# 智研方舟 SciArk

> 从问题到成稿，让每一步都能回到原文的一句证据。

SciArk 是一个**本地优先的科研工作台**：Windows 完整研究台 + Android 伴侣，共享 Rust 核心与同一个本地 SQLite 课题库。课题数据默认保存在用户本机；Rust 核心是唯一的数据库写入者与确定性校验层，Windows / Android 客户端负责界面、网络请求、模型调用、密钥保管与发送前同意。

## 最新动态

- **当前版本**：`0.33.0`，native-core contract `1`。核心、Windows 与 Android 版本保持统一。
- **Phase 9 计划日历、可回放时间线与可复现图表包（0.33.0）**：新增迁移 `011_plan_items` 与 `plan.*` RPC（含 `plan.upcoming` 真实项目信号联动与本地 RFC 5545 ICS 导出）；新增只读 `trace.replay` / `trace.export`；新增迁移 `012_figure_revisions` 与 `figure.revision.*` / `figure.exportPack`（含 SHA-256 清单，仅存脚本绝不执行）。
- **Phase 8 跨模型对抗审稿与工作流检查点（0.32.0）**：`models.profiles.*` 新增可选非机密字段 `role`（`executor` / `reviewer`，禁止 `local-cli` 作为 `reviewer`）；新增 AI 任务 `paper.adversarialReview` 与 `ai.verify` 校验（逐字 `quote`、禁止指控性结论词）；新增迁移 `010_workflow_runs` 与 `workflow.*` RPC（5 个内置模板、检查点暂停、选项框锁定、按步覆盖模型、单步重跑保留产物历史版本）。
- **Meridian 2.0 信息架构、交互式引导与 Phase 7（0.31.0）**：六站引入分段子标签条（保留「全部」展开开关），Windows 启动页置顶最近课题并折叠更新配置、左栏新增实时待办计数徽标与 3px 激活条、顶栏新增 `Ctrl+K` 全局命令面板；双端升级跨站伴随引导条（Coach Bar）与 4 页交互式概念速览；核心新增 `ai.context.estimate`（双端 Copilot 顶栏实时用量 Chip）、三层可审阅记忆（迁移 `009_memory`、`memory.*` 与 `memory.summarize`）、澄清回合（`copilot.clarify`）与本地只读 Markdown Skill 库（`skills.*` + 7 个内置科研技能，严禁脚本执行）；CI/CD 增加 fail-fast 版本/tag/notes 校验、NuGet 缓存、并发取消与超时保护，新增 `scripts/release-phase.ps1`。
- **下一阶段路线图**：[`docs/ROADMAP-V2.md`](docs/ROADMAP-V2.md) — 基于 Open DeepTutor、Modex（mingheng.xin）、ClawsGO Science 三项目调研的新路线图（Phase 7–12，v0.31.0–v0.36.0）：上下文透明/可审阅记忆/澄清回合与本地 Skill、跨模型对抗审稿与工作流检查点、计划日历/可回放时间线/可复现图表包、文献筛选与交付物导出/LaTeX 工作台、复习卡与块级笔记建议、Agent Handoff 与多端收尾；上一轮 V1 归档于 `docs/ROADMAP-VNEXT.md`。
- **GitHub Release**：[`v0.30.1`](https://github.com/CalciumSparks/SciArk/releases/tag/v0.30.1)（历史版本 [`v0.30.0`](https://github.com/CalciumSparks/SciArk/releases/tag/v0.30.0)、[`v0.29.0`](https://github.com/CalciumSparks/SciArk/releases/tag/v0.29.0)、[`v0.28.0`](https://github.com/CalciumSparks/SciArk/releases/tag/v0.28.0)、[`v0.27.0`](https://github.com/CalciumSparks/SciArk/releases/tag/v0.27.0)、[`v0.26.0`](https://github.com/CalciumSparks/SciArk/releases/tag/v0.26.0)、[`v0.25.0`](https://github.com/CalciumSparks/SciArk/releases/tag/v0.25.0)、[`v0.24.0`](https://github.com/CalciumSparks/SciArk/releases/tag/v0.24.0)、[`v0.23.0`](https://github.com/CalciumSparks/SciArk/releases/tag/v0.23.0)、[`v0.22.0`](https://github.com/CalciumSparks/SciArk/releases/tag/v0.22.0)）由 CI 自动构建并附带 Windows zip、Android APK、`manifest.json` 与 `CHECKSUMS.txt`；当前分支与标签的 CI 工作流为 `CI/CD Build Release`。
- **可选模型连接（0.30）**：模型传输新增 `byok`（自带 API Key、接口地址与模型，测试连接后直连服务商，费用由服务商收取、不消耗 TokenDance 额度）与 `local-cli`（Windows 本机调用已安装并登录的 Claude Code / Codex 非交互模式，工具禁用/只读沙箱，不读取 Agent 令牌；无需 TokenDance 账号，费用按 Agent 订阅或 API 照常计费）；核心 `models.profiles.*` 新增 `cliAgent`（仅 `local-cli`）；Windows「模型与隐私」与 Android 模型页均支持三种连接方式（TokenDance / BYOK / 本地 CLI）、安装登录探测、测试连接与如实计费说明；Android 同步显示本地 CLI 配置并标注「仅 Windows 运行」。 TokenDance 与 BYOK 的模型 ID 支持「拉取模型列表」（`GET {baseUrl}/models`，选择后填入，不静默覆盖手填值）。
- **体验收敛与发布运营（0.29 / Phase 6）**：Windows 研究工作台内置「研究入门」六步清单（连接模型 → 检索 → 收入文献 → 摘录证据 → 综合建议 → 采纳/复核，支持继续下一步、刷新、跳过与随时重开，进度来自真实本机数据），新增 `F1`/`Ctrl+Shift+H` 引导、`Ctrl+Shift+M` 模型、`Ctrl+Shift+R` 刷新与切站焦点；左栏随窗口宽度在 232/184/72px 间收窄适配窄屏与高 DPI；`WorkspacePage` 旧兼容工作区加固定提示条与「打开研究工作台」入口，旧版写作模块提示推荐路径；Android 启动页与案头新增「研究入门」清单、统一「在 Windows 完成」提示（长文/本地 ONNX/批量/OCR），新增仪器化验收源集（`CoreFlowSmokeTest`、`OnboardingInstrumentationTest`）与 `verifyReleaseSigningConfig` 签名状态检查；新增 `LocalRerank` 可选重排回退：`bge-reranker-v2-m3` 因尚未固定模型文件 SHA-256 保持 `pending-pin`（不下载、不冒充已交付），检索排序自动走确定性词法回退并如实说明。
- **复核与出版准备（0.28 / Phase 5）**：`review.run` 新增中性统计一致性检查（算式/百分比、GRIM、GRIMMER 近似、p 值边界、分组样本量）与可复现 `inputHash`/`ruleVersion`；`statcheck.run` 输出 相容/不相容/无法核验 条目；`review.report` 导出 JSON/自包含 HTML/Markdown 并保存历史（迁移 `008_review_reports`）；`integrity.report` 汇总 stale 证据、待确认断言、未审阅建议、来源缺口与 PDF 预检的 warning 与已核验发现；`figure.*` 记录图表溯源并提供本地配色对比度近似检查；`papers.preflight` 本地检查页面尺寸、字体嵌入、链接、元数据与加密；双端复核页提供导出、历史、统计重算、完整性清单、图表/配色与 PDF 预检。
- **成稿安全与双语（0.27 / Phase 4）**：`editor.previewDiff` 确定性 hunk 差异与保真摘要，`editor.applyPartial` 只采纳所选改动并重跑保真守卫，`editor.revert` 校验段落哈希/修订号后恢复原段并追加恢复修订（迁移 `007_writing_guard` 记录应用与译文）；`editor.diagnostics` 新增模板化表达、重复句、重复词组、段落过长提示；`longform.audit` 审计每章实际字数、预算与实际值、警告与不可视为完成的 `completeBlocked`；`bilingual.*` 段落译文与对照（数字/引用/链接/否定与限定语气/项目术语），只标待复核不静默合并；`reference.check` 在用户确认后联网查 Crossref/arXiv 线索并明确标注「仅作线索提示」。Windows/Android 成稿页新增诊断、差异预览/部分采纳/撤回、长文蓝图审计与摘要检查点、双语对照编辑与线索核查。
- **综合与论证工作台（0.26 / Phase 3）**：`synthesis.matrix` 证据矩阵（断言行 + 证据定位/文献题录/引用键/页码/关联笔记/来源状态）、`synthesis.conflicts` 中性多源方向冲突（支持/矛盾来源、可能的合理解释、核查问题、需补材料清单）、`synthesis.graph` 确定性断言图节点/边；`synthesis.recompute` 本地确定性重算算式/百分比/样本量/数值/`[P#]`/BibTeX 引用键，只给「吻合 / 不一致 / 无法核验」并附来源与段落锚点；`researchmap.*` 生成/保存/列表/查看/删除/对比研究地图快照（迁移 `006_research_maps`，内容哈希排除时间与标签）。Windows/Android 综合页均提供矩阵、冲突、图摘要、重算报告、地图预览与快照对比；本地任务入口新增「重算」「研究地图」「冲突」等路由。
- **研读与知识归档（0.25 / Phase 2）**：`materials.*` 支持 PDF / DOCX / Markdown / TXT / RIS / BibTeX 导入（复制到项目 materials 目录、SHA-256、页/字计数与诚实失败原因；不内置 OCR，扫描版 PDF 提示人工处理）；初始与手动快照 + `materials.diff` 段落级新增/修改/删除差异；证据卡新增 `paperTitle/paperAuthors/paperYear/citationKey/page/linkedNoteIds`、`evidence.summary`、`evidence.revalidateAll`、`evidence.diff`；`notes.*` 笔记/截图/归档（附件、文件夹、标签、检索、与证据/材料/文献双向链接）、`glossary.*` 项目术语表、`explain.*` 精讲历史；`copilot.explain` 支持原句/术语/公式/图表/表格与引用备注。Windows/Android 研读页均提供材料导入/预览/快照差异/删除、证据摘要与批量重验/差异说明、资料库笔记、术语表、精讲历史与「回到原句」高亮。
- **自动更新与 GitHub Release（0.24）**：双端可从 GitHub Release（默认仓库 `CalciumSparks/SciArk`，可改）或自定义 `sciark-release@1` 清单检查更新；`autoCheck` 启动时自动检查，`autoUpdate` 自动下载。下载只允许 HTTPS（回环除外），流式写入 `.part` 并边下边算 SHA-256，只有字节数与 SHA-256 都与清单一致才保留。Windows 解压已校验 zip 到 `%LOCALAPPDATA%\SciArk\updates\<version>\app`（校验路径越界与关键文件），用户确认后启动新版本并退出；Android 用 FileProvider 交给系统安装器（需用户允许安装未知应用）。不静默安装，失败保留当前版本。
- **AI Agent 接口（MCP）**：新增 `sciark-mcp`（`core/sciark-mcp`），支持 stdio 与本地 Streamable HTTP（`--http 127.0.0.1:8765`）、`--read-only`；暴露 39 个工具（27 只读 + 12 写入）、资源与提示，全部经共享核心 JSON RPC 执行（核心仍是唯一 SQLite 写入者，不保存密钥，不替智能体调用模型）。详见 [`docs/MCP.md`](docs/MCP.md)。
- **发现收入反馈与项目文件夹（0.24）**：点击「收入课题」后在结果列表旁就近显示进行中/已收入 N 篇（跳过 M 篇重复）/当前文献库共 X 篇/失败原因，已收入条目的按钮变为「已收入课题 ✓」并同步刷新文献库列表与计数。课题新增可选「项目文件夹」`workspaceDir`（默认 `<数据目录>/projects/<课题ID>`），新建课题与案头/工作区均可选择、编辑、恢复默认并在资源管理器打开（Android 填写绝对路径或留空默认），同时明确显示数据目录（`sciark.db`/`settings.json` 位置）。
- **文献发现（0.23）**：免费聚合检索 9 个来源（Crossref、Europe PMC、arXiv、PubMed、OpenAlex、DOAJ、Semantic Scholar、Google Scholar、Google Research）并行查询；逐源报告新增 `rateLimited` 与中文处理建议、每来源去重前后/合并贡献与 `totalUnique`，并可将查询、来源、耗时、去重与 AI 回退说明导出为本地 JSON 报告（`discover.report.save` / `discover.reports.list`）。接入 30 个校园网订阅平台与 3 个渠道（31 个共享页面桥适配器，19 个 `{q}` 直入模板 + 14 个入口页自动填写），支持学校 WebVPN/CARSI 登录；Windows/Android 校园批次遇到登录墙/验证码/超时暂停并保留队列，「继续自动检索」从当前来源续跑。`campus.calibration` 提供 31 个适配器的合成夹具、选择器与 `calibrated:false` 状态。
- **AI 自动分析与查找**：`literature.expand` / `literature.rank` 共享任务契约；`ai.verify` 返回可操作的修复建议（`suggestions[]`，针对 JSON 结构、索引/分数/理由/检索式长度等问题），发现站展示使用的检索式、模型改写/排序是否生效、候选截断与本地回退原因；同分候选按来源可信度、年份与开放获取链接确定性排序。未配置模型、调用失败或校验不通过时改用本地关键词排序，不伪造 AI 结果。
- **Copilot 与隐私**：流式问答、段落审阅、逐句精讲、停止生成、引用校验、Token 预算与用量账本；密钥由 Windows DPAPI / Android Keystore 按配置与主机绑定保管；所有出站模型请求在客户端显示目标与范围并先做本地脱敏。
- **复核与证据闭环**：证据卡字面校验、过期标记、断言—证据连接、CAS 修订时间线、确定性复核清单与导出；复核只陈述观察、可能的合理解释与核查建议，不指控作者，不自动改写正文。
- **本地语义检索**：Windows 支持 OpenAI 兼容 `/embeddings` 端点与本地 ONNX `multilingual-e5-small` 模型包（按需下载、逐文件 SHA-256 校验）；核心内 BM25 + 向量余弦 RRF 融合。
- **工程与交付**：GitHub Actions `CI/CD Build Release`（核心检查、校园夹具回归、Android 原生库交叉编译、Windows 构建与探针、Android 测试与 APK、`v*` 标签发布 GitHub Release；NDK 动态解析已安装版本、artifact 保留期 7/30 天、pull_request 仅跑 core job）；0.30.1 本地验证：Rust fmt/clippy/test 全通过（626 项，含 `local_cli_byok` 7 项、`sciark-mcp` 18 项）、Windows 构建 0 警告 0 错误且 NativeCore Probe 665/665、Android JUnit 650 项通过、`node scripts/campus-fixtures.mjs` 31/31 适配器 + 9/9 行为用例通过。
- **发布包**：Windows win-x64 自包含包（未签名）与 Android release APK（未签名，配置 `SCIARK_KEYSTORE_*` 后由 Gradle 签名）；GitHub Release 与本地 `release/` 目录使用同一版本号和清单校验（`node scripts/release-manifest.mjs --check`）。

## 产品工作流

界面遵循「Meridian · 子午线」设计语言，用研究航线组织工作，而不是按内部里程碑编号堆功能：

| 站点 | 目标 | Windows | Android 伴侣 |
| --- | --- | --- | --- |
| **01 案头** | 定题与进度 | 编辑研究问题与阶段、本地任务入口、航线步骤条、文献/证据/断言/修订读数与下一步建议 | 欢迎区、本地任务入口、步骤条、读数、课题档案编辑 |
| **02 发现** | 检索与收入 | 9 个免费来源聚合检索、校园网登录与自动检索、AI 智能检索、收入课题、项目文献库 | 文献雷达、免费来源与校园数据库选择、AI 智能检索、PDF/RIS 导入 |
| **03 研读** | 段落与证据 | 摘要/全文段落检索、整段摘为证据、笔记、失效复核、逐句精讲 | 段落检索、证据卡增删改、重验、逐句精讲 |
| **04 综合** | 论证与裁决 | 证据矩阵、断言—证据连接确认/拒绝 | 断言连接查看与确认/拒绝 |
| **05 成稿** | 写作与修订 | 结构化章节、自动保存、AI 建议收件箱、修订时间线恢复 | 结构化章节轻量编辑、自动保存、建议处理、修订查看/恢复 |
| **06 复核** | 提交前核查 | 本地确定性复核（数字、引用、断言、措辞、结构等）、处置与清单导出 | 同一套 `review.run` 规则的复核页 |
| **工具** | 配置与活动 | 模型与隐私、工具与活动、返回项目库 | 模型与隐私（顶栏入口） |

### 发现：多来源聚合与 AI 智能检索

1. **免费来源**：默认并行查询 9 个无需密钥的学术来源，每个来源独立报告 `ok` / `empty` / `error`，结果按来源交错、按 DOI 与保守的题名/作者/年份规则去重。
2. **校园网平台**：30 个订阅数据库（Web of Science、知识视界智库系统、ScienceDirect、IEEE、Wiley、ACS、RSC、CNKI、万方、维普、超星等）纳入统一目录；选择学校后套用 WebVPN/CARSI 派生入口。
3. **校园登录与自动检索**：登录与检索都在隔离的应用内浏览器会话完成；客户端只保存登录状态、来源域名与检查时间，不保存账号、密码、Cookie 或令牌。遇到登录墙、验证码或认证页会暂停并交给用户手动处理，不绕过访问控制。
4. **AI 智能检索**：`literature.expand` 把研究问题改写为最多 3 组检索式；聚合结果去重后，`literature.rank` 对最多 30 篇候选（标题与截断摘要）按相关度打分、排序并生成中文理由与总体分析；每次模型请求都需用户确认目标、模型与出站范围。没有模型、调用失败或 `ai.verify` 校验不通过时使用本地关键词排序（同分按来源可信度、年份、开放获取链接排序），并在界面显示可操作的修复提示。检索后可「导出 JSON 报告」保存到本机 `discovery_reports` 并复制 JSON。校园批次暂停后可在隔离窗口登录完成并点「继续自动检索」续跑。
5. **真实边界**：`campus.calibration` 中 31 个适配器均为 `calibrated:false`：共享夹具是合成 DOM 回归（登录墙/验证码/入口页/同源 iframe），真实站点页面结构与登录流程仍需在本人校园网和账号下逐站核对；验证码、人机验证与限流如实显示为单源错误与处理建议。

### 证据、复核与写作

- **证据闭环**：摘要/全文被确定性切段；证据摘录必须与来源段落字面一致并记录哈希；来源或段落变化后，相关证据与断言自动标记为 `stale`；用户显式确认后才变为 `accepted`。
- **文档与修订**：`document.*` 使用 `baseRevision` 乐观锁；每次保存或采纳建议追加不可变修订；恢复只追加新修订，不删除后来创建的内容。
- **共享 AI 任务契约**：`copilot.answer`、`copilot.explain`、`review.paragraph` 以及文献检索相关任务由核心编译提示词并做确定性校验；流式输出可停止，停止后保留部分文本且不声称已校验。
- **本地复核**：`review.run` 在本地确定性执行八类检查（数字溯源、断言连接、证据状态、绝对化措辞、指控性措辞、章节/局限结构等），每条发现固定包含锚点、观察、可能的合理解释与核查建议；`review.decide` 记录人工处置，支持导出审计式清单。

## 系统架构

```text
Windows (WinUI 3) / Android (Jetpack Compose)
  研究航线 UI · 校园隔离浏览器 · 出站确认 · DPAPI/Keystore 密钥
  ModelGateway / AiClient（OpenAI 兼容 + TokenDance + 本地 ONNX 嵌入）
                    │ JSON over C ABI / JNI
Rust 核心（core/sciark-core）
  SQLite 迁移与备份 · CAS 文档/修订 · 段落/向量/BM25 混合检索
  证据/断言/复核账本 · AI 任务契约与校验 · 文献聚合与校园目录
                    │
             本地 SQLite + backups/ + 附件
```

| 目录 | 内容 |
| --- | --- |
| `core/` | Rust workspace：`sciark-core`（JSON 分发、SQLite、C ABI、JNI）、`sciark-cli`、`sciark-jni`、`sciark-mcp`（MCP 服务） |
| `platforms/windows/` | WinUI 3 + Windows App SDK 客户端；主入口 `ResearchDeskPage`，兼容旧页面保留但不再作为主流程 |
| `platforms/android/` | Kotlin + Jetpack Compose 伴侣；主入口 `ui/companion` |
| `platforms/shared/` | 共享校园页面桥 `campus-page.js`、图标源、协议样例与校园夹具 |
| `resources/campus/` | 编译期内嵌高校入口库与数据库目录 |
| `protocol/` | `native-core-v1.md` 线协议（含 0.22 增量章节） |
| `docs/` | 架构、隐私、数据源、重构记录、开发环境、路线图与设计规范 |
| `scripts/` | Windows/Android 打包、发布清单、回归检查与回环 mock 模型服务 |
| `.github/workflows/` | CI/CD 构建与 GitHub Release 工作流 |

### 关键数据与隐私边界

- **本地优先**：课题库、附件、备份、修订记录保存在本机数据目录；SQLite 与附件默认不加密，安全依赖操作系统账户和磁盘加密。
- **核心不接触密钥**：`models.profiles.*` 只存非密钥配置；密钥由 Windows DPAPI 或 Android Keystore 按 `profileId + origin` 绑定保存；TokenDance 使用官方授权码 + S256 PKCE，授权码交换只在客户端完成。模型连接为可选三选一：TokenDance 账户、BYOK（自带 API Key 直连服务商，费用由服务商收取）或本地 CLI（本机已安装并登录的 Claude Code / Codex，仅 Windows 运行，费用按 Agent 订阅/API 计费），均无需强制 TokenDance 账号。
- **传输约束**：仅 HTTPS（回环 `localhost` / `127.0.0.1` / `[::1]` 可用 HTTP）；不跟随重定向；限制响应体大小与超时；拒绝带凭据的 baseUrl。
- **发送前同意**：模型调用前展示目标主机、模型、输入范围与字符数；本地先对邮箱、手机号、身份证号、IPv4 等脱敏，并明确提示自动识别有边界。
- **不做**：不绕过付费墙、验证码、DRM 或登录限制；不抓取或保存校园账号密码与 Cookie 明文；不自动上传论文/稿件到未配置服务；不拿用户数据训练模型；不把模型建议直接写入正文。

## 本地开发

### 环境

| 组件 | 版本 / 说明 |
| --- | --- |
| Rust | stable（工作区 `rust-version = 1.77`），`rustfmt`、`clippy`；交叉目标 `x86_64-pc-windows-gnu`、`aarch64-linux-android`、`x86_64-linux-android` |
| Windows | .NET SDK 9；`dotnet build platforms/windows/SciArk.Windows.sln -p:Platform=x64` |
| Android | JDK 21、Android SDK 35、Gradle Wrapper 8.10.2；重建 JNI 时使用 NDK r27 |
| Node.js | `scripts/release-manifest.mjs` 与 mock 服务 |
| Git | `vcs.*` 兼容能力与部分集成测试会调用真实 `git` |

详细的本机配置、WSL 与交叉编译说明见 [`docs/DEV-SETUP.md`](docs/DEV-SETUP.md)。

### Core

```bash
cd core
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
```

交叉编译 Windows 核心（Fedora / Linux 示例）：

```bash
cd core
cargo build --release --locked -p sciark-core --target x86_64-pc-windows-gnu
# 将 sciark_core.dll 复制到 platforms/windows/SciArk.WinUI/
```

### AI Agent 接口（MCP）

`core/sciark-mcp` 提供 Model Context Protocol 服务 `sciark-mcp`，让 Claude Code、Claude Desktop、Cursor、Codex 等智能体通过同一 Rust 核心读写本地课题库（核心仍是唯一 SQLite 写入者；不调用模型、不保存密钥、不绕过校园登录/付费墙）：

```bash
cd core
cargo build --release -p sciark-mcp
# stdio（默认）：
./target/release/sciark-mcp --data-dir /abs/path/to/sciark-data
# 只读模式 / 本地 HTTP：
./target/release/sciark-mcp --read-only --data-dir /abs/path/to/sciark-data
./target/release/sciark-mcp --http 127.0.0.1:8765 --data-dir /abs/path/to/sciark-data
claude mcp add sciark -- /abs/path/to/sciark-mcp --data-dir /abs/path/to/sciark-data
```

工具、资源、配置示例与安全边界详见 [`docs/MCP.md`](docs/MCP.md)。

### Windows

```powershell
dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64
$env:DOTNET_ROLL_FORWARD='Major'
$env:SCIARK_DATA_DIR="$PWD\.research\probe-scratch"
$env:SCIARK_PROBE_LIBRARY='1'
$env:SCIARK_PROBE_DEMO='1'
dotnet run --project platforms\windows\SciArk.NativeCore.Probe -c Debug
```

### Android

```powershell
$env:JAVA_HOME='C:\Android\tools\jdk21'
$env:ANDROID_HOME='C:\Android\sdk'
cd platforms\android
.\gradlew.bat --no-daemon clean testDebugUnitTest assembleRelease
```

产物：`platforms\android\app\build\outputs\apk\release\app-release-unsigned.apk`。未配置 `SCIARK_KEYSTORE_*` 时保持未签名；配置后由 Gradle 生成正式签名包。

### 打包与清单

```powershell
pwsh -File scripts\package-native.ps1 -Platform all
node scripts/release-manifest.mjs
node scripts/release-manifest.mjs --check
```

- 版本唯一来源：`core/Cargo.toml` 的 `[workspace.package]`；打包脚本会核对 core、Android 与 WinUI 的版本一致。
- 生成的 `release/*.zip`、`release/*.apk` 与 `release/stage/` 属于本地可重建产物，不提交；清单文件 `release/manifest.json`、`CHECKSUMS.txt`、`notes.md` 随仓库跟踪。
- Windows 包为 win-x64 自包含、未签名；Android 包在没有 `SCIARK_KEYSTORE_*` 时为 unsigned release。签名文件与口令永远不进仓库。

## CI/CD 与发布

`.github/workflows/ci-cd.yml`（`CI/CD Build Release`）：

- push 任意分支 / pull request / 手动触发：运行核心检查与 Windows DLL 交叉编译、Android JNI 交叉编译、Windows 构建与 NativeCore Probe、Android 单元测试与 release APK 构建，并上传 Actions artifacts。
- 推送 `v*` 标签：在上述任务全部成功后，核对标签与 `core/Cargo.toml` 版本，生成 manifest / checksums，创建或更新 GitHub Release 并上传 Windows zip、Android APK、`manifest.json` 与 `CHECKSUMS.txt`。
- 可选签名 Secrets：`WINDOWS_PFX_BASE64`、`WINDOWS_PFX_PASSWORD`（可选）、`ANDROID_KEYSTORE_BASE64`、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD`。具体流程见 [`.github/workflows/CI.md`](.github/workflows/CI.md)。

## 当前验证基线

- **Core**：`cargo fmt --all -- --check`、`cargo clippy --workspace --locked --all-targets -- -D warnings`、`cargo test --workspace --locked` 通过；当前源码 518 项测试通过、0 失败。
- **Windows**：Release / Debug 解决方案构建 0 警告 0 错误；NativeCore Probe `342/342 checks passed`（开启 `SCIARK_PROBE_LIBRARY=1 SCIARK_PROBE_DEMO=1`）；打包阶段可执行启动冒烟通过。
- **Android**：`clean testDebugUnitTest assembleRelease` 成功；49 个测试套件 / 453 项测试通过；APK 含 arm64-v8a 与 x86_64 的最新 `libsciark_jni.so` 与共享页面桥。
- **发布清单**：`release/manifest.json` 与 `CHECKSUMS.txt` 通过 `node scripts/release-manifest.mjs --check`。

> 验证结果会随每次发布刷新；以当前分支最新提交与 `release/manifest.json` 为准。

## 文档

- [架构与模块](docs/ARCHITECTURE.md)
- [隐私与数据边界](docs/PRIVACY.md)
- [数据源与校园网平台](docs/reference/data-sources.md)
- [线协议 native-core-v1](protocol/native-core-v1.md)
- [MCP 服务（AI Agent 接口）](docs/MCP.md)
- [开发环境与交叉编译](docs/DEV-SETUP.md)
- [界面与交互设计规范（Meridian）](docs/design/UI-REDESIGN.md)
- [开发路线图 RoadMap](docs/ROADMAP-VNEXT.md)
- [CI/CD 工作流说明](.github/workflows/CI.md)

## 边界与后续

- 本地重排 `bge-reranker-v2-m3`、CNN 版面检测与 RNN 研究节奏实验尚未进入主流程。
- Windows 安装包签名、Android 发布签名与真机/模拟器仪器化验收需要额外环境与密钥。
- 其他已知限制（例如旧 v1 兼容层、部分校园平台需真实校园网校准）在对应文档与路线图中持续记录。

完整开发路线见 [`docs/ROADMAP-VNEXT.md`](docs/ROADMAP-VNEXT.md)。
