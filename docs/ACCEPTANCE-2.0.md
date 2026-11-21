# SciArk 2.x 验收记录

日期：2026-11-21（2.10.0 修订）
环境：Windows 11 x64 · Node 24 · Electron 45.2.3 · pnpm 12
课题：`钠电池阳极材料综述`（26 篇文献）与 `现代人工智能是“效率外挂”还是“思维代偿”？`

> 本记录只列可复现的证据与限制，不把“页面能打开”写成“科学结论正确”。所有 AI 输出仍需研究者核对。

## 1. 自动化质量门

| 项目 | 命令 | 结果 |
| --- | --- | --- |
| 类型检查 | `pnpm run typecheck` | node + web 均通过 |
| 单元测试 | `pnpm test` | 41 个文件、335 项通过 |
| 渲染/主进程构建 | `pnpm run build` | 通过 |
| Web 客户端 | `pnpm run build:web` | 通过 |
| Web 服务端 | `pnpm run build:server` | `out/server/index.cjs` 3.6 MB |
| Windows 打包 | `pnpm package:win` | NSIS、portable、win-unpacked 均生成 |
| 绿色 ZIP | `pnpm package:zip` | `SciArk-2.10.0-win64-portable.zip` |

测试覆盖新增：`tests/rag.test.ts`（11）、`tests/zotero.test.ts`（18）、`tests/runProtocol.test.ts`（19）、`tests/discovery.test.ts`（15）、`tests/molecule.test.ts`（47）、`tests/smiles.test.ts`（7）、`tests/quantumCube.test.ts`（6）、`tests/usage.test.ts`（7）、`tests/promptLayout.test.ts`（6）、`tests/searchStrategy.test.ts`（6）。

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

- `node out/server/index.cjs --port 7799`，`/health` 返回 `{"ok":true,"version":"2.0.2","platform":"win32"}`。
- `app:bootstrap` 经 HTTP RPC 返回设置与 3 个项目。
- Playwright Pixel 7：PWA manifest、service worker、移动端抽屉导航、工作台单列均正常。
- 截图：`.research/shots/web-console.png`、`v2-63-web-mobile.png`、`v2-64-web-mobile-nav.png`。

## 8. 打包版与单实例

- `release/win-unpacked/SciArk.exe` 启动成功，CDP 页面正常；`startup.log` 记录 `packaged=true`、`single instance lock=true`，`app.version()` 返回 `2.0.2`（Electron 45.2.3 / Node 24.22.2）。
- 2.0.2 打包版使用独立 `--user-data-dir` 复核：关闭窗口后进程保持 3 个、页面 target 消失；再次启动同 exe 恢复已有窗口，第二个进程 8 秒内以 exitCode 0 退出；`startup.log` 记录 `single instance lock=false`。
- 打包版 Pi 在 2.0.1 已验证；2.0.2 隔离配置没有 API Key（`hasApiKey:false`），未伪造 Key，因此本轮未重跑代理端到端。代理代码路径本轮未改。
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

## 11. 2.0.2 功能验收

- **PDF 触控笔**：Playwright 在已绑定 PDF 上选择触控笔、拖画 10 个点；出现 `PEN NOTE · P.1`，识别到 78 字圈选内容，墨迹 polyline 落库，批注列表新增一条；截图 `.research/shots/v202-reader-ink.png`。
- **SMILES**：`tests/smiles.test.ts` 7 项通过；阿司匹林 `CC(=O)Oc1ccccc1C(=O)O` 解析为 C9H8O4、180.16 g/mol、21 atoms / 21 bonds；三维为弹簧-斥力预览构型，界面注明非量子优化。截图 `.research/shots/v202-smiles.png`。
- **量子表面**：`tests/quantumCube.test.ts` 6 项通过；合成水 HOMO cube（34×34×34、3 原子、1 dataset）载入后生成 11,392 个三角形，轨道正负相位与 ESP 色尺可见；截图 `.research/shots/v202-homo.png`。
- **滚动修复**：分子页 `.molecule-inspector` 改为页面内滚动列，`.content-scroll` 实测可滚到底；计算台 `.jobs-detail` 为独立滚动区，终端固定高度，产物区不再被挤出。
- **计算运行时路径**：设置新增 `compute.pythonPath` / `compute.rPath`；计算台可填写绝对路径并“保存并检测”，`RuntimeInfo.manual` 区分手动与自动探测。实测把 `pythonPath` 指向 bundled Python 3.12.14，`jobs.runtimes(true)` 返回 `manual:true`、`command` 为该绝对路径、版本 `Python 3.12.14`；检测后已恢复为空（继续使用自动探测）。
- **协作邮箱/角色**：`lan.start(projectId,'alice@example.com')` 返回动态密码；用该密码 `POST /api/join`（`bob@example.com`、独立 MAC）成功；`status.members` 显示 alice owner、bob participant；调用 `lan.transferOwner(projectId,'bob@example.com')` 后 owner 变为 bob、alice 降为 participant，设备 email/role 同步；截图 `.research/shots/v202-lan-email.png`。仍未在真实双机发现与消息通道上验收。
- **主题词检索**：`tests/searchStrategy.test.ts` 6 项通过；SearchView 默认追加 MeSH/LCSH/FAST 查询，可在筛选面板关闭；PubMed 源默认启用。
- **校园数据库目录**：设置 → 校园通道列出 30 个数据库（外文/中文/试用），点击经 WebVPN 窗口打开。
- **研究产物入稿**：计算任务与分子工作台均有「加入写作」；写作舱项目证据显示「研究产物」，点击「插入本节」后编辑器包含方法/参数/结果内容；截图 `.research/shots/v202-writing-assets.png`。

## 12. 2.1.0 能力、集群、成稿与出版级图表

- **能力 API**：`research.capabilities` 返回 23 项能力；`research.invoke` 实测 `molecule.smiles`（CCO→C2H6O/46.069/9 atoms/8 bonds）与 `figure.guide`。
- **多智能体集群**：`research.cluster` 四角色并行生成，主编综合；实测 4 个角色均返回，UI 结果卡保留综合结论与角色意见。
- **一键成稿**：`research.manuscript` 生成 6 节、12,293 字文稿并保存到写作舱；单节输出预算不足时自动从 8192 提高到 16384 重试，失败写占位而不丢整篇。
- **图表规范**：`scientific-figure-making` 复制到 `resources/skills/`；图表工坊 5 个模板、6 色出版色板、出版级样式；SVG 导出 `<svg width="1200" height="720">`；Web 端 PNG 实测 2400×1776、白底、约 208KB。
- **论文模板**：模板规划弹窗显示图表规范卡（3 条预览、总计 10 条规则）；规则规划自动继承 `FIGURE_RULES`。
- **关闭与多开**：关闭询问支持托盘/退出/取消、运行任务警告与「不再提醒」；设置中可调整；`instance.lock` + 单实例锁。2.1.0 修复了 `creatingMainWindow` 未复位导致第二次启动无法恢复窗口的问题；`app.closeWindow` 实测触发原生关闭询问，默认按钮「最小化到托盘」可正常隐藏主窗口。
- **不预置学校**：校园门户默认值为空，设置页由用户填写；空地址时校园窗口显示引导页，不再打开任何学校地址。旧设置的 `vpnUrl/institution` 通过 settings version 2 迁移清空。
- **运行时定位**：界面经纬度优先请求设备定位（`navigator.geolocation`），失败时回退到 `app.location`（IP 定位，6 小时缓存）；无定位时显示 `LOCAL · POSITION UNAVAILABLE`，不再写死城市坐标。
- **Google 来源**：Google Scholar / Google Research 已加入来源选择；Scholar 遇到人机验证返回明确 warning，Research 通过 OpenAlex 的 Google 机构过滤检索，不抓取验证页。
- **工作台头部**：改为「RESEARCH WORKBENCH + 研究对话/深度研究 pill」的纵向标题区与独立动作行，窄中栏不再把标题压成 `p...`。
- 质量门：typecheck 通过，`pnpm test` 28 文件 257 项通过；`pnpm build:web`/`build:server` 通过。

## 13. 2.2.0 校园隐藏检索与来源扩展

- **校园隐藏检索**：登录校园通道后，文献雷达新增「校园 CNKI / 校园 万方 / 校园 Scholar」；后台隐藏浏览器复用 `persist:sciark-campus` 会话，DOM 优先提取，结构不熟时由 AI 从可见正文提取。门户为空、登录页、验证码、零结果均返回明确 warning，不伪造记录。
- **实测**：临时以 `https://www.cnki.net/` 作为门户，`campus.search({query:'hard carbon anode',source:'cnki',limit:5})` 23,983ms 返回 5 条、`extractedBy='dom'`、首条「Optimally Carbonized Mangrove Wood-Derived Hard Carbon…」，随后清空门户；真实学校 WebVPN 登录后的机构全文权限仍需用户配置后验收。
- **Pi API**：第 24 项能力 `literature.campusSearch` 注册到能力注册表；`research.invoke` 与 Pi 的 `sciark_call` 均可调用；空门户时返回中文 warning。
- **来源扩展**：Google Scholar / Google Research 加入来源；Scholar 人机验证返回 warning，Research 通过 OpenAlex Google 机构过滤检索。
- **来源 UI**：12 个来源、校园数据库目录 30 项、来源级 warning；截图 `.research/shots/campus-sources.png`、`campus-directory.png`、`campus-warning.png`。
- **隐私与去硬编码**：不预置学校门户；`settings version 2` 迁移清空旧学校地址；经纬度优先设备定位、失败回退 IP；仓库中不再有青岛/QUST/固定城市坐标。
- 质量门：typecheck 通过，`pnpm test` 29 文件 261 项通过。
## 14. 2.3.0 斜杠命令、智能检索与 Papilot 式审阅

- **斜杠命令**：工作台 `/` 面板共 27 项，覆盖 24 项能力 + 集群 + 深度研究 + 一键成稿；`/project`、`/query`、`/smiles CCO`、`/note` 等已实测；未知命令返回中文提示。
- **智能检索**：`/query hard carbon anode first-cycle efficiency` 生成英文布尔式与中文检索词；默认免费源 + Google Research；校园会话有效时追加校园 CNKI/万方；返回 24 条带 score/reason 的候选。截图 `docs/screenshots/v2/slash-smart.png`。
- **人在环选择**：勾选 2 条并「收入已选」后显示「已收入 2 篇（重复 0）。本轮检索结束。」；未自动收入任何候选。
- **Papilot 式审阅**：写作舱「审阅」打开纸面预览，选中段落写下意见；AI 只重写该段；修订卡显示原文/修订，可接受、拒绝、评论；接受后写回当前章节并在写回前建立版本快照。实测接受后编辑器正文更新，截图 `docs/screenshots/v2/papilot-review.png`。
- **校园工具栏**：`#hintRis` 未勾选时提示先勾选；`#hintImport` 聚焦主窗口并打开文献雷达导入框；截图 `docs/screenshots/v2/campus-back-import.png`。
- 质量门：`pnpm run typecheck` 通过；`pnpm test` 30 文件 267 项通过；`build:web`/`build:server` 通过。

## 15. 2.4.0 写作舱 LaTeX、期刊模板与全来源智能检索

- **写作舱默认 LaTeX**：`WritingPage` 默认打开 `latex` 视图；整篇 `.tex` 可编辑；「同步到章节」用 `latexToSections` 回写结构化章节；「从章节重生成」用 `defaultLatexSource` 重建；导出 `.tex` 在 Web 端走 Blob 下载。实测默认源 14,681 字符；套用 Nature 模板后下载 17,542 字节，文件名为「现代人工智能是…（初稿）.tex」。
- **26 套期刊模板**：`src/shared/latexTemplates.ts` 内置 Nature、Science、Cell、IEEE、ACM、Elsevier、Springer、ACS、RSC、Wiley、MDPI、PLOS、PNAS、NeurIPS、ICML、CVPR、ACL、APS/REVTeX、MNRAS、A&A、Frontiers、BMC、JHEP、Optica、AAS、Generic；每套含 documentclass、packages、bibStyle、章节骨架；模板弹层显示 26 张卡。模板为非官方类文件，投稿前需替换出版社最新模板。
- **智能检索覆盖全部来源**：免费源显式加入 Google Scholar / Google Research；检测到有效校园会话时加入 30 个校园订阅库与 3 个自动检索通道（共 33 个校园来源）。3 个可自动检索的校园源走隐藏浏览器，其余无公开入口的库返回「从校园门户手动进入」的 warning，不伪造记录。
- **文献雷达接力**：`/query` 在 Workbench 触发后自动跳到文献雷达，候选 24 条带 score/reason 等待勾选；「收入已选并总结」导入后回到工作台，命令结果卡显示「已收入 5 篇（重复 0）。本轮检索结束。」。实测截图 `docs/screenshots/v2/smart-search-radar.png`、`smart-search-summary.png`。
- **来源选择 UI**：免费源 grid 与「校园订阅来源 · 30 个」折叠区分组；校园库默认关闭；选中后显示来源级 warning。
- **账号隔离**：调试用学校账号未写入源码、README、测试或安装包；`git grep` 未发现账号/密码。开发设置中的学校门户在交付前清空。
- **打包**：`SciArk-2.4.0-x64.exe` 151,493,576B、`SciArk-2.4.0-portable.exe` 134,491,221B、`SciArk-2.4.0-win64-portable.zip` 201,568,565B；SHA256 分别 `11eabd267425c3fb5e41e99b17e0e408e2c2e6d22e59de7e2f51c6d001e9d843`、`4853c3c16a982fe6b9c82dea490e564f5e3783f71a6a3e538b043d321a70de03`、`7d4c79b2f2281bee7fad90e33242bbb931bb04a11de3f157c0625e7632890f99`。
- **打包版验证**：`app.version()=2.4.0`；已有 3 个项目；写作舱默认 LaTeX 视图可打开；关闭窗口后进程保留、第二实例 exit 0、进程数保持 4；`resources/skills/scientific-figure-making` 随包分发。
- 质量门：`pnpm run typecheck` 通过；`pnpm test` 32 文件 277 项通过；`pnpm run build`、`build:web`、`build:server` 通过。

## 16. 2.5.0 写作舱设置、批注圆盘与 Ester 风格分子出图

- **写作舱设置**：新增「设置 → 写作舱」四张卡：通知（总开关、提示音、5 个场景）、审阅偏好（备选方案、默认视图、联网核对参考文献、追踪间接影响）、常用批注、技能库。保存后 `window.sciark.settings.get().studio` 返回完整对象，批注 5 条、内置技能 8 条；重启应用仍保留。
- **三栏审阅工作室**：审阅打开后为左侧改动/批注/章节、中间 A4 纸面、右侧对话/批注/历史；顶部进度 `0/1`、接受全部/拒绝全部、撤销、保存到文稿。选中第一段后出现 6 个批注按钮，数字 1–5 可直接执行，0/Esc 取消；点击「润色」生成 Change 1，BEFORE/AFTER 词级高亮，状态保持待决定。
- **技能库**：审阅顶部「技能」打开 8 项内置技能，支持搜索与 scope 标签；有选段时直接生成修订，无选段时把 prompt 写入 composer。
- **通知**：仅在浏览器通知权限已授予时发送；生成修订、错误、保存分别触发 review/error/complete 场景，受总开关与场景开关约束。未授予权限时静默，不阻塞审阅。
- **Ester 风格分子出图子集**：四种渲染预设、白底/透明 2400px PNG、结构库、V2000 MOL 导入导出、Gaussian/ORCA 电荷/自旋/核数/内存字段；结构库加载咖啡因显示 24 atoms / 25 bonds。截图 `docs/screenshots/v2/molecule-workbench.png`。
- 截图：`docs/screenshots/v2/review-studio.png`、`studio-settings.png`。
- **打包**：`SciArk-2.5.0-x64.exe` 151,517,257B、`SciArk-2.5.0-portable.exe` 134,520,130B、`SciArk-2.5.0-win64-portable.zip` 201,594,421B；SHA256 分别 `61b4297ccb2cd1ca7b333127c914741e58ec2b98236b6e4faa156ef0b1cf71f8`、`7af6b61e95d302f2663cbeabb1876b8e42fddd220f4881a05f3a8cfc101731b0`、`61c910e76201b888f9102d273b43487a6b5688e624428304164534f7d9d366f3`。
- **打包版验证**：`app.version()` 返回 `2.5.0`（Electron 45.2.3 / Node 24.22.2 / Chrome 156）；打开现有课题写作舱「审阅」，默认落在「文稿」，3 个段落正常显示；打包版 `settings.get().studio` 返回 5 条批注、8 条技能。
- 质量门：`pnpm run typecheck` 通过；`pnpm test` 34 文件 285 项通过；`pnpm run build`、`build:web`、`build:server` 通过。

## 17. 2.6.0 Ester 式分子工作台与审阅备选方案

- **四步工作台**：分子页为「结构 → 任务 → 方法 → 输出」；左图标栏与步骤栏、中央画布、右参数/结果栏；左栏步骤可滚动定位，右栏可收起/展开。
- **结构来源**：结构库 7 个常用分子；SMILES 解析；XYZ/PDB/MOL/SDF 导入；V2000 MOL 导出。
- **出图**：CPK / 青碳高光 / 柔和透明 / 线框四种渲染；白底/透明 2400px PNG；水分子画布与图例正常。
- **量化输入**：Gaussian/ORCA 电荷、自旋多重度、核数、内存字段写入输入文件。
- **审阅备选方案**：`studio.review.alternatives=2` 时 AI 返回两份修订；审阅卡可切换「方案 1 / 方案 2」，切换后 BEFORE/AFTER diff 同步更新，接受/拒绝仍只作用于当前方案。
- 截图：`docs/screenshots/v2/molecule-workbench.png`、`.research/shots/v251-review-variants.png`。
- **打包**：`SciArk-2.6.0-x64.exe` 151,519,070B、`SciArk-2.6.0-portable.exe` 134,531,808B、`SciArk-2.6.0-win64-portable.zip` 201,596,081B；SHA256 分别 `3398381ec447b96f36844ae171ee491c85e462434f368f75120faecb81147be8`、`122c7b684a5ca2639fbd09ef27aa8b3ca2a67bf46ba446be4da0d6d812302b11`、`693671408782f1031f5aa550efc1a41bdcf860bff05a825524de7f7d462466a2`。
- **打包版验证**：`app.version()=2.6.0`（Electron 45.2.3 / Node 24.22.2 / Chrome 156）；分子工作台为 4 步、结构库 7 项、栅格 `48px 205px 426px 300px`；截图 `.research/shots/v260-packaged-molecule.png`。
- 质量门：`pnpm run typecheck` 通过；`pnpm test` 34 文件 285 项通过；`pnpm run build`、`build:web`、`build:server` 通过。

## 18. 2.7.0/2.7.1 Ester 导入与 Papilot 协作

- **Ester 导入**：`.es` 清单校验 `sciyue-project/v1`，只读解析 `assets` 与 registry JSON；结构从 `atoms/bonds`、`molfile` 或 MOL/XYZ 资产提取；最多 40 个，按元素+坐标去重；缺失资产/非法 JSON 给出警告而不中断。已用真实 `.es` 文件验证读取；不修改 Ester 项目。
- **Papilot 导出**：写作舱生成 `paper/main.tex`、`paper/references.bib`、`README-SCIARK.md`、`sciark-export.json`；`main.tex` 默认包含完整 `\documentclass`，可被 Papilot「Open Folder」识别。
- **Papilot 导入**：优先读取 `.git/papilot/settings.json` 的 `main`/`source_dir`；否则扫描 `main.tex` 或含 `\documentclass` 的 `.tex`。导入前建立快照，保留标题与章节结构。
- **AI Agent 直接操作**：四项能力 `interop.esterOpen`、`interop.papilotOpen`、`interop.papilotTask`（dangerous）、`interop.papilotState` 与四条斜杠命令；Electron 中 `research.capabilities` 已确认暴露。Papilot 未安装/依赖缺失时返回可执行的中文错误，不会静默失败。
- **已验证**：`tests/interop.test.ts` 8 项；`pnpm run typecheck` 通过；`pnpm test` 35 个文件、293 项通过。
- **模拟 Papilot 验收**：用本地 mock HTTP 服务验证 `/api/health`、`/api/state`、`/api/projects/open`、`/api/tasks` 的请求体与返回；`interop.papilotState`/`papilotOpen`/`papilotTask` 均返回预期摘要；Papilot 依赖缺失时会快速返回「进程已退出…请先安装依赖」，不再等 30 秒。
- **打包**：`SciArk-2.7.1-x64.exe` 151,532,993B、`SciArk-2.7.1-portable.exe` 134,547,562B、`SciArk-2.7.1-win64-portable.zip` 201,616,172B；SHA256 分别 `ad2fbca0a7f05ababe8dc8fabfa8cc9625badf1601f5493cd34c4124958b3c9a`、`1ef1cf5c7833996d77f3a5403214661bc24a1de7a3cd5944bb4ff6b10acd7032`、`1e377ecbc4a327833af88f92464a927bf31b71e7eb92b359935d3be077aaee28`。
- **打包版验证**：`app.version()=2.7.1`（Electron 45.2.3 / Node 24.22.2 / Chrome 156）；四项 `interop.*` 能力存在；写作舱顶部 Papilot 菜单显示导出/导入两项；截图 `docs/screenshots/v2/papilot-export.png`。

## 19. 2.7.1 WSL Papilot 真实链路

- 用户本机 Papilot 为 Windows 桌面版（`%LOCALAPPDATA%\Programs\Papilot\Papilot.exe`），后端运行在 WSL `FedoraLinux-43`；`%APPDATA%\Papilot\environment.json` 为 `{"kind":"wsl","distribution":"FedoraLinux-43"}`。
- 桌面版端口不固定：`desktop-port-wsl-*.json` 记录当前端口（本次 43981）；`interop.papilotState` 自动发现该端口，返回 Papilot 0.10.4 的项目与任务状态。
- 打开项目时自动把 `D:\Users\wenyu\Documents\SciArk Projects\papilot-test` 转为 `/mnt/d/Users/wenyu/Documents/SciArk Projects/papilot-test`；从 `/api/state` 取 CSRF token 并带 `x-papilot-token`，POST 成功。
- 实测 `research.invoke(projectId,'interop.papilotOpen',{folder})` 返回「已在 Papilot 中打开「papilot-test」。」，`project.path` 为 WSL 路径，`started=false`（桌面版已在运行）。
- **Ester 启动**：`interop.esterOpen` 在 Downloads 的便携包中按版本倒序选择，实测启动了 `Ester-Studio-v2.1.1 ...\Ester-Studio.exe` 并传入 `.es` 路径；最小测试 `.es` 被 Ester 自己的格式校验判为“项目工作区格式不受支持”，说明启动链路有效、项目内容仍由 Ester 校验。真实用户项目应在 Ester 中创建后再由 SciArk 打开。
- **仍未验收**：`interop.papilotTask` 的真实任务提交（Papilot 当前运行时未连接 Agent）；真实有效 `.es` 项目的打开后状态。

## 20. 2.7.2 校园来源平级化

- 用户要求（m15743）：30 个校园订阅库与校园 CNKI / 万方 / Scholar 平级，均可单独启闭，均可进入 AI Agent API 与文献查找流程。
- 来源模型：`LITERATURE_SOURCES` 共 42 项 = 9 个非校园源 + 33 个校园源；`CAMPUS_LITERATURE_SOURCES` 为 30 项。每个校园源都有独立 id，默认关闭（校园 CNKI 为已有设置保留）。
- 界面：文献雷达的「校园订阅来源 · 33 个」是一个折叠组，33 个 toggle 全部可独立启停；不再分“3 个可自动检索”和“30 个只能手点”两层。说明文案明确“都会进入检索报告，也可通过 AI Agent 的 `literature.search` / `literature.campusSearch` 调用”。
- 检索入口：`buildCampusSearchUrl('campus-db-N', q)` 从 `CAMPUS_DATABASES[N-1].searchUrl` 生成 URL；ScienceDirect、WILEY、ACS、RSC、IEEE、CNKI、维普、万方 8 个库已填公开检索 URL；无 URL 的库返回明确 warning，不伪造题录。
- Agent API：`papers.search` 的 sources 白名单改为全部 `SOURCE_BY_ID`；`campus.search` 接受 `cnki|wanfang|scholar|campus-db-1…30`；`literature.campusSearch` 对 `campus-db-N` 透传；`literature.smartSearch` 只在校园会话有效时加入“用户已启用”的校园来源。
- 验证：展开组显示 33 个 toggle；单独开启 ScienceDirect 后 `settings.literature.enabledSources` 持久化为 `campus-db-2`，再关闭恢复；`literature.campusSearch({source:'campus-db-2'})` 与 `papers.search({sources:['campus-db-2']})` 均返回只针对该源的“校园门户未配置”warning，未回退免费源。截图 `.research/shots/v272-campus-sources-open.png`。
- 截图：`.research/shots/v272-campus-sources-open.png`，归档为 `docs/screenshots/v2/campus-sources-33.png`。
- **打包**：`SciArk-2.7.2-x64.exe` 151,542,749B SHA256 `3E3BE403BDBE1158DDCCEBA11FD01B0E811173A6A4CA024840A7EEF32BDFB955`；`SciArk-2.7.2-portable.exe` 134,521,046B SHA256 `1B3879F6BAEA65CEA813C8ED08E7DC2BA7E1E7A1396867198D36EEF8FD32479C`；`SciArk-2.7.2-win64-portable.zip` 201,628,121B SHA256 `2D07E8AFC902F769224080575754FE38F1E30F2AD3CBB8393626BCBCA7F79C7A`。
- **打包版验证**：`app.version()=2.7.2`（Electron 45.2.3 / Node 24.22.2 / Chrome 156）；文献雷达显示「校园订阅来源 · 33 个」、33 个 toggle、「已启用 1 / 42 个来源」；`literature.campusSearch({source:'campus-db-2'})` 与 `papers.search({sources:['campus-db-2']})` 均返回只针对该源的校园门户 warning。
- 测试：`tests/campusSources.test.ts` 5 项（33 个 campus 来源、42 个唯一 id、URL 路由、无 URL 空串）；全量 35 文件 295 项通过。

## 21. 2.7.3 校园测试账号验收与短名兼容

- 按用户提供的测试账号完成真实登录链路；账号、密码、Cookie 不写入源码、README、测试或安装包。
- 手动链路：校园通道打开学校门户 → CAS 登录 → 数智青科应用中心 →「图书馆资源(WVPN)」→ 再次 CAS 登录 → WebVPN 图书馆数字资源 → CNKI → 搜索 `hard carbon anode`，页面显示 620 条结果，机构名“青岛科技大学”正常显示。截图 `.research/shots/cnki-webvpn.png`。
- 修复：`campus.search({source:'cnki'})` 原报 `不支持的校园数据库。`，因为校验只认 `SOURCE_BY_ID` 的完整 id；新增 `normalizeCampusSearchSource()`，同时接受短名 `cnki|wanfang|scholar`、完整 id `campus-cnki|...` 与 `campus-db-1…30`，IPC、能力层与 `CampusSearchService.execute()` 统一使用。
- 验证：归一化后不再报“不支持”；`campus.search` 与 `literature.campusSearch` 均进入检索流程。隐藏浏览器直连 `https://kns.cnki.net/...` 返回标题“安全验证”、0 条与 warning「校园会话未登录或要求验证…」，2,832ms；说明 WebVPN 会话不能直接用于公网直连检索，必须从校园通道打开数据库页面。
- 限制：当前隐藏检索不接管已打开的 WebVPN 数据库页面；要自动复用 WebVPN 会话，需要后续实现“读取当前校园页 DOM”或 WebVPN 检索 URL 配置。未把测试账号写入仓库。
- 测试：`tests/campusSearch.test.ts` 增加别名、越界、URL、标签断言；`campusSearch`/`campusSources`/`slashCommands` 共 16 项通过；全量 35 文件 296 项通过。
- **打包**：`SciArk-2.7.3-x64.exe` 151,542,982B SHA256 `2A8B75C1DB94C0870A55638B458475813B769A7648CD2758AB58EC6B3EBF611D`；`SciArk-2.7.3-portable.exe` 134,533,471B SHA256 `35B1D76A5D470ADD923EB985737F60041F367C45F68583078B40D3962B01B51A`；`SciArk-2.7.3-win64-portable.zip` 201,628,400B SHA256 `3DC49635323891D6BAF6DF8868F50589299C8E83FB526471FDB226D308F84711`。
- **打包版验证**：`app.version()` 返回 `2.7.3`（Electron 45.2.3 / Node 24.22.2 / Chrome 156.0.8078.80）；29 项能力含 `literature.campusSearch`；空门户下 `campus.search({source:'cnki'})` 不再报“不支持的校园数据库”，返回“尚未配置校园门户”的明确 warning。

## 22. 2.7.4 校园登录后当前页 DOM 接管

- 用户需求（m16516）：真正实现“校园登录后 AI Agent 自动接管检索”，读取当前校园窗口 DOM，并增加 WebVPN 检索 URL 配置。
- 实现：`CampusSearchService` 在隐藏直连之前先调用 `fromCurrentPage()`；`CampusBrowser` 新增 `currentPage()`、`executeInPage()`、`loadForSearch()`。当前页标题/地址匹配知网、万方、Google Scholar 时，直接复用用户已登录的 `WebContentsView` 提取题录，返回 `extractedBy='dom'` 与 `metadata.pageOrigin='current'`。
- 当前页不匹配时，若用户配置了对应来源的 WebVPN 检索模板，`loadForSearch()` 会在校园窗口中加载模板再读取 DOM；模板必须包含 `{q}`（可选 `{limit}`），保存时校验 http(s)。模板可能含会话 token，只保存在本机设置。
- 误判修复：结果页页脚常出现“安全验证”字样，`pageScript()` 不再只要正文命中就判登录页，改为 `items.length < 2 && challenged`；`fromCurrentPage()` 只使用页面实际结果判断。
- 真实验收（不记录账号/密码/Cookie）：测试账号登录学校门户 → 数智青科「图书馆资源(WVPN)」→ WebVPN 图书馆 → 知网 → 搜索 `hard carbon anode`，页面显示 620 条；`literature.campusSearch({source:'cnki',limit:5})` 返回 5 条，`extractedBy='dom'`、`pageOrigin='current'`，首条 *Optimally Carbonized Mangrove Wood-Derived Hard Carbon with a Soft Carbon Coating for High-Performance Sodium-Ion Battery Anodes*。
- 模板实测：用知网实际结果页 URL 生成 `{q}` 模板并在校园窗口加载，URL 可打开“检索-中国知网”；但 WebVPN 深链 token 过期或会话不匹配时会返回登录/验证 warning，不伪造结果。当前页路径优先，模板是回退。
- 质量门：`pnpm run typecheck` 通过；35 个测试文件、299 项通过；`build`、`build:web`、`build:server` 通过。
- 清理：验收后清空 `campus.vpnUrl`、`searchUrls`、`sciark-campus` Cookie，并删除临时登录脚本与含凭据的上下文转储；仓库与安装包不含测试账号。
- 截图：`docs/screenshots/v2/campus-search-templates.png`（模板设置，空模板占位；不含学校地址、token 或账号）。
- 打包：`SciArk-2.7.4-x64.exe` 151,545,232B SHA256 `DA13651087F3767E70F54FCD10830C3E85616915BDEB5D35D3A509039524E1D9`；`SciArk-2.7.4-portable.exe` 134,541,995B SHA256 `305F0E806D3FFA582DCBDB801ACCDF6DE0F13B765AC4D9162FE49CB6392D6713`；`SciArk-2.7.4-win64-portable.zip` 201,629,245B SHA256 `1326EFDA94C7F3959E8A665E8FED196F713C3C575A7DAAEE03C64F608524CF88`。
## 23. 2.7.5 校园 30 个文献平台实测与目录校正

- 需求（m17380）：“图中所有列举的文献平台都进行测试”。
- 测试方式：使用学校测试账号完成统一身份认证与图书馆 WebVPN 登录，在校园窗口逐一打开「数字资源」中的 30 个外文/中文/试用平台；后 4 个试用平台以直接 HTTP 200 补充验证。过程不记录账号、密码、Cookie 或 token。
- 结果：25 个可用，2 个需登录（SciFinder 多会话、方正 Apabi 机构登录），3 个被拦截（RSC Cloudflare、IEEE Error 418、外文电子图书 WebVPN `CONNECTION_FAILED`）。
- 目录修正：按图书馆实际页面更新 30 个 `CAMPUS_DATABASES` 入口，包括 Web of Science `webofscience.clarivate.cn`、SciFinder `scifinder-n.cas.org`、DDS `oadds.cn`、万方镜像、超星汇雅、方正 Apabi 与 10 个试用平台；所有条目均有真实 http(s) 地址。
- 详情与逐项证据：[校园 30 个文献平台实测记录](./CAMPUS-PLATFORMS-2.7.5.md)。
- 质量门：`pnpm run typecheck` 通过；36 个测试文件、302 项通过。
- 打包：`SciArk-2.7.5-x64.exe` 151,546,181B SHA256 `E1AE29F9127D435F73C1910BBE2B1F3C54C60E7A7630131E85753D2336128C76`；`SciArk-2.7.5-portable.exe` 134,543,643B SHA256 `DD40D1119D9A887FAA1F38AD3E68D963D613DF53AC2E63C943072F8148B8D812`；`SciArk-2.7.5-win64-portable.zip` 201,630,699B SHA256 `87643615CD908A4E9DB4E937ECDB2CF1F35F250B9B100FADF4B195CCF6C45121`。

## 24. 2.7.6 30 个平台当前页识别与自动/手动标记

- 需求（m17805）：① 当前页 DOM 识别扩展到 30 个平台；② 为支持查询参数的其他平台补检索模板；③ 在界面标出“自动检索/手动进入”。
- 识别：`CampusDatabase.pagePatterns` 覆盖 30 个平台；`campusPageSource()` 先识别 Google Scholar，再按标题/URL 返回 `campus-db-N`。`campusPageMatches()` 处理 `cnki`↔`campus-db-13`、`wanfang`↔`campus-db-18` 与完整 id 等别名；`CampusSearchService` 的两处来源比较改用该函数。
- 模板：设置页新增「其他校园平台的检索模板 · 28 个」，任意 `campus-db-N` 均可保存 `{q}` 模板；`campus-db-13` 可回退 `cnki` 模板。`saveCampus` 逐项校验 http(s) 与 `{q}`。超星汇雅新增内置检索入口，内置自动检索来源 9 个。
- 标记：文献雷达 33 个校园来源逐项显示「自动检索」/「手动进入」；设置页同步显示。自动=有内置地址或已配置模板；手动=需先在校园窗口打开该库页面再由当前页接管。
- 修复：设置页模板输入原先把 `event.currentTarget.value` 放进 `setSearchUrls()` 的函数式更新，React 事件池清空后读取到 null 导致输入即崩溃；已改为先取 `value` 再更新。
- 验证：typecheck 通过；36 文件 304 项通过（`tests/campusSearch.test.ts` 10 项：30 平台识别、别名、自动/手动分类、模板回退）。UI 实测 WOS 自定义模板保存后徽标切到「自动检索」，清空后恢复「手动进入」；截图 `docs/screenshots/v2/campus-source-badges.png`、`campus-template-access.png`。
- 边界：手动进入仍依赖用户已登录的校园窗口；无有效 WebVPN 会话时不伪造结果。
- 打包：`SciArk-2.7.6-x64.exe` 151,549,243B SHA256 `D3A6AAE2FF98F867D282220824D675BF28CD5867F56F7B50850EE8B2E76BEB2E`；`SciArk-2.7.6-portable.exe` 134,514,505B SHA256 `DF1BBB28BD1F96AC5E30BBD35D74A044F2D26355077384ED12EB62E261AD9EBD`；`SciArk-2.7.6-win64-portable.zip` 201,634,991B SHA256 `0503325AD9440CCFB6115807D8B0A10B8E66C6E639AA12D7DE0741DB0E2AC5AA`。
- 打包版验证：`app.version()=2.7.6`（Electron 45.2.3 / Node 24.22.2 / Chrome 156.0.8078.80），29 项能力；`campus.vpnUrl=''`、`campus.searchUrls` 0 项。

## 25. 2.7.7 30 个平台内置检索地址与可用性检查

- 需求（m18258）：“现有的都配上内置检索地址，完成后检查全部平台的可用性”。
- 地址：`CAMPUS_DATABASES` 30/30 都有 http(s) `searchUrl`；17 个含 `{q}` 可直接构造查询，13 个为平台检索入口。`campusSearchEntryUrl()` 供校园数据库目录打开入口页；查询型条目优先打开平台主页，不把空 `?q=` 当成结果页。
- 分类：入口型平台在文献雷达/设置页保持「手动进入」，不因有首页地址而误标「自动检索」；有 `{q}` 内置地址或用户模板的才是「自动检索」。
- 修复：`buildCampusSearchUrl` 原只替换第一个 `{q}`，多占位符模板会残留；已改为全局替换 `{q}` 与 `{limit}`。`tests/campusSearch.test.ts` 新增全局替换与入口页测试。
- 验证：typecheck 通过；36 文件 307 项通过；`tests/campusSearch.test.ts` 12 项、`tests/campusPlatforms.test.ts` 4 项。
- 可用性（无登录直连）：14 个页面可达、5 个跳登录/安全验证、8 个被 403/418/Cloudflare/本地地址拦截、3 个空页或反爬。逐项见 [30 个平台检索地址检查](./CAMPUS-PLATFORMS-2.7.7.md)。
- 边界：直连结果不等于校园 WebVPN 登录态；2.7.5 真实登录态为 25 可用/2 需登录/3 拦截。本轮未保留账号、密码、Cookie 或 token，不把 2.7.5 结果冒充成 2.7.7 登录态结果。
- 截图：`docs/screenshots/v2/campus-search-urls.png`、`campus-search-templates-2.7.7.png`。
- 打包：`SciArk-2.7.7-x64.exe` 151,549,631B SHA256 `94310AFCC4BEA6E7BD05CA0EC7632201FBBC5554740D217092983B358666FDD4`；`SciArk-2.7.7-portable.exe` 134,519,381B SHA256 `50CC9BB81A0B202687DAB384BB7975691DF2EF43F3815E6055C6C3D2DDAD8BE1`；`SciArk-2.7.7-win64-portable.zip` 201,634,951B SHA256 `066DFA1F1CC97FAD6AF7274211DC8809ECB88ED27D7E775AC08D10198CC3C9A7`。

## 26. 2.7.8 AI 课题全流程与 Pi 工具链修复

- 课题：`1c26efae-f3f7-4e35-a2f5-c052e986f762`「现代人工智能是“效率外挂”还是“思维代偿”？」，AI/综述，stage writing，设计方案与数据工作台按航线跳过。
- 真实校园链路：测试账号 CAS 登录 → 门户 → 图书馆资源(WVPN) → 二次 CAS → WebVPN 图书馆 → CNKI；检索「人工智能 思维 依赖」返回 5,844 条，当前页 20 行。
- 校园自动接管：`campus.search` 从当前校园窗口提取 5 条，`extractedBy='dom'`、7ms；收入项目后文献 86→91，全部 `source='campus-cnki'`。
- 全流程页面：研究工作台、研究航图（91 篇/634 字/航线跳过 03、04）、文献雷达（91 篇/2 条综述）、方案设计与数据工作台跳过态、图表工坊空态、写作舱（6 节/634 字/参考文献 11,581 字/LaTeX Nature 模板/Papilot 菜单）、知识库（91 篇/2 笔记/9 类索引说明）均正常。
- Pi 工具链修复：
  - `createAgentSession` 的显式 `tools` 列表加入全部 `customTools`，`sciark_search_papers`/`sciark_capabilities`/`sciark_call` 可用。
  - 能力/集群/成稿工具在 `buildTools` 顶部闭包捕获服务实例，修复 SDK 调用时 `this` 非 PiKernel 导致的「能力注册表尚未接入」。
  - `papers.list`/`papers.search` 能力返回 `source`、`doi`；`sciark_search_papers` 输出「来源」与 DOI。
- 验收对话：`sciark_capabilities` 返回 29 项；`sciark_call papers.list` 返回 5 篇 `source='campus-cnki'` 并生成三条证据缺口；解释不再把 OpenAlex 题录误当本轮校园检索结果。
- 清理：测试账号、密码、Cookie、WebVPN token、登录脚本与临时截图均未进入仓库或安装包；`campus.vpnUrl=''`、`campus.searchUrls={}`，`sciark-campus` 分区已删除。
- 质量门：typecheck 通过；36 文件 307 项测试通过；build/build:web/build:server 通过。
- 打包：`SciArk-2.7.8-x64.exe` 151,549,793B SHA256 `ACCBC36370A797CE484F41780B715FF4BB664584101393BF44A2987D43FF0AB0`；`SciArk-2.7.8-portable.exe` 134,535,744B SHA256 `02922024C5ECA7723B80E06CAFB8892B57C1BC8EAD676351D3E5B2DF7F75AC26`；`SciArk-2.7.8-win64-portable.zip` 201,635,630B SHA256 `E4CDCA33B83F37F0577A7058D11063A8F495170D2577CF8C28F66C11670EAF1F`。
- 打包版 smoke：`app.version()=2.7.8`，29 项能力，4 项 `interop.*`，`papers.list` 首条 `source='campus-cnki'`。
- 截图：`docs/screenshots/v2/fullflow-ai-agent.png`。

## 27. 2.8.0 AI 课题全流程实测、引用体系与 Papilot 导入修复

- 课题：`1c26efae-f3f7-4e35-a2f5-c052e986f762`「现代人工智能是“效率外挂”还是“思维代偿”？」，AI 综述，stage writing；用真实测试账号完成校园 WebVPN → CNKI 检索与当前页接管（5 条，`source='campus-cnki'`）。
- 全流程：91 篇文献；生成 Introduction/Results/Discussion/Methods；三栏审阅工作室接受并保存 1 段 Methods 修订；Papilot 项目导出 → 修改 `main.tex` → 导入验证。
- 引用修复：`citationsToReferenceNumbers(text, paperCount)` 只映射 1..paperCount；`latexDocument`/`defaultLatexSource` 透传论文数；WritingPage 导出前重建 References，参考文献数量不一致显示同步徽标；`paperLibraryIndex` 改为 `[P#]` 并禁止 AI 自行编号。
- Papilot 导入修复：`parsePapilotLatex` 将 `\textbf/\textit/\noindent/\cite/\end{document}` 转为 Markdown、映射稳定章节键；`importPapilot(folder?)` 支持显式路径，真实导入 `main.tex` 得到 6 个稳定键、测试标记与 `**加粗**`，无原始 `\textbf`。
- 内容污染：Methods 曾混入 `sine.png` 技术冒烟测试段，已删除；提示词增加“技术自检、安装/连通性验证、示例任务与演示数据不是研究证据，禁止写入论文正文”。
- 导出验证：Markdown 33,544B、91 条 References；DOCX 26,042B/91 条；LaTeX 22,433 字符，`[P#]` 0、破损 `textbackslash` 0、“计算实验” 0、编号说明 0。
- Agent 终检（内容层）：正文仅 15 个唯一引用编号、91 条 References 中 76 条未被引用；Results 无自有数据，Abstract 的“课堂调查/纳入标准”缺少实际执行证据；核心结论未处理库内反向证据。以上如实记录，代码未伪造数据。
- 质量门：typecheck 通过；37 文件 312 项测试通过；build/build:web/build:server 通过。
- 清理：测试账号、密码、Cookie、WebVPN token、临时脚本与导出目录未提交；`campus.vpnUrl=''`、`campus.searchUrls={}`。
- 打包：`SciArk-2.8.0-x64.exe` 151,552,091B SHA256 `3BDD96945D81A809CBB3DF5D50C79687B9D82CB1890456541961BD33B4B02E5E`；`SciArk-2.8.0-portable.exe` 134,544,517B SHA256 `E0D719A06226583D8EAE9AD3FC9C77065A95D5F7C7A007CEBC41137667FB4E53`；`SciArk-2.8.0-win64-portable.zip` 201,638,737B SHA256 `2ECECAA4C41F693997AAA6BAF39B1A96DDE878FEC0FC0CB7F34CE15311E440F3`。

## 28. 2.8.1 除知网外全源实测与抽取修复

- 目标（m20092）：除知网外所有文献源逐个跑通检索、提取/警告、导入与来源元数据。
- 免费源 9 个：Crossref、Europe PMC、PubMed、OpenAlex、DOAJ、Google Research、arXiv 均返回 5 条并各导入 1 篇；Semantic Scholar 429、Google Scholar 人机验证以中文 warning 返回，0 条。
- 校园源 33 个：ScienceDirect 5 条、万方 2 条均成功导入临时课题；DDS 2 条；Metel 2 条为课程资源；优秀传统文化/研知/维普从“页脚/无关论文”修复为明确空结果；WILEY/ACS/RSC Cloudflare、IEEE 加载失败、QQ 阅读脚本卡死、软件通 `ERR_ABORTED` 均明确失败；13 个只有入口页的平台返回“手动进入”，不伪造查询。
- 抽取修复：页面框架过滤（`PAGE_CHROME`）、查询词元相关性过滤、ScienceDirect/IEEE 选择器、严格 AI 提示词、AI 结果二次过滤。
- 超时：检索 45s、AI 20s、页面脚本 8s；单页卡死不再永久占用串行队列；QQ 阅读由 45s 降到约 9s；混合检索 `crossref + campus-db-18` 恢复 5+5 条。
- 新增 `tests/literatureSources.test.ts` 3 项：42 个来源、9 免费/33 校园、ID 唯一与元数据可解析。
- 全量矩阵与限制见 [SOURCE-COVERAGE-2.8.1.md](./SOURCE-COVERAGE-2.8.1.md)。
- 质量门：typecheck 通过；38 文件 **315 项**测试通过；build/build:web/build:server 通过。
- 打包：`SciArk-2.8.1-x64.exe` 151,553,361B SHA256 `A2DC5783019868A582C00A0BFAAB0B38166A8831AC8028A100E690F043262606`；`SciArk-2.8.1-portable.exe` 134,526,760B SHA256 `8C928B20AE540AA95C4BD6B0D63FC7919DDCAA8BDAB34E585CBFDF0C3161DCCA`；`SciArk-2.8.1-win64-portable.zip` 201,639,767B SHA256 `B65CCF651CD34AC8D761DDB7C55132DB417C02D57B7E0BE9464F11BDD47BE9FF`。

## 29. 2.9.0 Longform 长文架构与手动入口点击导入

- **Longform 规划**：`LongformPlan` 保存全书规格、中心主题、部/章树、章节合同、限定 `[P#]`、目标字数与章摘要。`normalizeLongformPlan` 校验 2–8 个中心、至少 2 部/3 章、90 章上限、单章 800–6,000 字、目标字数是否够分，并清洗越界引用。
- **连续起草**：`LongformService` 按章注入“全书规格 + 本章合同 + 前两章 digest + 下一章问题 + 本章证据卡 + 术语表”，生成后产出 160–240 字章摘要；目标字数 55% 以下触发一次扩写。每章起草前建版本快照。
- **结构审计**：确定性检查缺章、篇幅、无引用、未知 P#、跨章重复、中心未落笔；AI 主编只读全书摘要与中心主题，找论证链断裂，最多返回 40 条。
- **规模验证**：12,000 字架构实测 3 部 7 章并连续起草 3 章；60,000 字架构生成 14 章、3 部、5 中心，单章 3,800–5,000 字，预算总和精确 60,000，无规划 warnings。
- **快照修复**：`draft_versions` 增加 `longform` 列；`DraftVersion` 读写与 `restoreDraftVersion` 均保存/恢复长文方案。实测恢复「长文规划前」快照后，`longform` 为空，不再残留测试方案。
- **AI 能力/命令**：`writing.longformStatus/Plan/Chapter/Audit`（33 项能力）与 `/longform`、`/longform-next`、`/longform-audit`、`/longform-status`（35 条命令）。
- **手动入口点击导入**：校园 `WebContentsView` 在论文详情页注入「导入 SciArk」按钮，使用 `sciark-import:` 自定义导航把题录交回主进程；支持 citation meta/标题/作者/DOI/摘要，按页面标题/URL 识别来源，直接收入当前课题。非论文页不注入，重复导入与未打开课题有明确提示。WOS 合成页（`campus-db-1`）、PubMed 文章页（`campus`）与 42 个 source id 已实测。
- **测试与构建**：`pnpm run typecheck` 通过；40 文件 328 项测试通过；build/build:web/build:server 通过。
- **打包**：`SciArk-2.9.0-x64.exe` 151,578,337B SHA256 `3550D4B4E16B6C7EFDBFC6B684CCA6F9374D424B6C7261118863010EFF20BD7A`；`SciArk-2.9.0-portable.exe` 134,557,681B SHA256 `743AD85F0C9D1F0A4038E15A388B88FE908B55F494E4AD05F63445E09FC94E40`；`SciArk-2.9.0-win64-portable.zip` 201,674,982B SHA256 `9121BFA0C0654E541AE4D1720F5F66F69D2BBD51DBF690BA80D70F4C586F75F3`。

## 30. 2.9.1 PDF 题录、项目切换与 WOS RIS 修复

- **PDF 题录**：`guessPdfMetadata` 优先可信元数据、描述性文件名和正文高分标题；拒绝“参赛学生姓名/指导教师/摘要”等封面噪声，作者只取元数据或标题后的姓名行，并清理 `*`/上标编号。`papers.importPdf` 使用推断标题与多作者。
- **项目创建与切换**：新建项目可选“使用同名已有文件夹（保留里面的 PDF 和资料）”；同名文件夹已有 `.sciarkproj` 时拒绝覆盖。`projects.open()` 通过 `projects:opened` 广播同步 renderer store，程序化打开后当前课题、页面标题/localStorage 一致。
- **WOS RIS**：`parseRis` 兼容 CR/LF/CRLF，读取 `C3/AD` 机构、`AN` accession、`TC/Z9` 被引；方向评估「从文献库补全」读取 `wosCitations`，自动统计 WOS 条数与平均被引，未获取字段留空。
- **验证**：typecheck 通过；41 文件 334 项测试通过；真实材料项目 WOS 4/6（568/677 条）自动补全得到平均被引 50.7/43.2；项目程序化打开后 UI 同步已实测。
- **打包**：`SciArk-2.9.1-x64.exe` 151,585,827B SHA256 `E860618387BE5F7D17F6E9DB8E93E17F91EE39C5643927053615CFA4CF14B466`；`SciArk-2.9.1-portable.exe` 134,593,520B SHA256 `79C2C3E0EECBE375B01AD66C03F6DC38951EA9FA20351DC2DE2E0C4330234B77`；`SciArk-2.9.1-win64-portable.zip` 201,681,492B SHA256 `B6C65F1F69A74FB596DD65F7EF0E5B2DF5D929E4E41C9792372E119970E43758`。

## 31. 2.9.2 WOS 产品导入、方向报告写回与 Zotero 双向同步

- **WOS 产品导入**：方向 4（569）与方向 6（OER 557 + HER 255）经 WOS 导出 RIS，拆成 8 个批次逐批走产品「导入题录」UI；最终去重 1,245 条，全部 `source='campus-db-1'`、`tags=['WOS']`、`citationCount` 非空、C3/AD 机构非空。修复 `ImportRecord.tags/citationCount` 丢失与 `parseRis` 的 `AN/TC/Z9/N1` 读取。
- **方向报告写回**：方向评估「写入写作舱」将总览 + 分方向 Markdown 写入当前课题 Draft 的 `direction-review` 节；实测材料项目新增 1,893 字，已有则替换，不影响其他章节。
- **Zotero 双向同步**：只读 SQLite 拉取「我的文库」全部题录，按 DOI/标题合并；通过 `POST /connector/saveItems` 推送当前课题。对话框轮询 connector 状态，显示版本与库内条目数；不直接改写 `zotero.sqlite`。真实 Zotero 10.0.8 下推送 1 条、拉取 1 条均成功。
- **验证**：typecheck 通过；41 文件 335 项测试通过；build/build:web/build:server 通过。
- **打包**：`SciArk-2.9.2-x64.exe` 151,589,040B SHA256 `2CF6F64E4B3D9F550C6D02964A22BA20A7019EF4993EFC6978B3D4DEEFC95139`；`SciArk-2.9.2-portable.exe` 134,555,242B SHA256 `75D8842517F53D7EEBB522A6390412D1D394689261F1D0399CF107F8A3906DAA`；`SciArk-2.9.2-win64-portable.zip` 201,686,624B SHA256 `3FDD4D05AB617700923C7A1F6F56836704B115D6BD1199882F73B5CF7798496B`。

## 32. 2.10.0 LaTeX 实时排版与 Flowing 写作助手

- **LaTeX 默认排版视图**：写作舱 view 增加 `typeset` 并设为默认；左侧整篇 LaTeX 源，右侧 Tectonic 编译的 A4 PDF；900ms debounce、页码/缩放/重新编译、失败保留上次成功 PDF；错误行从 Tectonic 日志解析，过滤 Missing character/Overfull 等非阻断 warning。
- **编译服务**：`LatexPreviewService` 串行队列，75s 超时；临时目录编译；CJK 自动注入 ctex/Fandol 与 `\emergencystretch`，省略 `\bibliographystyle/\bibliography`；源码上限 1.5MB；不改写已保存 `.tex`。
- **离线 Tectonic**：`resources/tectonic` 内置 Tectonic 0.15.0（约 50MB）与预热宏包缓存（约 62MB）；`electron-builder.yml` 以 extraResources 分发到 `resources/tectonic`；MIT 许可见 `resources/tectonic/LICENSE`。
- **Flowing 助手**：写作舱右侧浮动面板，三 tab：
  - 文献：按当前段落/关键词匹配本课题库，插入当前参考文献编号；
  - 证据：当前段落 + 最多 5 篇候选摘要交模型判定 support/partial/unsupported，给理由与收紧建议；
  - 续写/提问：围绕当前段落续写或提问，可插入光标。
  - 实现 `FlowingAssistant.tsx` + `flowing-assistant.css` + `WritingPage.insertFlowingText`；`api.ai.stream` 事件按 requestId 匹配，75s 超时。
- **实测**：材料项目写作舱「排版」编译 4,092ms、9 页；Tectonic 错误过滤有效；Flowing 面板 3 tabs、8 篇匹配文献；证据审查对方向 4/6 数量陈述判“证据不足”并给出检索凭证建议；提问返回方法学限定建议。
- **方向1 WOS**：158 条 RIS 经产品导入，去重 1 条后入库 157 条；项目总文献 1423；报告补方向1 热度行、WOS 证据段、对比表与检索式；方向评估 d1 默认 158/44.1/32。
- **已知边界**：当前是“LaTeX 源 + 实时 PDF”的双栏所见即所得，不是 PDF 内直接改写；尚未实现逐字 ghost-text 自动补全、富文本 LaTeX 节点编辑和自建引用节点。Flowing 助手不替代作者核对。
- **质量门**：typecheck 通过；41 文件 335 项测试通过；build/build:web/build:server 通过。
- **打包**：`SciArk-2.10.0-x64.exe` 198,146,082B SHA256 `5C697C7B8BFE7454F4E4700A3E9334C6B76CCC9F3DEDA3856920076FA0C3D9A3`；`SciArk-2.10.0-portable.exe` 160,246,690B SHA256 `34643EAE59161EFB07AB04F1C438E3221DF43EF48494DCF2904D3030BC1800D0`；`SciArk-2.10.0-win64-portable.zip` 261,043,885B SHA256 `71B5EA0042CED746866AC2A97168BDFD1CDB483BF47758636757DA13B94A7035`。

## 33. 未完成/已知限制

- Linux 已配置 AppImage/deb 目标，但未在本机产出安装包；Android 是 PWA，不是原生 APK。
- 真实双机局域网、真实 Zotero 库、真实 Gaussian/ORCA 计算未验收。
- Web 控制台为单用户共享 token，无多用户权限与审计；公网部署需自行加 TLS/反代。
- 无 GUI 的 Node Web 控制台无法解密 Electron safeStorage 的 DPAPI 凭据；首次在 WSL/服务器/Android 使用时，需要在 Web 设置中重新录入 API Key（之后使用 AES-256-GCM + 本机 `secrets.key` 保存）。桌面端可解同一份 AES 回退格式，反向则不行。
- 分子工作台不做量子化学计算；RAG 不是神经网络 embedding；扫描版 PDF 无 OCR。
- 打包版未签名，SmartScreen 可能提示未知发布者。
