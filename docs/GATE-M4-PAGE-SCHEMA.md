# Gate M4：校园页面结构分析与文献适配

SciArk 的校园通道不绕过任何权限。用户在应用内的独立窗口里用自己的学校账号登录 WebVPN，再从学校数据库门户检索；SciArk 只读取**用户已经打开的那个页面**的可见结构。

这套读取在 2.11 之前靠手写选择器（知网、万方、ScienceDirect、IEEE、Google Scholar 等）+ AI 兜底。学校太多、平台太多、页面还会改版，手写选择器无法覆盖。Gate M4 的目标是：把"看页面 → 认出结构 → 记住规则 → 复用抽取"变成一条可确认、可回看的链路，并为后续 AI 自动适配留出稳定接口。

本文定义这条链路的三个环节、字段契约与安全边界。实现分两层：Electron 主进程负责采集与提议，Rust core 负责在原生端复用同一套字段词汇。

## 1. 三层设计

### 1.1 采集（probe）

`campus.probePage` 在用户当前的校园窗口（`BrowserWindow.webContents`）里执行只读脚本，收集：

- 页面标题与地址；
- 表单：选择器、`action`、`method`、具名输入框；
- 重复出现的条目候选：容器选择器、数量、前几条标题；
- 登录墙与验证码信号（密码框、`login`/`captcha` 文案、站点验证页特征）；
- 可见正文样本（截断到 8,000 字符，仅用于判断页面类型）。

采集结果结构化为 `CampusPageProbe`，不写入磁盘，不主动上传。没有校园窗口时返回中文提示而不是抛错。

### 1.2 提议（propose）

`proposeCampusPageSchema(probe)` 先做启发式映射：

| 信号 | 推断字段 |
| --- | --- |
| 搜索表单里的文本输入 + 提交按钮 | `queryInputSelector` / `submitSelector` |
| 重复次数最多的条目容器 | `itemSelector` |
| 条目内最长的链接文本 | `titleSelector` / `linkSelector` |
| 条目内的 `<a href>` | `linkSelector` |
| 年份、作者、期刊样式文本 | `yearSelector` / `authorsSelector` / `venueSelector` |
| 摘要块 | `abstractSelector` |
| 含"下一页"、`page=`、`next` 的链接 | `nextPageSelector` |

当用户在设置里启用了 AI 且发起探测时勾选了"用 AI 细化"，主进程把上述**结构化摘要**（不含正文全文、不含账号信息）交给 AI，要求只返回 JSON 选择器；返回值经 `normalizeCampusPageSchema` 校验后才使用。AI 不可用、超时或返回非法 JSON 时保留启发式结果，并标注 `generatedBy: 'heuristic'`。

置信度 `confidence` 为 0–1：命中越多、结构越整齐越高；任何字段缺失都会拉低整体置信度，用户可以在保存前手动改。

### 1.3 存储与消费（schema）

保存后的规则进入本机设置 `settings.campus.pageSchemas`（`CampusPageSchema[]`），字段见下节。抽取时按以下顺序匹配：

1. `url` 前缀 + `source`/`platformId` 同时命中的用户规则；
2. 内置选择器（知网、万方、ScienceDirect、IEEE、Google Scholar 等）；
3. 通用启发式；
4. AI 从可见正文提取（`extractedBy: 'ai'`）。

命中用户规则时返回 `extractedBy: 'dom'`，并在结果里带上所用规则的 `id`，方便回看"这条题录是按哪条规则抽出来的"。

> 规则是"选择器"，不是"页面快照"。页面改版后规则失效会退回下一层，不会伪造题录。

## 2. 字段契约

| 字段 | 含义 | 示例 |
| --- | --- | --- |
| `queryInputSelector` | 检索框 | `input[name="q"]` |
| `submitSelector` | 提交按钮 | `button[type="submit"]` |
| `itemSelector` | 单条结果容器 | `.result-item` |
| `titleSelector` | 标题 | `h3 a` |
| `linkSelector` | 详情链接 | `h3 a` |
| `authorsSelector` | 作者 | `.authors` |
| `yearSelector` | 年份 | `.year` |
| `venueSelector` | 期刊/来源 | `.journal` |
| `abstractSelector` | 摘要 | `.abstract` |
| `nextPageSelector` | 下一页 | `a.next` |

选择器一律是 CSS 选择器，相对 `itemSelector` 解析（`itemSelector` 本身相对文档）。空字符串表示"该字段不适用"。

`CampusPageSchema` 其余字段：

- `id`：本机唯一 id；
- `school`：学校名（来自选校）；
- `source`：来源 id（如 `campus-db-13`）；
- `platformId`：WakeUp 平台 id（如 `cnki`）；
- `url` / `title`：采集时的页面地址与标题；
- `generatedBy`：`heuristic` / `ai` / `user`；
- `confidence`：0–1；
- `aiModel`：参与提议的模型（没有则为空）；
- `capturedAt`：采集时间（ISO 字符串）；
- `notes`：人工备注。

## 3. 对外接口

### Electron IPC

```ts
const probe = await window.sciark.campus.probePage({ useAI: true })
// probe.probe   采集结果
// probe.proposed 提议的规则（未保存）
// probe.warning 中文提示（无窗口、无 Key 等）

await window.sciark.campus.savePageSchema({ ...probe.proposed, id: 'cnki-1' })
const rules = await window.sciark.campus.pageSchemas()
await window.sciark.campus.deletePageSchema('cnki-1')
```

对应 channel：`campus:page-probe`、`campus:page-schemas`、`campus:page-schema-save`、`campus:page-schema-delete`。

### 能力（AI Agent 可调用）

- `literature.campusSchools`：按关键词搜索全国高校入口库；
- `literature.campusSchool`：读取一所学校的 VPN/CARSI 状态与 30 个库的派生入口；
- `literature.campusPageSchema`：读取当前已保存的页面规则（Gate M4 消费方用它决定抽取策略）。

### Rust core（原生端共用）

`campus.pageSchemaContract` 返回同一套 10 个字段名、`generatedBy` 枚举、置信度范围与版本号。原生端实现抽取时按此契约读写，不各自发明字段。

契约见 [`protocol/native-core-v1.md`](../protocol/native-core-v1.md) 的 M2.4 小节。

## 4. 安全与隐私边界

- 不保存学校账号、密码、Cookie、WebVPN 会话 token；
- 不自动登录、不自动填写账号、不绕过验证码；
- 探测只读当前页面 DOM，不点击、不提交表单；
- AI 细化只发送结构化摘要（选择器候选、字段名、截断标题），不发整页正文；用户可关闭 AI，只用启发式；
- 规则保存在本机设置里，随课题库一起由用户自己管理；
- 规则失效时明确提示"选择器未命中"，不生成假题录。

## 5. 演进（M4 之后）

1. **批量探测**：一次探测多个学校/多个库，生成规则库；
2. **规则评分与自愈**：按命中率排序，失效规则自动降级并提示重测；
3. **共享与同步**：把验证过的规则导出为 JSON（不含任何会话信息），供同校用户导入；
4. **与 Gate M4 抽取器打通**：规则命中时跳过 AI，直接走 DOM 抽取，降低 token 成本；
5. **可视化标注**：在页面上点选标题/作者/年份，直接生成规则（`generatedBy: 'user'`）。

## 6. 验收

- 选校后，校园数据库目录里的 30 个库显示该校派生入口；
- 打开校园页并点击"分析当前校园页"，得到字段完整度与置信度；
- 保存规则后，从同一页面检索能按规则抽取题录（`extractedBy: 'dom'`）；
- 删除规则后退回内置选择器 / AI 兜底；
- 无校园窗口、无 AI Key、AI 返回非法 JSON 三种情况都有中文提示且不崩溃。
