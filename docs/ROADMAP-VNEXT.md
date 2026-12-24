# SciArk 开发路线图（RoadMap）V1（已归档）

> 本路线图（Phase 0–6，v0.22.0–v0.29.0）已完成并归档；后续路线图见 [`ROADMAP-V2.md`](ROADMAP-V2.md)（基线 0.30.1，Phase 7–12，v0.31.0–v0.36.0）。

> 基线：SciArk `0.22.0` · native-core contract `1` · Windows WinUI 3 + Android Compose + Rust 核心
> 本文是产品方向、参考项目融合方式、分阶段交付物和验收门禁的单一事实来源；更新实现前先更新本文。

## 1. 产品方向与不可妥协的原则

SciArk 的目标是让研究过程中的每一步都能回到原文的一句证据：

1. **本地优先**：课题库、附件、修订、证据与模型配置保存在用户本机；Rust 核心是唯一 SQLite 写入者，迁移只允许加法。
2. **证据可追溯**：检索结果 → 原文段落 → 证据卡 → 断言连接 → 成稿修订 → 复核发现，任一步都能回溯到来源。
3. **人机边界清晰**：模型只给建议、排序或解释；任何写操作必须由用户确认，AI 建议只进入建议收件箱，采纳前经过保真校验。
4. **不伪造**：不编造文献、引用、统计结论或登录结果；找不到、无法核验、登录墙、验证码、限流都如实展示。
5. **不越权**：不绕过付费墙、CAPTCHA、DRM、学校认证或数据库访问控制；校园登录与检索只发生在用户自己的隔离浏览器会话内。
6. **双端一致，各有侧重**：Windows 承担完整研究台与重活（长文、排版、本地模型、批处理）；Android 承担随身读、证据卡、轻量 Copilot 与资料采集，二者使用同一份核心契约。

每个功能只有在「核心契约 + 自动化测试 + Windows/Android 可达入口 + 文档/隐私说明」同时一致时才视为完成。

## 2. 当前基线（0.22.0 已交付）

| 领域 | 已交付 | 关键入口 |
| --- | --- | --- |
| 核心数据安全 | 增量迁移账本、迁移前自动备份、`document.*` CAS 修订/恢复、证据与断言账本、AI 用量账本与每日 Token 预算 | `core/sciark-core/src/workspace.rs`、`evidence.rs`、`ai_usage.rs` |
| 文献发现 | 9 个免费来源并行聚合（Crossref、Europe PMC、arXiv、PubMed、OpenAlex、DOAJ、Semantic Scholar、Google Scholar、Google Research）、30 个校园网订阅平台目录、19 个直入模板 + 14 个入口页自动填写、共享页面桥 `autoSearch` | `core/sciark-core/src/literature.rs`、`platforms/shared/campus-page.js`、发现站 |
| AI 智能检索 | `literature.expand` / `literature.rank` 共享任务契约；中英文检索式扩写、最多 30 篇候选排序、中文理由与分析摘要；无模型时本地关键词回退 | `core/sciark-core/src/ai.rs`、Windows/Android 发现站 |
| 证据 Copilot | `copilot.answer`、`copilot.explain`、`review.paragraph` 共享提示词与 `ai.verify` 校验；SSE 流式、停止生成、引用校验、Token 预算/记账、客户端 DPAPI/Keystore 密钥 | `platforms/windows/SciArk.NativeCore/ModelGateway.cs`、Android `AiClient` / `AiTasks` |
| 复核 | `review.run` 本地确定性复核（数字、断言、证据状态、绝对化/指控性措辞、结构等）；`review.decide` 处置；复核清单导出 | `core/sciark-core/src/review.rs`、06 复核站 |
| 本地语义检索 | BM25 + int8 向量余弦 RRF 融合；Windows `multilingual-e5-small` 本地 ONNX 嵌入包（按需下载、逐文件 SHA-256 校验）与 OpenAI 兼容 `/embeddings` | `platforms/windows/SciArk.NativeCore/LocalModelPacks.cs`、`core/evidence.rs` |
| 客户端体验 | Meridian 子午线设计系统、研究航线 01–06、本地任务入口 `ResearchIntent`、发送前脱敏、TokenDance PKCE 授权、Windows/Android 新手引导与使用指南 | `docs/design/UI-REDESIGN.md`、`LaunchPage`/`ResearchDeskPage`、Android `ui/companion` |
| 工程与发布 | GitHub Actions `CI/CD Build Release`：核心检查、Windows DLL 交叉编译、Android JNI/NDK 构建、Windows Probe、Android JUnit/APK、`v*` 标签发布 GitHub Release；`scripts/package-native.ps1` / `release-manifest.mjs` | `.github/workflows/ci-cd.yml`、`.github/workflows/CI.md` |

当前验证口径：

- Rust：`cargo fmt --all -- --check`、`cargo clippy --workspace --locked --all-targets -- -D warnings`、`cargo test --workspace --locked`；当前源码 518 项测试通过。
- Windows：解决方案构建 0 警告 0 错误；NativeCore Probe `342/342`（`SCIARK_PROBE_LIBRARY=1 SCIARK_PROBE_DEMO=1`）。
- Android：`clean testDebugUnitTest assembleRelease` 成功；49 个测试套件 / 453 项测试通过；APK 含 arm64-v8a / x86_64 最新 JNI 库。
- 发布：`release/manifest.json` 与 `CHECKSUMS.txt` 通过 `node scripts/release-manifest.mjs --check`；CI 在分支推送与 `v0.22.0` 标签上提供可下载 artifacts 与 GitHub Release。

## 3. 参考项目融合矩阵

> 以下参考项目来自前期调研与需求讨论；原则是吸收其「独特创意与用户价值」，而不是复制实现或引入 SaaS 依赖。

| 参考项目 | 核心创意 | 已在 SciArk 落地 | 下一阶段演进 |
| --- | --- | --- | --- |
| **ResearchTrace（研迹）** | 首页即任务入口（一句话说明想做什么 + 常用入口 + 真实文献库读数）；文献搜索/资源库/分析分站；精读的概览·批注·笔记·问答；来源与核验状态诚实标注（待补证、仅摘要支持、待人工核对）；阶段进度 | 案头研究问题置顶、本地关键词 `ResearchIntent` 任务路由、研究航线步骤条、文献/证据/断言/修订读数；发现/研读/综合/成稿/复核分站；证据来源徽标与状态标签 | 增加任务执行历史与可恢复任务草稿；把「分析」扩展为跨文献主题/方法/争议地图；更细的来源可信度与全文可用性徽标 |
| **super-anon-sci（论文侦探）** | 双轨复核（数据/事实轨 + 逻辑/论证轨）；GRIM/GRIMMER/statcheck/表格算术/引文保真/中性措辞检查；四条发现格式：分级与原文锚点、客观证据、替代性良性解释、可操作核查建议；禁止指控性措辞；提交前引用与中性 lint | `review.run` 固定 finding 结构 `severity / anchor / observation / alternative / question`；8 类确定性检查；06 复核站「观察 / 可能的合理解释 / 建议核查」三问卡片与 `review.decide` 处置 | Phase 5 扩展统计一致性检查：分组样本量、百分比、p 值、表格算术、GRIM/GRIMMER 可用性边界；提供本地可导出的复核报告；保持「只给线索、不判断意图」 |
| **knowledge-workbench（知识工作台）** | 笔记、截图与文档归档；按来源检索原文；文件夹汇总；将选题任务分享出去并保留出处 | 证据卡来源标题/作者年份/段落定位；摘录字面校验与来源变化标 stale；复核卡片锚定原文短摘录；本地数据库统一保存课题材料 | 增加资料归档（笔记/截图/附件）与按来源/文件夹聚合视图；导出带出处的选题包与分享包（不依赖云端）；沿用证据卡语言 |
| **zhishi（智识）** | Windows 本地 AI 操作插件：安全边界默认拒绝、失败闭锁、目标漂移拦截、急停（双击 Esc）、操作后回读核验 | Copilot 发送前逐次确认目标、模型、输入范围与字符数；停止生成保留部分文本并标注未完成校验；本地复核标注「不上传正文」；模型与隐私显式状态行 | 将「失败闭锁/操作后回读核验」系统化到长文生成、批处理和外部连接器；所有写操作保留干跑与回滚路径；明确快捷键与急停行为 |
| **研序 · 通用科研工作台（HackFlows·2026）** | 文献整理与出处核查（PDF/DOCX/MD/TXT、段落锚点、DOI 识别、Crossref/arXiv 查证，未核实不补造）；浏览器端隐私脱敏（邮箱/手机/身份证/IP/自定义名称，映射仅内存）；实验对比与统计核查（分组样本量、百分比、p 值、只给线索不判意图）；结果导出 JSON | Windows/Android 发往模型前本地脱敏（邮箱/手机/身份证/IP 占位符，映射单次内存）；`review.run` 输出只含观察与核查建议；发现站来源徽标 / 证据卡字面校验承载「未核实」；复核清单可导出 | 扩展 DOCX/PDF/MD/TXT 文献导入与出处核验流水线；加入「自定义敏感词表」本地脱敏配置；补齐实验参数对比与统计一致性检查；支持结构化 JSON 导出 |
| **知阶 Knowledge Ladder（adventure-x 画廊 · HackFlows·2026）** | 论文逐句精讲：选中卡住的原句 → 结合上下文和读者背景生成三档解释（通俗易懂 / 专业解读 / 深入探究）→ 三问结构（这句话在说什么 / 拆开看 / 前置与关联概念）→ 可一键回到原句；显式授权只发送选中片段；任务隔离、过期/迟到结果丢弃 | 核心 `copilot.explain` 编译三档提示与出站核算；`ai.verify` 校验三档小节、三问结构和 `[P#]`；Windows 研读卡片 / Copilot 面板与 Android 研读 / Copilot 对话框均可进入；流式输出、可停止、只读不改稿 | 扩展到公式/术语/图表引用讲解；建立读者背景档案与解释历史；术语表跨文献对齐；为精讲结果增加「回到原句」定位动画与批量导出 |
| **PaperLens（研鉴）** | 审阅进度可视化、按类汇总、可导出的审阅报告 | `review.run` 的 `summary`（分类/处置计数、已复核条数、章节/段落/断言/证据读数）；复核页四项读数与筛选器；「复制核对清单」导出 | 增加复核进度趋势、按章节/作者/规则维度的报告；支持导出 HTML/PDF 审计报告并在本地保存历史快照 |
| **duigeshu（对个数）** | 不依赖模型的重算核验；结果只分「吻合 / 不一致 / 无法核验」；最终由人决定 | `review.run` 确定性规则本地执行、重复结果一致；处置含「无法核验」；界面不自动改写正文 | 增加显式「重算」工具：输入/引用/统计结果三方对照，输出「吻合/不一致/无法核验」；与证据卡和成稿段落编号联动；支持批量重算与差异导出 |
| **PaperProbe-LabTrace（labcourt）** | 实验记录与可追溯证据：证据与原文/实验步骤绑定，记录可回溯 | finding 的 `anchor`（章节键/章节名/段落序号/原文摘录）与 fingerprint 指纹；复核结果可重复定位同一段原文；证据卡保存来源段落与哈希 | 将实验步骤/代码运行/数据文件纳入本地溯源链；为每个结论生成可回放的时间线与来源快照；接入本地代码仓库只读关联 |
| **AgentFlow** | 预览分区与确认差异：先给可审阅的 diff / 预览，再由用户确认改动，不直接落盘 | AI 建议只进「建议收件箱」并做保真校验；复核页不提供「自动修改」；成稿采纳前展示原段/新段对照 | 长文重规划、批量改写、文献合并与引用重排均提供可视化 diff 分区与逐项确认；支持「部分采纳」与撤回已采纳改动 |
| **LocalMind ResearchVault（hackflow-qingdao）** | 引文与来源逐字核对、生成审计报告、本地优先 | 证据卡摘录与来源字面一致、来源变化即标 stale；复核清单复制为审计式文本报告 | 扩展审计报告：记录复核时间、输入文件哈希、规则版本与人工处置；输出可归档的本地证据审计包 |
| **Adventure-X Gallery 两个项目页（知阶 / 研序）** | 本地优先、显式授权、原文可回溯、隐私脱敏、统计核查、结果可导出 | 见上述「知阶 Knowledge Ladder」「研序 · 通用科研工作台」两行；原始页面保存在工作区 `参考资料/`，不纳入版本库 | 后续迭代继续以「显式授权、只发必要片段、保持原文可回溯」为共同设计约束 |

## 4. 工程质量门与架构约束

### 4.1 必须保持的约束

- Rust 核心是唯一 SQLite 写入者；客户端不得打开或写 `sciark.db`，只能通过 JSON 契约调用核心。
- 迁移只允许追加表/列与索引，不删除旧列；迁移前自动备份到 `<数据目录>/backups/`。
- 模型调用、进程执行、密钥存储属于平台客户端；核心只存放非密钥配置、提示词契约、校验规则与用量账本。
- 旧 v1 `literature.*`、`vcs.*`、`lan.*`、update 检查保持兼容适配层，不作为新主流程；新能力优先走新契约并维护双端一致性。
- JSON 键名 camelCase，显式映射序列化字段；Rust 函数/模块 snake_case，Kotlin 函数/属性 lowerCamelCase，类型 PascalCase。
- 任何外部请求（模型、搜索、校园源）必须用户触发或明确确认；不绕过付费墙/CAPTCHA/DRM；不保存明文密码/Cookie/Token。
- 不提交 `sciark_core.dll`、`jniLibs/*.so`、`release/*.zip|apk`、`.research/`、`deliverables/`、`参考资料/` 或签名文件；`.editorconfig` 要求 UTF-8、LF、2 空格、无尾随空白。

### 4.2 每个阶段统一验收命令

```bash
# Rust 核心
cd core
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked

# Windows（先部署最新 sciark_core.dll）
dotnet build platforms/windows/SciArk.Windows.sln -c Release -p:Platform=x64 --nologo -v:minimal
SCIARK_PROBE_LIBRARY=1 SCIARK_PROBE_DEMO=1 dotnet run --no-build --project platforms/windows/SciArk.NativeCore.Probe -c Debug

# Android（先部署最新 jniLibs）
cd platforms/android
./gradlew --no-daemon clean testDebugUnitTest assembleRelease

# 发布清单
node scripts/release-manifest.mjs
node scripts/release-manifest.mjs --check
```

CI 必须保持 `.github/workflows/ci-cd.yml` 的 `CI/CD Build Release` 绿灯；标签发布只允许在 `v*` 标签与 `core/Cargo.toml` 版本一致时触发。

## 5. 分阶段路线图

### Phase 0 — 0.22 稳定与发布工程（当前，P0）

**目标**：让 0.22 的本地验证、CI/CD 和 GitHub Release 可重复，任何 flaky 或发布链路问题优先关闭。

交付物：

1. **CI 稳定性**：修复跨平台测试时间戳同毫秒排序假设（`projects.list` 同毫秒按 id 排序的断言）；持续观察 `cargo test`、Probe、Android/Windows 构建；保留失败注解与日志。
2. **GitHub Release 闭环**：整理并移动 `v0.22.0` 标签至含 CI 修复的提交，触发 `release` job 生成 manifest/checksums，上传 Windows zip、Android APK、`manifest.json`、`CHECKSUMS.txt` 到 GitHub Release（修复「只有 tag 没有 release」）。
3. **发布文档**：README 使用版本无关标题、首屏「最新动态」；`docs/DEV-SETUP.md`、`.github/workflows/CI.md` 与实际工作流、本机路径保持一致。
4. **发布签名预留**：Windows PFX / Android keystore 通过 GitHub Secrets 注入；默认未签名包保持可构建；在 README 标注签名边界。
5. **仓库卫生**：生成物不提交；`release/notes.md`、manifest/checksums 版本化；每次发布更新版本号时同步 `core/Cargo.toml`、Android `versionName`、WinUI `<Version>`。

验收门：Rust fmt/clippy/test 全绿；Windows 构建 0 警告 0 错误 + Probe 通过；Android 测试/打包通过；标签触发 GitHub Release 成功且资产可下载；`release-manifest --check` 通过。

### Phase 1 — 0.23 文献发现、校园平台与 AI 检索深化（P0/P1）

**目标**：把「多来源聚合 + AI 智能检索 + 校园登录」，从框架可用推进到逐平台可维护、可评测、可审计。

工作项：

1. **校园平台逐站校准**：按 30 个平台分组建立页面夹具与校准记录（Web of Science、知识视界、ScienceDirect、IEEE、Wiley、ACS、RSC、CNKI、万方、维普、超星、SciFinder 等）；为泛化适配器补充真实站点样本；维护 `platforms/shared/campus-fixtures/` 与页面桥回归脚本。
2. **登录体验**：完善学校 WebVPN / CARSI 登录入口、会话过期提示与失败原因分类；Windows 补齐与 Android 一致的「暂停后继续自动检索」队列；登录页/验证码/超时/无检索框均保留用户可见操作路径，不绕过。
3. **统一发现报告**：逐源 `ok/empty/error`、耗时、错误摘要、限流与人工处理建议；记录并展示去重前后数量与来源贡献分布。
4. **AI 智能检索增强**：`literature.expand` / `literature.rank` 的可观测性（用了哪组检索式、候选截断、回退原因）；模型返回校验失败时的明确修复提示；按来源可信度/年份/开放获取的同位排序；预算与出口确认复用现有账本。
5. **全文来源与开放获取**：建立 `fulltext.capabilities` 账本，区分「仅题录 / 摘要 / 开放全文链接 / 需校园手动获取」；不抓取绕过验证的页面；用户手动选择合法全文链接或导入 PDF/RIS。
6. **来源元数据与审计**：为每次聚合检索生成可导出 JSON 的来源报告（查询、来源、条数、错误、耗时），便于复现与问题定位。

验收门：每个新增/调整适配器有夹具或测试；聚合检索在至少 2 个网络环境（普通公网、校园网络）结果可解释；登录暂停/继续流程在 Windows + Android 均可演示；AI 回退路径与预算拦截有测试。

### Phase 2 — 研读、证据与知识归档（P1）

**目标**：让用户可以从「任何来源材料」到「可回原文的证据卡」，并把零散笔记/截图沉淀为可检索的本地知识库。

工作项：

1. **多格式导入与解析**：PDF、DOCX、Markdown、TXT、RIS/BibTeX 导入；段落锚点、页码、DOI 识别；扫描 PDF 的 OCR 作为单独可选项，不伪造识别成功；导入失败保留原因。
2. **证据卡升级**：来源标题/作者年份/段落定位/页码/哈希/状态；引用键 chip；批量重验、筛选、按证据状态聚合；证据卡与笔记、截图双向链接。
3. **逐句精讲与术语表**：`copilot.explain` 支持公式/术语/图表引用备注；建立项目术语表；精讲历史与回到原句定位。
4. **知识工作台能力**：引入「资料库」视图（笔记、截图、归档文件、文件夹汇总），按来源检索原文；所有索引只写本地数据库。
5. **LabTrace 式溯源**：为每份材料记录摄入时间、来源、哈希、解析版本、段落快照；证据变化显示可解释 diff（新增/修改/删除）。

验收门：导入→解析→切段→证据卡→引用→导出全链路加入集成测试；旧数据库迁移兼容测试覆盖缺失列/空标签；证据卡字面不一致必须拒绝或标 stale。

### Phase 3 — 综合、论证与研究工作台（P1）

**目标**：从单篇文献阅读提升到跨文献证据综合，吸收 ResearchTrace / duigeshu / labcourt 的创意。

工作项：

1. **证据矩阵与断言图**：断言—证据关系（支持/矛盾/背景）、置信度、状态（待确认/已接受/已拒绝/已过期）；同屏查看证据、来源段落与修订。
2. **研究工作台快照**：生成研究地图快照（主题、方法、人群、争议、证据缺口），保留来源论文/分析版本，支持导出与对比。
3. **确定性重算工具**：对段落中的数字、百分比、样本量、引用键做规则重算，结果只呈现「吻合 / 不一致 / 无法核验」；与 `review.run` 共用确定性规则但保持独立入口。
4. **多源矛盾提示**：检测同一断言的多条证据方向冲突；给出中性表述与需补充材料清单。
5. **本地任务入口扩展**：`ResearchIntent` 本地规则路由到发现/研读/综合/成稿/复核；未识别意图保持诚实提示。

验收门：断言与证据连接可持久化、可恢复、可重算；地图快照与复核结果在重启后一致；所有综合结果可追溯到具体段落哈希。

### Phase 4 — 成稿、长文安全与双语写作（P1/P2）

**目标**：让长文规划、多章节写作、改写建议与双语版本保持结构、数字、引用和论证保真。

工作项：

1. **长文可靠性**：蓝图重建/章节排序/摘要检查点（digests）/进度恢复端到端测试覆盖双端；章节证据与引用预算、预算不足提示；未生成蓝图不显示完成。
2. **建议收件箱与预览差异**：结合 AgentFlow：原段/新段 diff 分区、逐项确认、部分采纳、采纳前冲刷未保存修改并 CAS 校验；保留数字/引文/URL/否定与限定词保真守卫。
3. **写作诊断扩展**：在 `review.run` 之外提供可选写作诊断（长句、模板腔、重复、段落衔接），每条诊断定位到段落与规则，不替作者自动修改。
4. **双语写作**：项目术语表、语言变体、段落级对照；差异只标出待审，不静默合并主张；复用保真校验。
5. **外部事实核查边界**：Crossref/arXiv 校验只做线索提示，未核实明确标注，不补造参考文献；联网查询需用户可见记录。

验收门：长文重规划不丢章节 id/状态/预算/digest；采纳建议在并发编辑/冲突/重启场景中一致；双语差异测试覆盖数字、引用、术语与否定。

### Phase 5 — 复核、出版准备与审计（P1/P2）

**目标**：把 06 复核从「本地规则检查」升级为可导出、可回放、可归档的出版前质量门（吸收 super-anon-sci / PaperLens / LocalMind ResearchVault）。

工作项：

1. **规则扩展**：统计一致性检查（分组样本量、百分比、p 值、表格算术）；可用的 GRIM/GRIMMER 检查需明确输入前提，无法核验时输出「无法核验」；引用保真、数字溯源、绝对化/指控性措辞、局限讨论继续中性表述。
2. **复核报告**：`review.run` summary + finding + 处置 + 锚点 + 规则版本 + 输入哈希生成可导出 HTML/PDF/JSON 审计报告；本地历史快照；PaperLens 式进度可视化。
3. **Integrity Report**：按选定修订汇总过期证据、未确认断言、未审阅建议、来源缺口、PDF 预检结果；区分 warning 与 verified finding。
4. **图表与数据溯源**：为图表记录来源数据/证据/生成参数；本地配色无障碍检查（色觉辅助仅作近似提示）；PDF 预检（页面尺寸、嵌入字体、链接、元数据）先在本地完成。
5. **合规边界**：不代替同行评审或作者判断；不提供「造假/抄袭」结论；不自动上传文稿或数据到第三方。

验收门：相同输入重复复核结果一致（除时间戳）；导出报告可重建来源锚点与规则版本；所有新增规则有正反例与 UI 卡片测试。

### Phase 6 — 平台体验、本地模型与发布运营（P2）

**目标**：让 Windows 完整研究台与 Android 伴侣在质量、可用性和发布节奏上可持续演进。

工作项：

1. **Windows 体验**：可发现的新手引导（连接 TokenDance、模型与隐私、导入文献、摘录证据、复核）；键盘快捷键与焦点顺序；高 DPI/窄屏布局；旧兼容页逐步收敛或明确入口边界。
2. **Android 伴侣**：保持首页/发现/研读/成稿核心路径与 Copilot 流式；补齐与 Windows 一致的新功能契约；长文/本地模型/大批量任务明确标注「在 Windows 完成」；增加真机/模拟器仪器化验收与发布签名配置。
3. **本地模型**：Windows 本地 ONNX 嵌入包已交付；后续可选 `bge-reranker-v2-m3` 重排、版面检测/OCR、研究节奏实验，按需下载、固定 SHA-256、失败回退词法检索；Android 不强制本地推理。
4. **CI/CD 发布**：保持分支 CI 与 `v*` 标签 Release；可选签名 Secrets；构建缓存与 runner 兼容（Windows / Ubuntu / NDK 27）；Release notes 自动同步；Android APK 签名与 Windows 代码签名独立验证。
5. **文档与社区**：README、DEV-SETUP、PRIVACY、ARCHITECTURE、data-sources、UI-REDESIGN、ROADMAP 与 protocol 保持同步；每次发布更新「最新动态」。

验收门：新手用户能在引导下完成「连接模型 → 检索/聚合 → 收入文献 → 摘录证据 → 生成建议 → 采纳/复核」；Windows/Android 核心工作流各有一键可复现的检查；发布资产可下载且 checksums 一致。

> **2026-12-23 状态**：Phase 0–5 已交付并发布（v0.22.0–v0.28.0）；Phase 6 于 0.29.0 交付：Windows/Android 新手引导与「在 Windows 完成」标记、快捷键/焦点与窄屏左栏收窄、旧兼容页边界提示、Android 仪器化验收源集与 `verifyReleaseSigningConfig`、`LocalRerank` 词法回退（`bge-reranker-v2-m3` 因未固定模型文件 SHA-256 保持 `pending-pin`，不冒充已交付）；版面/OCR/节奏包仍为可选延后项。文档与 CI 同步见 `docs/DEV-SETUP.md`、`docs/design/UI-REDESIGN.md` 与 README。

## 6. 里程碑与优先级总表

| ID | 里程碑 | 优先级 | 依赖 | 交付物 | 验收要点 |
| --- | --- | --- | --- | --- | --- |
| M0.1 | CI 全绿与测试稳定 | P0 | 现有 Rust/Windows/Android | 修复 flaky 测试、失败注解、CI 缓存 | `cargo test`、Probe、Android、Windows 连续通过 |
| M0.2 | GitHub Release 可用 | P0 | M0.1 | `v0.22.0` 标签 Release、manifest/checksums、包资产 | GitHub Release 页面有 zip/apk/checksums |
| M1.1 | 校园平台逐站校准 | P0 | M0.1 | 30 平台适配器/夹具/真实站点记录 | 登录、模板直入、入口页自动填充分类可演示 |
| M1.2 | AI 智能检索可观测 | P1 | M0.1 | 检索报告、回退原因、候选摘要导出 | 模型/无模型两条路径均可复现 |
| M1.3 | 全文来源账本 | P1 | M1.1 | `fulltext.capabilities` 覆盖与 UI 状态 | 开放链接/仅摘要/手动来源准确 |
| M2.1 | 多格式导入与 OCR 边界 | P1 | M1.3 | PDF/DOCX/MD/TXT 导入、锚点、失败原因 | 导入测试与旧库兼容 |
| M2.2 | 知识工作台资料库 | P1 | M2.1 | 笔记/截图/归档/文件夹汇总 | 按来源检索、回到原文 |
| M3.1 | 研究工作台地图 | P1 | M2.1 | 主题/方法/争议快照与导出 | 重启一致、可回溯来源 |
| M3.2 | 确定性重算工具 | P1 | M3.1 | 吻合/不一致/无法核验 | 正反例与批量导出 |
| M4.1 | 长文可靠性 | P1 | M0.1 | 蓝图/章节/digest/进度端到端 | 双端恢复与预算显示 |
| M4.2 | Diff 预览与部分采纳 | P2 | M4.1 | 建议收件箱 diff 分区 | 保真守卫、撤回/重载 |
| M4.3 | 双语写作 | P2 | M4.1 | 术语表与段落对照 | 数字/引用/否定保真 |
| M5.1 | 统计复核扩展 | P1 | M5.0 `review.run` | GRIM/GRIMMER/表格算术边界 | 中性表述、可核查 |
| M5.2 | 审计报告与完整性报告 | P1 | M5.1 | HTML/PDF/JSON 导出 | 锚点/规则版本可重建 |
| M5.3 | 图表溯源与 PDF 预检 | P2 | M5.2 | 本地溯源与预检清单 | 不替代出版方检查 |
| M6.1 | 新手引导与双端一致性 | P2 | M0.1 | 引导、快捷键、无障碍、真机验收 | 用户路径可走通 |
| M6.2 | 本地重排/版面可选包 | P2 | M6.1 | 按需模型包与回退 | 校验、失败回退词法 |

## 7. 风险、依赖与明确不做

### 风险与应对

- **校园网页面变化**：站点 DOM/登录流程随时间变化。应对：路径/标题/结构多层适配器 + 夹具回归 + 真实页面校准记录；错误状态明确提示用户手动提取或使用 RIS。
- **第三方来源限流/验证码**：Semantic Scholar 429、Google Scholar 人机验证、部分站点登录墙。应对：单源错误隔离、逐源报告、不重试绕过、用户可见说明。
- **模型输出不稳定**：JSON 契约校验失败、生成中断、引用无效。应对：核心 `ai.verify` + 降级本地关键词排序/规则排序，绝不伪造。
- **数据迁移与旧库兼容**：用户旧数据库缺少新增列/标签。应对：只加列、旧列回退、迁移前自动备份、代表性旧库集成测试。
- **CI runner 差异**：Ubuntu 与 Windows 的 Git/文件系统/时间精度差异导致测试脆性。应对：测试显式控制时间/排序/环境，失败日志注解可定位。
- **发布签名缺失**：Windows/Android 未配置签名。应对：CI 默认未签名可构建；文档明确正式发布需配置 Secrets，不在仓库保存签名材料。

### 明确不做 / 延后

- 不做 Linux/GTK 客户端；
- 不绕过付费墙、登录认证、CAPTCHA、DRM 或数据库许可；
- 不建立未经验证的云端自动研究代理，不自动上传文稿/数据；
- 不把本地规则复核表述为同行评审、学术不端判定或出版保证；
- 不在发现阶段克隆或执行研究代码仓库；
- 暂不做项目级分支/字段级合并，除非修订历史与恢复被证明不足；
- 本地重排/CNN 版面/RNN 节奏等可选模型不阻塞主路线，且不得冒充已交付。

## 8. 文档与变更协同

| 变更类型 | 必须同步 |
| --- | --- |
| 新 RPC / 字段 / 迁移 | `protocol/native-core-v1.md`、核心测试、Windows DTO、Android DTO、`docs/ARCHITECTURE.md` |
| 新来源 / 校园平台 | `resources/campus/*`、`docs/reference/data-sources.md`、共享页面桥与夹具有关测试 |
| 新 AI 任务 / 验证规则 | `core/sciark-core/src/ai.rs`、`ai.tasks.list`、`ai.verify`、客户端准备/确认/记账/校验、`docs/PRIVACY.md` |
| UI / 主题 / 交互 | `docs/design/UI-REDESIGN.md`、Windows XAML、Android Compose 主题、双端截图/验收记录 |
| 版本 / 打包 / 发布 | `core/Cargo.toml`、Android `versionName`、WinUI `<Version>`、`release/notes.md`、manifest/checksums、GitHub Release |
| 路线图调整 | 本文（`docs/ROADMAP-VNEXT.md`）与 README「最新动态」 |
