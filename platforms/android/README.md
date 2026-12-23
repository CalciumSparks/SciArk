# SciArk Android 0.30.0（伴侣客户端 · 案头 / 发现 / 研读 / 成稿 / 模型与设置）

SciArk 原生迁移的 Android 客户端：Kotlin + Jetpack Compose，通过 `native-core-v1` JSON 契约访问共享 Rust 内核。当前版本 **0.30.0 / versionCode 18**。

## 0.22.0 伴侣客户端

0.22 把 Android 从「Windows 全功能镜像 + 13 模块横向 chip 条」改为 **Windows 全流程 + Android 伴侣**。重负载（本地大模型、长文生成、Tectonic/LaTeX 编译、计算任务、版式 CNN）留在 Windows；Android 负责轻量的捕获、研读、证据审阅、带引用问答与短稿修订。

底部五个空间取代旧的 13 模块导航（旧屏幕文件保留用于兼容/次要入口，不再出现在主导航）：

- **案头**：通过 `projects.update` 编辑标题、领域、研究问题、摘要、研究阶段/类型；展示来自真实内核响应的文献、证据卡、断言关联、修订与段落索引指标，并给出下一步入口。
- **发现**：复用现有文献雷达与校园浏览流程——跨源检索、收入当前课题、文献库、SAF PDF/RIS 导入、PDF 预览/标注与校园浏览器入口都保留在这里（作为次要完整流程）。
- **研读**：`search.query` 在当前项目原文段落中检索；`index.status` / `index.sync` 显示与同步索引；`evidence.create/list/update/delete/revalidate` 管理证据卡（摘录、备注、标签、active/stale 状态，均来自内核真实响应）。
- **成稿**：结构化文稿编辑器（`document.get/apply/patchSection/history/restore`）。标题、章节集合或 LaTeX 元数据变化走 `document.apply`，普通正文/章节标题 900 ms 防抖后走 `document.patchSection`，每次携带 `baseRevision` 做 CAS；冲突（内核 `conflict`）时保留本地文本并显示「重新载入最新版本」，绝不覆盖。待保存内容在应用 ON_STOP、离开工作区、打开恢复前都会先写入；恢复前先把当前未保存修改保存成新修订，`document.restore` 只追加新修订。保留轻量章节新增、修订历史/恢复确认、`editor.listSuggestions/editor.decide` 的接受/拒绝（接受后经 `document.apply kind=accept` 追加修订），以及 `claims.list/claims.decide` 的接受/拒绝。
- **模型与设置**：`models.profiles.get/save/delete` 管理非机密模型配置（chat / embedding / rerank / layout，openai / local-onnx）。配置与模型选择不包含密钥。旧版 `ai.settings/ai.saveSettings` 的校园页面细化设置保留为可折叠的次要入口。

### Copilot（案头 / 研读 / 成稿 的问 Copilot 按钮）

1. 输入问题，先在当前项目上执行 `search.query`（top 8 候选）。
2. 没有命中时明确显示「未发现相关原文段落」，**不向任何外部服务发送**；没有启用的 chat 配置或该 profile+origin 未绑定密钥时也明确报错且不发送。
3. 有命中时弹出出站确认对话框：列出目标 Base URL + `/chat/completions`、profile/model/origin、问题与将发送的段落清单/字符数。提示词只包含用户问题与至多 5 条、单条 ≤1200 字符、合计 ≤5000 字符的命中段落，不发送文稿、未命中段落、文献库或项目档案；API Key 只作为请求头。
4. 确认后才由客户端直连用户配置的 OpenAI 兼容 chat 端点（`AiClient`，HTTPS 除外仅 loopback，响应体最多 1 MiB）。回答显示在对话框中并解析有效的 `[S#]` 引用；若无有效引用会提醒核对原文。每次请求绑定 generation/copilot token，关闭对话框或切项目后的迟到响应会被丢弃。

### 密钥与端点安全

- `EndpointPolicy` 统一要求 HTTPS，仅 `localhost` / `127.0.0.1` / `[::1]` 允许 http://；拒绝带用户名/密码、查询或片段的 Base URL。保存模型配置（`ModelProfileRules`）、旧版 AI 设置与 `AiClient` 发起请求前都会校验。
- 新模型的 API Key 使用 Android Keystore（AES/GCM）加密后按 **profile id + 规范化 origin** 分槽保存（`AiKeyStore.saveBinding/hasBinding/loadBinding/clearBinding`，存储键为 SHA-256(profile+origin)）。修改主机、端口或 profile 后旧密钥不会复用；旧版 AI 设置同样以 `legacy-ai @ origin` 绑定。密钥不进入 UI 状态之外的内核、配置 JSON 或日志。
- `AiClient` 对成功/错误响应体做硬上限（默认 1 MiB）读取；明文远端 http 在联网前拒绝。旧版 AI 设置的服务商下拉使用 `AiSettingsRules.applyProviderSelection`，切换服务商时同步替换该服务商的 Base URL 与模型默认值。
- 默认服务商为 TokenDance。选择 TokenDance 网关后可使用授权码 + S256 PKCE 连接账户（授权 URL 携带 `app_url` 与 `key_name=SciArk`），授权码由用户从浏览器复制回应用。TokenDance 请求带 `X-App-URL: https://tokendance.space/apps/01MAC794BJGKR14V8MA8T9HXM2` 归因头，并根据 `TokenDance-Recovery-Action` 显示余额、密钥或周期额度恢复提示。

### 数据层与状态修复

- 新增 DTO 与参数构造：`data/WorkspaceContracts.kt`、`CoreContract`（projects.update、document.*、revisions.*、index.*、search.query、evidence.*、claims.*、models.profiles.*、editor.decide）与 `ProjectRepository` 对应方法。DemoCore 对未实现的新能力诚实返回 `unsupported`（`projects.update` 与内存项目更新除外），不伪造文稿/证据/检索结果。
- 新建项目成功后关闭新建表单（`newProjectOpen = false`）；切换/创建项目统一走 `enterProjectState + bumpProjectGenerations` 重置所有项目级状态并推进加载令牌；文献搜索/导入、校园 AI 细化等迟到响应通过 generation/token 丢弃；AI 细化还校验项目、浏览器 source 与 pageUrl。
- 项目 JSON 导入限 512 KiB（`ProjectFileImport` 在 IO 线程有界读取和解析），启动页文件选择器不在主线程 `readBytes`；旧写作舱的离开/恢复也改为先保存未保存文本（`backToLaunch` 等自动保存成功后才离开，`restoreVersion` 先写入当前离线编辑再创建恢复前快照）。
- 构建/测试：`platforms/android> .\gradlew.bat --no-daemon testDebugUnitTest assembleDebug`（JDK 21，Android SDK Platform 35 / Build-Tools 35.0.0）。新增测试覆盖 DTO/仓库 RPC、文稿 CAS 规则、Copilot 边界与引用、profile+origin 密钥绑定、端点策略、响应上限与项目文件导入。

- **M1**：原生启动页（最近项目、打开项目文件、新建研究项目）与工作区壳。
- **M2**：JNI 接入真实共享内核，并在工作区加入「文献雷达」：读取数据源目录、跨源检索、
  展示逐源报告、选择条目并收入当前课题。
- **M2.1**：收入后通过 `papers.list` 从共享内核读回课题文献库，显示总篇数与已存题录
  （标题 / 年份 / 出版物 / 来源）；空库与读取失败都有明确状态。
- **M2.2**：文献库支持 SAF 选择 PDF、复制到应用缓存后调用 `papers.importPdf` 写入内核
  attachments，列表显示真实 PDF 徽标与大小；`papers.pdf` 返回成功后用 Android
  `PdfRenderer` 渲染真实第 1 页并支持前后翻页。没有内核能力、没有文件或渲染失败时如实报错，
  不生成占位 PDF。
- **M2.3a**：文献雷达的「已收入文献」卡片新增 `＋ 导入 RIS`：通过 SAF `OpenDocument`
  （`application/x-research-info-systems` / `text/plain` / `*/*` 兜底）读取 ≤10 MiB RIS 文本，
  交内核 `papers.importRis {projectId, ris, source:'campus', tags:['Campus']}` 解析去重；
  成功、全部重复、部分重复与错误都有中文状态，成功后刷新 `papers.list(force)`。
- **M2.3（基础版，其「打开」路径已被 M2.4/M2.5 取代）**：文献雷达新增「校园认证源 · 33 个」
  折叠区与「查看校园源」对话框，列出知网、万方、Google Scholar 与 30 个订阅库。
- **M2.4**：校园认证区支持按校名 / 根域 / VPN 主机检索学校（`campus.searchSchools`，350 ms 防抖，
  显示根域、WebVPN 主机、访问方式与入口数），「使用该校」调用 `campus.applySchool` 把学校选择与
  派生模板写入内核设置；当前学校卡片显示 VPN 类型、主机与「已派生 N 个数据库模板 · M 个入口」，
  并提供两步确认的「清除」。「查看校园源」对话框用所选学校的 `templates` 把 `campus-db-N`
  解析为真实 WebVPN 地址（无模板时退回目录地址），点「打开」进入应用内浏览器。
- **M2.5**：新增「M2.5 校园浏览器」：Compose + `AndroidView` WebView，启用 JS 与 DOM Storage，
  经 `CookieManager` 接受 Cookie 并在页面结束 / 退出时 `flush()`（登录态持久化在应用内浏览器），
  带地址栏、后退 / 重载 / 入口页 / 前往。页面内「提取文献」注入 `assets/campus-page.js` 后调用
  `sciarkCampus.extract(50)`，把题录映射为 `papers.import` 记录并显示中文篇数 / 告警；
  「分析页面结构」调用 `probe()`，交内核 `campus.proposePageSchema` 生成十条选择器与置信度，
  可 `campus.savePageSchema` 保存、`campus.pageSchemas` 列出、`campus.deletePageSchema` 删除。
  提取只读取页面公开内容，不读取账号、Cookie 或密码，也不自动提交表单。
- **M3（基础版）**：新增「06 写作舱」，通过 `drafts.list/get/save` 读写共享内核中的
  LaTeX 草稿：草稿列表与新建、章节页签、章节正文编辑、LaTeX 源码编辑、保存、
  字数统计与未保存/已保存状态。
- **M3.1**：写作舱读取 `latex.status`，新增「桌面端排版」能力卡片；Android 内核固定报告
  `available=false`（`typesetting is desktop-only in M3.1`），因此界面只展示桌面端专属的
  禁用状态，不编译、不渲染、不伪造 PDF。源码编辑与保存保持可用，界面继续标注
  「LaTeX 源码模式，排版预览 M3.1」。
- **M3.2**：写作增强：`drafts.templates` 模板新建、2 秒防抖自动保存（保存中/已保存/未保存
  状态）、`drafts.versions/snapshot/restore` 历史快照与恢复（恢复前自动快照）、
  `papers.list + papers.bibtex` 文献引用在 LaTeX 光标处插入 `\cite{...}` 并合并
  `thebibliography`。排版状态仍为桌面端专属禁用态。
- **M4.1**：设置屏新增可编辑的「AI」区块，通过真实内核 `ai.settings` / `ai.saveSettings`
  读取与保存非敏感配置（provider / baseUrl / model / temperature / maxTokens / enabled）；
  API Key 只在本机 Android Keystore（AES/GCM）加密后落入应用私有 SharedPreferences，
  不写入内核、设置文件或日志。新增 OpenAI 兼容「连接测试」（`{baseUrl}/chat/completions`，
  Bearer + JSON，60 秒超时，401/403/404/429/5xx/超时/网络异常中文映射），
  以及校园「分析页面结构」面板的「用 AI 细化」：只发送标题、地址、表单与候选容器选择器
  （≤2500 字符，不含正文），只采用探针中出现过的选择器，失败保留启发式规则。
- **M4.3**：新增「协作」模块，只做局域网发现、加入与只读摘要。UDP 47899 每 3 秒广播
  `sciark-lan@1` 公告（≤1200 B，只含设备名/可选账号标签/项目数，不含标题与正文），15 秒
  未见即移除，忽略本机 deviceId；前台在协作模块内运行，离开模块或应用进入后台即停止。
  凭 8 位加入码 `POST /sciark-lan/v1/pair`，成功后调用内核 `lan.importGrant`，32 字节配对
  密钥只写入 Android Keystore（每授权别名 `lan-grant-<grantId>`，AES/GCM），加入码与密钥
  都不进 SharedPreferences 明文、内核或日志。已配对项目通过
  `GET /sciark-lan/v1/summary?projectId=` 读取标题、文献/草稿/批注/任务计数与最近草稿，
  请求带 `X-SciArk-Grant` / `X-SciArk-Timestamp` / `X-SciArk-Signature`
  （HMAC-SHA256，`grantId\ntimestamp\nGET\n<path>`，±300 秒；先按含 `?projectId=`
  的请求目标签名，收到 401 再按纯 `/sciark-lan/v1/summary` 重试，兼容两种桌面端宿主）。
  身份与账号标签走真实内核 `lan.identity` / `lan.saveIdentity` / `lan.saveAccount` /
  `lan.clearAccount`，授权列表与审计走 `lan.grants` / `lan.revokeGrant` / `lan.audit`。
  托管项目、生成加入码与转让所有权在界面上明确标注为桌面端专属；Android 不托管、不写入、
  不同步文件或批注。

应用优先加载随 APK 打包的 `libsciark_jni.so` 调用共享内核；原生库缺失或加载失败时自动回退到纯
Kotlin 的 `DemoCore`，界面顶部明确标注「预览内核 DemoCore · 项目仅存于内存」。DemoCore 只实现
M1 的项目/设置方法与 `core.version`；`literature.*`、`papers.import`、`papers.list`、
`papers.importPdf`、`papers.importRis`、`papers.pdf`、
`drafts.list/get/save/templates/versions/snapshot/restore`、
`papers.bibtex` 与 `latex.status/compile` 会返回明确的 `unsupported` 错误，
**不会伪造检索结果、文献库、PDF、草稿、模板、历史版本、引用或排版能力**。

## 目录

```
platforms/android/
├── settings.gradle.kts / build.gradle.kts / gradle.properties
├── gradle/wrapper/                     Gradle Wrapper 8.10.2
├── app/build.gradle.kts
├── app/src/main/
│   ├── AndroidManifest.xml             # INTERNET（内核检索 + 用户触发的 AI 请求）
│   ├── assets/campus-page.js           # M2.5 页面桥（与 platforms/shared 同源、逐字节一致）
│   ├── cpp/sciark_env.c                # 把 SCIARK_DATA_DIR 指向应用私有目录
│   ├── jniLibs/arm64-v8a/              # libsciark_jni.so + libsciark_env.so
│   ├── jniLibs/x86_64/                 # 同上
│   ├── java/com/sciark/core/           # NativeCore（JNI 入口，包名固定 com.sciark.core）
│   ├── java/com/sciark/android/
│   │   ├── MainActivity.kt
│   │   ├── data/                       # 契约、仓库、DemoCore、草稿/排版/PDF 状态模型、内核选择、
│   │   │                               # 校园契约 CampusContracts.kt（M2.4/M2.5 模型 + 页面桥解析）
│   │   └── ui/                         # 启动页、新建、工作区、文献雷达、校园浏览器、写作舱、PDF 预览、组件、主题
│   └── res/                            # 主题、颜色、图标
├── app/src/test/java/com/sciark/android/data/
│   ├── CoreContractTest.kt             # JSON 信封 / M2–M3.2 契约解析与编码
│   ├── CampusContractsTest.kt          # M2.4 学校/模板解析、M2.5 页面桥与选择器映射（14 个）
│   ├── DemoRepositoryTest.kt           # DemoCore、仓库往返、unsupported 语义
│   ├── PdfSupportTest.kt               # PDF 命名/大小/文件头与预览状态机
│   ├── TypesettingTest.kt              # latex.status 状态模型与禁用语义
│   ├── WritingDraftsTest.kt            # 草稿本地模型：字数、脏标记、保存请求
│   ├── WritingAutosaveTest.kt          # 2 秒防抖条件与保存状态文案
│   ├── WritingTemplatesTest.kt         # 模板到编辑器的映射
│   ├── WritingHistoryTest.kt           # 快照排序/去重与恢复前置条件
│   └── CitationsTest.kt                # 引用插入、bibitem 合并与文献筛选
└── README.md
```

## 前置要求

| 依赖 | 版本 |
| --- | --- |
| JDK | 17–21（AGP 8.7 支持；本次验证使用 JDK 21，系统 Java 25 不作为构建 JDK） |
| Android SDK Platform | 35 |
| Android Build-Tools | 35.0.0 |
| Android Platform-Tools | 最新稳定版 |
| Gradle | 8.10.2（仓库自带 Wrapper；网络受限时可用本机同版本安装） |
| Android NDK（仅重建原生库时需要） | 27.0.12077973 |

### 1. 安装 JDK 17 或 21

Windows（二选一）：

```powershell
winget install --id Microsoft.OpenJDK.17 -e
# 或直接下载解压：
curl.exe -L -o "$env:TEMP\jdk17.zip" https://aka.ms/download-jdk/microsoft-jdk-17-windows-x64.zip
Expand-Archive "$env:TEMP\jdk17.zip" "$env:USERPROFILE\.jdks"
```

macOS：`brew install openjdk@17`；Ubuntu/Debian：`sudo apt install openjdk-17-jdk`。

构建时让 Gradle 使用 JDK 17 或 21（也可在 Android Studio 的 Gradle JDK 设置里选择；若本机已装 21，直接把 `JAVA_HOME` 指向其安装目录即可）：

```powershell
$env:JAVA_HOME = "C:\Users\<you>\.jdks\jdk-17"
# 或临时只作用于一条命令：
# .\gradlew.bat assembleDebug -Dorg.gradle.java.home="C:\Users\<you>\.jdks\jdk-17"
```

### 2. 安装 Android SDK 命令行工具

Windows：

```powershell
$sdk = "$env:LOCALAPPDATA\Android\Sdk"
$zip = "$env:TEMP\cmdline-tools.zip"
curl.exe -L -o $zip https://dl.google.com/android/repository/commandlinetools-win-11076708_latest.zip
Expand-Archive $zip "$env:TEMP\cmdline-tools"
New-Item -ItemType Directory -Force "$sdk\cmdline-tools" | Out-Null
Move-Item "$env:TEMP\cmdline-tools\cmdline-tools" "$sdk\cmdline-tools\latest"
& "$sdk\cmdline-tools\latest\bin\sdkmanager.bat" --sdk_root=$sdk `
    "platform-tools" "platforms;android-35" "build-tools;35.0.0"
```

macOS / Linux：下载 `commandlinetools-mac-11076708_latest.zip` 或
`commandlinetools-linux-11076708_latest.zip` 后，将解压出的 `cmdline-tools` 目录放到
`$ANDROID_HOME/cmdline-tools/latest`，再执行：

```bash
sdkmanager --sdk_root="$ANDROID_HOME" "platform-tools" "platforms;android-35" "build-tools;35.0.0"
```

在 `platforms/android/local.properties`（已被 `.gitignore` 忽略）写入 SDK 路径，或设置
`ANDROID_HOME` / `ANDROID_SDK_ROOT` 环境变量：

```properties
sdk.dir=C\:\\Users\\<you>\\AppData\\Local\\Android\\Sdk
```

## 构建与测试

```bash
cd platforms/android

# JVM 单元测试（契约 + DemoCore + 草稿模型，不需要模拟器）
./gradlew testDebugUnitTest        # Windows: .\gradlew.bat testDebugUnitTest

# Debug APK
./gradlew assembleDebug            # Windows: .\gradlew.bat assembleDebug

# 安装到已连接的设备
./gradlew installDebug
```

产物：`app/build/outputs/apk/debug/app-debug.apk`。
首次构建会下载 Gradle 8.10.2 与 AGP 依赖，需要网络访问 `services.gradle.org`、
`dl.google.com` 和 `repo.maven.apache.org`。

替换 `app/src/main/jniLibs/<abi>/` 里的原生库后，建议先执行 `clean` 再 `assembleDebug`：
增量打包会复用旧 APK，可能留下未被 ZIP 目录引用的旧库数据，使产物明显大于实际内容。

## native-core-v1 契约

请求与响应都是单行 JSON 字符串，经 `NativeCore.invoke` 进出：

```json
{"id":"...","method":"core.version","params":{}}
{"id":"...","ok":true,"result":{"version":"0.6.0","contract":1}}
{"id":"...","ok":false,"error":{"code":"not_found","message":"没有找到项目"}}
```

M1 方法：`core.version`、`app.bootstrap`、`projects.list`、`projects.open`、`projects.create`、
`settings.get`。M2 新增：

- `literature.sources` → 数据源目录（`id/name/enabled/campus/reason`）。
- `literature.search`（参数 `query/sources/limit`）→ `results/reports/totalBeforeDedupe/duplicatesRemoved`。
- `papers.import`（参数 `projectId/records`）→ `imported/duplicates`，由内核去重并写入 SQLite。

M2.1 新增：

- `papers.list`（参数 `projectId` 必填；`limit` 可选，默认 50，范围 1–200；`offset` 可选，默认 0）
  → `{"total": N, "papers": [...]}`。`total` 是该课题总篇数（不受分页影响）；每条文献固定包含
  `id/title/authors/year/venue/doi/abstract/source/citationCount/tags/addedAt`，缺失字段按
  `""` / `[]` / `null` / `0` 回退，`year`、`doi` 允许为 `null`。未知 `projectId` 返回空库而不是错误；
  参数非法由内核返回 `invalid_params`。仓库层 `ProjectRepository.listPapers(projectId, limit, offset)`
  负责编码请求与解析结果，Android 端不直接读取 SQLite。M2.2 起每条文献另有
  `hasPdf`（bool）与 `pdfSize`（int，无 PDF 时为 0）。

M2.2 新增（共享内核 0.6.0）：

- `papers.importPdf`（参数 `projectId/sourcePath` 必填，可选 `title/authors/year/doi`）→
  `{paperId,title,hasPdf,pdfSize,duplicate}`。`sourcePath` 必须是内核进程可读的本地 `.pdf`；
  Android 端先由 SAF 读入并复制到应用缓存，再把绝对路径交给内核。内核校验 `.pdf` 后缀、
  `%PDF-` 文件头与 50 MiB 上限，把文件复制到 `dataDir/attachments/<uuid>.pdf`，并写
  `pdf_path` / `pdf_size`。标题缺省时取文件名；按 DOI/标题匹配到既有文献时把 PDF 附着到
  该文献并返回 `duplicate:true`，不重复建记录。源文件为空、超过上限、不可读或不是 PDF
  会返回 `invalid_params`；课题不存在返回 `not_found`。
- `papers.pdf`（参数 `projectId/paperId`）→ `{path,size,fileName}`。内核确认文献属于该课题
  且附件真实存在后返回绝对路径；文献不存在或无 PDF 返回 `not_found`。Android 端只读取
  该路径，不自行拼接 attachments 路径。
- 仓库方法为 `ProjectRepository.importPdf(projectId, sourcePath, title?)` 与
  `paperPdf(projectId, paperId)`；契约模型在 `CoreContract.kt`，纯命名/校验/预览状态机在
  `data/PdfSupport.kt`，可脱离 Android 运行时做 JVM 测试。

M3 新增（共享内核 0.4.0）：

- `drafts.list`（参数 `projectId`）→ `{"drafts":[{id,title,updatedAt,templateId?,wordCount,sectionCount}]}`，
  按 `updatedAt` 倒序、同时间按 id 升序。未知课题、数据库尚未建立或没有草稿表时返回空列表，
  不视为错误。
- `drafts.get`（参数 `projectId`，`draftId` 可省略）→ 单篇草稿：
  `{id,projectId,title,sections:[{key,title,content,wordCount}],latexSource?,templateId?,createdAt,updatedAt}`。
  省略或留空 `draftId` 时返回最新一篇；草稿不存在、不属于该课题或参数为空时返回 `not_found`。
  `sections` 损坏时按空数组回退。
- `drafts.save`（参数 `projectId` + `draft`）→ 保存后的同一份草稿文档。`draft` 为
  `{id?,title,sections,latexSource?,templateId?}`：省略 `id` 时新建并由内核生成 UUID；
  更新时保留 `createdAt` 并刷新 `updatedAt`；标题为空时回退为「未命名文稿」。
  响应中的每个 section 带内核计算的字数，文档不额外提供顶层 `wordCount`。
- 字数规则：CJK 汉字/假名每字计 1，其他字母数字连续串计 1，标点与空白不计；只统计
  section 的 `content`，LaTeX 源码不计入；客户端提交的 `wordCount` 会被内核忽略并重算。
  草稿列表中的 `wordCount` 为各 section 字数之和，`sectionCount` 为章节数。

草稿模型、参数编码与响应解析同样集中在 `CoreContract.kt`，仓库方法为
`ProjectRepository.listDrafts/getDraft/saveDraft`；界面状态与纯模型（空白草稿、字数、脏标记、
保存请求映射）在 `data/WritingDrafts.kt`，便于 JVM 单元测试覆盖，不依赖 Android 运行时。

M3.1 新增（共享内核 0.4.1）：

- `latex.status`（参数 `{}`）→ `{available,engine,binary,cacheDir,reason}`。Android 构建在编译期
  排除 Tectonic，内核固定返回 `available:false`、`binary:null`、
  `reason:"typesetting is desktop-only in M3.1"`，`cacheDir` 仍为应用私有目录下的
  `tectonic-cache`。客户端不得据此推断可以预览 PDF。
- `latex.compile`（参数 `source` 必填，可选 `documentId`）→ `{compiled,engine,pdfBase64?,log,errors,durationMs}`；
  Android 端不调用该方法，也没有 PDF 渲染实现。参数为空由内核返回 `invalid_params`，引擎不可用
  返回 `engine_unavailable`，编译过程不会改写草稿。
- 排版状态模型与文案在 `data/Typesetting.kt`（`TypesetUiState`、`Typesetting`），仓库方法为
  `ProjectRepository.latexStatus()`；`latex.status` 调用失败（例如旧 JNI 返回 `unknown_method`）
  会显示真实错误与重试，而不是伪造可用状态。

M3.2 新增（共享内核 0.5.0）：

- `drafts.templates`（参数 `{}`）→ `{"templates":[{id,name,description,language,latexSource,sectionTitles}]}`。
  内置模板固定为 article-en、ctexart-zh、report、ieee；`latexSource` 是完整可编译文档骨架，
  `sectionTitles` 只作为新建草稿的初始章节标题。
- `drafts.versions`（参数 `projectId`、`draftId`）→ `{"versions":[{id,draftId,label,title,wordCount,createdAt}]}`，
  最新在前、最多 30 条；草稿不存在或不属于该课题返回 `not_found`，历史表尚未建立时返回空列表。
- `drafts.snapshot`（参数 `projectId`、`draftId`，可选 `label`）→ `{"version":DraftVersionSummary}`。
  标签去空白，空标签由内核回退为「未命名快照」，超过 120 字符返回 `invalid_params`；
  快照保存当前标题、章节（内核字数）、LaTeX 源码与模板 id，不修改草稿本身。
- `drafts.restore`（参数 `projectId`、`draftId`、`versionId`）→ `{"draft":DraftDocument}`。
  恢复标题、章节、LaTeX 源码与模板 id，保留草稿 `createdAt`，刷新 `updatedAt`；
  内核不会隐式创建恢复前快照，客户端必须先调用 `drafts.snapshot`。
- `papers.bibtex`（参数 `projectId`、`ids`）→ `{"entries":[{paperId,key,bibtex}],"thebibliography":"..."}`。
  `ids` 最多 200 个，去空白、按首次出现顺序去重；空数组合法，任一文献不存在返回 `not_found`。
  引用键由内核按「第一作者姓氏 + 年份 + 标题首词」生成并处理冲突；`thebibliography` 是可直接插入
  LaTeX 的完整块，没有条目时为空字符串。

M3.2 的模板、历史与引用纯模型分别在 `data/WritingTemplates.kt`、`data/WritingHistory.kt`、
`data/WritingAutosave.kt`、`data/Citations.kt`，仓库方法为
`ProjectRepository.draftTemplates/draftVersions/snapshotDraft/restoreDraft/bibtex`。

模型与解析集中在 `app/src/main/java/com/sciark/android/data/CoreContract.kt`；仓库层
`ProjectRepository` 只负责构造请求、校验响应，不直接读写数据库。`storage_error` 的
`error.data`（`dataDir`、`dbPath`、`storage.kind`）会出现在错误提示里，便于定位设备上的存储问题。

## M3 写作舱

工作区导航中的「写作舱」接入共享内核的 `drafts.list` / `drafts.get` / `drafts.save`：

- 打开项目时自动载入草稿列表；无草稿时立即创建一份本地空白草稿（标题「未命名文稿」，
  含「第 1 节」），无需先手动点击新建。已有草稿时读取最新一份，并在草稿列表中点选切换。
- 编辑器包含草稿标题、章节页签与「＋ 新增一节」、章节正文编辑框、LaTeX 源码编辑框，
  以及「LaTeX 源码模式，排版预览 M3.1」的明确提示。M3.1 仍只编辑源码，Android 端不编译、
  不渲染 PDF；排版能力见下一节。
- 「保存草稿」通过 `drafts.save` 整篇提交（标题 + 全部章节 + LaTeX 源码 + 模板 id），
  内核返回更新后的文档与权威字数；保存中禁用按钮，成功后刷新草稿列表并把编辑状态标记为
  已保存。修改标题/章节/源码会立即标为「未保存修改」；保存请求在途时继续编辑，
  返回后仍保留新的未保存内容，不会用旧响应覆盖。
- 字数与节数显示在标题下方：优先采用内核对章节正文计算的 CJK 感知字数，未保存的本地
  修改则用同一套规则的客户端实现即时估算；LaTeX 源码本身的字符数单独显示，不计入正文字数。
- 草稿读取失败、列表读取失败、保存失败都显示带重试或错误说明的状态，不会清空本地正在
  编辑的内容。草稿列表为空、内核未返回数据、DemoCore 预览内核等分支各有独立提示。
- 草稿标题为空时保存会被客户端拦下并提示先填写标题；内核侧同样会把空标题回退为
  「未命名文稿」。切换草稿前若存在未保存修改，会提示先保存，避免丢失编辑内容。

## M3.1 排版状态（桌面端专属）

写作舱在「保存草稿」下方显示「桌面端排版」卡片，数据只来自 `latex.status`：

- 打开项目或进入写作模块时自动探测一次；卡片显示检查中、桌面端专属、内核报告可用或
  调用失败四种真实状态，并提供「检查/重新检查排版状态」。
- Android 内核返回 `available:false` 时，卡片明确写出内核的 `reason`（即
  `typesetting is desktop-only in M3.1`）以及 Android 不内置 Tectonic 的说明；
  「编译并预览 PDF（桌面端可用）」按钮始终保持禁用。
- 即使内核报告 `available:true`，Android 客户端 M3.1 也没有 `latex.compile` 调用与 PDF
  渲染实现，按钮仍然禁用，只展示引擎与可执行文件路径，不伪造预览。
- 旧 JNI 或尚未实现该方法的内核返回 `unknown_method` 时，卡片显示「无法读取排版状态」并
  保留重试；不会把未知能力当作可用，也不影响 LaTeX 源码编辑与 `drafts.save`。

## M3.2 写作增强

写作舱在 M3 基础编辑之上增加模板、自动保存、历史版本与引用插入：

- **模板新建**：草稿列表的「模板…」读取 `drafts.templates`，显示名称、语言、说明与初始章节数；
  选中后立即创建一份本地草稿（标题「未命名文稿」、章节标题来自模板、LaTeX 源码来自模板、
  模板 id 记入草稿），首次保存或 2 秒自动保存时落库。模板由内核提供，Android 端不内置模板文本。
- **自动保存**：标题/章节/LaTeX 修改后启动 2 秒防抖；只有草稿已修改、标题非空、且不处于
  手动保存或历史恢复时才排队。状态文案统一为「待自动保存 / 保存中… / 已保存 / 未保存修改 /
  自动保存失败」；失败保留本地内容并显示错误，不静默丢弃。恢复历史版本期间暂停自动保存，
  避免把恢复前的旧内容写回。
- **历史版本**：「历史版本」读取 `drafts.versions`，可输入标签创建 `drafts.snapshot`；
  恢复前先确认，然后客户端先用当前草稿创建「恢复前自动快照」，再调用 `drafts.restore`。
  恢复前快照失败会取消恢复并提示，不会出现“已恢复但没有回退点”的状态。
- **引用插入**：「插入引用」用 `papers.list` 读取课题文献库（最多 200 篇），可按标题/作者/
  期刊/年份筛选并多选；插入时调用 `papers.bibtex` 获取引用键，在 LaTeX 编辑器的当前光标处
  插入 `\cite{a,b}`，并把返回的 `thebibliography` 合并进源码。已有参考文献条目按原顺序保留、
  按 `\bibitem{key}` 去重、新条目追加，全篇只保留一个 `thebibliography` 块。
- 排版状态卡片保持 M3.1 的桌面端专属禁用态；本版本不在 Android 上编译或渲染 PDF。

## M3.3 PDF 标注、结构化引用与原生排版

M3.3 在写作舱与阅读器之上补齐三件事（core `0.10.0`，JNI 双 ABI）：

- **PDF 原位标注**：`PdfReaderScreen` 用 `PdfRenderer` 逐页渲染，叠一层 Compose `Canvas`
  记录荧光笔笔画；坐标归一化到 0..1 页空间后经 `papers.saveAnnotation` 落库，重开页面由
  `papers.annotations` 回填。支持四种标记（`highlight`/`ink`/`note`/`rect`）、五色、撤销、
  「清空本页」、按页列表与删除（`papers.deleteAnnotation`）。原 PDF 始终只读。
  设备实测：一条荧光笔笔画保存 → 强杀重开仍在 → 列表可见 → 删除后画布与列表同时清空。
- **标注 PDF 导出**：`papers.annotatedPdf` 让内核用 `lopdf` 把标注扁平化进页面内容流，写到
  `<课题>/exports/<paperId>-annotated.pdf`，再由系统分享面板发出。设备实测导出 7,217 B、1 页，
  用 pypdf 核对到半透明黄色矩形，其距页顶约 0.156（与画布位置一致）；另提供「发送标注摘要」
  文本分享。未标注的论文导出与原文件逐字节相同。
- **结构化引用节点**：写作舱「引用节点」页签读取 `drafts.citations`，可在当前光标插入
  `[P<n>]` 标记（`drafts.saveCitation`），并显示标记账本与「正文里有、账本里没有」的孤儿标记
  提示；删除后正文中的标记会以提示形式保留，不静默改写用户文字。设备实测 `[P24]` 插入、
  列表、删除与重装后持久化。
- **原生排版**：新增 `typeset/PdfTypesetter.kt`，用 `android.graphics.pdf.PdfDocument` 生成
  A4（595×842 pt）分页 PDF，NotoSerif 正文、标题分级、页脚固定写「SciArk · 原生 PDF（非 LaTeX）
  · 第 N 页」，参考文献按引用节点顺序输出。设备实测 169,201 B。它**不是 LaTeX**，桌面端的
  Tectonic 编译仍是唯一 TeX 路径；同一份草稿随时可导出 LaTeX 源码（实测 470 B）。

验证：`gradlew testDebugUnitTest assembleDebug` → **188 项 JVM 测试**（新增 33），
APK 44,817,572 B SHA256 `19EE46D04693C69956DBF0B53D7FBBB7382A665B31172ED337DDAAED26E1106B`；
16 张 `docs/screenshots/m3_3-*.png`。诚实边界：荧光笔只在模拟器上用注入的指针事件验证，
未做真机多点触控与压感；排版引擎是简化分页（无断词、无浮动体、无公式）；未做真实鼠标/手写笔
倾斜与橡皮擦。

## M2.2 PDF 导入与预览

文献雷达的「已收入文献」卡片提供 `＋ 导入 PDF`：

- 通过 `ActivityResultContracts.OpenDocument` 打开系统文件选择器（MIME
  `application/pdf`），不需要存储权限。选中后查询 `OpenableColumns.DISPLAY_NAME`，在 IO
  线程把字节读入 `cacheDir/pdf-import/`，边复制边校验：前 5 字节必须是 `%PDF-`，总大小
  必须大于 0 且不超过 50 MiB；失败会删除半成品缓存并显示原因。
- 复制完成后把缓存文件的绝对路径交给 `papers.importPdf`；成功后清理缓存，并重新调用
  `papers.list(force)`。列表中的每条文献按内核返回的 `hasPdf/pdfSize` 显示「PDF」或
  「PDF · 2.0 MB」徽标；`duplicate:true` 时提示 PDF 已附加到既有文献。
- 点击「预览 PDF」先调用 `papers.pdf` 取得真实路径，再在对话框里用
  `android.graphics.pdf.PdfRenderer` 打开该文件，按 1440px 宽度把当前页渲染为位图，
  显示真实页数并支持「上一页 / 下一页」。文件不存在、页数为 0、渲染异常都显示错误，
  不绘制占位页，也不把缓存路径当作预览来源。
- 未安装包含 `papers.importPdf/papers.pdf` 的 JNI、DemoCore 预览内核、文献无 PDF 或
  内核返回 `not_found` 时，界面显示真实错误或禁用入口，不伪造 PDF 文件。
- 本轮没有真机/模拟器运行证据：PDF 选择器、`PdfRenderer` 与内核附件路径的端到端行为
  仍需在设备上验收；JVM 测试只覆盖命名/大小/文件头、请求编码、响应解析与预览分页状态机。

## M2.3a RIS 导入

文献雷达的「已收入文献」卡片新增 `＋ 导入 RIS`，与 `＋ 导入 PDF` 并列：

- 通过 `ActivityResultContracts.OpenDocument` 选择文件，依次尝试 MIME
  `application/x-research-info-systems`、`text/plain`、`*/*`；`*/*` 兜底让 MIME 未注册的
  `.ris` 文件仍可被选择，客户端再用 RIS 记录标记而不是扩展名做校验。选中后读取
  `OpenableColumns.DISPLAY_NAME`（缺失时从 URI 文件名回退）与 `SIZE`。
- 在 IO 线程读取字节：若提供方声明大小 >10 MiB 立即拒绝；实际读取同样以 10 MiB 为上限，
  超限不进入解析。文本按 BOM（UTF-8 / UTF-16LE / UTF-16BE）解码，再依次尝试严格 UTF-8、
  GB18030、宽容 UTF-8；要求至少一条 `TY  -` 记录且不超过 500 条，否则给出中文原因。
- 解析成功后调用 `papers.importRis`，参数为 `{projectId, ris, source:'campus', tags:['Campus']}`；
  `ris` 文本原样提交（不重排、不截断换行），由内核按 `ER  -` 分条、按 DOI/标题去重，
  返回 `{imported, duplicates}`。
- 结果用中文状态呈现：「RIS 导入完成 · 文件名」+「新增 X 条文献，跳过 Y 条重复记录。」；
  全部重复时标题为「没有新增文献」并说明提交的记录都已在文献库中；内核没有解析出记录时
  提示未导入。错误单独显示「RIS 导入失败」（选择失败与内核失败都可清除）；内核返回
  `unknown_method` 时明确说明需要 core 0.7.0 的 `libsciark_jni.so`。成功或部分成功后都会
  重新调用 `papers.list(force)` 刷新列表，文献行显示内核返回的 tags 徽标。
- 随包 JNI 已重建为 core 0.7.0（双 ABI 均含 `papers.importRis`）；API 35 x86_64 模拟器
  已通过 SAF 选择 `sample-m23.ris`（286 B）→「新增 1 条文献」，文献库 3 篇，新行带
  `Campus/SciArk/WOS` 徽标（截图见「构建验证 / M2.3a」）。

## JNI 接线

- Kotlin 入口：`app/src/main/java/com/sciark/core/NativeCore.kt`，包名固定为 `com.sciark.core`。
  方法与 Rust 导出符号一一对应：
  - `external fun invoke(request: String): String` ↔ `Java_com_sciark_core_NativeCore_invoke`
  - `private external fun setDataDir(path: String)` ↔ `Java_com_sciark_core_NativeCore_setDataDir`
- 动态库：`System.loadLibrary("sciark_jni")`，对应 `libsciark_jni.so`；加载前先加载
  `libsciark_env.so` 并写入 `SCIARK_DATA_DIR`。
- `MainActivity` 在 `onCreate` 中调用
  `NativeCore.prepare(File(filesDir, "core").apply { mkdirs() }.absolutePath)`。
  Android 进程默认的 HOME/temp 目录不可写；共享内核按 `SCIARK_DATA_DIR` 解析 SQLite 路径，
  因此必须由 `libsciark_env.so` 先把环境变量指到应用私有目录。
- 任一原生库缺失或加载失败都不会崩溃：`DefaultCore` 自动使用 `DemoCore`，UI 显示实际内核来源。
  将两个 `.so` 放入 `app/src/main/jniLibs/<abi>/` 即切换到真实内核。

### 重建 libsciark_jni.so

原生源码在 `core/sciark-jni`，Android 目录不复制其逻辑，只打包产物。需要 Rust 的 Android 标准库
（`rustup target add aarch64-linux-android x86_64-linux-android`）和 NDK r27。以 Linux/WSL 为例：

```bash
cd core
NDK=$HOME/android-ndk-r27/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_DIR=$HOME/.cache/sciark-jni-target

CC_aarch64_linux_android=$NDK/aarch64-linux-android26-clang \
AR_aarch64_linux_android=$NDK/llvm-ar \
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/aarch64-linux-android26-clang \
cargo build --release -p sciark-jni --target aarch64-linux-android

CC_x86_64_linux_android=$NDK/x86_64-linux-android26-clang \
AR_x86_64_linux_android=$NDK/llvm-ar \
CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$NDK/x86_64-linux-android26-clang \
cargo build --release -p sciark-jni --target x86_64-linux-android
```

把产物复制到对应 ABI 目录：

```bash
cp $CARGO_TARGET_DIR/aarch64-linux-android/release/libsciark_jni.so \
   platforms/android/app/src/main/jniLibs/arm64-v8a/
cp $CARGO_TARGET_DIR/x86_64-linux-android/release/libsciark_jni.so \
   platforms/android/app/src/main/jniLibs/x86_64/
```

### 重建 libsciark_env.so

```powershell
$bin = "$env:LOCALAPPDATA\Android\Sdk\ndk\27.0.12077973\toolchains\llvm\prebuilt\windows-x86_64\bin"
& "$bin\aarch64-linux-android26-clang.cmd" -shared -fPIC -O2 `
  -o app\src\main\jniLibs\arm64-v8a\libsciark_env.so app\src\main\cpp\sciark_env.c
& "$bin\x86_64-linux-android26-clang.cmd" -shared -fPIC -O2 `
  -o app\src\main\jniLibs\x86_64\libsciark_env.so app\src\main\cpp\sciark_env.c
```

APK 仅打包 `arm64-v8a` 与 `x86_64` 两个 ABI；其他 ABI 的设备会因缺少原生库回退到 DemoCore。
如需 32 位支持，按同样方式交叉编译并放入 `armeabi-v7a` / `x86`。

> **当前 `libsciark_jni.so` 已按共享内核 0.10.0 重新交叉编译**（M3.3，在 WSL Fedora 43、
> Linux NDK r27 下完成），并替换了 `app/src/main/jniLibs/<abi>/`。未 strip 产物为
> arm64-v8a 12,812,136 字节、x86_64 12,728,880 字节；`nm -D` 可见
> `Java_com_sciark_core_NativeCore_invoke`，`strings` 可检到
> `campus.searchSchools`、`campus.applySchool`、`campus.selectedSchool`、
> `campus.proposePageSchema`、`campus.pageSchemas`、`campus.savePageSchema`、
> `campus.deletePageSchema`，以及 M3.3 的 `papers.annotations`、`papers.saveAnnotation`、
> `papers.deleteAnnotation`、`papers.annotatedPdf`、`drafts.citations`、
> `drafts.saveCitation`、`drafts.deleteCitation`，还有
> `invalid papers.importPdf params`、`invalid papers.importRis params`、
> `invalid latex.compile params` 与 `typesetting is desktop-only in M3.1`。APK 中经 strip
> 打包的两个 ABI 库同样包含以上方法字符串。
> Windows 本机没有 Rust Android target，构建此类 `.so` 需要 Linux/WSL 加 Android
> 标准库与 NDK r27。若换回不含 M2.4/M2.5 方法的旧库，学校检索与 `campus.*` 会显示真实的
> `unknown_method` 错误；页面结构分析、保存与删除规则同样会失败，客户端不会伪造学校或规则。

## 权限说明

`AndroidManifest.xml` 只声明 `android.permission.INTERNET`。检索请求由共享内核发起，客户端
Kotlin 层不直接联网；项目文件与 PDF 都通过系统文件选择器（SAF）导入，因此不需要存储权限。
PDF 仅在导入瞬间复制到应用私有缓存，交给内核后立即删除缓存副本；预览时只读取内核返回的
attachments 路径。

## DemoCore

`data/DemoCore.kt` 是 `SciArkCoreClient` 的内存实现，覆盖 M1 的项目/设置方法与 `core.version`，
并带有三条演示项目用于 UI 预览。它不落盘，重启后恢复种子数据；输入校验与错误码（`invalid_params`、
`not_found`、`invalid_response`）和原生内核保持同一套契约。M2/M2.1 方法（`literature.*`、
`papers.import`、`papers.list`、`papers.importPdf`、`papers.pdf`）、M3 草稿方法（`drafts.list/get/save`）、
M3.2 写作增强（`drafts.templates/versions/snapshot/restore`、`papers.bibtex`）与 M3.1 排版方法
（`latex.status/compile`）在 DemoCore 中明确返回 `unsupported`，提示安装包含
`libsciark_jni.so` 的原生构建，而不会生成模拟文献、PDF、草稿、模板、历史版本、引用或排版能力。

## 设计

Material 3 浅色主题，取自桌面端 `src/renderer/src/styles/base.css` 的纸感中性色：
paper `#F2EFE6`、ink `#17201C`、pine `#244D40`、signal `#D9ED72`、gold `#B08D57`、
rust `#C84B31`，界面强调色为松绿而不是默认紫色。字体使用系统衬线/无衬线/等宽字体，
不打包第三方字体。

## 里程碑

- M1（已完成）：原生启动页、新建项目、工作区壳、设置展示、契约测试
- M2（已完成）：真实 JNI 内核接入、文献雷达（检索 / 逐源报告 / 收入课题）
- M2.1（已完成）：`papers.list` 读回课题文献库，收入后展示总篇数与已存题录
- M2.2（已完成）：SAF 导入 PDF → 缓存 → `papers.importPdf` attachments、PDF 徽标、`papers.pdf` + `PdfRenderer` 预览
- M2.3a（已完成）：SAF 导入 RIS（≤10 MiB）→ `papers.importRis` 解析去重 → 中文状态与文献库刷新；0.7.0 JNI 重建步骤已记录
- M3（基础版已完成）：写作舱的草稿列表/新建/章节正文/LaTeX 源码/保存与字数状态
- M3.1（已完成）：`latex.status` 桌面端排版能力探测与禁用状态；Android 不编译、不渲染 PDF
- M3.2（已完成）：模板新建、2 秒防抖自动保存、历史快照/恢复、`papers.bibtex` 引用插入
- M2.4（已完成）：学校检索 / 使用该校 / 两步清除、当前学校卡片、按 `templates` 派生的 33 个校园源与应用内浏览器入口
- M2.5（已完成）：应用内浏览器提取文献 → `papers.import`，页面结构 probe → propose → 保存 / 列出 / 删除
- M2.3.0（已完成）：应用内登录（隔离 WebView 窗口 + 来源白名单 + 本机会话状态/退出清除），
  只记录状态、来源与确认时间，不保存 Cookie、令牌或密码
- M4 计算：等待共享内核对应方法
- M4.3（已完成）：局域网发现（UDP 47899）、8 位加入码配对、Keystore 保存 32 字节密钥、
  带 HMAC 签名的只读摘要、角色/撤销/审计展示；托管与转让仅桌面端
- AI 与协作：等待共享设置与凭据管理方案（客户端不存密钥）

## 构建验证

本仓库不声称未经执行的构建结果。以下为 M2.2（含 0.6.0 JNI 重建）的实际执行记录
（2026-11-22，Windows 11 + WSL）：

- 环境：Microsoft OpenJDK 21（`D:\Program Files\Java\jdk-21`；系统默认 Java 25 不能用于
  Gradle）、Android SDK Platform 35、Build-Tools 35.0.0、platform-tools 37.0.3、
  NDK 27.0.12077973、Gradle 8.10.2。因当前网络无法下载 wrapper 分发包，本次构建直接使用
  本机已安装的 Gradle 8.10.2；`gradle-wrapper.properties` 未改动。重建 JNI 使用
  WSL Fedora 43、Rust 1.96.0、Linux NDK r27 的 `aarch64-linux-android26-clang` /
  `x86_64-linux-android26-clang`，源码为工作区中的共享内核 0.6.0（`papers.rs` 与
  `dispatch.rs` 已含 `papers.importPdf`、`papers.pdf`，`papers.list` 输出
  `hasPdf/pdfSize`）。
- JNI 重建：设置 `SCIARK_NO_TECTONIC=1` 后执行
  `cargo build --release -p sciark-jni --offline`，分别为 arm64-v8a 与 x86_64 交叉编译；
  arm64-v8a `libsciark_jni.so` 8,693,096 字节、x86_64 8,463,736 字节。
  `file` 确认 ELF64 AArch64 / x86-64、Android 26、NDK r27；
  `nm -D` 显示导出 `Java_com_sciark_core_NativeCore_invoke`，两个库均可检到
  `invalid papers.importPdf params`、`invalid papers.pdf params`、
  `invalid papers.bibtex params`、`invalid drafts.versions params` 与
  `typesetting is desktop-only in M3.1` 字符串。
- 构建（含测试）：`gradle --no-daemon -p platforms/android --console=plain clean
  testDebugUnitTest assembleDebug` → `BUILD SUCCESSFUL in 35s`（42 个任务，20 个执行、
  22 个来自缓存）。随后单独重跑 `testDebugUnitTest` 为 `BUILD SUCCESSFUL in 18s`。
- 单元测试：97 个全部通过，0 failures / 0 errors（`CoreContractTest` 28 个、
  `DemoRepositoryTest` 24 个、`PdfSupportTest` 11 个、`TypesettingTest` 7 个、
  `WritingDraftsTest` 9 个、`WritingAutosaveTest` 4 个、`WritingHistoryTest` 4 个、
  `WritingTemplatesTest` 3 个、`CitationsTest` 7 个）。M2.2 覆盖 SAF URI 文件名解码与
  回退、`.pdf` 后缀/`%PDF-` 文件头、0 字节与 50 MiB 边界、缓存文件名清理、
  `papers.importPdf`/`papers.pdf` 请求编码与响应解析、`papers.list` 的 hasPdf/pdfSize
  回退、DemoCore `unsupported` 语义，以及预览加载/失败/无伪页/分页夹取状态机。
- 产物：`app/build/outputs/apk/debug/app-debug.apk`，**23,506,599 字节**，
  SHA-256 `E2EEB3598CB10EDCF3AAAEFDD0D933643CB978187F623E952073C04F4C1027D7`；
  `aapt dump badging` 显示 `com.sciark.android`，versionCode 7 / versionName 0.6.0，
  minSdk 26 / targetSdk 35，声明 `android.permission.INTERNET`。
- APK 内原生库（读取 ZIP 目录与条目字节验证）：`lib/arm64-v8a/libsciark_jni.so`
  6,438,176 字节、`lib/x86_64/libsciark_jni.so` 6,902,776 字节；从 APK 解出后用
  `strings` 均能检到 `papers.importPdf`、`papers.pdf` 与
  `typesetting is desktop-only in M3.1`。`libsciark_env.so`（4,224 / 4,208 字节）
  与 AndroidX 的 `libandroidx.graphics.path.so` 也在包内。
- 契约来源：共享内核 0.6.0 的 `papers.rs`（`ImportPdfParams/ImportPdfResult`、
  `PaperPdfParams/PaperPdf`、`PaperSummary.hasPdf/pdfSize`）与 `dispatch.rs` 的
  `papers.importPdf`/`papers.pdf` 分支；协议文档 `protocol/native-core-v1.md` 的
  M2.2 章节与 `platforms/shared/native-m2_2.sample.json` 已补齐，示例中的
  `pdfSize:524288`、`hasPdf:true`、`pdfSize:0` 旧记录回退与 `papers.pdf` 的
  `path/size/fileName` 三键均与 `CoreContract.kt` 的宽容模型一致。核心答复确认：
  `importPdf` 成功时 `hasPdf:true`、`pdfSize>0`；`papers.pdf` 始终输出三键；
  `papers.list` 始终输出 13 键（旧记录 `hasPdf:false/pdfSize:0`）。
- 运行时验收（2026-11-22，Android API 35 x86_64 模拟器，NativeCore）：
  `papers.importPdf` 经系统 SAF 选择 `/sdcard/Download/test.pdf`（6,015 B），
  成功后文献行显示 `PDF · 5.9 KB`；点击「预览 PDF」打开 `PdfRenderer` 预览，
  标题 `PDF 预览 · PdfRenderer`，1/1 页，附件文件名为内核生成的
  `3ce71e93-3536-45da-88fc-44dcd85cc8a1.pdf`。截图
  `docs/screenshots/native/android-pdf-preview.png`。本轮仍未覆盖重复 PDF、
  超 50 MiB、错误文件头和 ARM64 真机。
- 增量打包注意：替换 `jniLibs` 后先 `clean` 再 `assembleDebug`；未 clean 的增量打包可能
  复用旧 APK 并留下未被 ZIP 目录引用的旧库数据，使产物异常增大（M2.1 曾观察到
  28,705,835 字节，clean 后恢复）。

### M2.3a（2026-11-22）

- 环境沿用 M2.2：Microsoft OpenJDK 21（`D:\Program Files\Java\jdk-21`；系统默认 Java 25
  不能用于 Gradle）、Android SDK 35、Build-Tools 35.0.0、Gradle 8.10.2（本机安装，wrapper
  分发包未下载）。
- JVM 测试：`gradle --console=plain testDebugUnitTest` → `BUILD SUCCESSFUL in 19s`，
  **115 个测试全部通过**（97 个基线 + 18 个新增：`RisSupportTest` 13 个、
  `CoreContractTest` +3 至 31 个、`DemoRepositoryTest` +2 至 26 个）。新增覆盖：
  RIS MIME 选择链、`OpenableColumns.DISPLAY_NAME`/URI 回退、`TY`/`ER` 记录标记、
  UTF-8/BOM/GB18030/UTF-16LE 解码、10 MiB 边界、500 条上限、`papers.importRis`
  请求编码（`ris` 原文与换行保留、`source:'campus'`、`tags:['Campus']` 去重）、
  `{imported,duplicates}` 解析与空响应宽容、DemoCore `unsupported` 语义、三种结果标题与文案。
- M2.3a 实现时的 APK 为 `23,620,541` 字节（SHA-256
  `8D2412E01C2F2E09ED8C73B3F6EA5D38D703FCB21A5B32CD42A7E26C93C917BF`），当时
  `jniLibs` 仍是 0.6.0；随后已重建 0.7.0 JNI（双 ABI 均含 `papers.importRis`），当前
  APK 见下方「M2.3 校园源目录」。
- 契约来源：共享内核 0.7.0 `core/sciark-core/src/papers.rs` 的
  `ImportRisParams {project_id, ris, source?, tags}`（camelCase）、
  `MAX_RIS_BYTES = 10 * 1024 * 1024`、`MAX_IMPORT_RECORDS = 500`、
  `validate_import_ris`/`parse_ris`/`import_ris` 与 `ImportResult {imported, duplicates}`；
  `dispatch.rs` 的 `papers.importRis` 分支；协议 `protocol/native-core-v1.md` 的 M2.3a
  章节与 `platforms/shared/native-m2_3.sample.json`。客户端只发送文档列出的四个键，
  并容忍响应缺省为 0。
- 设备/模拟器验收：API 35 x86_64 模拟器已通过 SAF 选择
  `/sdcard/Download/sample-m23.ris`（286 B）→「新增 1 条文献。共提交 1 条记录。」，
  文献库 3 篇，新行 `campus` + tags `Campus/SciArk/WOS`；截图
  `docs/screenshots/native/android-ris-import.png`。10 MiB 上限、`duplicates` 状态、
  `papers.list(force)` 刷新与 tags 徽标由 JVM/契约测试覆盖。
- 测试边界：JVM 测试不覆盖 Compose UI 与 SAF 实际选择流程；`RisPicker` 的 URI 读取与
  `AppViewModel.importRis` 的状态切换通过代码审查与契约测试验证。

### M2.3 校园源目录（2026-11-22）

- `ProjectRepository.campusSources()` 调用 `literature.campusSources`；`AppViewModel`
  在文献模块预取并暴露加载、错误、重试状态；`LiteratureRadarScreen` 的
  `CampusSourcesSection` 显示「校园认证源 · 33 个」和「查看校园源」对话框。
- 对话框逐项列出 label、分组（主渠道/外文/中文/试用）、稳定 id 与「手动」徽标；
  「打开」通过 `Intent.ACTION_VIEW` 交给系统浏览器，自动去掉 `{q}` / `{limit}` 占位符。
  客户端不接收、不保存账号、Cookie 或 WebVPN 会话；需要导入时由用户在浏览器导出 RIS，
  再回到「已收入文献」的「＋ 导入 RIS」。
- 构建：JDK 21 + Android SDK 35，`gradlew.bat --no-daemon testDebugUnitTest assembleDebug`
  → `BUILD SUCCESSFUL in 42s`；**115 个 JVM 测试**通过。随包 JNI 0.7.0：arm64
  8,786,936 字节、x86_64 8,550,832 字节，均含 `papers.importRis`。
- 当前 APK：`app-debug.apk` **23,773,652 字节**，SHA-256
  `DEA987C43A7A4F7001F0A4B20CE72A3E9AC740D6DB3C07859A90BC7D327D675D`；
  `com.sciark.android`、versionCode 7 / versionName 0.6.0、minSdk 26 / targetSdk 35。
- 模拟器验收：API 35 x86_64（`SciArk_API35` / `emulator-5554`）安装并打开项目
  `Android Native Test`；文献雷达显示「共 33 个已核验入口」，弹窗
  「校园认证源 · 33 个」可见知网、万方、Google Scholar、Web of Science、
  ScienceDirect、SciFinder、WILEY 等，WOS/SciFinder 标「手动」，「打开」进入系统浏览器。
  截图 `docs/screenshots/native/android-campus-sources.png`。
- 测试边界：未新增 JVM 测试；Compose 对话框与系统浏览器跳转由代码审查和模拟器运行验证。

### M2.4/M2.5 校园联动（2026-11-22）

- 契约来源：`protocol/native-core-v1.md` 的 M2.4 / M2.5 章节与
  `platforms/shared/native-m2_4.sample.json`；页面桥 `platforms/shared/campus-page.js`
  （17,123 字节，SHA-256 `3DEE412D065263F71685DCD962EAC88352995DF5B8E0084E19CA8F6FD13EB94D`）
  原样复制为 `app/src/main/assets/campus-page.js`，由 `WebView.evaluateJavascript` 注入。
  客户端只发送协议列出的参数（`searchSchools {query, limit}`、`applySchool {name}`、
  `proposePageSchema {probe}`、`savePageSchema {schema}`、`deletePageSchema {id}`），
  对响应做宽容解析并裁剪到与桌面端一致的页面上限。
- 实现：`data/CampusContracts.kt`（M2.4/M2.5 模型、`CampusPageBridge` 页面桥解析与
  提取/探测脚本、`CampusLinks` 模板解析与占位符剥离）、`ProjectRepository` 新增
  `searchCampusSchools/selectedCampusSchool/applyCampusSchool/clearCampusSchool/
  proposeCampusPageSchema/campusPageSchemas/saveCampusPageSchema/deleteCampusPageSchema`、
  `AppViewModel` 新增校园检索防抖（350 ms）、当前学校加载、切换、两步清除、
  浏览器打开/关闭、提取与探测回调、规则保存/列出/删除、导入状态（约 30 个新状态字段）、
  `ui/workspace/CampusBrowserScreen.kt`（WebView + 地址栏 + 提取/结构分析结果面板 +
  规则列表），以及文献雷达里的「校园认证 · M2.4」检索与当前学校卡片。
- JVM 测试：`gradlew.bat --no-daemon testDebugUnitTest` → **129 个测试全部通过**
  （115 个基线 + `CampusContractsTest` 14 个）。新增覆盖：`evaluateJavascript` 双重编码
  JSON 解码、probe 裁剪（表单 10 / 输入 20 / 候选 8 / 文本 8000）、缺失 probe 的
  `bridge_error`、提取题录映射（作者去重、年份 0→null、DOI/标题去重、空标题丢弃）、
  模板优先与 `{q}` 剥离、地址补全、选择器 400 字符裁剪，以及八个新仓库方法的请求编码
  （`limit` 夹到 200、probe/schema 序列化、CRUD 顺序 `pageSchemas → save → delete`）。
- 构建：`gradlew.bat --no-daemon testDebugUnitTest assembleDebug` → `BUILD SUCCESSFUL in 41s`。
  产物 `app/build/outputs/apk/debug/app-debug.apk` **43,123,030 字节**，SHA-256
  `D7E27D995EEAECB4842A453FF9C61A5688D9480E638D9074655B655A68036F95`；包内
  `lib/arm64-v8a/libsciark_jni.so` 9,447,704、`lib/x86_64/libsciark_jni.so` 9,996,264 字节
  （未 strip 源文件 11,820,968 / 11,647,048 字节，Gradle `stripDebugDebugSymbols` 后入包），
  `assets/campus-page.js` 17,123 字节。
- 模拟器验收（API 35 x86_64，`SciArk_API35`，内核 NativeCore，设备序列号
  `emulator-5556`）：输入 `qust` → 「检索结果 2 所」；青岛科技大学行显示
  `根域 qust.edu.cn · VPN wvpn.qust.edu.cn · WebVPN · 入口 30`，重庆科技大学为
  `cqust.edu.cn · 入口 0`；「使用该校」后卡片显示 `类型 wrdvpn · VPN wvpn.qust.edu.cn ·
  WebVPN` 与「已派生 33 个数据库模板 · 30 个入口」。内核 `files/core/settings.json`
  出现 `campus.school`（含 33 个 `templates`、30 个 `entries`、`derivedAt`），强制停止并
  重启后卡片由 `campus.selectedSchool` 重新载入。「查看校园源」弹窗标题
  「校园认证源 · 33 个」，提示「已套用「青岛科技大学」的 WebVPN 模板」，`campus-db-1..4`
  带「WebVPN」徽标；「打开」进入应用内「M2.5 校园浏览器」，地址栏为派生的
  `wvpn.qust.edu.cn` 加密链接（知网跳转到 `kns.cnki.net/verify/home` 安全验证页）。
  截图：`docs/screenshots/m2_4-school-search.png`、`m2_4-school-selected.png`、
  `m2_4-campus-sources-derived.png`、`m2_5-campus-browser.png`、`m2_5-propose-extract.png`。
- 页面结构与提取运行时：在安全验证页点「分析页面结构」→ 内核 `campus.proposePageSchema`
  返回「建议规则（置信度 0.20）」、十条选择器与说明「来源：中国知网。 启发式捕获：0 个表单、
  0 组候选条目。 未识别到稳定的结果条目容器。」；「保存为页面结构规则」后提示
  「已保存规则：安全验证」，`settings.json` 的 `campus.pageSchemas` 出现
  `id=page-1ce5f38d70dd78b8`（`generatedBy=heuristic`、`confidence=0.2`），规则列表显示
  「青岛科技大学 · heuristic」；「删除」后回落为「尚未保存页面结构规则。」且
  `campus.pageSchemas` 变为 `[]`。点「提取文献」→ 面板显示「0 条」与桥的真实告警
  「未在当前页识别到文献条目：请确认已打开检索结果页，或改用 RIS 导入。」——验证页没有
  结果条目，界面如实呈现，不伪造题录。
- 运行时缺陷与修复：Android 的 ICU 正则不接受只转义左花括号的 `\{[^}]+}`（JVM 桌面实现
  接受），`CampusLinks` 初始化时抛 `PatternSyntaxException`；已改为 `\{[^}]+\}` 并在
  真机流程中复验（学校检索、模板解析、浏览器打开均恢复）。
- 清除学校：协议与 0.9.0 内核均没有 `campus.clearSchool`，客户端按两步确认先尝试该 RPC，
  收到 `unknown_method` 后只在本机隐藏并如实提示「当前仅在本机隐藏了学校选择；内核还没有
  campus.clearSchool 方法。」，不伪造内核已被清除；内核 `settings.json` 中的学校选择保留。
- 测试边界：模拟器没有机构登录态（知网返回安全验证页），因此「提取到真实题录 → 收入课题」
  的端到端篇数未在本轮出现；提取解析、去重与 `papers.import` 映射由 14 个 JVM 测试覆盖。
  未覆盖 ARM64 真机与已登录的 WebVPN 会话。

### M2.3.0 应用内登录（2026-11-22）

- 方案：按 `docs/native/M2.3-AUTH-BRIDGE.md` 的推荐方案 2 实现——由用户显式点
  「在应用内登录」后才打开隔离的应用内 WebView 窗口（独立于系统 Chrome 的 Cookie jar），
  窗口内完成学校 WebVPN/SSO/MFA；应用不询问、不读取、不转发账号、密码或 Cookie。
  状态只由用户点「我已登录」显式确认产生，绝不从重定向或页面标题推断。
- 新增 `data/CampusSession.kt`（纯 Kotlin，可在 JVM 单测）：
  - `CampusOrigins` 用 `java.net.URI` 解析并规范化来源，只接受 http/https，拒绝
    `userinfo`（防 `https://信任域@evil` 钓鱼）、opaque URI 与非法端口；来源展示为
    `scheme://host[:port]`，不含路径与查询串。
  - `CampusOriginAllowlist` 按「主机或子域」匹配（`host == allowed` 或
    `host.endsWith(".$allowed")`），因此 `kns.cnki.net.evil.example`、`evil-kns.cnki.net`
    不会被 `kns.cnki.net` 放行。来源集合 = 学校 WebVPN 登录页 + 学校根域 + 学校派生的
    `templates`/`entries` + `literature.campusSources` 的检索地址（含 `{q}` 模板，先剥离
    占位符再取来源）。
  - `CampusSessionCodec` 严格序列化：会话 JSON 只允许 `state / origin / sourceId /
    lastCheckedAt` 四个键；多余键、未知状态、缺来源的「已登录」一律作废，超长字段裁剪。
  - `CampusSessionRules.confirm(probe, pageUrl, sourceId, allowlist, previous)`：
    无页面桥结果、当前地址或桥报告的真实地址不在白名单、页面含验证码或仍是登录页，都只
    返回诚实的拒绝；只有「白名单落地页 + 无登录墙/验证码」才写入
    `authenticated(origin, sourceId, lastCheckedAt)`。已登录状态下遇到登录墙/验证码会
    降级为「已过期」并写回，避免旧记录继续冒充有效会话。
  - `CampusSessionRules.reconcile`：学校或校园源变更后若记录来源已不在白名单则标记
    「已过期」；白名单尚未加载（空）时不误判。
  - `CampusLoginEntry.resolve`：登录入口优先学校 `vpnLogin`，其次 `campus-db-N` 派生模板
    （按数字排序，`campus-db-2` 先于 `campus-db-10`），再次 `entries`，最后校园源目录中
    第一个非「手动」来源。
- 新增 `data/CampusSessionStore.kt`：会话写入 `SharedPreferences("campus_session",
  "campus.session.v1")`（`commit()`，无敏感字段）；`CampusWebSession.clear()` 调用
  `CookieManager.removeAllCookies + flush` 与 `WebStorage.deleteAllData()`。
- `AppViewModel` 新增 M2.3.0 动作：`openCampusLogin`（推导入口 + 计算白名单 + 打开窗口）、
  `handleCampusPageUrl`、`handleCampusBlockedNavigation`、`markCampusLoginConfirming`、
  `handleCampusLoginConfirm`、`logoutCampusSession`、`dismissCampusBlockedNavigation`、
  `dismissCampusSessionFeedback`；在校园源加载、学校加载/应用/清除后自动
  `reconcileCampusSession`。`MainActivity` 用 `viewModelFactory` 注入 Context 版
  `CampusSessionStore`。
- 界面：`CampusBrowserScreen` 顶栏在登录模式显示「M2.3.0 应用内登录」，地址栏下方常驻
  「真实地址」与「校园白名单 N 个来源 · 站外跳转会被拦截」；`WebViewClient` 的
  `shouldOverrideUrlLoading` 与 `onPageStarted` 双重拦截站外顶层跳转（`about:` 等内部页
  除外），被拦截时显示中文横幅「已拦截站外跳转」并保留真实地址，不加载该页；登录态卡片
  显示状态 Pill（未登录/已登录/已过期/被拦截）、一行诚实说明、「我已登录」「退出并清除」
  与状态反馈。文献雷达「校园认证」卡片新增「应用内登录」小节，`CampusCallbacks` 增加
  `onOpenLogin/onLogout/onDismissSessionFeedback`。
- 「退出并清除」（M2.3.3）：文献雷达卡片与校园窗口内的两个入口都会先弹出确认框
  「退出并清除本地校园登录？」，说明会删除本机记录、清空 Cookie 与 WebStorage，但不会影响
  学校账号或已收入文献；「取消」保持原记录不变，「退出并清除」才真正清理（`campus_session.xml`
  变为空 `<map />`，`app_webview/Default/Cookies` 查询为 0 行）。此前是一点即清，属于破坏性
  操作缺少确认的真实缺陷。证据：`docs/screenshots/m2_3_3-logout-confirm.png`、
  `m2_3_3-logout-cleared.png`。
- JVM 测试：`gradlew.bat --no-daemon testDebugUnitTest` → `BUILD SUCCESSFUL`，
  **155 个测试全部通过**（129 个基线 + `CampusSessionTest` 24 个 + 真实 ticket 回跳 1 个 + 过期窗口 1 个），
  12 个测试套件、0 failures / 0 errors。新增覆盖：白名单精确主机/子域/相似域名/带凭据 URL、来源去重与
  端口忽略、`fromCampus` 汇集学校与目录来源、中文拦截提示不泄露查询串、会话 JSON 严格四键
  与篡改拒绝、来源规范化去掉路径/查询/凭据、确认矩阵（无 probe、站外页、站外真实地址、
  登录墙、验证码、白名单落地页）、已登录降级为已过期、学校变更后 `reconcile` 过期、
  空白名单不误判、退出清空、登录入口优先级（WebVPN 优先、`campus-db-2` 先于
  `campus-db-10`、目录回退）、状态中文标签。
- 构建：`gradlew.bat --no-daemon assembleDebug` → `BUILD SUCCESSFUL`；产物
  `app/build/outputs/apk/debug/app-debug.apk` **43,123,030 字节**，SHA-256
  `C0DCB6A5F946D2C67C6980AA8C0E137DC24EA8B836C55833DEE16D5E0A1A31B5`（过期窗口与桥归一化之后
  桥与解析修复版本）；仅有一条 `WebSettings.databaseEnabled` 弃用警告。
- 模拟器验收（API 35 x86_64，`SciArk_API35`；本次启动的序列号为 `emulator-5554`，任务
  说明里的 `emulator-5556` 未在运行；设备真实网络可用，WebView 可加载真实站点）：
  1. 文献雷达 → 校园认证卡片显示「应用内登录 · 未登录」，点「在应用内登录」后打开窗口，
     标题「学校 WebVPN」、地址为学校派生的 WebVPN 加密入口
     `https://wvpn.qust.edu.cn/https/77726476706e69737468656265737421…`，真实地址与
     「校园白名单 33 个来源」可见（`m2_3-01-login-window.png`）。
  2. 地址栏输入 `https://example.com/` → 拒绝加载并显示中文横幅：已拦截站外跳转：
     example.com 不在校园登录白名单内…（共 33 个来源），真实地址仍为原校园页
     （`m2_3-02-blocked-navigation.png`）；导航到 Wiley 时其跳转
     `wiley.scienceconnect.io` 也被同样拦截，说明重定向同样受控。
  3. 在 WebVPN CAS 登录页点「我已登录」→ 状态「被拦截」，提示「当前页面包含验证码…」，
     未写入登录记录（`m2_3-03-captcha-blocked.png`）；知网跳转的
     `kns.cnki.net/verify/home` 同样被识别为验证码而拒绝。
  4. 导航到白名单内的万方公开落地页 `https://s.wanfangdata.com.cn/paper` 后点
     「我已登录」→ 状态「已登录」，显示来源 `https://s.wanfangdata.com.cn` 与用户确认时间
     （`m2_3-04-authenticated.png`）。`run-as` 读取
     `shared_prefs/campus_session.xml` 只有四个键：
     `state=authenticated`、`origin=https://s.wanfangdata.com.cn`、
     `sourceId=campus-login`、`lastCheckedAt=2026-11-22T15:48:28.603167Z`，无 Cookie/令牌。
  5. 强制停止并重启应用后，文献雷达仍显示「已登录」、同一来源与确认时间
     （`m2_3-05-persisted-after-restart.png`）。
  6. 点「退出并清除」→ 状态回到「未登录」，提示「已退出并清除：本机记录、WebView Cookie
     与 WebStorage 均已清空。」并弹出同名 Snackbar；`campus_session.xml` 已删除；
     WebView 的 `Cookies` 数据库中不再含 `wanfangdata`/`qust.edu.cn`/`cnki.net` 字符串
     （`m2_3-06-logout-cleared.png`）。
### M2.3.0 真实账号实测（2026-11-23）

用户提供本人的测试账号（凭据只用于本轮实测，不写入仓库、日志、会话 JSON 或提交记录）。
在 API 35 x86_64 模拟器上完整走通「登录 → 认证页面 → 提取 → 入库」：

1. 文献雷达 → 校园认证卡片 →「在应用内登录」→ 应用内 WebView 打开学校派生入口，
   CAS 页标题「登录 - 青岛科技大学」。在窗口内用 CDP（WebView 调试）提交登录表单，
   经 CAS 跳转 `数智青科` 门户 `main.html#/IndexStudent`，回跳 URL 带约 1.1 KB 的 ticket。
2. 点「我已登录」后写入四键会话：
   `state=authenticated`、`origin=https://wvpn.qust.edu.cn`、`sourceId=campus-login`、
   `lastCheckedAt=2026-11-23T14:58:37.811884Z`，无账号、无 Cookie、无令牌。
   强制停止、重装 APK 后仍显示「已登录」。
3. 在应用内窗口打开 IEEE Xplore（经 WebVPN）：
   `search/searchresult.jsp?queryText=perovskite` 显示
   `Access provided by: Qingdao University of Science and Technology`，标题
   「IEEE Xplore Search Results」。
4. 「提取文献」→ **21 条**真实题录（标题/作者/年份/出处齐全），预览前 8 条；
   「收入当前课题」后库中由 3 篇变为 **24 篇**，21 条均为 `source=campus`
   （`m2_3-real-login-ieee-extract.png`、`m2_3-real-login-imported-24.png`）。
5. 同一会话下 CNKI 直连检索落到滑块验证码（`verify/home?captchaType=blockPuzzle`），
   万方/维普直连落到 `about:blank`：应用如实提示，不伪造记录。

实测中发现并修复 3 个真实缺陷：

- `CampusSession.kt`：`CampusOrigins` 原上限 2,048 字符，真实 CAS 回跳 URL（带 `path=`
  二次转义）超限被拒，表现为点「我已登录」报「当前地址不是可核验的 http/https 页面」。
  改为 8,192 并新增回归测试 `campusOriginsKeepRealisticCasTicketUrls`。
- `CampusBrowserScreen.kt`：`isInternalPage` 未包含 `blob:`/`filesystem:`，门户内资源
  被误判为站外跳转并弹「已拦截站外跳转」。两者现按窗口内部页面处理。
- `platforms/shared/campus-page.js`（并同步 `assets/campus-page.js`）：适配器只按
  `location.hostname` 选择，经 WebVPN 后主机名恒为 `wvpn.qust.edu.cn`，IEEE/CNKI 适配器
  全部落空，通用兜底抓到「Search History」等导航文字。改为**先按页面结构 probe、再用
  主机名兜底**；IEEE 出处按 `Journal:/Book:/Conference:` 分段解析，不再把
  `Year: … | Volume: …` 带进题录；通用兜底跳过 `nav/header/footer/aside`、短标题与导航词。

### M2.3.0 过期窗口与桥归一化（2026-11-24）

- 问题：冷启动时校园源目录先返回、学校后返回，`reconcileCampusSession()` 用不完整白名单
  把一条已确认记录降级为 `expired` **并写盘**，界面上就出现「来源已不在当前白名单」这种
  与事实不符的原因，且记录不可逆地失效。
- 修复：`CampusSessionRules.reconcileForDisplay(record, allowlist, allowlistReady)` 在
  学校未就绪时原样返回；`AppViewModel` 以 `campus.selectedLoaded` 为就绪条件，并且**只更新
  界面、不再写盘**。Android 同时补上与 Windows 一致的 8 小时窗口：
  `expireIfStale()` + `staleMessage()`（坏时间戳按过期处理，不会永久显示「已登录」）。
- 设备证据：种子 `authenticated` + 当前时间 → 冷启动后仍显示「已登录」
  （`m2_3-session-cold-start-kept.png`）；种子 9 小时前的记录 → 「已过期」并显示
  「上次确认是 2026-11-23 21:08:20 UTC…已超过 8 小时窗口；请重新登录确认。」
  （`m2_3-session-expired-window.png`），`shared_prefs/campus_session.xml` 仍保留原始
  `authenticated` 负载，证明降级只影响展示。
- 桥归一化：`platforms/shared/campus-page.js` 的所有适配器统一走 `normalizeRecord()`，
  输出固定 7 字段（`title/authors/year/venue/doi/abstract/url`），作者去重上限 50、年份
  只接受 1000–2999（`2024年` → 2024）、DOI 去前缀/小写/去尾标点、URL 只留绝对 http(s)；
  新增 Wiley 与 CQVIP 适配器。`assets/campus-page.js` 与 shared 副本逐字节一致
  （SHA-256 前 16 位 `6C860C5EAD928DFE`）。legacy desktop 时代的 `campus:check` 曾用 8 份脏夹具在隐藏
  BrowserWindow 里跑通 **8/8 PASS**；WinUI 嵌入同一文件，改桥后需 `-t:Rebuild`。

- 诚实边界：
  - WinUI 已用同一真实账号复跑并入库 21 条（2026-11-24）；GTK 已用 `webkit6` 0.6.1 补上
    内嵌校园窗口（M2.3.2，2026-11-24），但 WSLg 上没有真实学校账号，登录窗口与白名单/
    会话/清除路径已在 WSL 里运行验证，机构 SSO 本身仍未在 GTK 上实测。
  - CNKI 滑块验证码、万方/维普 `about:blank` 未绕过，属于站点侧限制；提取只在用户已
    打开的真实结果页上工作。
  - 「已过期」已补设备证据（2026-11-24：种子 9 小时前记录 → 「已过期」+ 8 小时窗口说明，prefs 仍保留原记录、不写坏），见下文「过期窗口」小节。
  - 站外拦截只覆盖顶层导航（新窗口与重定向），不拦截页面内子资源。
  - 未覆盖 ARM64 真机；`WebSettings.databaseEnabled` 弃用警告保留。

- 早期（无账号）验收记录，保留作为状态机证据：当时没有学校账号，第 4 步的「已登录」是
  用户在**白名单内的公开落地页**上显式确认后记录的状态，只能证明状态机、白名单与持久化
  路径；2026-11-23 的真实账号实测已补上机构 SSO 与真实检索/入库这一段。
  - 「已过期」由 JVM 测试（学校/来源变更、登录墙降级）覆盖，未在设备上通过真实换校复现。
  - 站外拦截只覆盖顶层导航（新窗口请求与重定向），未拦截页面内的子资源请求；这与
    M2.3-AUTH-BRIDGE 的「拦截意外顶层导航」边界一致。
  - Cookie 清理以「文件内无校园域名字符串」为准；设备无 `sqlite3`，未做行级计数。
  - 未覆盖 ARM64 真机；`WebSettings.databaseEnabled` 弃用警告保留。

### M3.3 构建与设备证据（2026-11-24）

- JNI：随包换成 core `0.10.0` 的双 ABI 产物（arm64 `12,812,136` B、x86_64 `12,728,880` B），
  `cargo build --release -p sciark-jni --target {aarch64,x86_64}-linux-android` 由 WSL 内
  `/home/blueice/android-ndk-r27` 的 clang 包装器构建（`AR` 必须显式指到 `llvm-ar`，
  否则 cc-rs 找不到 `aarch64-linux-android-ar`）。
- 测试：`gradlew.bat --no-daemon testDebugUnitTest assembleDebug` → **188 个 JVM 测试**
  （新增 33：标注几何/颜色/校验、引用节点默认标记与 200 字截断、幂等删除、排版分页与页脚、
  `[P<n>]` 渲染），15 个套件、0 failures/0 errors。
- 产物：`app-debug.apk` **44,817,572 字节**，SHA-256
  `19EE46D04693C69956DBF0B53D7FBBB7382A665B31172ED337DDAAED26E1106B`。
- 模拟器（`emulator-5554`，API 35 x86_64，1080×2400）：
  1. 阅读器打开论文 → 画一笔荧光笔 → 保存 → 重开页面笔画仍在 → 按页列表显示 1 条
     （`m3_3-annotate-saved.png`、`m3_3-annotate-list.png`）；
  2. 「导出标注 PDF」→ 文件 7,217 B、1 页，pypdf 读到半透明黄色矩形、距页顶约 0.156，
     与画布位置一致；系统分享面板出现（`m3_3-annotated-pdf.png`、`m3_3-share.png`）；
  3. 写作舱插入引用 → 正文出现 `[P24]`、引用节点列表新增一条 → 删除后正文标记保留并提示
     「账本里没有该标记」（`m3_3-citation-inserted.png`、`m3_3-citation-deleted.png`）；
  4. 「导出排版 PDF」→ 169,201 B、A4 多页、页脚「SciArk · 原生 PDF（非 LaTeX） · 第 1 页」，
     `m3_3-typeset-pdf.png`；「导出 LaTeX 源码」→ 470 B，`m3_3-latex-source.png`。
- 修复：`citationsLoadToken` 冲突（切换草稿时旧响应覆盖新列表）、`\bibitem` 在 Android ICU
  正则下崩溃（`\{[^}]+}` → `\{[^}]+\}`）。
- 诚实边界：荧光笔由注入的指针事件驱动，未做真机多点触控/压感/手写笔倾角；排版是简化分页
  （无断词、无浮动体、无公式）；未覆盖 ARM64 真机。

### M3.4 标注编辑、参考文献与排版选项（2026-11-25）

- JNI：换成 core `0.11.0` 双 ABI（arm64 `12,901,192` B、x86_64 `12,829,632` B），
  `campus`/`papers` 之外的 `drafts.bibliography`、`drafts.renumberCitations`、
  `papers.annotatedPdf` 的 `pages`/`includeNotes` 均走真实内核，没有「内核较旧」回退。
- 测试：**240 个 JVM 用例**（新增 52：`AnnotationsEditingTest` 15、`BibliographyTest` 11、
  `CitationRenumberTest` 8、`TypesetOptionsTest` 9、`TypesetPaginationTest` 9），20 个套件、0 失败。
- 产物：`app-debug.apk` **44,961,428 字节**，SHA-256
  `28F37AFF02C1DCA9B9FAC78A6B0D05B3FD79754C1CC1DD4A7F7993860634AECB`。
- 模拟器（`emulator-5554`，API 35 x86_64，1080×2400）：
  1. 参考文献预览：真实 `\begin{thebibliography}{99}` + `\bibitem`，`[P3]` 与 `[P1]` 合并为一条
     并显示别名（`m3_4-11-bibliography.png`）；
  2. 重新编号：预览「将按首次出现顺序重排 2 处引用标记」、mapping `[P3]→[P1]`、孤儿 `[P24]`
     提示；确认后正文写回、快照与「已重新编号 2 处引用」通知（`m3_4-12-renumber.png`、
     `m3_4-13-renumber-applied.png`）；
  3. 标注编辑：矩形新建/拖动都落库，拖动后 `createdAt` 保持 `16:17:24.359Z`（同 id 重发
     `papers.saveAnnotation`）；橡皮擦删到「全部标注 · 0 条」，撤销恢复 1 条、重做可用
     （`m3_4-15-pdf-annotate.png`、`m3_4-16-annotation-moved.png`、`m3_4-21-undo-erase.png`）；
  4. 导出选项：自定义页 `1` + 不含备注 → 1 页副本；pypdf 独立解析为 A4、原文文字保留、
     无 `/Annots`，内容流含 `0.949 0.7569 0.3059 rg` 与矩形算子（与 `#f2c14e` 一致，
     `m3_4-17-export-options.png`、`m3_4-18-export-result.png`、`docs/screenshots/m3_4-annotated-sample.pdf`）；
  5. 排版选项：12 pt / 1.5 / 72 pt、目录开、页码关 → 2 页 PDF，第 1 页「目录」带点线页码、
     两页均无「第 N 页」页脚（`m3_4-09-typeset-options.png`、`docs/screenshots/m3_4-typeset-options.pdf`）。
- 偏差：`BibliographyEntry` 的 `year` 为 `Long?`、`doi`/`url` 为 `String?`（按内核真实 JSON 修正）；
  排版选项是会话内状态，重启回到 11/1.45/56/false/true，尚未跨进程持久化。

### M4.1 AI 设置、连接测试与页面规则细化（2026-11-25）

- JNI：换成 core `0.12.0` 双 ABI（arm64 `12,957,160` B，SHA-256 前缀 `917c6a4d`；
  x86_64 `12,855,008` B，`9a11dafc`）。`ai.settings {}` 返回补全默认值的
  `{settings}`；`ai.saveSettings {settings}` 校验 / 钳制 / 落盘并回读；`settings.get` 与
  `bootstrap` 不包含 `ai`，AI 密钥从不下发给内核。
- 测试：`gradlew.bat --no-daemon testDebugUnitTest assembleDebug` → **275 个 JVM 用例**
  （新增 35：`AiClientTest` 11、`AiContractsTest` 10、`AiKeyStoreTest` 7、
  `AiRefinementTest` 7），24 个套件、0 failures / 0 errors。
  `AiClientTest` 用本地 `ServerSocket` stub 起 HTTP 服务：本项目的 `android.jar` 单元测试
  类路径不含 JDK `com.sun.net.httpserver`（`jdk.httpserver` 模块），因此没有依赖宿主进程或
  JDK HttpServer，而是用 `LocalHttpStub` 自己解析请求行 / 头 / `Content-Length` / chunked。
  覆盖：`Authorization: Bearer …`、`Content-Type: application/json`、body 中
  `model / messages / temperature / max_tokens / stream:false`、成功回复解析、
  401/403/404/429/500 中文文案、超时（客户端 150 ms vs 响应 900 ms）、连接失败、
  空回复与缺 key 不发请求。
- 产物：`app/build/outputs/apk/debug/app-debug.apk` **45,034,757 字节**，SHA-256
  `6076b27c70da94e09e1398e10066e27f8cf08d3740a4fce062b71d0cd08b8c5a`
  （每次重签哈希都会变化；以最后一次 `assembleDebug` 为准）。
- 密钥：`data/AiKeyStore.kt`（纯 Kotlin 逻辑）+ `data/AiKeystoreProvider.kt`（Android 适配）。
  Android Keystore alias `sciark-ai-key`，AES-256/GCM/NoPadding，GCM tag 128；
  IV 由 Keystore 随机生成（Android Keystore 默认拒绝调用方提供 IV，首版显式 IV 在模拟器上
  被拒，已改为让 Keystore 生成并读回 `cipher.iv`），密文格式固定为
  `base64(iv(12) + ciphertext)`，写入 `SharedPreferences("sciark-ai", "ai.key")`。
  明文不落盘、不写 `settings.json`、不进日志、不发给内核；Keystore 不可用或写入失败时
  直接中文报错，**没有明文或软加密兜底**。`allowBackup=false` 保持不动。
- 明文 HTTP 只放行回环：新增 `res/xml/network_security_config.xml`，默认
  `cleartextTrafficPermitted="false"`，只对 `127.0.0.1` / `localhost` 放行，便于
  Ollama、LM Studio 等监听本机回环的 OpenAI 兼容服务；远程端点与局域网地址必须 https。
  早期版本额外放行了模拟器宿主别名 `10.0.2.2`，但它落在 `10/8` 私网，真实设备的
  局域网里可能指向另一台主机，属于比必要更宽的明文豁免，已删除；模拟器联调改用
  `adb reverse tcp:18765 tcp:18765`，设备侧仍访问 `127.0.0.1`（复验见下方第 5 条）。
- AI 细化：`data/AiRefinement.kt` 生成严格 JSON 探针摘要（title/url/source + ≤10 forms +
  ≤8 candidates，每项 ≤3 个样例标题，共 ≤2500 字符，**不含页面正文**），要求模型返回
  `{"fields":{十个字段之一:"选择器"|null},"notes":"…"}`；只接受探针中出现过的选择器，
  缺失字段保留启发式值，成功后写 `generatedBy="ai"` 与 `aiModel=<model>`，失败保留启发式
  并给出中文原因。
- 设备验收（API 35 x86_64，`emulator-5556`，1080×2400；任务说明里的 `emulator-5554`
  本轮未运行，实际启动的是 5556）：
  1. 设置 → AI：provider 选「自定义（OpenAI 兼容）」、Base URL
     `http://10.0.2.2:18765/v1`、Model `stub-chat`、temperature 0.7、maxTokens 2048、
     启用；保存后 `run-as com.sciark.android cat files/core/settings.json` 出现
     `"ai": {"baseUrl":"http://10.0.2.2:18765/v1","enabled":true,"maxTokens":2048,
     "model":"stub-chat","provider":"custom","temperature":0.7}`，没有密钥；
     强制停止并重启后，AI 区块仍显示上述已保存值（真实 `ai.settings` 读回）。
     （`m4_1-01-ai-settings.png`）
  2. 保存 API Key `sk-local-test`（非真实密钥）→ 显示「已配置」；
     `shared_prefs/sciark-ai.xml` 只有 `ai.key` 的 base64 密文；连接测试 73 ms / 36 ms，
     模型 `stub-chat`、tokens 18、回复 `pong from stub · request N`。宿主 stub 的
     `.research/ai-stub.log` 记录到 `Authorization: Bearer …`、
     `Content-Type: application/json; charset=utf-8` 与完整 body
     `{"model":"stub-chat","messages":[…],"temperature":0.7,"max_tokens":2048,"stream":false}`。
     （`m4_1-02-ai-test.png`）
  3. 把密钥换成 `stub-401` 再测 → 「连接测试失败：密钥无效或未授权」，随后恢复
     `sk-local-test`；证明 401 映射不是只存在于单测。（`m4_1-03-error-401.png`）
  4. 校园浏览器打开万方公开页 `https://s.wanfangdata.com.cn/paper?q=`，点「分析页面结构」
     得到启发式规则（表单 0、候选 1、置信度 0.20）；再把 Base URL 改为
     `http://10.0.2.2:18766/v1`、Model `stub-refine`（本机细化 stub，18 行 Node，
     只回填请求里出现过的 `"selector"`），保存后点「用 AI 细化建议规则」：
     「AI 已细化 5 个选择器；5 项沿用启发式值；过滤 0 个探针中不存在的选择器（14 ms）」；
     保存规则后 `settings.json` 的 `campus.pageSchemas[0]` 为
     `"generatedBy": "ai"`、`"aiModel": "stub-refine"`，选择器均为该页真实探针值。
     （`m4_1-04-ai-refine.png`）
   5. 收紧明文策略后的回环复验（同一台 `emulator-5556`）：先 `adb reverse tcp:18765
      tcp:18765`，把 Base URL 改为 `http://127.0.0.1:18765/v1`（Model 保持
      `stub-refine`），保存后点「测试连接」，显示「连接成功 · 88 ms · 模型 stub-refine ·
      tokens 18」与「回复片段：pong from stub · request 17」；`settings.json` 的
      `ai.baseUrl` 为 loopback，仍无密钥。这证明收窄到 `127.0.0.1`/`localhost` 后本机
      服务路径仍可用；非回环明文由 `<base-config>` 静态拒绝（本轮未单独构造失败截图，
      该结论来自配置语义而非运行时断言）。（`m4_1-05-ai-loopback.png`）
- 诚实边界：
  - 设备上的 AI 细化成功链路用本机 stub（`127.0.0.1:18766`）与万方**空结果页**验证；
    它证明「探针摘要 → HTTP → JSON 解析 → 选择器过滤 → `generatedBy=ai` 落盘」的接线，
    但不证明真实模型在正常检索结果 DOM 上的选择器质量。宿主 18765 stub 的正常回复是纯文本
    `pong from stub · request N`，只能验证失败回退（该路径由 7 个 `AiRefinementTest`
    的摘要不含正文、超长截断、伪造选择器过滤、缺失字段回退、Markdown 围栏容错覆盖）。
  - 连接测试只验证到本机 OpenAI 兼容 stub；没有真实 DeepSeek/OpenAI 密钥，也没有调用任何
    付费端点，真实供应商的网络与计费路径未实测。
  - 未覆盖 ARM64 真机；模拟器序列号与任务说明不同（`emulator-5556` vs `emulator-5554`），
    属环境偏差而非代码差异。
  - AI 请求由客户端 `HttpURLConnection` 直连；未接入流式输出、重试、代理或证书固定。

### M4.2 计算任务（只读，2026-11-28）

- JNI：换成 core `0.13.0` 双 ABI（arm64 `13,116,984` B，SHA-256 前缀 `d5238204`；
  x86_64 `13,044,216` B，`670252b6`）。Android **不创建、不运行、不取消**任务：
  设计上计算进程只在桌面端，手机端只读历史。
- 数据层：新增 `data/JobContracts.kt`（`ComputeJob`、`JobStatus`、`JobKind`、`JobArtifact`
  与 `jobs.list` 解析）、`data/JobDisplay.kt`（状态中文名、耗时、退出码与产物大小格式化），
  `ProjectRepository` 加 `jobs.list(projectId, limit)`；12 个状态/事件接进 `AppViewModel`，
  失败保留上次结果并给 `storage_error` 中文提示，可重试。
- 界面：侧栏「计算任务」（`ui/workspace/ComputeJobsScreen.kt`）按新→旧列出题目、类型徽标、
  状态、相对时间、耗时与产物数；点开显示参数、退出码、产物名与大小，以及深色等宽、
  可滚动的日志尾部，底部注明「仅保留最后 200000 字符」。页头明说
  「计算任务在桌面端运行，这里查看记录」，空态是「桌面端运行脚本后，这里能看到记录」。
- 测试：`gradlew.bat --no-daemon testDebugUnitTest assembleDebug` → **291 个 JVM 用例**
  （新增 16：`JobContractsTest`），25 个套件、0 failures / 0 errors。
- 产物：`app/build/outputs/apk/debug/app-debug.apk` **32,774,874 字节**，SHA-256
  `159AECAE5EB2FD712CD43142619310D7BCD65B31121F1EA1D2BD6FD4A1DF0894`
  （比 M4.1 小是因为 `.so` 以压缩形式入库，不是功能删减；每次重签哈希都会变化）。
- 设备验收（API 35 x86_64，`emulator-5554`，1080×2400；用 `sciark-cli` 0.13.0 在项目库
  里造了四条记录，手机端不参与执行）：
  1. 列表显示四条：`蒙特卡洛温度扫描` succeeded（4 m 30 s，1 个产物，96.0 KB，2.7 KB 日志）、
     `拟合 Langmuir 曲线` succeeded、`方差分析 R` failed（exit 1，
     `Rscript 退出码 1：object 'group' not found`）、`导出补充材料 Shell` queued。
  2. 展开成功任务 → 深色等宽日志面板显示「2.7 KB · 最后 2779 字符」，滚动 001→011 行，
     产物区列出名称与大小；底部是「仅保留最后 200000 字符」的说明。
  3. 未知/空项目显示空态；把数据库换成垃圾文件后刷新 → 「刷新失败，显示上次结果」与
     `storage_error`，恢复数据库后重试成功。
  4. 截图：`platforms/android/docs/screenshots/m4_2-jobs-*.png`（8 张）。
- 诚实边界：
  - Android 端没有「新建/运行/取消」入口是本轮设计决定，不是遗漏：跨端共享的是任务账本，
    执行仍然绑定桌面端的解释器与进程树。
  - 设备上的四条记录由 CLI 造数，不是由手机提交；20 万字符截断标记只有单测覆盖
    （设备上最长日志 2.7 KB）。
  - 覆盖了仓库预置的 `jniLibs` 两个 `.so`（旧的不含 `jobs.*`），因此 M4.1 的 APK 记录
    与 0.12.0 ABI 只作历史；当前以 0.13.0 为准。
  - 未覆盖 ARM64 真机；模拟器序列号是 `emulator-5554`。

### M4.3 局域网协作（2026-11-29）

- 内核：JNI 重建为 core 0.14.0（`arm64-v8a` 13,353,592 字节 SHA-256
  `FDE9002AE91DF55183B5F89526B954D69FF852987BAEE90FE1832E196120E0DD`；`x86_64`
  13,315,896 字节 SHA-256 `6EDD1793E56D036BEFD5A2A47293F75706DB5BA1AA6D32D811C24AE1CB1CC751`），
  设备上 `lan.identity` 返回真实 deviceId，加入时 `lan.importGrant` 写入内核授权表。
- 新增代码：`data/LanContracts.kt`（11 个 `lan.*` 方法与 DTO）、`data/LanProtocol.kt`
  （公告编解码、对端表、加入码归一化、HMAC 签名、原生 Socket HTTP 客户端）、
  `data/LanDiscovery.kt`（UDP 47899 收发与 3 秒节拍）、`data/LanStorage.kt`
  （SharedPreferences 索引 + Keystore AES/GCM 密钥库）、`data/LanServices.kt`
  （配对与摘要服务）、`ui/workspace/LanScreen.kt`（协作页、加入与摘要对话框）；
  `ProjectRepository`、`AppViewModel`、`App`、`WorkspaceScreen`、`WorkModules`、
  `MainActivity` 接入。
- 测试：`gradlew.bat --no-daemon testDebugUnitTest assembleDebug` → **321 个 JVM 用例**、
  29 个套件、0 failures / 0 errors（新增 30：`LanContractsTest` 8、`LanProtocolTest` 10、
  `LanStorageTest` 6、`LanServicesTest` 6）。覆盖公告 camelCase 与 1200 字节上限、
  HMAC 已知向量与 ±300 秒边界、加入码归一化、对端 15 秒过期、密钥库 32 字节校验、
  配对网络路径与一次性加入码的本地预检、401/过期错误映射。
- 产物：`app/build/outputs/apk/debug/app-debug.apk` **34,061,110 字节**，SHA-256
  `13446d046699ed78e968255a4d15f5700962d2d46525110f27b5289483f75c33`；
  versionCode 8 / versionName 0.7.0。
- 设备验收（API 35 x86_64，`emulator-5554`，1080×2400；桌面端用
  `.research/sciark-lan-stub.mjs` 模拟 UDP 公告与配对/摘要 HTTP）：
  1. 协作页显示本机 deviceId（真实 `lan.identity`）与只读说明；发现列表出现
     「桌面端 Stub」、账号标签、`10.0.2.2:47950`、`可加入` 标记。
  2. 输入 8 位加入码 `7KQ2M9XA` → 配对成功，`lan.importGrant` 写入内核并在审计里出现
     「导入了授权 / grant grant-stub-2 imported with role participant」。
  3. 摘要对话框显示项目标题、12 文献 / 4 草稿 / 31 批注 / 2 任务与两条最近草稿；
     桩服务端校验 `X-SciArk-Signature` 通过后才返回数据，日志记录
     `POST /sciark-lan/v1/pair` 与带 `?projectId=p-2` 的签名 `GET /sciark-lan/v1/summary`。
  4. 配对卡显示角色「参与者」、主机、授权时间与「最近读取 今天」；「撤销本机授权」后
     内核审计出现「撤销了授权 / grant grant-stub-1 revoked」，卡片状态变「已撤销」，
     本机密钥与配对记录删除。
  5. 截图：`platforms/android/docs/screenshots/m4_3-*.png`（7 张：launch、collab、
     join-dialog、join-code、summary、paired、revoked）。
- 诚实边界：
  - 局域网 HTTP 按契约是明文：加入码与摘要内容在同一网段可被观察；Android 侧用原生
    Socket 客户端（应用级明文流量仍全局关闭），不做 TLS。
  - 公告只含设备名、可选账号标签与项目数量；不发送项目标题、文献或正文。
  - Android 只发现、加入、读摘要、撤销本机授权；托管项目、生成加入码、转让所有权
    与任何写入/同步都只在桌面端。摘要不含文献全文、批注内容或文件。
  - 桌面端宿主本轮并行落地（Windows `LanHostService`；旧 Linux 客户端已于 0.22.0 移除）。
    两端对签名原文里的“path”理解不同：Windows 按含查询串的请求目标验签，Linux 只按
    `/sciark-lan/v1/summary` 验签，契约文本没有写死。Android 先按含查询串的目标签名，
    收到 401 再用纯 path 重试一次（有单测覆盖），两种宿主都能联调；跨端真机联调未在本轮
    执行，设备验收用 `.research/sciark-lan-stub.mjs`（两种变体都接受）。
  - 模拟器无广播网卡，出站公告会提示「没有可用的广播地址」，入站经
    `adb emu redir add udp:47899:47899` 验证；真机同网段无需该重定向。

## 更新检查（M5.1）

- 内核升级到 **0.15.0**（`arm64-v8a` 13,410,824 字节 SHA-256 `8F8536986E414A1E8921D7443AC5A23CE56F5AAC6F507EC5DA215C39B9BE31AF`；`x86_64` 13,375,248 字节 SHA-256 `A4C58F91116AEF69859CAE74427444FCEFDDB3820E8D778749948D0FE06AA628`），新增 `app.updateSettings` / `app.saveUpdateSettings` / `app.checkUpdate` 三个只读方法。
- 新增 `data/UpdateContracts.kt`（清单 DTO 与 `UpdateRules`：URL/本地路径校验、点分版本比较、平台资产映射）、`ui/UpdateUiState.kt`、`ui/workspace/UpdateSettingsSection.kt`；`ProjectRepository`、`AppViewModel`、`CoreContract` 同步接线。设置页的「更新」卡片提供地址输入、保存地址、检查更新与结果块（当前/最新/通道/资产/大小/sha256/检查时间），并固定写明「检查只读发布清单：不下载、不安装」。`About` 改用 `BuildConfig.VERSION_NAME`。
- 测试：30 个套件 / **333** 个 JVM 用例、0 失败（新增 11：`UpdateContractsTest`）。`versionCode 9`、`versionName 0.15.0`；release 签名从 `SCIARK_KEYSTORE_PATH` 等环境变量读取，缺省保持 unsigned。
- 设备验收（`emulator-5554`，`run-as` 写入本地种子清单 `/data/data/com.sciark.android/files/core/manifest.json`，声明 0.15.1 与 28.2 MB 的 android 资产）：
  1. 设置 →「更新」显示已保存地址；点「检查更新」后显示「有新版本 · 当前 0.15.0 · 最新 0.15.1 · stable · Android 资产 SciArk-0.15.1-android.apk · 28.2 MB」，以及 sha256、检查时间与发布说明。
  2. 截图 `docs/screenshots/m5_1-update-check.png`。
- 本轮修掉一个真实 UI 缺陷：`PrimaryActionButton` 内部写死 `fillMaxWidth()`，放进 `Row` 后会把「检查更新」挤出屏幕；按钮行改为 `Box(Modifier.weight(1f))` + `OutlinedButton(Modifier.weight(1f))`，两个按钮都完整可见。
- 诚实边界：没有 keystore，release APK 是 unsigned；检查只读清单，不下载/安装/启动；清单上限 64 KiB、超时 10 秒，本地路径与 http(s) 均可。M4.3 小节里的 0.14.0 / versionCode 8 / 34 MB 是当时的记录，当前版本以上面为准。

## 连接器与轨迹（M6）

- 内核升级到 **0.16.0**（`arm64-v8a` 13,579,560 字节 SHA-256 `6FD7F112D9968C5F7DE0BB5BFFCC88F328CB2BA99E44C7799E6603A9E1422627`；`x86_64` 13,577,976 字节 SHA-256 `48992BA14CDBC4AB1AC5FAB8AA6886E7C20128D11844A5FD9C940578168E4438`），新增只读方法 `connector.registry` 与 `trace.timeline`。
- 新增 `data/TraceContracts.kt`、`ui/TraceFormat.kt`、`ui/workspace/TraceScreen.kt`；`ProjectRepository`、`CoreContract`、`AppViewModel`、`WorkModules`、`WorkspaceScreen`、`App` 接线。模块 **M6「连接器」** 列出 14 个内置连接器（名称、模式、`id · lines · 需确认/需账户`、边界）与本课题的运行/连接器事件时间线，最新在前。
- 页面只读：Android 不创建运行、不记录连接器事件、不打开外部工具、不上传文件；需要确认的工具只在桌面端显式授权后才可能被调用。时间线视图上限 50 条。
- 测试：31 个套件 / **337** 个 JVM 用例、0 失败（新增 5：`TraceContractsTest` 4、`TraceViewModelTest` 1）。`gradlew assembleDebug` 产物 44,613,109 B SHA-256 `9A2A9589DD82D3D62582781A5FBC49EDBE2763C165583CEBA721A081CF70D369`。
- 设备验收（`emulator-5554`，真实 JNI 0.16.0）：打开「计算任务验证项目」→「连接器」显示「14 个连接器 · sciark-connectors@1」；用 `sciark-cli` 在离线副本里记录一次运行（「连接器目录巡检」，两帧，succeeded）与一次 catalyzex「跳过」事件，回灌数据库后页面显示「时间线 2 条」，两条分别为 `catalyzex · registry`（跳过）与「连接器目录巡检」（成功）。截图 `docs/screenshots/m6-trace.png`、`docs/screenshots/m6-trace-timeline.png`。
- 诚实边界：时间线内容来自内核账本，页面不解释业务含义；模拟器验证的是 x86_64 JNI，arm64 只完成构建与打包。

## 打包（M5）

`pwsh -File scripts/package-native.ps1 -Platform android` 执行 `gradlew assembleRelease`
并把 APK 复制为 `release/SciArk-<version>-android.apk`。未配置 `SCIARK_KEYSTORE_PATH` /
`SCIARK_KEYSTORE_PASSWORD` / `SCIARK_KEY_ALIAS` / `SCIARK_KEY_PASSWORD` 时产物是
unsigned release；只有 release 构建整体失败才回退 debug。版本以 `release/version.json`
为准，详见 `docs/native/M5-RELEASE.md`。

## 全文获取（M7）

工作区新增 `M7 全文` 模块（只读）：`data/FullTextContracts.kt` 解码能力矩阵与记录，
`ProjectRepository` 封装 `fulltext.capabilities` / `list` / `get` / `attempts`，
`ui/workspace/FullTextScreen.kt` 展示来源能力矩阵（开放全文 / 混合 / 仅题录、获取方式、校园源
标记）与当前课题的全文记录、逐次抓取尝试，首条记录自动选中。页面不触发下载、不写校验结果、
不归档全文。

- 验证：`gradlew testDebugUnitTest assembleDebug` 成功，**32 套件 / 342 用例 / 0 失败**
  （新增 `FullTextContractsTest` 5 项）；调试 APK 44,709,381 B，
  SHA256 `9FBD76A5816833C12F12817ECD1558BEBB35A02E48A9DADBA5380AE059B0E152`；JNI 重建为
  core 0.17.0（arm64 13,736,696 B、x86_64 13,692,032 B）。
- 设备证据：模拟器 API 35，向演示课题写入一条真实全文记录后，页面显示「开放全文 1 · 混合 2 ·
  仅题录 9 · 至少 200 字」以及记录 `43f339bd`（12 页 / 986 字符 / 1 次尝试）与两条尝试；
  截图 `docs/screenshots/m7-fulltext.png`、`m7-fulltext-record.png`。
- 边界：Android 不下载也不归档，全文只能由桌面端抓取后随数据库同步；校园来源标记为人工，
  不保存账号或 cookie。

## 结构化分析（M8）

新增只读页 `M8 分析`：`data/AnalysisContracts.kt` 解码 `analysis.list` / `analysis.get` /
`analysis.coverage`，`ui/AnalysisFormat.kt` 负责设计、方向、证据、可复现性、缺口类型与置信度的中文
映射，`ui/workspace/AnalysisScreen.kt` 展示主题覆盖（总数、已分析、无摘要、缺口）与文献卡片
（问题/设计/样本/方向/证据/标签/方法/发现/局限/缺失项）。

- 验证：`gradlew testDebugUnitTest assembleDebug` 成功，**33 套件 / 349 用例 / 0 失败**
  （新增 `AnalysisContractsTest` 7 项）；调试 APK 44,929,285 B，SHA256
  `7C1998F6151F8F47B75805083ADC89B5C5406AAE942EA9190A864D33BDF92971`；JNI 同步为 core 0.18.0
  （arm64 13,952,944 B、x86_64 13,957,752 B）。
- 设备证据：模拟器 API 35，用 CLI 种子库（项目「结构化分析演示」，5 篇、4 篇已分析）替换应用数据库后，
  页面显示「共 5 篇 · 已分析 4 · 未分析 1 · 无摘要 1 · 缺口 6 条」，卡片显示正念 RCT 的 n=80 与
  rct/mindfulness/supports/students/high；截图 `docs/screenshots/m8-analysis.png`、
  `m8-analysis-detail.png`。
- 边界：Android 只读，不运行规则分析、不写 `paper_analyses`，也不调用模型；分析结果由桌面端生成后
  随课题库同步；覆盖度按首个标签分组，未分析文献计入缺口。

## 人机共改（M9）

新增只读页 `M9 诊断`：`data/EditorContracts.kt` 解码草稿、诊断、建议、溯源与事件，
`ui/EditorFormat.kt` 负责诊断类别、建议状态与溯源类型的中文映射，
`ui/workspace/EditorScreen.kt` 展示草稿/章节切换、段落诊断、待处理建议、逐段溯源与操作事件。

- 验证：`gradlew testDebugUnitTest assembleDebug` 成功，**34 套件 / 356 用例 / 0 失败**
  （新增 `EditorContractsTest` 7 项）；调试 APK 45,084,485 B，SHA256
  `1781BA9338D89D32CE06055708C77B103BC4F5A19812373AAD3F13E6EE2AFB75`；JNI 同步为 core 0.19.0
  （arm64 14,102,808 B、x86_64 14,141,712 B）。
- 设备证据：模拟器 API 35，用 CLI 种子库（项目「写作诊断演示」、草稿「讨论初稿」、接受 1 条建议）
  替换应用数据库后，页面显示 3 段中 2 段有诊断（套语 / 长句）、待处理 0 条、溯源「采纳建议 1」与
  两条事件；截图 `docs/screenshots/m9-editor.png`、`m9-editor-provenance.png`。
- 边界：Android 只读，不生成建议、不接受/拒绝、不写正文；账本由桌面端生成，跨端不合并建议。

## 版本控制（M10）

模块 `M10`「版本」只读展示课题的本地 Git 状态与 `vcs_events` 事件：契约在
`data/VcsContracts.kt`，页面在 `ui/workspace/VcsScreen.kt`，经 `ProjectRepository` 调
`vcs.status` 与 `vcs.events`。

- Android 不自带 Git 可执行文件：`gitAvailable=false` 时页面显示「不可用 · 本机未检测到可用的
  Git 可执行文件」，但事件账本仍可读（初始化、提交、恢复）。不做提交、恢复或差异。
- 验证：`gradlew testDebugUnitTest assembleDebug` **35 套件 / 363 用例 / 0 失败**（VCS 新增 7 项），
  调试 APK 45,214,485 B；core/JNI 均为 0.20.0。
- 截图：`docs/screenshots/m10-versions.png` 与 `m10-versions-events.png`（模拟器
  emulator-5554，「版本控制演示」项目）。
- 边界：只读；没有 Git 时无法查看历史提交，只有事件账本；不访问任何网络。

## 长文规划（M11）

模块 `M11`「长文规划」只读展示 LG-1 长文蓝图、计划完成度与章节摘要：契约在
`data/LongformContracts.kt`，参数构造在 `CoreContract`（`longformGetParams` /
`longformProgressParams` / `longformDigestsParams`），数据访问在 `ProjectRepository`
（`longform.get` / `longform.progress` / `longform.digests`），中文文案在
`ui/LongformFormat.kt`，页面在 `ui/workspace/LongformScreen.kt`。

- 进度卡：`N 章 · 已完成 k`、已写字数 / 目标字数、百分比进度条（夹取 0..100）、章节计数
  （计划中 / 撰写中 / 已完成）、引用预算与「下一章」；未建蓝图时 `built=false`，页面提示到桌面端生成。
- 章节列表：按 `order` 排序，行内展示标题、状态、目标 / 已写字数、`sectionKey`、引用预算与
  `purpose`；摘要列表按 newest first 展示 `summary`、引用数、字数与 `HH:mm`。为控制渲染量最多
  显示 200 章 / 50 条摘要，超出时在卡片头注明总数。
- 解码要点：`longform.get` 在课题未规划时返回 `{"blueprint": null}`，[LongformBlueprintResult.blueprint]
  可空；`progress.nextChapter` 可缺省；摘要 `limit` 默认 20、内核上限 100。
- 验证：`gradlew testDebugUnitTest assembleDebug` **36 套件 / 372 用例 / 0 失败**
  （新增 `LongformContractsTest` 9 项）；调试 APK 56,856,805 B，SHA256
  `EA623954A5069EA850BEFB53606A8AE2FA8B78D309AF08C4E05BFC0B90F599C8`；core/JNI 均为 0.21.0。
- 边界：只读；Android 不生成蓝图、不推进章节状态、不写摘要，规划由桌面端
  `longform.build` / `save` / `chapter` / `digest` 维护后随课题库同步；不访问任何网络。
