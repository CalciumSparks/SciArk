# 0.22 重构记录

## 已完成

- **AI 用量账本校验加固**：`ai.usage.record` 现在拒绝负的 `totalTokens`，并保证显式总量不会低于 `promptTokens + completionTokens`，避免预算统计被低报；新增回归覆盖。
- **分析迁移兼容**：分析读取论文主题时同时支持 `tags_json` 与旧版 `tags` 列，在新列为空时回退到旧列，避免旧库分析结果丢失主题标签；新增回归覆盖。
- **Fedora 验证入口**：新增 `scripts/run-core-checks-fedora.sh`，在已打开的 Fedora WSL shell 内执行 `fmt`、离线工作区测试和 `clippy`。Windows Terminal 中 Fedora 正常时，不再要求 API 进程通过 `wsl.exe` 创建新的登录会话。

- **删除 Linux/GTK**：客户端目录、截图、依赖、打包参数/WSL 分支、tar.gz 清单项与相关构建命令；版本统一 0.22.0（核心/Windows/Android）。
- **核心新增**：迁移账本 + 自动备份 + 并发安全；`document.*` CAS + 追加式修订；段落/向量混合检索 + RRF；证据卡 + 断言连接账本；`projects.update`；`models.profiles.*` 与 HTTPS-except-loopback 策略；`conflict` 错误码。
- **核心修复**：`editor.decide` 单事务与幂等守卫；建议去重校验 baseHash；长文非破坏合并/事务/排序/恢复目标；分析规则否定感知与保守证据封顶；文献 DOI 冲突不合并；采纳建议追加修订记录。
- **AI 任务契约（续）**：新增 `ai.tasks.list` / `ai.tasks.prepare` / `ai.verify`，核心持有 `copilot.answer` 与 `review.paragraph` 的版本化提示词、有界证据预算与输出契约；`ai.verify` 校验回答引用编号、审阅改写的引文/数字/URL/否定与限定类别；`editor.createSuggestion(source=ai)` 和 `editor.decide` 强制执行保真守卫。新增 7 项 `ai_tasks_v2` 回归测试。
- **流式 Copilot（续）**：`ModelGateway.ChatStreamAsync` 支持 SSE、字节/字符上限、超时与调用方取消；Windows Copilot 回答流式显示、停止生成保留部分文本且不声称已校验，完成后经 `ai.verify` 才显示引用校验结果；mock 模型服务支持 `stream:true` 与可配置 chunk 延迟。流式/取消/HTTPS 策略由 6/6 harness 及真实窗口「生成中 → 停止 → 已停止保留 24 字符」验证。
- **AI 用量账本与每日预算（续）**：核心新增 `ai_usage` 增量迁移与 `ai.usage.record/summary`、`ai.budget.get/set`，3 项集成测试覆盖记账校验、按任务/模型汇总、项目隔离、预算持久化/保留其他设置键、达到上限与清零；Windows 模型设置对话框加入每日预算编辑，Copilot 发送前拦截超预算请求，完成后记账并在状态行显示今日用量（真实窗口：预算 100，首问回显 150 tokens usage → 状态「今日用量 150/100 tokens」，第二次提问被拦截且未发起模型调用；清零后恢复不限）。
- **Android AI 任务与流式（续）**：新增 `data/AiTasks.kt`（`ai.tasks.list/prepare/verify` 的 DTO 与契约）；`AiClient.chatStream` 实现 SSE、字节上限、取消；`CompanionViewModel.askCopilot/confirmCopilotSend/stopCopilot` 改为核心 `ai.tasks.prepare` 消息、流式逐 delta、停止保留部分文本并标注未完成引用校验、完成后 `ai.verify` 引用校验；`CopilotDialog` 展示生成/停止/校验状态。新增 `AiTasksContractsTest` 5 项、`CopilotVerificationRulesTest` 5 项、扩展 `AiClientTest` 6 项；总计 **41 套件 / 424 测试 / 0 失败**，debug APK 41,213,115 字节。Android 未接入 `ai.usage` 预算记账。
- **本地 ONNX 嵌入模型包（续）**：`SciArk.NativeCore` 引入 ONNX Runtime 1.32.0 与 Microsoft.ML.Tokenizers 3.0.0，新增 `LocalModelPacks.cs`：固定修订 `614241f622f5` 的 `multilingual-e5-small` int8 模型（MIT），5 文件大小/SHA-256 锁定（135,430,817 字节）；下载写入 `.part`、流式哈希、校验通过后改名并写 manifest；支持离线导入、重新哈希校验、篡改拒绝、删除；`ModelGateway.EmbedAsync` 对 `transport=local-onnx` 走本地推理（XLM-R tokenizer.json → 512 token 截断 → ONNX → mean pooling → L2 归一化，384 维）。Windows 模型对话框提供下载/校验/删除与状态显示；新建本地嵌入配置（`kind=embedding, transport=local-onnx, model=multilingual-e5-small-qint8`，无需 Base URL/密钥）后，研读检索自动懒索引并写入 `passage_vectors`（真实窗口验证：2 条向量 dim=384 blob=388 字节；状态引用校验通过）。harness 验证下载 22,986ms、复用缓存、4 句嵌入、相关段落排序高于无关诗句（0.9196 vs 0.8003）、错误维度/类型拒绝、篡改 config 后 VerifyPack 与推理均拒绝、重新导入修复、删除回到未安装。
- **Android AI 用量与预算（续）**：新增 `data/AiUsage.kt`（`ai.usage.record/summary`、`ai.budget.get/set` DTO、契约与 `AiUsageRules` 本地自然日→UTC `since` 转换/校验）；`DemoCore` 对相关 RPC 返回 unsupported；`AiClient.chatStream` 发送 `stream_options:{include_usage:true}` 并解析末帧 usage 到 `AiChatResult.usage`；`CompanionViewModel.confirmCopilotSend` 发送前按项目查询今日预算，`budget.exceeded` 时拦截并提示「今日 Token 预算已用完（已用 X / 上限 Y）」且不调用模型；成功/失败/取消（停止生成）均在不可取消作用域调用 `ai.usage.record`（taskId `copilot.answer`、version、`<profileId>:<model>` 截断 160、tokens/耗时/outcome），记账失败只添加可见备注不覆盖回答；`CopilotDialog` 显示今日用量，`CompanionModelsScreen` 增加 Token 预算区（当前限额、已用/剩余、输入校验 0..1e9、保存并刷新）。新增 14 项测试（`AiUsageContractsTest` 9、`CopilotUsageRulesTest` 4、`AiClientTest` +1）；最终 JUnit XML 独立复核 **43 suites / 423 tests / 0 failures / 0 errors / 0 skipped**（源码 `@Test` 计数 423；此前记录的 424 为读数误差，以本次 XML/源码双重核对为准）；debug APK **41,237,339 字节** SHA-256 `bfc48a029e046ea835190297dd908e74c7eacdffe671e9286f95fa2ee5ee6839`。
- **发布打包（续）**：`scripts/package-native.ps1` 修复 Windows 自包含发布会遗漏 `SciArk.WinUI.pri`（导致启动时 `Microsoft.UI.Xaml.dll` 崩溃 0xc000027b/80004005）的问题：publish 后若缺 PRI 则从同一 Release/Debug 输出补回；并恢复脚本 UTF-8 BOM。实测 `-Platform windows` 重新生成 `release/SciArk-0.22.0-win-x64.zip`（99,962,086 字节，SHA-256 `2fe09a6c…cb09dc`，514 条目，含 `SciArk.WinUI.pri`、`sciark_core.dll`、`onnxruntime.dll`），解出/暂存目录的 exe 启动后存活且主窗口标题为「SciArk 科研方舟」；`-Platform android -SkipBuild` 生成 `release/SciArk-0.22.0-android.apk`（debug 签名，41,237,339 字节）；`node scripts/release-manifest.mjs` 生成 `release/manifest.json`（2057 字节，sciark-release@1）与 `release/CHECKSUMS.txt` 并通过 `--check`。`release/version.json` 旧文件仍保持删除。
- **换行与 dirty 修复（续）**：核心段落切分容忍 LF/CRLF/CR 空行且 `document.*` 写入统一 LF；Windows 编辑器保存前规范化换行，dirty 比较与 TextChanged 判定在规范化空间进行。修复真实窗口发现的 WinUI CR 换行导致审阅 `originalText` 不匹配与保存后仍显示未保存/阻止采纳的问题；`accept` 修订正确写入时间线。
- **Windows UI**：新 ResearchDeskPage 五空间 + 证据 Copilot；新 Core 客户端契约、ModelGateway、ModelKeyVault；可编辑课题信息、发现/收入、检索/证据卡、证据矩阵/断言确认、成稿自动保存/冲突、建议收件箱、修订时间线；真实窗口跑通端到端流程（含回环 mock 模型）。
- **Android 伴侣**：`ui/companion` 五目的地、数据层/仓库新契约、证据/成稿/修订/模型设置/带引用问答；修复新建课题停留、自动保存丢失、恢复覆盖、跨课题串数据、无界导入、密钥跨主机重用、过期 AI 响应等问题；39 个套件 / 408 个 JVM 测试通过 + debug APK 构建成功。
- **文档/打包**：README、架构、隐私、协议追加 0.22 章节；打包脚本只允许 Windows/Android，版本源改为 core/Cargo.toml。

## 尚未交付 / 后续门禁

- 本地 ONNX 仅交付 `multilingual-e5-small` 嵌入模型包（按需下载）；本地重排 `bge-reranker-v2-m3`、PP-DocLayout-S CNN 版面检测尚未接入；Windows 语义检索已同时支持 OpenAI 兼容 `/embeddings` 与本地 ONNX 模型包。
- RNN「研究节奏」实验：尚未达到上表/文档所述门禁，不进入产品；不应为此伪造功能。
- 成本估算（货币）与跨任务运行账本完善（当前只统计 token，不估算货币成本）。
- 旧版 Windows 写作舱的 Tectonic 编译、PDF 注释面板、校园浏览器尚未全部嵌回新五空间，只保留旧页面在程序集中的兼容源码；新桌面页的主流程聚焦证据—成稿闭环。
- Windows 安装包重新打包签名、Android 真机/模拟器仪器化验收与发布签名。
