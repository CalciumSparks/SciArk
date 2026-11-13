# SciArk 2.0 验收记录

日期：2026-11-14（2.0.1 修订）  
环境：Windows 11 x64 · Node 24 · Electron 45.2.3 · pnpm 11  
课题：`钠电池阳极材料综述`（26 篇文献）与 `现代人工智能是“效率外挂”还是“思维代偿”？`

> 本记录只列可复现的证据与限制，不把“页面能打开”写成“科学结论正确”。所有 AI 输出仍需研究者核对。

## 1. 自动化质量门

| 项目 | 命令 | 结果 |
| --- | --- | --- |
| 类型检查 | `pnpm run typecheck` | node + web 均通过 |
| 单元测试 | `pnpm test` | 26 个文件、241 项通过 |
| 渲染/主进程构建 | `pnpm run build` | 通过 |
| Web 客户端 | `pnpm run build:web` | 通过 |
| Web 服务端 | `pnpm run build:server` | `out/server/index.cjs` 3.5 MB |
| Windows 打包 | `pnpm package:win` | NSIS、portable、win-unpacked 均生成 |
| 绿色 ZIP | `pnpm package:zip` | `SciArk-2.0.1-win64-portable.zip` |

测试覆盖新增：`tests/rag.test.ts`（11）、`tests/zotero.test.ts`（18）、`tests/runProtocol.test.ts`（19）、`tests/discovery.test.ts`（15）、`tests/molecule.test.ts`（47）、`tests/usage.test.ts`（7）、`tests/promptLayout.test.ts`（6）。

## 2. 持久研究工作台与深度研究

- 工作台三栏：任务流、对话/运行、上下文与运行环境。
- 研究对话：Pi 读取项目文件、文献与笔记，返回中文回答；工具卡可见。
- 深度研究：run `fb7b2b3f` 完成，定位 8 段证据 / 8 篇文献，推理约 5,249 字，最终回答含方法共同点、分歧、空白、下一步与 `[R]` 引用；`status=completed`，`seq=2135`，约 5,875 tokens。
- 断线恢复：关闭/重开页面后从 snapshot 重建；终态 ack 写入 `acked_seq`。
- 截图：`.research/shots/v2-31-deep-research.png`、`v2-52-workbench-chat-done.png`、`v2-54-workbench-research-done.png`、`v2-55-workbench-restarted.png`。

## 3. 文献库 RAG

- `rag.stats`：79 篇论文、97 个 passage、68,484 字符（测试课题）。
- 英文查询 `hard carbon anode` 命中 2 段，最高分 0.832。
- `rag.ask` 返回中文回答、8 条引用；当题录与 PDF 正文不匹配时，模型明确指出“证据不足/材料不一致”，没有编造。
- 中文关键词查询在测试数据上曾出现 0 命中，说明 CJK 2–4 gram 对少量短摘要仍有限；这是已知边界，不是“语义检索”。

## 4. PDF 阅读、批注与页内问答

- 绑定测试 PDF：1 页、402 字符；`metadata.pdfFile` 写入，`pdfPages=1`、`pdfChars=402`。
- 文本层可选中；拖选句子保存四色批注，右侧列表显示 P.01 与笔记。
- AI 问答修复 `Buffer` → `Uint8Array` 后返回中文答案与 `[p.1]` 引用；模型指出题录与正文不一致。
- 截图：`.research/shots/v2-24-reader-b.png`、`v2-26-reader-annotation.png`。

## 5. 分子与计算化学

- 默认水分子在 Three.js 中可旋转、缩放；原子/键列表与 Gaussian 输入面板正常。
- 单元测试覆盖 XYZ 多帧、PDB CONECT、成键推断、Gaussian/ORCA 输入、日志解析、错误终止。
- 未执行真实 Gaussian/ORCA 计算；本工作台只准备输入与解析输出。
- 截图：`docs/screenshots/v2/molecule.png`。

## 6. 局域网协作

- Web 控制台点击「开启局域网协作」成功：状态「协作中 · 47800」，6 位动态密码 `661131`，显示多个本机 IPv4。
- 设备 1 / 分组 0；消息与快照通道已接。
- 限制：尚未在真实双机环境验证自动发现、加入、消息与快照同步；动态密码与会话令牌走明文 HTTP。
- 截图：`.research/shots/v2-62-lan-host.png`。

## 7. 跨平台与 Web 控制台

- `node out/server/index.cjs --port 7799`，`/health` 返回 `{"ok":true,"version":"2.0.1","platform":"win32"}`。
- `app:bootstrap` 经 HTTP RPC 返回设置与 3 个项目。
- Playwright Pixel 7：PWA manifest、service worker、移动端抽屉导航、工作台单列均正常。
- 截图：`.research/shots/web-console.png`、`v2-63-web-mobile.png`、`v2-64-web-mobile-nav.png`。

## 8. 打包版与单实例

- `release/win-unpacked/SciArk.exe` 启动成功，CDP 页面正常；`startup.log` 记录 `packaged=true`、`single instance lock=true`，`app.version()` 返回 `2.0.1`（Electron 45.2.3 / Node 24.22.2）。
- 打包版 Pi 端到端：prompt「只回复两个字：可用」→ 回答「可用」，status idle。
- 托盘：关闭窗口后进程数保持 3、页面 target 消失；再次启动同 exe 恢复已有窗口（页面 target 重新出现），第二个进程以 exitCode 0 退出。
- 单实例：先启动一个实例，再启动同 exe；第二个进程 5 秒内以 exitCode 0 退出，进程数保持 4，`startup.log` 记录 `single instance lock=false`。
- 排查记录：若 shell 里残留 `ELECTRON_RUN_AS_NODE=1`，Electron 会以 Node 模式运行，启动参数被 Node 拒绝，表现为 exit 9 且没有 `startup.log`；启动安装包/绿色版前需清除该环境变量。
- 多项目标签：切换到「钠电池阳极材料综述」，两个标签并存，当前课题正确切换。
- 截图：`.research/shots/v2-70-packaged-agent.png`、`v2-71-project-tabs.png`、`v2-99-packaged-201.png`。

## 9. 主题

四套主题在字体、侧栏宽度、顶栏高度、导航形态、面板圆角与背景纹理上有结构性差异：

- voyage：羊皮纸、书目录、珊瑚；observatory：深空网格、HUD、青色；
- herbarium：压花纸、标本抽屉、无衬线 500；celadon：灰青釉、开片、胶囊导航、大留白。

截图：`docs/screenshots/v2/theme-{voyage,observatory,herbarium,celadon}.png`。

## 10. 2.0.1 可读性与 Android 修订

- **字体**：25 个 renderer CSS 完成去衬线；所有 UI 字体回落到 `Segoe UI Variable Text / Segoe UI / Microsoft YaHei UI / Noto Sans SC / system-ui`；正文 15px/500，最小标注 11px；删除未使用的 Instrument Serif 与 `@font-face`。
- **回归**：替换脚本一度产生 `$1500` 错误，已修复；`pnpm run build:web` 与 `pnpm run typecheck` 通过。
- **托盘**：`startup.log` 记录 `tray ready`；关闭窗口后进程存活、CDP target 消失；再次启动同 exe 只恢复已有窗口并退出第二个进程。
- **手机 390×844**：任务流横向滚动、卡片 186px、抽屉导航、composer 单列、输入 16px；无横向溢出或控制台错误。截图 `research/shots/v2-92-android-phone.png`。
- **平板 820×1180**：阅读边距与触控目标放大，左任务轨与中栏保持双栏，右栏自动隐藏；无横向溢出或控制台错误。截图 `research/shots/v2-93-android-tablet.png`。
- **PWA**：manifest、service worker 与图标允许匿名获取，安装条件不再被 token 401 阻断。

## 11. 未完成/已知限制

- Linux 已配置 AppImage/deb 目标，但未在本机产出安装包；Android 是 PWA，不是原生 APK。
- 真实双机局域网、真实 Zotero 库、真实 Gaussian/ORCA 计算未验收。
- Web 控制台为单用户共享 token，无多用户权限与审计；公网部署需自行加 TLS/反代。
- 无 GUI 的 Node Web 控制台无法解密 Electron safeStorage 的 DPAPI 凭据；首次在 WSL/服务器/Android 使用时，需要在 Web 设置中重新录入 API Key（之后使用 AES-256-GCM + 本机 `secrets.key` 保存）。桌面端可解同一份 AES 回退格式，反向则不行。
- 分子工作台不做量子化学计算；RAG 不是神经网络 embedding；扫描版 PDF 无 OCR。
- 打包版未签名，SmartScreen 可能提示未知发布者。
