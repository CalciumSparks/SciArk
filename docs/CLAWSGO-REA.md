# ClawsGo 实现逻辑的 REA 静态复核

> 目的：不是复述产品文档，而是从 ClawsGo 已发布的前端产物中，找出“持久运行 + 订阅式增量 + 断线对账”在代码里的落点，判断哪些机制可以迁移到 SciArk。
>
> 工具：REA `analyze_javascript_application`（惰性语法分析，不执行应用代码）。
> 目标目录：`D:\Users\wenyu\Documents\Dev\Claws-Go\research\raw\app`。
> 选中文件：`useConversationStream-Y4vrQ_VQ.js`、`api-D8Uco-CL.js`、`useLocalDevice-DG7YJ22J.js`、`ChatMessageParts-Ba4T74VE.js`、`ChatMessages-Cxwj5864.js`、`_shell-NsvsRydh.js`。
> 证据：`ev_254ad00c236f857546d4101d06007545bdbca42f3f6177917d419a89501a8653`（应用图摘要）；`ev_261cb868f938146ecab05150871e6fd29a8c7b1b1fda65f480142528a5f69ac0`（路由视图，空）。
> 置信边界：只做了 6 个 chunk 的静态分析；390 个未选文件仍属未知。`_shell` 等 bundle 是压缩后的单行文件，行号只用于定位，不代表可读源码结构。静态匹配不能证明运行时一定走该分支。

## 一、代码里确认存在的机制

### 1. 订阅 key 与 40ms 合批

`useConversationStream-Y4vrQ_VQ.js` 第 7 行可直接读到：

- `Ct = 40`，渲染/通知合批间隔；
- `At = 100`，订阅上报节流；
- `Mt = 200`，客户端订阅 key 上限；
- key 构造函数：
  - `p:${messageId}/${index}` → full 层；
  - `t:${messageId}/${index}/${agentId}` → tracks 层；
- `Ft()` 只返回当前 `Map` 的前 200 个 key；
- `F(e=At)` 以 100ms 定时把 `[keys, fresh]` 通过 `send(++Nt, ...)` 上报；
- 失败后用 `[1e3,2e3,5e3,1e4,3e4,3e4]` 退避重试（1/2/5/10/30/30 秒）；
- 另有 `xt=55e3`（SSE 看门狗）和 `St=6e4`（settle 兜底）。

这与技术尽调报告中的“40ms 合批、100ms 上报、200 key 上限、55s 看门狗、60s settle”逐项对齐。

### 2. 客户端生成消息 id，失败可回滚

`api-D8Uco-CL.js` 第 22 行可见：

```js
sendMessage({
  conversationId, messageId, assistantMessageId, text, files,
  compact, goal, resume, modelId, effort, mode, context
})
```

`messageId`/`assistantMessageId` 均由客户端 `newId()` 生成；请求失败时把本地 pending 改成 `sendFailed` 并保留文本，供重试；成功时用服务端返回的 `userMessage`/`assistantMessage` seed 本地行。`stopMessage` 是独立动作，不依赖发送连接。

### 3. 受理与执行分离

`useConversationStream` 维护的是 `conversationId → pending / stopping / supplement` 的客户端状态；`interruptAndSend` 先发 `stopMessage`，再把补充消息排队后 dispatch。`supplement` 有 `sending / queued / later / read / withdrawn / ended` 等状态，说明“人在环转向”是独立于当前轮执行的队列，而不是简单地 abort 当前请求。

### 4. 工具结果与失败谱系

`api` chunk 中有 `notRun` 三态：

- `rejected` → `chat_tool_rejected`
- `blocked` → `chat_tool_blocked`
- `interrupted` → `chat_tool_interrupted`

还有 `output-error` 分支和 `Write`/`Edit` 的 diff 生成。工具输出被折叠为 `detail`/`diff` 等 UI part，符合“服务端给结构，客户端决定展开”的分工。

### 5. 流式通道

同文件第 7 行可见 `EventSource` 风格的 `data:` 解析、SSE 帧处理和重连退避；55s 看门狗说明客户端会主动判定连接失活，而不是等 TCP 超时。

## 二、对 SciArk 的迁移判断

| ClawsGo 机制 | SciArk 的对应实现 | 取舍 |
| --- | --- | --- |
| 客户端生成 id | `RunService.start` 接收客户端 `runId`；工作台用 `crypto.randomUUID()` 预生成 | 已实现 |
| 帧带 seq、delta 追加 | `src/shared/runProtocol.ts`：`applyRunFrame`、去重、容量上限 | 已实现 |
| 断线 snapshot + ack | `runs.get` 返回 snapshot；工作台重开后重建并 ack | 已实现 |
| 订阅裁剪 / clipped 预览 | runProtocol 有 `clipPreview`；当前 UI 一次性渲染 part，尚未按展开状态回传订阅 key | 部分实现 |
| 受理与执行分离 | `runs`/`run_frames` 落库；关闭页面不取消运行 | 已实现 |
| 工具审批 | runProtocol 有 permission 帧类型；UI 尚未接审批队列 | 待补 |
| 60s settle / channel-ack | 当前以 `done`/`error` 终态 + `markRunningRunsInterrupted` 收敛 | 已用简化语义 |
| 上下文仪表 | `ai_usage.breakdown` + 用量面板八段堆叠条 | 已实现 |

## 三、没有从静态产物中证明的部分

- 无法证明 `reportExpanded` 的服务端路由与鉴权逻辑；静态分析只看到客户端上报函数，没有后端代码。
- 无法证明 SSE 帧的完整集合与真实到达顺序；压缩 bundle 里的分支可能被运行时裁剪。
- 无法证明多智能体 `tracks` 的合并规则；`t:` key 只能说明分层存在。
- 无法证明云端主机/本机 daemon 的切换与休眠恢复；那属于控制面与执行面，不在前端 chunk 里。

这些未知不应被写成“已确认”。SciArk 的 README 只把上述代码事实作为设计参考，不宣称复刻了 ClawsGo 的全部实现。

## 四、复现命令

```powershell
# 已执行，证据 ID 见文首
# REA: analyze_javascript_application
#   input_path = D:\Users\wenyu\Documents\Dev\Claws-Go\research\raw\app
#   format = directory
#   source_paths = 上列 6 个 chunk
```

同目录 `runProtocol.ts` 的常量与测试是 SciArk 对这套机制的**独立实现**，不是 ClawsGo 代码的复制。
