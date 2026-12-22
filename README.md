# 智研方舟 SciArk 0.22

**从问题到成稿，让每一步都能回到原文的一句证据。**

SciArk 已重构为 **Windows 完整研究台 + Android 伴侣**，共享 Rust 核心与同一个本地 SQLite 课题库。Linux/GTK 客户端及其打包链已从项目中移除；核心版本、Windows 与 Android 统一为 **0.22.0**。

## 产品工作流

不再用里程碑编号组织界面，而是五个用户目标：

| 空间 | Windows | Android 伴侣 |
| --- | --- | --- |
| **案头** | 编辑研究问题、摘要与阶段；查看文献/证据/断言/修订读数与下一步 | 编辑课题信息、查看进度，进入各工作流 |
| **发现** | 聚合 9 个免费来源与校园数据库检索、AI 智能检索、收入课题、项目文献库 | 复用文献雷达、校园来源、AI 智能检索、PDF/RIS 导入 |
| **研读** | 检索课题摘要与全文，整段摘为证据，编辑笔记，失效复核，删除 | 段落检索、证据卡增删改、重验 |
| **综合** | 证据矩阵、断言—证据连接确认/拒绝 | 断言连接查看与确认/拒绝 |
| **成稿** | 结构化章节编辑、CAS 修订、AI 建议收件箱（采纳/拒绝）、修订时间线恢复 | 结构化章节轻量编辑、自动保存、建议处理、修订查看/恢复 |
| **证据 Copilot** | 共享核心任务契约 + 流式证据问答、引用校验、停止生成保留部分文本；段落审阅改写建议；发送前逐次确认目标与范围；每日 Token 预算与用量记账 | 共享核心任务契约 + 流式证据问答、引用校验、停止生成保留部分文本；发送范围确认；重活交 Windows |

开发入口收进「模型与隐私」与「工具与活动」。旧版里程碑页、局域网协作、更新检查、外部 Git 面板不再进入新工作流；旧数据与 v1 RPC 在核心中保留为兼容层。

## 核心变化（0.22.0）

- **不再丢编辑**：`document.get/apply/patchSection/history/restore` 使用 `baseRevision` 乐观锁与单一修订时间线；恢复只追加新修订。自动保存采用单节补丁，冲突时保留输入并提示重新载入。
- **增量迁移与备份**：集中迁移账本 `_sciark_migrations`；旧库第一次升级前用 `VACUUM INTO` 自动备份到 `<数据目录>/backups/`；迁移在 `BEGIN IMMEDIATE` 中执行。
- **证据闭环**：确定性的摘要/全文切段、精确引文字面校验与哈希、来源变化自动标为 `stale`、断言必须锚定到真实段落文本，改动后过期。
- **混合检索**：核心内 BM25（CJK 二元组 + Unicode 词）与 int8 量化向量余弦，经 RRF 融合；嵌入由客户端计算或调用兼容 `/embeddings` 端点，核心不调用模型。
- **规则修复**：分析规则处理否定与安全性陈述，证据等级保守封顶；文献去重时 DOI 冲突永不合并，标题回退需要作者+年份一致；建议去重与采纳在同事务中校验 `baseHash`。
- **长文安全**：重规划按 `sectionKey` 保留章节 id/状态/预算/摘要归属；排序以显式 `order` 为准；未生成蓝图不再显示完成。
- **模型与隐私**：新增 `models.profiles.*` 非密钥配置（chat / embedding / rerank / layout）。Windows 客户端有独立 `ModelGateway`（不走重定向、响应硬上限、超时/取消、HTTPS 除回环）、`ModelKeyVault`（DPAPI 且按「配置 + 主机 origin」绑定）。云端/本机服务发送前显示主机、模型、段落数与字符数并确认。
- **共享 AI 任务契约**：核心新增 `ai.tasks.list`、`ai.tasks.prepare`、`ai.verify`。`copilot.answer` 与 `review.paragraph` 两个版本化任务由核心校验输入、限制证据长度并编译同一套提示词与 JSON 输出契约；`ai.verify` 确定性校验回答引用编号，以及改写是否保持引文/数字/URL/否定与限定词类集合。`editor.createSuggestion(source=ai)` 与 `editor.decide` 对 AI 建议强制执行同一保真守卫；采纳建议追加 `accept` 修订。
- **流式 Copilot 与停止**：Windows `ModelGateway.ChatStreamAsync` 解析 SSE（`stream:true`、`[DONE]`、字节上限、取消/超时、不跟随重定向）；Copilot 回答逐段流式显示，提供「停止生成」并保留已显示部分且不声称已完成引用校验；完整回答经 `ai.verify` 通过后才标注引用校验结果。
- **AI 用量账本与每日 Token 预算**：核心新增 `ai.usage.record` / `ai.usage.summary` / `ai.budget.get` / `ai.budget.set`（迁移 `002_ai_usage`），只记录任务/模型/提示与补全 tokens/耗时/结果的非密钥元数据；预算存于 `settings.json → aiBudget.dailyTokenLimit`（0 = 不限制）。Windows 在每次发送前检查预算、完成后记账（流式请求 `stream_options.include_usage`，读取末帧 usage）；「模型与隐私」可编辑每日预算，状态行显示今日用量；达到上限时阻止发送且不调用模型。
- **本地 ONNX 嵌入模型包**：Windows 新增 `LocalModelPacks`（NativeCore，ONNX Runtime 1.32 + Microsoft.ML.Tokenizers 3.0）：`multilingual-e5-small` int8 量化模型（MIT，384 维，mean pooling + L2 归一化）。「模型与隐私」可一键下载并校验模型包：固定 Hugging Face 修订 `614241f622f53c4eeff9890bdc4f31cfecc418b3`，5 个文件逐一锁定大小与 SHA-256（合计 135,430,817 字节），先写 `.part`、流式哈希校验通过后才改名为正式文件，并写 `pack-manifest.json`；支持「校验完整性」（重新哈希）与删除。新增嵌入配置选「本地 ONNX 模型包」、模型 id `multilingual-e5-small-qint8` 即可在本机完成查询/段落嵌入并写入 `passage_vectors`，无需 API Key 或网络上传；损坏/被篡改的模型包会被校验拒绝且不参与推理。
- **跨客户端换行统一**：段落切分识别 LF/CRLF/CR 空行；`document.*` 写入与 Windows 编辑器保存统一规范化为 LF，修复 WinUI TextBox 的 CR 换行导致 AI 建议 `originalText` 不匹配及保存后 dirty 状态不清除的回归。
- **聚合文献检索与 AI 智能检索**：核心 `literature.sources` / `literature.search` 默认并行查询 9 个免费来源（Crossref、Europe PMC、arXiv、PubMed、OpenAlex、DOAJ、Semantic Scholar、Google Scholar、Google Research），逐源报告 `ok/empty/error`、来源交错与 DOI/题名去重；新增 `literature.expand` / `literature.rank` AI 任务契约。Windows / Android 发现站支持勾选免费来源与 30 个校园数据库、在隔离校园窗口登录并自动检索（19 个 `{q}` 模板直入结果页，14 个入口页通过共享页面桥 `autoSearch` 填写站点检索框；登录墙/验证码会暂停，不绕过），并以模型扩写中英文检索式、对最多 30 篇候选排序并生成中文分析；无模型时回退本地关键词排序。
- **规则分析样本量修复**：`analysis.run` 能识别「180 shift workers」「120 older adults」等带修饰词的角色名词前样本量，且不把年份等邻近数字误判为样本量。

## 当前验证

- Core：`cargo fmt --all -- --check`、`cargo clippy --offline --all-targets -- -D warnings`、`cargo test --workspace --offline` 全通过；当前源码 **518 passed / 0 failed**（33 个测试二进制，另有 2 个空测试二进制）。
- Windows：`dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` 0 警告 0 错误；NativeCore Probe **342/342**（含 `SCIARK_PROBE_LIBRARY=1 SCIARK_PROBE_DEMO=1`）；`ModelGateway` 流式/取消/HTTPS 策略测试 harness 6/6 通过；新 ResearchDeskPage 在真实窗口验证了：新建课题、发现检索并收入、片段检索摘证据、嵌入向量索引与混合检索、发送确认、流式带引用回答与引用校验、停止生成保留部分文本、段落审阅（核心 `ai.tasks.prepare`/`ai.verify`）生成建议与断言连接、采纳后生成 `accept` 修订且不再误报保存冲突。
- Android：`gradlew.bat --no-daemon clean testDebugUnitTest assembleRelease` 成功；**49 个测试套件 / 453 个 JVM 测试 / 0 失败 / 0 错误 / 0 跳过**；未签名 release APK 40,806,925 字节，SHA-256 `df08dae1d90e2be2807c564dbce2b57085e28f2c724fa5ed9db7670dca8a721c`。
- 发布打包：Windows 自包含 zip **99,867,385 字节**（515 条目，含 `SciArk.WinUI.pri`、最新 `sciark_core.dll` 与 onnxruntime 原生库，窗口启动冒烟标题「SciArk 科研方舟」），Android 未签名 release APK **40,806,925 字节**；`node scripts/release-manifest.mjs --check` 通过（`release/manifest.json` 2117 字节）。

## 仓库结构

```text
core/                 Rust workspace：sciark-core、sciark-cli、sciark-jni
protocol/             native-core-v1 契约（含 0.22 追加章节）
platforms/windows/    WinUI 3 + Windows App SDK（新入口 ResearchDeskPage）
platforms/android/    Kotlin + Jetpack Compose 伴侣（新入口 ui/companion）
platforms/shared/     共享校园页面桥接
resources/campus/     编译期内嵌高校目录
scripts/              Windows + Android 打包/清单、回环 mock 模型服务
docs/                 架构、隐私、0.22 重构说明、数据源
```

## 构建与测试

### Core

无本机 Rust 工具链时，在已打开的 Fedora WSL 终端中运行以下命令。让 Fedora shell 直接执行检查，避免依赖其他 Windows 进程创建 WSL 登录会话：

```bash
cd /mnt/c/Users/wenyu/Documents/Dev/SciArk
bash scripts/run-core-checks-fedora.sh
```

脚本默认把 Cargo 构建缓存放在 Fedora 家目录下的 `~/.cache/sciark-target`，也可以通过 `CARGO_TARGET_DIR` 覆盖。脚本依次运行格式检查、离线工作区测试与 Clippy。交叉编译 Windows DLL 时，在 `core/` 目录运行：

```bash
CARGO_TARGET_DIR="$HOME/.cache/sciark-target" cargo build --release -p sciark-core --target x86_64-pc-windows-gnu
```

构建后把 `sciark_core.dll` 放到 `platforms/windows/SciArk.WinUI/`。

### Windows

```powershell
dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64
$env:DOTNET_ROLL_FORWARD='Major'; $env:SCIARK_DATA_DIR="$PWD\.research\probe-scratch"
$env:SCIARK_PROBE_LIBRARY='1'; $env:SCIARK_PROBE_DEMO='1'
dotnet run --project platforms\windows\SciArk.NativeCore.Probe -c Debug
```

### Android

需要 JDK 21 与 Android SDK 35（本机可设在 `C:\Android\tools\jdk21` 与 `C:\Android\sdk`）：

```powershell
$env:JAVA_HOME='C:\Android\tools\jdk21'; $env:ANDROID_HOME='C:\Android\sdk'
cd platforms\android
.\gradlew.bat --no-daemon testDebugUnitTest assembleDebug
```

APK：`platforms\android\app\build\outputs\apk\debug\app-debug.apk`。

### 打包

`scripts/package-native.ps1` 只接受 `windows | android | all`；版本唯一来源为 `core/Cargo.toml` 的 `[workspace.package]`，并核对 WinUI 与 Android 版本。Linux 分支、WSL 构建和 `linux-x64.tar.gz` 已删除；`scripts/release-manifest.mjs` 只生成 Windows zip 与 Android APK 的清单。

## 本地模型与质量门

- **LLM**：经客户端 `ModelGateway`（Windows）或 `AiClient`（Android）使用任意 OpenAI 兼容端点（云端或本机 Ollama / LM Studio）；密钥只在客户端 DPAPI/Keystore 中并绑定配置与主机。两端 Copilot 问答均走核心 `ai.tasks.prepare` 共享任务契约、SSE 流式输出、`停止生成` 保留未校验部分，并在完成后调用 `ai.verify` 校验 `[P#]` 引用。两端均已接入 `ai.usage` Token 预算/记账：发送前检查每日预算，完成后记账（成功/失败/取消），并展示今日用量。
- **嵌入 / 向量**：核心支持向量存储、int8 量化、余弦和 RRF 混合检索；Windows 已接通 OpenAI 兼容 `/embeddings` 与本地 ONNX `multilingual-e5-small` 模型包两种嵌入来源的懒索引与查询向量；Android 保留词法与接口，不执行本地推理。
- **本地 ONNX 模型包**：`multilingual-e5-small` 嵌入模型（MIT，int8，384 维）已接入并在「模型与隐私」按需下载、逐文件 SHA-256 校验、完整性复验与删除；模型文件约 129 MiB，不随仓库或 0.22 安装包分发。`bge-reranker-v2-m3` 本地重排、PP-DocLayout-S CNN 版面与 RNN「研究节奏」实验尚未进入主流程。
- 本地回环 mock 用于端到端 UI 测试：`node scripts/mock-model-server.mjs 8788`，端点为 `http://127.0.0.1:8788/v1`。

## 边界

- 版本 0.22.0，contract 1；新增方法为追加，旧 v1 方法仍兼容。`lan.*`、`vcs.*`、update 检查不再作为产品入口。
- 核心仍是唯一 SQLite 写入者；新流程不把密钥放进核心/数据库/日志。
- 模型只给建议，不直接改稿；引用须字面存在。AI 输出不保证学术正确。
- 完整迁移/兼容/隐私细节见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)、[docs/PRIVACY.md](docs/PRIVACY.md)、[docs/REFACTOR-0.22.md](docs/REFACTOR-0.22.md) 与 [protocol/native-core-v1.md](protocol/native-core-v1.md)。
