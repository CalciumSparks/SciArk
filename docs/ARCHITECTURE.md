# SciArk 0.22 架构

## 形态

Windows（WinUI 3，`platforms/windows`）与 Android（Jetpack Compose，`platforms/android`）共享 Rust 核心（`core/`）和课题 SQLite 数据库。Linux/GTK 客户端与打包链已删除。核心是唯一 SQLite 写入者、JSON 契约宿主和确定性算法层；客户端负责 UI、网络、模型调用、密钥保管与同意。

```text
WinUI 3 / Compose
  五空间 UI · CAS 会话/修订 · 证据/断言界面 · 模型与隐私
  ModelGateway (HTTP) / ModelKeyVault (DPAPI/Keystore) / 同意对话框
                │ JSON / C ABI / JNI
Rust Core
  迁移+备份 · 文档/修订(CAS) · 段落/向量/BM25 混合检索 · 证据/断言账本
  长文合并 · 建议账本(事务) · 规则分析 · 模型配置(非密钥)
                │
SQLite (+ backups/)
```

## 核心新增域（0.22.0）

- **迁移**：`workspace::ensure_schema` 维护 `_sciark_migrations`。对已有 `projects` 表的库，在首次待应用迁移前做唯一命名的 `VACUUM INTO` 备份；迁移在 `BEGIN IMMEDIATE` 中检查和执行，兼容并发 FFI 调用。
- **文档与修订**：在旧 `drafts` 表上追加新表，不删旧列。`document_meta(draft_id, project_id, revision, head_revision_id)` 存当前版本，`revisions` 存不可变快照（JSON + SHA-256）。所有新写路径要求 `baseRevision`，冲突返回 `conflict` 与当前版本。旧 `drafts.save`、`editor.decide` 维持 v1 行为；当已有文档历史时，编辑采纳追加修订。
- **段落与检索**：`passages`、`passage_vectors` 为增量表。`index.sync` 从 `papers.abstract` 与 `fulltext_records.text` 生成 ≤1400 字符的确定性段落；未变段落保留 id，变更/删除段落使依赖证据 stale 并清向量。向量按 `modelId` 隔离，以 int8+scale BLOB 存储并校验来源 hash；`search.query` 用 BM25（CJK 二元组 + Unicode 词）与余弦/RRF 融合。
- **证据与断言**：`evidence_cards` 校验引文是来源段落字面子串；`claim_links` 校验断言存在于目标草稿块并记录关系、分数、模型与状态。改动来源/段落会让相关记录 stale；用户显式确认才变为 accepted。
- **模型配置**：`models.profiles.*` 存非密钥配置；`apiKey` 等未知字段被拒绝；OpenAI 兼容 URL 非回环必须 HTTPS（`ai.saveSettings` 同策略）。
- **AI 用量与预算**：`ai_usage` 追加式账本记录 taskId/version/modelId/prompt/completion/total tokens/elapsedMs/outcome/createdAt；`ai.usage.summary` 按项目/任务/模型汇总并计算窗口预算（`since` 为 ISO UTC 下界）；`ai.budget.*` 在 `settings.json` 写 `aiBudget.dailyTokenLimit`（0 不限，保留其他键）。Windows 与 Android 均在发送前检查 `budget.exceeded`，完成后 `ai.usage.record`；流式请求附带 `stream_options.include_usage=true` 并从末帧 `usage` 记账，提供方未返回 usage 时本次记账为 0 tokens。Android 以设备本地自然日换算 UTC 作为 `since`，在成功/失败/取消（停止生成）时分别记 `ok|failed|cancelled`，记账失败不覆盖已有回答/停止状态；`CompanionModelsScreen` 提供每日预算读取/保存与今日用量展示，`DemoCore` 对 usage/budget RPC 诚实返回 unsupported。
- **AI 任务契约**：`src/ai.rs` 新增 `ai.tasks.list` / `ai.tasks.prepare` / `ai.verify`。`copilot.answer` 与 `review.paragraph` 为核心版本化任务：输入校验并截断证据（单项 ≤900 字符、总量 ≤6000）、返回 system/user 消息、温度/token 上限、输出契约与 egress 字符统计。`ai.verify` 确定性验证回答的 `[P#]` 编号在给定证据范围内；审阅改写保持 `[P#]`、URL、数字集合一致，且否定/可能性/报道/限定四类认识标记不丢失不新增（"表明"↔"提示" 同属报道类可互换）。`editor.createSuggestion(source=ai)` 与 `editor.decide` 复用该守卫拒绝破坏保真的 AI 建议并把违规明细写入错误信息。段落切分和 `document.*` 写入统一 LF 换行。
- **长文/规则修复**：长文重规划按 `sectionKey` 合并且不删 digest；保存/摘要/章节更新事务化；`order` 唯一非负并决定恢复指针。分析规则不再把设计关键词直接当高质量证据，处理否定；文献 DOI 冲突不合并。

## 客户端

### Windows
- 新入口 `Views/ResearchDeskPage.xaml`：左侧五空间导航，默认折叠 Copilot（窄 DPI 下让出空间），展开时收起左栏。包含案头、发现、研读、综合、成稿与证据 Copilot。
- `Models/ResearchDeskModels.cs`：新 RPC 的 UI 侧 DTO，显式 camelCase 映射。
- `platforms/windows/SciArk.NativeCore/ModelGateway.cs`：OpenAI 兼容 chat/embeddings；禁用重定向、响应 2/16 MiB 上限、超时/取消、HTTPS 策略、错误不泄露密钥/响应体。
- `ModelGateway.ChatStreamAsync`：SSE `stream:true` 流式聊天，逐 delta 回调、总字节与内容长度上限、调用方取消/超时、拒绝非 2xx/重定向；Copilot 回答用 `ai.tasks.prepare` 的共享提示词，流式显示并可在生成中停止，停止后保留部分文本且不标记为已校验；完成后调用 `ai.verify` 验证 `[P#]` 引用。
- `ModelKeyVault.cs`：DPAPI CurrentUser，文件名/熵绑定 `profileId + origin`；支持 `SCIARK_MODEL_KEY_DIR` 显式覆盖用于受限环境/测试。
- 成稿用 `document.patchSection` 单节自动保存（标题变化则整篇 CAS 保存）；冲突保留文本并显示「重新载入」；采纳建议前先冲刷未保存修改，并从核心重载。Copilot 改写有数字/引文/URL/否定词保真提示与拦截，只写「AI 建议收件箱」。
- 成稿与研读的换行在客户端保存前归一化为 LF；dirty 判定在规范化空间比较，避免 WinUI TextBox 的 CR 换行导致保存成功后仍停留未保存状态。
- 旧 `WorkspacePage` 等文件仍留在工程以保持兼容构建，但启动页只导航到 `ResearchDeskPage`；旧模块不再作为产品主流程。

### Android
- 新入口 `ui/companion/` 采用 5 个底部目的地（案头/发现/研读/成稿/模型与设置）；旧 13 模块 `WorkspaceScreen` 不再路由。
- 数据层新增 `WorkspaceContracts.kt` 及 Repository/CoreContract 方法；拆分/补充项目会话代际、请求 token、范围化状态重置、离开/恢复前冲刷、限大小离主线程导入。
- `EndpointPolicy`、`AiClient` 响应大小上限与 HTTPS 策略、按 `profileId+origin` 绑定的 Keystore 密钥；模型配置 CRUD 与预设。
- Android Copilot（`ui/companion/CopilotDialog.kt`、`CompanionViewModel.kt`、`data/AiTasks.kt`、`data/AiUsage.kt`、`AiClient.kt`）：问答经 `search.query` 后调用核心 `ai.tasks.prepare` 获取版本化消息、温度/token 上限与 egress；确认前读取 `ai.usage.summary` 检查本地自然日预算，超限则不调用模型并关闭确认框；确认发送后用 `AiClient.chatStream` 读取 SSE（`stream:true`、`stream_options.include_usage=true`、`data:` 帧末帧 `usage`、`[DONE]`、字节上限、协程取消断开连接），逐 delta 更新状态并支持 `stopCopilot()` 取消任务、保留部分文本并标注未完成引用校验；完成后调用 `ai.verify` 校验证据编号引用，并以不可取消方式调用 `ai.usage.record` 记账（失败只显示备注不覆盖回答/停止状态）。
- `LocalModelPacks.cs`（NativeCore）：本地模型包目录/安装/校验与 ONNX 推理。当前目录含 `multilingual-e5-small-qint8`（来源 `intfloat/multilingual-e5-small` 固定修订 `614241f622f53c4eeff9890bdc4f31cfecc418b3`，MIT，384 维）；文件清单 5 项（config.json 653 / tokenizer_config.json 443 / special_tokens_map.json 167 / tokenizer.json 17,082,730 / model_qint8_avx512_vnni.onnx 118,346,824 字节，合计 135,430,817）逐一锁定 SHA-256。下载流式写入 `.part` 并同步哈希，符合大小与哈希后才原子改名；全部完成写 `pack-manifest.json`。`VerifyPack` 重新哈希并报告损坏文件；`DeletePack` 仅允许受管根目录内删除并卸载运行时；`ImportFromDirectory` 支持离线导入且仍校验哈希。`ModelGateway.EmbedAsync` 在 `transport=local-onnx` 时不需要密钥，调用 `LocalModelPacks.Embed`：`tokenizer.json` 的 XLM-R SentencePiece（BOS 0 / EOS 2，512 token 截断）→ ONNX `last_hidden_state` → 对序列做 mean pooling → L2 归一化。目录默认 `%LOCALAPPDATA%\SciArk\model-packs`，可用 `SCIARK_MODEL_PACK_DIR` 覆盖。模型文件按需下载，不随仓库或安装包分发。
- 保留校园浏览器、文献雷达、PDF 预览/标注、原生 PDF 排版等既有入口作为伴侣能力；长文、本地大模型与本地重排/版面不在 Android 主流程。

## 已知边界

- 本地 ONNX 模型包及模型下载/许可验证、CNN 版面检测与 RNN 节奏预测本版未交付；window Copilot 可使用 OpenAI 兼容嵌入端点（含本机 Ollama 等）完成语义检索，断网时回退词法检索。
- 旧 v1 的 `literature.search`、`vcs.*`、update 检查仍是核心中的兼容代码，不是新流程；新的模型/网络/进程逻辑不放入核心。
- Windows 未做安装包重打；当前验证为 Debug 构建、Probe 与真实窗口手动流程。Android 未运行模拟器/仪器化测试，仅 JVM 测试 + debug APK 构建。

## 发现与校准增量（0.23.0 / Phase 1）

- **统一来源报告**：`core/sciark-core/src/literature.rs` 的 `SourceReport` 新增 `rateLimited` 与 `suggestion`，`SearchResult` 新增 `contributions[]`（每个请求来源 `beforeDedupe / unique / merged`）与 `totalUnique`。`classify_provider_error` 把 429/限流、超时/网络与一般失败分类为一句中文建议；单源失败仍不阻断整体聚合。
- **可观测 AI 检索**：`core/sciark-core/src/ai.rs` 为 `literature.expand` / `literature.rank` 的 `ai.verify` 增加 `suggestions[]` 与违规项 `suggestion`，并在 `literature.rank` prepare 的 `egress` 增加 `candidateCount` / `abstractChars`。Windows 与 Android 的发现站在结果区展示使用的检索式、模型改写/排序是否生效、回退原因、候选截断说明与修复提示。
- **校园平台校准账本**：新增 `discover.rs` 与 `resources/campus/calibration.json`（`sciark-campus-calibration@1`），`campus.calibration` 返回 31 个共享页面桥适配器的夹具文件、行选择器、入口模式与校准状态；所有 `calibrated` 当前为 `false`，表示仅通过合成 DOM 夹具回归，尚未进行真实校园站点验证。`platforms/shared/campus-fixtures/` 与 `scripts/campus-fixtures.mjs` 在 CI 中离线回归全部适配器（含登录墙、验证码、入口页自动检索、同源 iframe 检索）。
- **Windows 校园批次暂停/继续**：Windows 发现站与 Android 对齐：登录墙、验证码或超时后保留会话与剩余校园队列，点击「继续自动检索」从当前来源重试并继续后续来源；窗口关闭不丢失暂停状态，直到用户继续或发起新检索。
- **可导出发现报告**：迁移 `004_discovery_reports` 新增 `discovery_reports` 表；`discover.report.save` / `discover.reports.list` 保存并列出本地 JSON 报告（查询、来源报告、贡献、去重前后数量、AI 回退说明）。客户端「导出 JSON 报告」写入本机并通过剪贴板复制 JSON；旧内核不支持保存时只复制 JSON 并如实提示。
- **全文能力矩阵入口**：发现站展示 `fulltext.capabilities` 的逐来源访问与获取方式（开放全文/混合/仅题录；直链/开放检索/落地页/人工），校园订阅保持人工获取，不自动抓取或绕过。

## 更新与自动更新（0.24.0）

- **核心（`core/sciark-core/src/update.rs`）**：`app.updateSettings` / `app.saveUpdateSettings` 增加 `githubRepo`（`owner/repo`，默认空）、`autoCheck`、`autoUpdate`；`app.checkUpdate` 增加 `source`（`auto|manifest|github`）、`refresh`、`githubRepo` 覆盖参数。结果增加 `source`、可选 `downloadUrl`、`releaseUrl`、`sourceNote`。`source:"auto"` 下已配置的清单地址优先；否则当配置了 GitHub 仓库时读取 `releases/latest/download/manifest.json` 并派生版本化资产下载地址与发布页；两者都为空仍是 `invalid_params`。核心仍然只读清单，不下载资产、不安装。
- **Windows（`SciArk.NativeCore/UpdateDownloader.cs`、`UpdateStaging`、`LaunchPage`）**：启动时按 `autoCheck` 自动检查一次；`autoUpdate` 开启且存在可用 GitHub 资产时自动后台下载到 `%LOCALAPPDATA%\SciArk\updates\<version>\` 的 `.part`，流式计算 SHA-256 与字节数，匹配后才改名；用户确认后校验 zip 路径与关键文件并解压到版本目录，启动新 exe 并退出当前进程。失败保留当前版本并显示中文原因。
- **Android（`data/UpdateDownloader.kt`、`UpdateUiState`、`AppViewModel`、`LaunchScreen`/`UpdateSettingsSection`、`AndroidManifest.xml`、`res/xml/file_paths.xml`）**：同样自动检查与自动下载；APK 存入 `cacheDir/updates/<version>/`，校验字节数与 SHA-256 后通过 FileProvider 交给系统安装器；未授予「安装未知应用」时引导到系统设置，不静默安装。新增 `REQUEST_INSTALL_PACKAGES` 权限仅用于用户确认后的安装。

## 项目文件夹与收入反馈（0.24.0）

- `ProjectSummary.workspaceDir` 由核心在 `app.bootstrap`/`projects.*` 中计算并返回：显式记录文件夹 → 旧 `.sciarkproj` 的父目录 → `<dataDir>/projects/<id>`。`projects.create` / `projects.update` 接受可选绝对 `workspaceDir`（校验长度、控制字符、必须绝对路径；创建目录失败返回 `storage_error` 且不写行；空串恢复默认；旧文件不搬移）。
- Windows 与 Android 在新建课题表单、案头项目档案与工作区路径/卡片中显示并可编辑/选择该文件夹；同时显示数据目录（数据库所在位置）。「发现」站收入课题后在结果列表旁给出明确、就近的成功/失败提示，已收入条目的按钮变为「已收入课题 ✓」，并同步刷新文献库计数与列表。

## 研读、证据与知识归档（0.25.0 / Phase 2）

- **迁移 005**：`workspace.rs` 追加 `005_knowledge_archive`，新增 `materials`、`material_texts`、`material_snapshots`、`notes`、`note_links`、`glossary_terms`、`explain_history`（只加表/索引，旧库迁移前仍自动 `VACUUM INTO` 备份）。
- **多格式导入（`core/sciark-core/src/ingest.rs`）**：`materials.*` 支持 PDF（`lopdf` 逐页提字，无文本→`needs_manual/no_extractable_text`，损坏→`failed/pdf_parse_failed`，`ocr:true`→`failed/ocr_unavailable`）、DOCX（纯 Rust ZIP + `word/document.xml` 解析，`flate2` 解压）、Markdown/TXT、RIS（复用 `papers.validate_import_ris`）与 BibTeX（内置解析器）；PDF/DOCX/MD/TXT 关联/去重文献并生成带 `page`/`part` 定位的 `sourceType:"material"` 段落；初始及手动快照保存全文/段落哈希，`materials.diff` 按 ordinal 输出 added/modified/removed/unchanged。
- **证据升级**：证据卡附加 `paperTitle/paperAuthors/paperYear/citationKey/page/linkedNoteIds`（旧库缺表/列时安全回退）；新增 `evidence.summary`（状态/来源/论文聚合）、`evidence.revalidateAll`（逐条重验并给出 reason）、`evidence.diff`（exact_match/passage_changed/passage_missing/quote_mismatch 解释）。
- **知识工作台（`archive.rs`）**：`notes.*` 笔记/截图/归档（附件复制 + SHA-256、文件夹、标签、按来源/文件夹/全文检索、`notes.folders`、与证据/材料/文献双向链接 `notes.link/unlink`）；`glossary.*` 项目术语表 upsert/查询/删除；`explain.*` 记录、历史与查看精讲结果；`copilot.explain` 准备扩展 `kind`（sentence/term/formula/figure/table）与 `referenceNote`（≤300 字），保持三档三问提示与出站统计。
- **客户端**：Windows「研读」与 Android 研读页新增材料导入（文件选择/粘贴文本）、材料列表/预览/快照/差异/删除、证据摘要与批量重验/差异说明、笔记截图归档（新建/编辑/附件/关联/检索/文件夹/复制出处）、术语表、精讲历史（查看/回到原句高亮）；Copilot 精讲支持类型与引用备注并在完成后记录历史。

## 综合、论证与研究工作台（0.26.0 / Phase 3）

- **迁移 006**：追加 `006_research_maps`（`research_maps` 表与索引；只新增表）。
- **证据矩阵与断言图（`core/sciark-core/src/synthesis.rs`）**：`synthesis.matrix` 按草稿章节/段落顺序输出断言行（关系、置信度、状态、锚点是否在范围内、`sourceStatus`）及关联证据对象（段落文本/哈希/摘录/来源/文献题录/引用键/页码/关联笔记）；`synthesis.graph` 生成确定性节点与边（claim/evidence/paper/note/conflict）；`synthesis.conflicts` 对同规范断言文本中同时出现支持与矛盾（排除已拒绝/已过期）给出中性方向冲突与需补材料清单。
- **确定性重算**：`synthesis.recompute` 对段落内算式、百分比、样本量、数值、`[P#]`、BibTeX 引用键进行本地规则核验，输出 match / mismatch / cannot_verify、输入值、来源证据与段落锚点；可按 `sectionKey`/`blockIndex` 过滤，结果可复制为报告。
- **研究地图（`core/sciark-core/src/researchmap.rs`）**：`researchmap.generate/save/list/get/delete/diff` 组合 `analysis.coverage`、证据卡、断言、材料/笔记/术语表计数生成主题/方法/人群/争议/缺口快照，保存时计算排除 `generatedAt` 与 `label` 的内容哈希；`researchmap.diff` 给出主题/方法/缺口/争议/计数的新增/删除/字段变化与中文摘要。
- **客户端**：Windows「04 综合」与 Android 综合页新增证据矩阵与冲突提示、可展开断言图摘要、确定性重算、研究地图生成/预览/保存/查看/删除/两份快照对比；`ResearchIntent` 本地关键词路由增加「重算」「研究地图」「地图」「冲突」「矛盾」等任务入口与建议芯片。

## 成稿、长文安全与双语写作（0.27.0 / Phase 4）

- **迁移 007**：`007_writing_guard` 新增 `editor_applications`（建议应用记录，支持撤回与冲突检测）与 `bilingual_paragraphs`（段落译文，按 `(draftId, sectionKey, blockIndex, lang)` 唯一）。
- **Diff 与部分采纳（`editor.rs`）**：`editor.previewDiff` 提供确定性 token diff、字符统计与保真校验摘要；`editor.applyPartial` 仅应用所选非 equal hunk，合并段落重新经保真守卫校验，事务化更新草稿/建议/溯源/事件与修订；`editor.revert` 校验段落哈希与修订号后恢复原文、追加恢复修订并保留建议记录；完整 `editor.decide` 也写入应用记录。
- **写作诊断扩展**：`editor.diagnostics` 在原有四类之外追加 `template_tone`、`repeated_sentence`、`repeated_phrase`、`long_paragraph`，仅提示不自动改写。
- **长文审计**：`longform.audit` 汇总每章实际字数/目标百分比、证据/引用/图表预算与实际值、章节未完成/字数偏离/预算不足警告、全局 `completeBlocked`（未生成蓝图或存在未完成章节则不可视为完稿）与摘要。
- **双语（`bilingual.rs`）**：`bilingual.save/list/delete` 保存与列出译文；`bilingual.compare` 比较当前草稿原文与译文，标出缺失译文、源段落已修改、数字/引用/链接差异、否定/可能性/报道/限定语气变化与术语未用约定译法，状态仅 `missing/aligned/needs_review`，只提示待人工复核。
- **参考文献线索（`reference.rs`）**：`reference.check` 复用 `literature.search` 查询 Crossref 与 arXiv 公开题录，按归一化 DOI / 标题匹配分类候选并给出 `boundary` 提示；可选把结果保存为本地发现报告；需用户显式触发，不自动写入参考文献。
- **客户端**：Windows「05 成稿」与 Android 成稿页新增写作诊断、建议差异预览/部分采纳/撤回、长文蓝图审计（章节状态、摘要检查点、预算/警告）、双语段落对照与译文编辑、参考文献线索联网核查（先确认，只显示线索与边界）；`ResearchIntent` 增加写作诊断/长文/双语关键词。

## 复核、出版准备与审计（0.28.0 / Phase 5）

- **迁移 008**：`008_review_reports` 新增 `review_reports`（导出报告快照，按项目/时间倒序）与 `figure_provenance`（按 `(projectId, draftId, figureKey)` 唯一的图表溯源）。
- **统计一致性（`review.rs` / `statcheck.rs`）**：`review.run` 保留原检查并追加算式/百分比不匹配、GRIM（百分比 vs 整数样本量，仅 N≤1000）、GRIMMER（均值/标准差/样本量，整数型近似）、p 值越界与分组样本量求和检查，全部中性表述；结果附加 `ruleVersion` 与可复现的 `inputHash`；`statcheck.run` 输出 compatible/incompatible/cannot_verify 独立条目与过滤。
- **复核报告与完整性（`review.rs` / `audit.rs`）**：`review.report` 生成 JSON（`sciark-report@1`）/自包含无脚本 HTML/Markdown，`contentHash` 排除生成时间使相同输入稳定；`save:true` 存入 `review_reports` 并可列出、读取、删除；`integrity.report` 汇总证据/断言/建议/复核发现/来源缺口/PDF 预检的 warning 与 verified_finding 七段清单，警告为零时 status=verified。
- **图表溯源与配色（`figure.rs`）**：`figure.colorCheck` 用 WCAG 相对亮度计算对比度（AA≥4.5、AA_large≥3.0、fail）与两两近似可区分性；`figure.save/list/get/delete` 管理图表/表格/图表引用来源、证据/材料/参数/配色并返回对比度摘要。
- **PDF 预检（`papers.preflight`）**：本地读取附件副本，检查可解析性、页数、A4/Letter±5pt 页面尺寸、字体嵌入、外部链接注解、标题/作者元数据与加密标记，返回 pass/warn/fail 清单和固定边界声明。
- **客户端**：Windows「06 复核」与 Android 复核页新增导出 JSON/HTML/Markdown 报告并保存、历史报告查看/删除、统计一致性重算、完整性报告、图表配色近似检查与图表溯源保存/列表/删除、本地 PDF 预检；`ResearchIntent` 增加「预检」「统计一致性」等路由。

## 可选模型连接：BYOK 与本地 CLI（0.30.0）

- **核心配置（`model_profiles.rs`）**：传输扩展为 `openai | byok | local-cli | local-onnx`；chat 允许 openai/byok/local-cli，embedding/rerank 允许 openai/byok/local-onnx，layout 固定 local-onnx；`local-cli` 必填 `cliAgent`（claude|codex）、禁止 `baseUrl` 与 `dimensions`、`model` 可为空；非 local-cli 不得带 `cliAgent`；密钥仍被 `deny_unknown_fields` 拒绝。无数据库迁移。
- **Windows 传输**：`ModelGateway` 对 `byok` 复用 OpenAI 兼容 HTTP（Key 仍由 `ModelKeyVault` 按 profileId+origin 用 DPAPI 保存）；对 `local-cli` 走 `LocalCliRunner`：探测本机 `claude`/`codex`（安装、登录状态、版本，不输出账户信息），在全新临时目录以非交互模式运行（Claude Code：`-p --output-format json --tools "" --safe-mode --no-session-persistence`；Codex：`exec --skip-git-repo-check --sandbox read-only --ephemeral --json -o <file> -`），提示词只经 stdin，解析 JSON/JSONL 或末条消息文件得到内容与 token 用量，带超时、取消与输出上限，绝不传 `--dangerously-skip-permissions`/`danger-full-access`；流式接口对 CLI 一次性输出。`ConfirmEgressAsync` 按传输显示目标主机/Agent CLI 与计费说明。
- **Windows 界面**：模型与隐私对话框支持传输选择（TokenDance 网关 / BYOK / 本地 CLI / 本地 ONNX），BYOK 有接口地址、模型预设（OpenAI/DeepSeek/自定义）、API Key 输入与「保存并测试连接」；本地 CLI 有 Claude Code / Codex 选择、本机安装与登录状态、可选模型覆盖与「测试本地 CLI 连接」；配置列表与 Copilot 选择按传输区分就绪条件（TokenDance/BYOK 需密钥，本地 CLI 需登录）。
- **Android**：仅 `openai` 与 `byok` 可在设备上调用 Copilot；`local-cli` 配置可同步/编辑并标注「仅 Windows 运行」，不进行网络或进程调用。BYOK 复用 `AiClient` 与 Android Keystore 绑定密钥，新增接口地址/模型/预设/API Key 输入、「保存 API Key」与「测试连接」，OAuth 仍仅限 TokenDance 网关。
- **模型列表拉取（0.30.1）**：TokenDance 网关与 BYOK 的模型 ID 输入框旁提供「拉取模型列表」/「拉取模型列表」按钮，客户端以已保存或当前输入的 API Key 请求 OpenAI 兼容 `GET {baseUrl}/models`（同一 HTTPS/回环策略、拒绝重定向、1 MiB 响应上限、20 秒超时、不发送提示词或证据、不附带 BYOK 的 TokenDance 归因头）；解析 `data[].id` 并容忍 `models[]` 与顶层数组，去重、截断至 500 个，由用户点选填入模型 ID，不静默覆盖手填值。`local-cli`（模型覆盖由 Agent 决定）与 `local-onnx`（固定本地包）不显示该按钮；Windows `ModelGateway.ListModelsAsync` 与 Android `AiClient.listModels` 实现相同语义，Pull 失败时如实显示原因（未保存密钥、401/403、超时、空列表等）。

## Meridian 2.0 与 Phase 7（0.31.0）

- **UI / 信息架构**：Windows 与 Android 六站统一引入分段子标签条、跨站伴随引导条（Coach Bar）与 4 页交互式概念速览；Windows 启动页将最近课题置顶并折叠更新配置，研究工作台新增左栏实时计数徽标与 `Ctrl+K` 全局命令面板。
- **核心模块**：新增 `core/sciark-core/src/memory.rs`（迁移 `009_memory`，L1/L2/L3 可审阅记忆与图谱/导出）、`core/sciark-core/src/skills.rs`（7 个内置只读 Markdown 技能与用户技能 CRUD/白名单校验），`ai.rs` 新增 `ai.context.estimate`、`copilot.clarify` 与 `memory.summarize`。
