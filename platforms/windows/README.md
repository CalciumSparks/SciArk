> **DEPRECATED — 正在分阶段移除 C# / .NET 9 客户端**
>
> 自去 C# 重构 **阶段 1** 起，Windows 主线桌面端与 CI/CD Release 已切换为 [`platforms/desktop/`](../desktop/)（Tauri 2 + React + `sciark-campus-core` + `sciark-desktop-runtime`）：
>
> - **阶段 1（已完成）**：将 `SciArk.NativeCore` Tier-1 服务（DPAPI 密钥库、ModelGateway/SSE、Local CLI、ComputeJobs、DataDir 偏好、UpdateDownloader）迁入纯 Rust crate `sciark-desktop-runtime`（字节兼容 WinUI 3 DPAPI 文件）；默认 CI/CD 与 `scripts/package-native.ps1` 已脱离 C#/.NET 9，`legacy-winui` 仅在手动 `run_legacy_winui=true` 或 `-LegacyWinUI` 时执行；移除遗留脚本 `artifacts/capture-m6.ps1`。
> - **阶段 2（待执行）**：迁入局域网协作 Host/Guest（`LanHostService` / `LanDiscovery` / `LanSecretStore`）与 PDF 阅读/标注 UI 至 Tauri 2，随后删除 `SciArk.WinUI/`。
> - **阶段 3（待执行）**：将 `SciArk.NativeCore.Probe` 有效契约校验迁移至 Rust 集成测试，删除 `SciArk.NativeCore/`、`SciArk.NativeCore.Probe/` 与整个 `platforms/windows/`。

---

# SciArk.WinUI — Windows 原生壳（M1 + M2 / M2.2 / M2.3a / M2.3.0 校园登录 / M2.4 / M2.5 校园 + M3 / M3.1 / M3.2 写作舱 / M3.3 标注与引用）

WinUI 3 / Windows App SDK 桌面客户端，通过 `protocol/native-core-v1.md` 的 JSON 信封调用 Rust 核心
`sciark_core.dll`。当前实现对应 `docs/native/migration-architecture.md` 的 M1「原生启动器」，
并接入了 M2 的切片：**可恢复的存储错误**、**文献雷达**、**已收入文献库 / PDF 附件 / RIS 导入**、
**应用内校园登录与校园浏览器（M2.3.0 / M2.4 / M2.5）**，以及 M3 / M3.1 / M3.2 的**写作舱草稿编辑器、本机 LaTeX
排版预览、模板 / 自动保存 / 版本历史 / 引用插入**。

- 最近课题列表、打开 `.sciarkproj`、新建课题（标题 / 领域 / 研究问题 / 研究类型 / 当前阶段）
- 工作区壳：左侧 00–09 模块导航 + 课题档案 + 原生核心状态
- **存储恢复**：`app.bootstrap` 返回 `storage_error` 时展示数据目录 / 数据库路径 / 错误详情，
  可打开系统目录选择器、校验写入、记住选择并原地重试；绝不把打不开的库显示成空库
- **文献雷达**（02）：Crossref / OpenAlex 检索、逐来源状态报告、结果卡片、勾选后收入当前课题
- **已收入文献库**（02）：收入后调用 `papers.list`，显示当前课题库总篇数和按时间倒序的
  已收入文献（标题 / 年份 / 期刊 / 来源）；打开课题时自动重读，可手动刷新；空库、分页截断、
  核心未部署、存储不可写都有独立文案
- **PDF 附件**（02，M2.2）：`papers.importPdf` 把本机 PDF 复制进 NativeCore 附件目录并挂到文献上，
  `papers.pdf` 取回本机副本，库行显示 `PDF · 大小` 徽标；「打开 PDF」在应用内 WebView2 查看器中
  阅读，不调用系统浏览器，也不删除或移动原文件
- **RIS 导入**（02，M2.3a）：文献库「导入 RIS」用系统文件选择器挑选 `.ris`，客户端只读取文本并交给
  核心 `papers.importRis`（`source=campus`、`tags=['Campus']`）；解析、DOI / 标题去重和入库都由核心
  完成，界面按新增 / 重复 / 部分导入 / 无记录 / 空文件 / 10 MB 超限 / 核心未部署分别给出中文说明，
  成功后刷新已收入文献库，不伪造条目
- **校园认证 / 校园浏览器**（02，M2.4 / M2.5）：`campus.searchSchools / school / applySchool /
  selectedSchool` 提供学校检索、当前学校卡片与 33 个校园源；每个校园源按选中学校的 `templates`
  解析成 WebVPN 入口。校园浏览器是独立的 WebView2 浮层（持久配置目录
  `%LOCALAPPDATA%\SciArk\campus-webview`），注入共享 `campus-page.js` 后用 `extract(50)` 提取
  文献并交给 `papers.import`；`probe()` → `campus.proposePageSchema` 展示 10 个选择器，并可
  `savePageSchema / pageSchemas / deletePageSchema` 保存、列出与删除页面结构
- **应用内校园登录**（02，M2.3.0）：选好学校后点「在应用内登录」，在同一个 WebView2 浮层里打开该校
  派生入口（cnki / wanfang / scholar 优先），地址栏始终显示真实 URL；白名单由 33 个校园源主机 + 该校
  根域名（含子域）派生，越界跳转会被拦截并显示目标 URL 与原因；登录状态只记录在客户端本地
  `%LOCALAPPDATA%\SciArk\campus-session.json`（仅 state / origin / sourceId / lastCheckedAt），
  「我已登录」需当前页在白名单内且桥探测未发现登录墙 / 验证码；「退出并清除」删除 WebView2 配置目录
  与本地记录。状态只有 未登录 / 已登录 / 已过期 / 被拦截 四种，不把跳转或登录页当成已登录
  - **受限主机回退**：当 `%LOCALAPPDATA%\SciArk` 被安全软件拦截时，WebView2 配置目录与会话文件
    依次回退到 `native-data-dir.txt` 指定的数据目录、再回退到 `%TEMP%\SciArk`；浮层脚注与状态行会
    显示实际使用的目录，「退出并清除」删除全部副本
  - **真实账号实测（2026-11-24）**：CAS 登录 → IEEE Xplore（`Access provided by: Qingdao University of
    Science and Technology`）→「我已登录」写入 `state:"signedIn"` →「提取文献」显示
    `当前页识别 21 条，导入 21 条，重复 0 条`，课题库 `papers` 恰为 21 条 `campus` 记录；
    截图 `docs/screenshots/m2_3-real-login-imported-21.png`
- **写作舱**（06）：`drafts.list / get / save` 的草稿列表与标题、章节列表、LaTeX 源码编辑器
  （等宽、主 tab）与章节内容编辑器（次 tab）、保存按钮；打开课题时重读，空课题可创建空白草稿；
  显示核心返回的保存时间与字数；核心没有 drafts 契约时明确降级
- **编译预览**（06，M3.1）：`latex.status` 检测本机 Tectonic，`latex.compile` 编译当前 LaTeX 源码，
  WebView2 显示真实 PDF；显示引擎、耗时、PDF 大小与编译时间，编译失败保留上一次成功预览并给出
  行列错误与完整日志；引擎缺失 / 不支持 / 超时都有独立提示，不伪造 PDF
- **结构化工具体验**（06，M3.2）：`drafts.templates` 提供 article-en / ctexart-zh / report / ieee
  四套模板；停止输入 1.5 秒后自动保存并显示状态；`drafts.snapshot / versions / restore` 创建、
  浏览与恢复版本（恢复前自动再快照一次）；`papers.list` 选文献 + `papers.bibtex` 在光标处插入
  `\cite{…}` 与唯一的 `\section*{References}` / `thebibliography`，重复引用不会重复条目
- **PDF 标注与结构化引用**（02 / 06，M3.3）：已收入文献的 PDF 在应用内标注阅读器里可做荧光笔 /
  墨迹 / 备注 / 矩形框标注（`papers.saveAnnotation`），右栏按页列出、跳转、清空与删除
  （`papers.deleteAnnotation`），「导出标注 PDF」走 `papers.annotatedPdf` 把标注压平进副本并交给
  资源管理器定位，原附件不被修改；写作舱「插入 [P#]」把 `drafts.saveCitation` 的结构化引用节点
  写进草稿，同时在光标处插入 `[P<n>]` marker，面板里可删除节点（`drafts.deleteCitation`）
- 核心缺失 / M2 / M3.1 方法未部署 / 网络失败都有可操作的应用内提示，不崩溃、不伪造数据
- 浅色纸感 / 松绿配色（对齐 legacy desktop 端 `base.css` 的 paper/pine 设计变量），不使用默认紫色

> 平台状态：这不是功能对等版本。01 研究航图、03 方案设计仍是占位页，04–09 等 M3/M4 迁移。
> 06 写作舱已接通 M3.2 的模板、自动保存、版本历史与本机引用插入；`.docx` 导出、协作等仍留待后续里程碑。

## 构建

前置条件（已验证的最小集合）：

| 依赖 | 说明 |
| --- | --- |
| Windows 10 1809+ / Windows 11 | 目标框架 `net9.0-windows10.0.19041.0`，最低 10.0.17763 |
| .NET SDK 9 | 本次验证版本 `9.0.321` |
| Visual Studio / Windows SDK | **不需要**。WinUI 的 XAML 编译器随 NuGet 包提供 |
| VC++ 2015–2022 运行库 | Windows App SDK 自包含运行时仍会加载它，常规机器已存在 |

```powershell
cd platforms\windows
dotnet build SciArk.WinUI\SciArk.WinUI.csproj -p:Platform=x64
# 或：.\build.ps1            （Debug）
#     .\build.ps1 -Configuration Release
```

产物（unpackaged、Windows App SDK 自包含）：

```
platforms\windows\SciArk.WinUI\bin\x64\Debug\net9.0-windows10.0.19041.0\win-x64\SciArk.WinUI.exe
```

运行：

```powershell
.\platforms\windows\SciArk.WinUI\bin\x64\Debug\net9.0-windows10.0.19041.0\win-x64\SciArk.WinUI.exe
```

成功构建的实测输出：`已成功生成。 0 个警告 0 个错误`（`dotnet build ... -p:Platform=x64`，全量约 14 秒，增量约 6.5 秒）。
Debug 产物约 150 MB，主要是自包含的 Windows App SDK 运行时文件。

## 部署原生核心 DLL

应用启动后按以下顺序解析 `sciark_core.dll`：

1. `SCIARK_CORE_DLL` 环境变量（完整文件路径）
2. 构造函数显式传入的路径（仅探针使用）
3. `AppContext.BaseDirectory`（即 exe 所在目录）
4. `runtimes\win-x64\native\`
5. `native\`
6. 从应用目录向上最多 10 层查找：
   - `core\target\release\sciark_core.dll`
   - `core\target\debug\sciark_core.dll`
   - `platforms\shared\windows\sciark_core.dll`

因此从仓库内直接运行 Debug 产物时，只要核心构建过一次 release/debug，无需复制；发布目录则可以把
DLL 放到 exe 旁边。

```powershell
# 1) 构建 Rust 核心（在仓库根目录；不属于 Windows 客户端的写入范围）
cargo build --release -p sciark-core

# 2) 复制到应用输出目录（自动探测 core\target\release|debug）
.\platforms\windows\copy-core.ps1
```

`copy-core.ps1 -SourcePath <path>` 可指定 DLL；`-Configuration Release` 用于发布构建。

M2 的文献雷达和结构化 `storage_error` 需要 `core.version` 0.2.0 的 DLL。若部署的仍是 M1 DLL：

- 雷达页的来源说明会标注「该核心未提供来源清单」；
- 检索 / 收入会明确提示「该核心版本还没有 literature.search / papers.import（核心 M2 未部署）」；
- 存储面板仍可用，只是写权限 / 数据库状态显示「未知（核心未提供 error.data）」，并明确说明原因。

已收入文献库需要 `core.version` 0.3.0 的 DLL。若部署的是 0.2.0：

- 雷达检索与收入照常工作；
- 「已收入文献」卡片显示「当前核心还没有 papers.list（unknown_method），需要 core 0.3.0 或更新」，
  不会把未知方法误报成空库。

## 存储错误与可写目录

`sciark_core.dll` 能加载、但 SQLite 打不开时（受控文件夹访问、ACL、只读副本、旧库结构），
`app.bootstrap` 返回 `storage_error`。启动页会：

1. 显示数据目录、数据库文件、错误类型、写入检测和核心原始消息；
2. 优先使用核心 `error.data.storage`；M1 DLL 没带 `error.data` 时退化为按当前
   `SCIARK_DATA_DIR` / `SCIARK_DB_PATH` 推导，并明确标注「该核心未返回结构化 error.data」；
3. 核心若在 `error.data.projects` 里返回索引回退列表，就把它作为「最近记录」卡片显示；
4. 提供「选择可写数据目录」（`FolderPicker`）、「重试」和（曾经选过目录时的）「恢复默认目录」。

选择的目录写入：

```
%LOCALAPPDATA%\SciArk\native-data-dir.txt
```

应用启动时读取该文件，并向核心进程设置 `SCIARK_DATA_DIR`（同时清除 `SCIARK_DB_PATH`）。
核心按 `SCIARK_DB_PATH` > `SCIARK_DATA_DIR` > `SCIARK_USER_DATA` > `%APPDATA%\SciArk` 解析；
客户端从不直接打开 SQLite，也不会删除或重建数据库。

## 文献雷达（02）

- 来源：核心 `literature.sources` 的 `crossref` / `openalex`；其他来源按核心返回显示为未启用
- 检索：`literature.search {query, sources, limit}`，请求前校验至少 2 个字符与至少一个来源
- 结果：标题、作者、年份、期刊、摘要、DOI / 来源链接；逐来源显示 `ok/empty/error`、耗时与错误消息
- 收入：勾选结果后调用 `papers.import {projectId, records}`，显示本次收入 / 重复数量与会话累计，
  随后重新读取 `papers.list`，显示当前课题库总篇数与「已收入文献」列表；
  重复与去重由核心处理，客户端不自己判断
- 状态：加载中、逐来源失败、全部失败、空结果、核心 M2 未部署、存储不可写都有独立文案

## 已收入文献库（02）

收入区下方紧跟「已收入文献」卡片，数据全部来自核心 `papers.list`：

- 参数 `{projectId, limit, offset}`，客户端固定读取 `limit=200, offset=0`；`total` 是当前课题的
  总篇数（不受 limit/offset 影响）。超过 200 篇时标题显示「共 N 篇 · 显示最近 200 篇」，
  并说明只展示最近的记录，不假装列表完整
- 每行显示标题、年份 · 期刊、来源标签；标题 / 年份 / 期刊缺失时显示「（没有标题）」「年份未知」
  「来源未注明」，不编造数据
- **打开课题时自动读取**；「刷新」按钮可手动重读。收入成功后会清空勾选并立即重读，
  导入提示变为「已收入 X 篇，重复 Y 篇；当前课题库中共 Z 篇，本次会话累计收入 W 篇。」
- 空库显示「还没有收入文献」及下一步操作；核心未部署 / 存储不可写 / 其他错误都以红色说明，
  并保留雷达结果区域，不影响继续检索
- 兼容老库和 legacy desktop 表结构：`citationCount` 缺失或 NULL 时为 0，`tags` 缺失时为 `[]`，
  `source` 缺失时空列按核心规则回退为 `manual`，`addedAt` 可能为空字符串
- 未知 / 空课题按契约返回 `total=0, papers=[]`（而不是报错），所以新建课题不会出现假数据或错误弹窗

`papers.list` 需要 **core 0.3.0**。若部署的仍是 0.2.0，文献库卡片会显示「当前核心还没有
papers.list」，雷达检索和收入本身仍可使用。

### PDF 附件（M2.2）

已收入文献卡片右上角提供「导入 PDF」，每篇带附件的文献显示 `PDF · 大小` 绿色徽标和「打开 PDF」：

- **导入**：`FileOpenPicker` 只接受 `.pdf`，选中后调用 `papers.importPdf {projectId, sourcePath}`
  （不发送额外书目信息，核心按 DOI、再按标题去重）。核心把源文件复制到
  `<dataDir>/attachments/<uuid>.pdf`，**不移动、不修改、不删除源文件**；同 DOI / 同标题的文献
  只挂附件并返回 `duplicate:true`，不会新增重复行。界面按结果提示「已导入 / 已挂到已有文献」并
  自动刷新库列表；核心没有该方法时显示金色提示「需要 core 0.6.0」，导入按钮禁用
- **徽标与大小**：`papers.list` 的 `hasPdf` / `pdfSize` 来自核心存储的附件元数据；客户端不探测
  文件系统，也不伪造 PDF 标记。老核心不返回这两个字段时恢复为 `false` / `0`，行内不显示徽标
- **查看**：点「打开 PDF」调用 `papers.pdf {projectId, paperId}`，核心返回本机绝对路径、当前
  磁盘大小与存储文件名；应用内 `WebView2` 以 `file://` 打开这份**本机附件副本**，显示文件名、
  大小和「本机附件副本」说明。关闭预览时先把查看器导航到 `about:blank` 再收起，释放 WebView2
  对文件的占用；不复制第二份文件，也不改动附件。`not_found`（文献无附件 / 文件已移动）显示红色
  错误条，查看器保持关闭
- **失败不污染列表**：导入失败（文件不是 `.pdf`、超过 50 MiB、不是常规文件、核心未部署、
  存储不可写）只更新卡片内的提示条，已收入文献列表保持原样；重复导入按核心的 `duplicate`
  语义报告，不显示成新增

`papers.importPdf` / `papers.pdf` / `hasPdf` / `pdfSize` 需要 **core 0.6.0** 的 DLL；0.5.0 上
PDF 按钮走降级提示，文献库其余功能仍正常。

## 校园认证与校园浏览器（M2.4 / M2.5）

02 文献雷达下方的「校园认证」卡片把这些能力收在一处，全部通过 `campus.*` 契约完成；客户端不直接
访问学校门户，也不保存任何账号密码、Cookie 或 WebVPN 令牌：

- **学校选择器**：输入停止 350ms 后调用 `campus.searchSchools {query, limit:30}`，行内显示学校名、
  根域名、WebVPN 主机、访问方式徽标（WebVPN / CARSI / 门户 / 无直连入口）和入口数量；点选后调用
  `campus.applySchool {name}` 并按规范重新读取 `campus.school`，卡片显示当前学校、WebVPN 主机、
  VPN 类型与产品、入口 / 模板数量、CARSI IdP 与派生时间。当前学校来自 `campus.selectedSchool`，
  打开应用即可恢复；空查询按核心语义返回入口库中的全部学校（最多 30 条），不做本地伪造
- **33 个校园源**：「校园认证源」列表保持核心 `literature.campusSources` 的 33 项（`campus-cnki`、
  `campus-wanfang`、`campus-scholar` 与 `campus-db-1..30`）。选中学校后，每个 `campus-db-N` 按
  `campus.school` 的 `templates` 解析成该校 WebVPN 检索入口（三个频道同理映射到 `cnki` / `wanfang` /
  `scholar`）；没有模板时回退到核心目录里的校方门户 URL；两者都没有时该行禁用，并显示
  「需先选择学校」/「暂无入口」中文说明，不伪造地址
- **应用内浏览器**：点校园源行打开页面级 WebView2 浮层，使用独立的持久化配置目录
  `%LOCALAPPDATA%\SciArk\campus-webview`，不读取系统浏览器的 Cookie；地址栏只接受 `http` /
  `https`（缺少协议时补 `https://`），支持后退 / 前进 / 刷新 / 回车跳转 / 在系统浏览器打开。
  URL 始终可见；登录、验证码、WebVPN / CARSI 权限问题都由学校页面本身提示，SciArk 不绕过任何
  访问控制，也不会把登录页当成检索结果
- **提取文献**：在浮层里完成学校登录、打开检索结果页后点「提取文献」。客户端通过
  `ExecuteScriptAsync` 注入共享桥 `platforms/shared/campus-page.js`（嵌入为资源
  `SciArk.WinUI.campus-page.js`，与 legacy desktop 端同一份 `sciark-campus-page@1` 源码），调用
  `sciarkCampus.extract(50)`。桥只做只读 DOM 抽取，不读取密码框内容、不自动提交；识别到的记录
  映射为 `papers.import {projectId, records}`（`source=campus`），界面显示「当前页识别 X 条，
  导入 Y 条，重复 Z 条」与桥 / 核心返回的中文 warning 原文；登录页或未识别到条目时明确说明，
  不伪造结果。导入成功后自动刷新「已收入文献」
- **分析页面结构**：点「分析页面结构」调用 `sciarkCampus.probe()` 读取当前页的 URL、标题、表单、
  候选条目与登录墙 / 验证码标记，再调 `campus.proposePageSchema {probe}`。面板列出 10 个选择器
  （检索框 / 提交按钮 / 条目容器 / 标题 / 链接 / 作者 / 年份 / 来源 / 摘要 / 下一页）、置信度与核心
  notes；登录墙、验证码、候选条目为 0 时额外警告。只做启发式建议，不会自动点击、填表或提交页面
- **保存 / 列表 / 删除**：确认后「保存页面结构」调用 `campus.savePageSchema {schema}`（同一 URL 的
  提案带稳定 id，重复保存是更新而不是新增）；「已保存结构」列出 `campus.pageSchemas`，可逐条
  `campus.deletePageSchema {id}` 删除。结构保存在核心 `settings.json` 的 `campus.pageSchemas`，
  最多 100 条，选择器截断 400 字符由核心执行，客户端不自行改写

当前学校卡片上的「清除选择」只清除当前窗口的展示：协议 0.9.0 没有 `campus.clearSchool` 这类写入
方法，客户端不会伪造一个不存在的契约；重启后仍会从核心设置恢复上次选择，界面会如实提示这一点。
`campus.proposePageSchema / pageSchemas / savePageSchema / deletePageSchema` 需要 **core 0.9.0** 的
DLL；0.8.0 上学校检索 / 选择 / 33 个源仍可用，页面结构面板显示「核心还没有该方法」的中文降级提示，
不会把未知方法显示成空列表，也不会伪造保存成功。

### 在应用内登录（M2.3.0）

「校园检索入口」上方的「在应用内登录」卡片把 M2.3.0 的登录切片收在一处，客户端不读取、不保存任何
账号密码、Cookie 或 WebVPN 令牌：

- **打开入口**：选中学校后按钮启用，目标入口按 `campus.school` 的 `templates` 解析（优先 `cnki` /
  `wanfang` / `scholar`，再次是其余 `campus-db-N`，然后学校 `entries`，最后是目录里的校方门户）；
  没有可用入口时按钮禁用并显示中文原因。点击后复用应用内浏览器浮层，地址栏显示真实 URL
- **来源白名单**：`CampusOriginAllowlist` 只接受 `http` / `https`，允许集合由
  `literature.campusSources` 中有 URL 的来源主机、选中学校的 33 个派生模板 / 已购入口主机、
  WebVPN 主机与学校根域名（含子域）组成；顶层导航越界时取消这次跳转，浮层顶部显示
  「已拦截这次跳转」、完整目标 URL 与原因，并保留当前页。只做导航层拦截，不修改页面内容
- **本地登录状态**：`%LOCALAPPDATA%\SciArk\campus-session.json` 只有 `state` / `origin` /
  `sourceId` / `lastCheckedAt` 四个字段（`CampusSessionStore`，无 Cookie / 令牌 / 密码）；文件损坏、
  未知状态或非 http(s) origin 时按未登录失败关闭。状态机：`未登录`（无记录）、`已登录`
  （用户确认且未超过 8 小时）、`已过期`（超过 8 小时，仅客户端启发式，不向学校服务器校验）、
  `被拦截`（最近一次确认时页面是登录墙 / 验证码）。界面明确说明这是本地记录
- **我已登录**：点击后先注入共享桥执行 `sciarkCampus.probe()` 读取当前页 URL / 登录墙 / 验证码，
  再经 `CampusLoginGate` 判定：不在白名单 → 拒绝并提示；登录墙 / 验证码 → 记录为「被拦截」；
  其余才记录「已登录（用户确认，时间）」。绝不因为一次跳转就报告已登录
- **退出并清除**：确认后释放 WebView2、调用 `CoreWebView2Profile.Delete()` 并删除**每一个**候选配置目录
  （`%LOCALAPPDATA%\SciArk\campus-webview` → 数据目录 → `%TEMP%`），同时清除本地记录；某个目录被策略拒绝
  或仍被占用时，其余目录照样删除，提示里列出仍然存在的路径与原因，并在可写位置写入
  `campus-webview.reset` 标记供下次打开时重试（标记本身也按同一顺序回退，写不进去就不承诺重试）
- **错误路径（M2.3.3）**：地址栏只接受 http(s)，其他协议直接提示「地址无效」；站外地址显示
  「已拦截这次跳转」+ 完整 URL + 原因；这两种面板与加载失败面板互斥，显示时会收起 WebView2 页面层
  （否则面板会被页面合成层盖住）；会话文件损坏时提示「记录格式无效，已按未登录处理」并保持未登录。
  证据：`docs/screenshots/m2_3_3-logout-partial.png`、`m2_3_3-blocked-origin.png`、
  `m2_3_3-scheme-rejected.png`、`m2_3_3-corrupt-session.png`、`m2_3_3-overlay-maximized.png`
- **不做的事**：不要求用户在 SciArk 里输入密码、不读密码框、不导出 Cookie、不自动提交登录表单、
  不在后台刷新会话、不把未登录页面上的条目当成校园检索结果；CARSI / 学校 SSO 的跳转目标若不在
  白名单会被拦截，界面提示改用「系统浏览器」或 RIS 导入

## 写作舱（06）

模块 06 的草稿编辑器全部走核心 `drafts.*`，客户端不直接打开 SQLite、不缓存草稿：

- `drafts.list {projectId}`：打开 06 时读取当前课题草稿，按核心返回的更新时间倒序显示标题、
  字数、章节数和更新时间；再次打开课题或切回 06 会重读，切换草稿会重新 `drafts.get`
- `drafts.get {projectId, draftId}`：读取标题、`sections[{key,title,content}]` 与 `latexSource`；
  缺省 `draftId` 时取最新一份，核心返回 `not_found` 时显示「草稿不存在」
- `drafts.save {projectId, draft}`：保存标题、章节、LaTeX 源码；客户端不发送时间戳与字数，
  由核心生成 id / 时间戳并重新计算字数。新草稿（空态按钮）也通过一次 `drafts.save` 创建
- 编辑区有两个 tab：**LaTeX 源码**（主 tab）是等宽 `Cascadia Mono / Consolas` 多行 TextBox，
  不自动换行、双向滚动；**章节内容**（次 tab）左侧是章节列表，右侧是等宽章节标题与正文编辑器
- 四种界面状态分离：加载中、空课题（无草稿，可「新建空白草稿」）、编辑器、错误提示；
  保存成功后在页脚显示「已保存 yyyy-MM-dd HH:mm · N 字（核心）· N 章节」，
  有未保存修改时显示红色「● 未保存」，此时切换草稿会要求先保存或重新加载
- 空标题按「未命名文稿」保存；空章节内容保留为空字符串，不编造正文
- 核心 0.3.0 及更早没有 drafts 方法：界面明确显示「当前核心还不支持 drafts 契约」，
  禁用新建 / 保存，并提供「重新检测核心」；不会把未知方法显示成空库，也不会伪造保存
- 界面标注「LaTeX 源码模式，排版预览 M3.1」：源码编辑与真实排版预览分开，未编译时明确显示
  「尚未编译」，不会用一张假预览图冒充编译结果

`drafts.*` 需要 **core 0.4.0** 的 DLL。核心未部署 / 存储不可写 / 未知课题等错误分别以红色或
金色提示呈现，不会吞掉错误，也不会影响 02 文献雷达与文献库。

### 编译预览（M3.1）

第三个 tab **编译预览** 调用本机 Tectonic，不把源码上传到网络：

- 进入 tab 或点「重新检测引擎」时调用 `latex.status {}`：可用时显示引擎、二进制与缓存目录；
  不可用时显示原因，并提示通过 `SCIARK_TECTONIC` / `SCIARK_TECTONIC_CACHE` 指定路径
- 点「开始编译」调用 `latex.compile {source, documentId}`；核心返回的 `pdfBase64` 先写入本机
  临时 PDF，再交给 WebView2 查看器，界面显示「排版成功 · 引擎 · N 秒 · PDF 大小 · 编译时间」
- LaTeX 出错时核心仍返回 `ok:true` 的 `compiled:false`：界面列出 `第 N 行：…` 与完整 Tectonic
  日志，并**保留上一次成功预览**；`engine_unavailable` / `compile_timeout` / 核心没有 latex
  方法（老核心）都有独立文案，编译按钮在引擎不可用时禁用
- 临时目录：本机安全策略禁止应用进程在 `%TEMP%` 下为 Tectonic 建目录，因此编译临时根目录按
  `SCIARK_DATA_DIR\native-temp` → 应用目录 `native-temp` → `%LOCALAPPDATA%\SciArk\native-temp`
  依次探测；调用核心期间把 `TMP` / `TEMP` 指向该目录，结束后恢复。预览 PDF 写入同一根目录的
  `preview` 子目录，替换预览或离开工作区时清理；再次打开写作舱时也会清掉上次被强杀留下的旧 PDF
- 引擎与缓存的开发环境变量（仓库内自带一份 Tectonic 时）：
  `SCIARK_TECTONIC=<repo>\resources\tectonic\tectonic.exe`、
  `SCIARK_TECTONIC_CACHE=<repo>\resources\tectonic\cache`。首次编译会按需下载宏包，可能需要
  数十秒并依赖网络；缓存预热后同一文档约 1–2 秒
- 不做假编译、不伪造 PDF：只有核心真实返回 `compiled:true` 才显示预览，失败不覆盖上次成功结果

`latex.*` 需要 **core 0.4.1** 的 DLL；0.4.0 上会显示「当前核心还不支持 latex.status」并禁用编译，
写作舱的草稿编辑与保存仍可用。

### 模板、自动保存、版本与引用（M3.2）

写作舱的日常写作流程由四个核心能力支撑，全部走 `drafts.*` / `papers.*`：

- **模板选择器**：`drafts.templates {}` 返回固定顺序的四套模板（`article-en`、`ctexart-zh`、
  `report`、`ieee`）；空态「从模板新建」与左栏「模板」按钮打开同一条对话框，逐项显示名称、语言、
  章节结构与用途。创建时客户端把模板的 `sectionTitles` 转成空 `sections`，带上模板 `latexSource`
  与 `templateId` 调一次 `drafts.save`；核心没有模板契约时提示需要 0.5.0，空白草稿仍可使用
- **自动保存**：标题 / LaTeX / 章节内容停止输入 1.5 秒后触发一次 `drafts.save`（`DispatcherQueueTimer`），
  保存期间继续输入会在本次完成后重新排期，页脚与工具行显示「正在保存」「已保存」或「已自动保存
  较早的修改」；手动「保存草稿」会取消待执行的自动保存。自动保存失败只更新状态文字，不弹错误框
- **版本历史**：`drafts.snapshot {projectId, draftId, label?}` 保存当前标题、章节、LaTeX 与模板，
  可选说明留空为「未命名快照」；`drafts.versions` 按核心返回的最新在前显示最多 30 条
  （说明、字数、相对时间、短 id）。恢复前先用 `drafts.snapshot` 写一条「恢复前自动快照」，
  再 `drafts.restore` 应用所选版本，因此当前文字不会丢失；恢复会替换标题 / 章节 / LaTeX / 模板，
  历史本身不会被删除。恢复前有确认对话框
- **引用插入**：打开「插入引用」读取当前课题 `papers.list`（limit 200）供多选，点「插入 \cite{…}」
  调 `papers.bibtex {projectId, ids}`，在 LaTeX 源码光标处插入 `\cite{key1,key2} `，并只用核心
  返回的 `bibtex` 建唯一的 `\section*{References}` + `thebibliography`：已有 `\bibitem` 会跳过，
  已有 `thebibliography` 则插在 `\end{thebibliography}` 前，否则整块插在 `\end{document}` 前；
  重复插入不会重复条目。文献库为空时提示先去 02 收入文献

`drafts.templates / versions / snapshot / restore` 与 `papers.bibtex` 需要 **core 0.5.0** 的 DLL；
旧核心上这些工具会显示金色「当前核心还不支持 …」提示，草稿编辑、自动保存与编译预览不受影响。


## PDF 标注与结构化引用（M3.3）

`papers.*` 的标注契约与 `drafts.*` 的引用节点契约把「读 PDF」升级成「可批注、可引用」，几何全部是
页面归一化坐标（0..1），不随缩放或 DPI 变化。

- **标注阅读器**（02）：PDF 覆盖层有两个 tab——「标注阅读」（本机渲染页面 + 标注层）与「原始 PDF」
  （WebView2 阅读原始附件）。页面由 `Windows.Data.Pdf` 逐页渲染并按阅读区宽度自适应（最小 280，
  上限 900 px，最多渲染 60 页），每页叠一个透明 `Canvas`；`IsHitTestVisible` 只在下笔工具激活时打开，
  阅读模式下滚动不受影响
- **工具**：阅读 / 选择·删除 / 荧光笔 / 墨迹 / 备注，五色取色（金 #c8a24a、松绿 #3f6e5a、朱红
  #b3452f、靛蓝 #3b5c8a、紫 #6b4c8a）。荧光笔与矩形框提交 `rect` + `quads`，墨迹提交 `points`，
  备注先弹输入框再写固定小矩形；「撤销上一笔」只移除本次会话里新建的节点，「清空本页」逐个删除该页节点
- **保存语义**：每次落笔立即 `papers.saveAnnotation`（客户端不做几何预校验——校验属于核心，客户端
  「修正」会掩盖契约）。保存失败时把刚画上的图元从 Canvas 移除并重新从核心拉取列表，界面上不会
  留下「看起来存进去了」的笔迹；核心没有 M3.3 契约时只提示（需要 core 0.10.0），页面照常可读
- **标注列表与导出**：右栏按页分组显示条数与摘要，可跳转到页、清空该页、逐条删除；
  「导出标注 PDF」调 `papers.annotatedPdf`，核心把标注压平进 `<project>/exports/<paperId>-annotated.pdf`
  并返回绝对路径，客户端用 `explorer.exe /select` 定位该文件。原附件始终保持原样
- **结构化引用**（06）：写作舱「插入引用」里选文献、可填定位 / 前缀 / 后缀，点「插入 [P#]」按文献
  顺序生成 marker（核心返回 `[P<n>]`），在 LaTeX 光标处插入并在下方「结构化引用」面板列出节点；
  删除节点只删 `drafts.citations` 记录，正文里的 marker 由作者自己删

新增 RPC 与 DTO：`papers.annotations`、`papers.saveAnnotation`、`papers.deleteAnnotation`、
`papers.annotatedPdf`、`drafts.citations`、`drafts.saveCitation`、`drafts.deleteCitation`，
模型集中在 `SciArk.NativeCore/AnnotationContracts.cs`，客户端方法在 `NativeCoreClient.cs`。
这些 RPC 需要 **core 0.10.0** 的 DLL；旧核心上标注层与引用面板都只显示中文降级提示，编辑与阅读不受影响。

证据截图（由 `artifacts/capture-m33.ps1` 生成，200% 缩放下用 PrintWindow 截取完整窗口）：

- `docs/screenshots/m33-annotate.png`：标注阅读器显示 3 页 PDF 第 1 页，荧光笔高亮带 + 页边备注点，
  右栏「2 条」标注列表与「导出标注 PDF」
- `docs/screenshots/m33-citations.png`：写作舱「结构化引用 1 条」面板（`[P2]` + 文献标题 + 删除）
  与源码里的 `[P2]` marker

## 标注编辑、导出选项与参考文献（M3.4）

M3.3 只做「新增与删除」，M3.4 把标注补成可反复调整的对象，并把引用从「插入 marker」推进到
「生成参考文献 / 自动重编号」。这些 RPC 需要 **core 0.11.0**；旧核心上面板给出中文降级提示，
正文编辑不受影响。

- **原位编辑**：在「选择」工具下点中标注后出现虚线包围盒与四角手柄；拖动移动、拖角缩放矩形与
  高亮（拖动过程只在 Canvas 上画克隆预览，松手才 `papers.saveAnnotation` 一次）、色板一点即改色、
  「编辑备注」可改 note/quote（清空即删除该字段）、橡皮擦点击删除。「撤销/重做」是打开窗口期间的
  全局内存栈（跨页、只存快照，不持久化；`OpenAsync`/卸载即清空），清空本页也进栈。更新一律回传
  收到的同一 `id`，核心保持 `createdAt` 不变——用 Probe 的 `annotatedPdf` + 列表往返断言验证
- **导出对话框**：「导出标注 PDF…」可选全部页 / 当前页 / 自定义页码范围（如 `1,3-5`），
  「包含备注标记」对应 `includeNotes`；核心返回 `includedPages` 后状态栏会说明「导出 N 页」
- **参考文献面板**（06 写作舱）：「参考文献」按钮调 `drafts.bibliography`，列表按正文首次引用排序，
  同一论文的重复 marker 合并为别名；「插入参考文献」把 `\bibitem` 块追加到源码末尾（已存在的 key
  不重复插入，只提示）；「重新编号」先弹确认框，确认后调 `drafts.renumberCitations`、把返回的
  `text` 写回并 `drafts.save`，孤立 marker 用通知列出但不删正文
- **验证**：`dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` → 0 警告 0 错误；
  Probe（demo 环境）**196/196**，默认只读 **120/120**，已删除 SKIP 逻辑——旧核心会让新检查直接失败
  并提示 `copy-core.ps1`。截图由 `artifacts/capture-m34.ps1` 生成：
  `docs/screenshots/m34-annotate.png`（选中态 + 工具条）、`m34-export.png`（页范围面板）、
  `m34-bibliography.png`（真实条目 + 排序提示）

## AI 设置与页面结构细化（M4.1）

M4.1 把「AI 连接」接进 WinUI，但核心保持零网络：`ai.settings` / `ai.saveSettings` 只读写
`settings.json` 的 `ai` 段（provider / baseUrl / model / temperature / maxTokens / enabled），
**API 密钥从不进入核心、settings.json 或日志**。这些 RPC 需要 **core 0.12.0**；旧核心上
AI 卡片给出中文降级提示并禁用保存 / 测试，校园「用 AI 细化」同样提示需要 0.12.0+。

- **AI 卡片的位置**：WinUI 目前没有独立「设置页」（侧栏 00–09 固定），AI 面板放在
  **00 研究工作台**的「原生核心」卡片下方，标题「AI 设置 / M4.1 · 本机密钥」；这是与任务书
  「设置页」的唯一偏差，功能一致。
- **参数**：服务商下拉 DeepSeek / OpenAI / 自定义（OpenAI 兼容）；baseUrl 与 model 文本框；
  temperature / maxTokens 输入框；`enabled` 开关。保存走 `ai.saveSettings`，核心负责校验与
  夹取（provider 枚举、http(s) baseUrl、model 1–120、temperature 0–2、maxTokens 1–32768），
  成功后回填核心返回值；失败显示 `invalid_params` 的中文字段说明。
- **密钥**：`PasswordBox` 只写不显，保存后只显示「已保存密钥（DPAPI，当前用户）· ai-key.bin」。
  加密用 `ProtectedData.Protect(..., DataProtectionScope.CurrentUser)` + 固定 entropy，文件
  `ai-key.bin` 按 `%LOCALAPPDATA%\SciArk` → 当前数据目录 → `%TEMP%\SciArk` 顺序尝试：保存取
  第一个可写目录并清掉旧副本，读取取第一个存在的文件，「清除密钥」删除全部候选。本机这次
  保存落在数据目录（以受限令牌启动时 `%LOCALAPPDATA%\SciArk` 首次写入被拒，回退顺序按设计
  生效），三处文件都已确认不含密钥明文。
- **连接测试**：`连接测试` 用当前（未保存也可）参数 + 已保存密钥 POST
  `{baseUrl}/chat/completions`，`Authorization: Bearer <key>`、`Content-Type: application/json`，
  body `{model,messages,temperature,max_tokens,stream:false}`，60 秒超时；成功后显示
  「连接成功 · 69 ms · 模型 stub-model · tokens 18」与回复片段，失败显示中文原因
  （401 密钥无效或未授权 / 403 无权访问该模型 / 404 地址或模型不存在 / 429 请求过多 /
  5xx 服务端错误 / 超时）。本轮只对 `127.0.0.1:18765` 的本地 stub 测试，未调用任何付费端点。
- **AI 细化页面规则**：校园浏览器「分析页面结构」先跑启发式，再可点「用 AI 细化」。客户端把
  probe 摘要压成严格 JSON（title / url / source、≤10 个 forms 的选择器与输入、≤8 个
  candidates 的选择器 / count / ≤3 条 sampleTitles），**不含正文**，整段 prompt ≤2500 字符；
  模型须回 `{"fields":{<10 个字段名之一>: "<selector>"|null},"notes":"…"}`。客户端只接受
  在 probe 选择器集合里逐字出现过的值，其余字段保留启发式，结果写
  `generatedBy:"ai"` + `aiModel:<model>`；解析失败、0 个可用字段或网络错误时给中文说明并
  **保留原启发式结果**，不会把未经验证的选择器写回。
- **验证**：`dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` → 0 警告 0 错误；
  Probe（demo 环境）**221/221**，默认只读 **144/144**（空数据目录；数据目录里已有校园选择时
  会多一项 `live selected school` 检查 → 145/145，两者均退出码 0），均为 core 0.12.0，已删除
  SKIP / 旧核心兜底；新增 25 项 AI 检查（DTO camelCase、请求体形状、五种状态映射、provider 校验、
  DPAPI 往返、摘要长度与选择器过滤、失败保留启发式、`ai.settings` / `ai.saveSettings` 真实
  RPC 往返）。截图 `docs/screenshots/m4_1-ai-settings.png`（已保存 + 已保存密钥）与
  `m4_1-ai-test.png`（连接成功）；本机桌面为 1440×900 @192 DPI，截图用 `DPIUNAWARE` 以 96 DPI
  运行，故为 **1240×772**，与 M3.4 的 2200×1400（200% DPI）不同。
- **未验证 / 边界**：AI 细化按钮的完整链路没有在真实学校页面上跑过（需要登录态与可写数据
  目录；本轮只验证了同一 `AiClient` 的连接测试、摘要 / 过滤 / 失败保留的探针断言与界面接线），
  因此不声称「已对真实校园页面验证」；连接测试只覆盖 401 的界面显示，403/404/429/5xx 与超时
  由探针的假处理器断言；未实现流式输出、多轮会话、token 计费与模型列表；密钥绑定当前 Windows
  用户 + 本机（DPAPI），换用户或换机不可解密；AI 面板不是独立设置页。

## 计算任务（M4.2）

侧栏「计算任务」页把 Python / R / Shell 脚本作为**可回看的任务记录**跑起来。真正的进度
来自 core 的任务账本（`jobs.create/list/get/update/clear/reconcileInterrupted`，`core 0.13.0`），
WinUI 只负责起进程、收日志、写回状态。

- **运行时探测**：依次尝试 `python`、`py -3`、`Rscript`，显示版本与来源；可在页面里
  手动指定解释器路径并持久化到 `%LOCALAPPDATA%\SciArk\compute.json`（受限主机上同样走
  数据目录 / `%TEMP%` 回退）。
- **提交**：脚本必须位于当前课题目录内（先 canonicalize 再比较前缀），参数按空白与引号
  拆分（不支持管道与重定向），超时 1..86400 s（默认 900）。同一课题同时只跑一个任务，
  页面会说明「已有任务在运行」。
- **运行**：`ComputeJobRunner` 用 `ProcessStartInfo` 起进程、合并 stdout/stderr、按
  250 ms 批量写 `jobs.update.logChunk`（避免每行一次 IPC）；超时与取消都走
  `Kill(entireProcessTree: true)`，退出码与 `succeeded`/`failed`/`cancelled` 一起回写。
- **产物与回看**：结束后扫描 `artifactsDir`（默认 `<project>/jobs/<jobId>/`），写入
  `{name, bytes}`；列表按状态着色，详情页显示完整日志尾部与产物大小；应用启动时调用
  `jobs.reconcileInterrupted`，把上次退出时仍在跑的记录改为 `interrupted`。
- **验证**：`dotnet build` 0 警告 0 错误；Probe 带 demo 数据 **247/247**、默认只读
  **164/164**，新增 26 项（DTO、状态机拒绝、日志截断与 `logBytes`、取消、并发 1、真实
  Python 3.13.18 成功 / 2 s 超时 / 退出码 3 / 取消 / artefacts）。真实任务
  `66059a4a-…`（`scripts/analysis.py --demo 42`，2.0 s，1,226 B 日志，`result.csv` 102 B +
  `summary.json` 142 B，截图 `docs/screenshots/m4_2-running.png`、`m4_2-succeeded.png`）。
- **边界**：本机 PATH 里的 `python` 是 Microsoft Store 存根，验收时用的是 anaconda 路径；
  运行器放在 `SciArk.NativeCore` 而不是 `SciArk.WinUI`，便于探针无界面复用；日志截断的
  「20 万字符」只在探针与单测里构造，真实任务日志都很短；`jobs.get` 未命中返回 `not_found`，
  与早期协议里的 `CORE_NOT_FOUND` 措辞不同但两者都接受。

## 局域网协作（M4.3）

侧栏「协作台」（08）是只读的局域网协作页：发现同网段的其他 SciArk、用 8 位配对码建立授权、
查看已配对设备与审计日志，并通过签名请求读取对方的项目摘要。核心侧契约在
`protocol/native-core-v1.md` 的 “M4.3 additions”（`core 0.14.0`，依旧是 contract 1）。

- **本机身份**：`lan.identity` 首次调用时由核心建一条设备记录（`deviceId` / 名称 /
  创建与更新时间），名称 1–60 字，邮箱与显示名可选（`lan.saveAccount`，邮箱
  `^[^@\s]+@[^@\s]+\.[^@\s]+$`，≤200 字）。账号可随时清除（`lan.clearAccount`）。
- **发现**：`LanDiscoveryService` 在 UDP 47899 上每 3 秒广播一次信标
  （`sciark-lan@1`、设备 ID、名称、可选账号、版本、配对端口、项目数量，≤1200 B，
  不含任何项目标题或内容），同时向 255.255.255.255 与各网卡子网定向广播；接收端忽略自己的
  `deviceId`，15 秒没有新信标即视为离线。`LanPeerTracker` 与 socket 解耦，探针可无网络测试
  自忽略、远端保留与 TTL 过期。
- **配对**：主机的 `LanHostService` 监听 TCP（默认 47900，占用时自动 +1..+10），处理
  `POST /sciark-lan/v1/pair`：把 8 位码交给 `lan.redeemInvite`（核心做常量时间比较、过期/重放
  校验），成功后生成 32 字节随机秘钥、以 DPAPI 加密写入本机，响应
  `{grantId,projectId,projectTitle,role,hostDevice,secret}`。访客端用 `LanGuestClient` 发起配对，
  再 `lan.importGrant` 落本地副本。
- **签名读取**：`GET /sciark-lan/v1/summary?projectId=…` 要求
  `X-SciArk-Grant` / `X-SciArk-Timestamp` / `X-SciArk-Signature`，签名是对
  `grantId + "\n" + timestamp + "\n" + method + "\n" + path(...)` 的
  HMAC-SHA256（hex），时间戳允许 ±300 s。主机依次校验头部、时间、秘钥存在、HMAC、
  项目归属（403）与撤销状态（401），最后返回
  `{project, counts:{papers,drafts,annotations,jobs}, recentDrafts[≤3]}`；只读，不改任何数据。
- **秘钥存储**：`LanSecretStore` 每个授权一个 `lan-secret-<grantId>.bin`，DPAPI
  `CurrentUser` + 熵 `SciArk.LAN.Secret.v1`，候选目录
  `%LOCALAPPDATA%\SciArk\lan` → 数据目录 `lan` → `%TEMP%\SciArk\lan`；撤销授权时删除对应
  文件。秘钥不进 `settings.json`、日志、截图或探针输出。
- **页面**：`Views/LanView.*` 包含身份编辑、附近设备列表（在线/离线 + 「配对」）、手动配对
  （跨网段或被防火墙拦截广播时直接填地址、端口与配对码）、生成配对码（5/10/30/60 分钟，
  只显示一次，1 秒刷新倒计时）、已配对设备（角色徽标、只读摘要、转移所有权、撤销）与审计日志。
  主窗口切换模块走到 `OpenLanPanelAsync()`，会话在首次加载时启动、随页面存活。
- **验证**：`dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` 0 警告 0 错误；
  Probe 带 demo 数据 **276/276**、默认只读 **199/199**。新增 34 项覆盖信标序列化上限与
  proto/app 校验、码表规范化与非法字符、发现自忽略与 15 s 过期、HMAC 篡改拒绝与
  ±300 s 时间窗、DPAPI 往返（密文不出现明文秘钥）、真实回环 `LanHostService` 上的配对成功 /
  错误码 400 / 错误秘钥 401 / 未知授权 401 / 过期时间戳 401 / 跨项目 403 / 未知路径 404，
  以及核心侧 `lan.*` 的身份、命名与邮箱校验、邀请创建（8 位码、5..1440 分钟）、错误码 /
  过期 / 重放、兑换与授权列表、非所有者转移拒绝、撤销幂等、审计事件顺序。
- **证据**：`docs/screenshots/m4_3-pair-code.png`（配对码 + 倒计时）、`m4_3-summary.png`
  （签名读取的只读摘要：文献 2 · 稿件 1 · 批注 2 · 任务 0）、`m4_3-grants.png`（有效授权与
  角色徽标）、`m4_3-audit.png`（邀请 / 兑换 / 导入 / 撤销事件）。截图由
  `artifacts/capture-m43.ps1` 生成：同一实例通过 `127.0.0.1:47900` 手动配对到自身，配对交换、
  DPAPI 落盘与签名摘要都走真实的 `LanHostService`，不出本机。
- **偏差**：协议写的是 `POST /sciark-lan/v1/pair` 与 `GET …/summary`，没有规定服务端实现，
  这里用 `TcpListener` + 最小 HTTP/1.1（单请求、`Connection: close`）而不是 `HttpListener`：
  Windows 上通配前缀 `http://+:port/` 需要管理员 URL ACL，而 `localhost` 前缀无法被局域网
  访问；请求体同时接受 `Content-Length` 与 `Transfer-Encoding: chunked`（.NET 的
  `JsonContent` 默认分块）。配对请求里的 `account` 形状协议未细化，客户端发送
  `{email,displayName}` 并原样转给 `lan.redeemInvite`。摘要里的批注数按前 100 篇文献累加
  （核心没有聚合统计方法），任务数受 `jobs.list` 200 条上限约束；只有当前窗口打开的课题
  能返回摘要，其他授权课题返回 404（页面对应提示）。
- **边界**：明文 HTTP，配对码与摘要内容在同网段可被抓包观察；秘钥在配对交换里交给访客，
  安全性依赖 DPAPI 与局域网信任；信标会泄露设备名、可选账号、版本与项目数量（不含标题与
  内容）；只做发现 / 配对 / 只读摘要，没有文件、批注或草稿同步；主机能力仅桌面端（Android
  侧只发现、加入与读取）；Windows 主机同账号不同用户或换机后无法解密已保存的秘钥；不做
  IPv6、TLS、二维码或跨三层网络的发现，`SCIARK_LAN_*` 未提供端口覆盖的环境变量。

## 核心缺失时的行为

`sciark_core.dll` 不存在或加载失败时：

- 启动页状态胶囊显示「NativeCore 未安装 / 加载失败」，下方金色提示给出原因和全部搜索路径，
  可一键复制路径或「重新检测核心」
- 「新建课题 / 打开 .sciarkproj」仍可点开；提交时在表单内显示明确错误，而不是静默失败
- 窗口与最近课题区保持可用；`SciArk.NativeCore.Probe` 对此有专门的降级断言

不会出现“窗口直接消失”或未处理异常对话框；启动期未处理异常会写
`%LOCALAPPDATA%\SciArk\winui.log` 并只弹一次说明对话框。

## 解决方案结构

```
platforms/windows/
├─ SciArk.Windows.sln
├─ build.ps1                # dotnet build 封装
├─ copy-core.ps1            # 部署 sciark_core.dll 到输出目录
├─ SciArk.NativeCore/       # 无 UI 依赖的契约 + P/Invoke 客户端（可被探针/其他壳复用）
│  ├─ NativeCoreClient.cs   #   JSON 信封、DllImportResolver、Probe、类型化方法
│  ├─ CoreContracts.cs      #   ProjectSummary / Settings / Bootstrap / Create / M2 雷达、文献库与 PDF 元数据
│  ├─ PdfContracts.cs       #   papers.importPdf / papers.pdf 的导入结果与本机附件模型
│  ├─ DraftContracts.cs     #   drafts.list/get/save 的草稿、章节、保存请求模型
│  ├─ LatexContracts.cs     #   latex.status / latex.compile 的状态、错误与编译结果模型
│  ├─ DraftM32Contracts.cs  #   模板、版本快照、恢复与 BibTeX 结果模型
│  ├─ AnnotationContracts.cs #  papers.annotations / annotatedPdf 与 drafts.citations 的 M3.3 模型
│  ├─ CampusContracts.cs    #   campus.* 学校 / 选择 / 页面结构模型（M2.4 / M2.5）
│  ├─ CampusSession.cs      #   来源白名单、登录闸门与客户端本地登录状态（M2.3.0，无 UI 依赖）
│  ├─ AiContracts.cs        #   ai.settings / ai.saveSettings DTO、聊天请求与校验（M4.1）
│  ├─ AiKeyStore.cs         #   DPAPI 当前用户加密的 ai-key.bin 候选目录读写（M4.1）
│  ├─ AiClient.cs           #   OpenAI 兼容 /chat/completions 客户端、状态映射与 60s 超时（M4.1）
│  ├─ AiRefinement.cs       #   probe 摘要、严格 JSON 提示与选择器过滤（M4.1）
│  ├─ NativeCoreExceptions.cs #  code/message/method + error.data
│  ├─ DataDirectoryPreference.cs # 可写数据目录偏好与环境变量
│  ├─ ProjectFileReader.cs  #   .sciarkproj 描述符校验
│  └─ NativeCoreStatus.cs   #   状态模型（Unknown/Ready/MissingLibrary/Failed）
├─ SciArk.NativeCore.Probe/ # 无头验证：合约、降级路径、项目文件解析、papers/drafts/latex/PDF 往返
└─ SciArk.WinUI/
   ├─ Styles/Theme.xaml     # paper/pine 调色板、字体、Light 主题覆盖
   ├─ Styles/Controls.xaml  # 文本/卡片/按钮/输入控件样式
   ├─ Views/LaunchPage.*    # 启动页 + 新建课题浮层 + 存储恢复面板
   ├─ Views/WorkspacePage.* # 工作区壳（248px 侧栏 + 00 工作台含 AI 设置 + 02 文献雷达 / 文献库 / 校园 + 06 写作舱）
   ├─ Views/CampusView.*    # 02 校园认证：学校检索、当前学校卡片、在应用内登录与会话状态、33 个校园源
   ├─ Views/CampusBrowserView.* # 应用内 WebView2 校园浏览器：来源白名单 / 登录状态、提取文献 / 分析页面结构
   ├─ Views/WritingCabinView.* # 06 写作舱：草稿列表、LaTeX/章节编辑、模板、自动保存、版本、引用、编译预览
   ├─ Views/PdfAnnotatorView.* # 02 PDF 标注阅读器：本机渲染页面 + 标注层、按页列表、导出标注 PDF
   ├─ Models/UiText.cs      # 中文枚举标签、相对时间、导航参数
   ├─ Models/LiteratureItems.cs # 雷达结果 / 已收入文献 / 来源报告行模型
   ├─ Models/CampusItems.cs # 学校行 / 校园源行 / 页面结构与选择器行模型
   ├─ Models/DraftItems.cs  # 草稿列表行 / 章节行 / 本地字数估算
   ├─ Models/DraftM32Items.cs # 模板行 / 版本行模型
   └─ Models/AnnotationItems.cs # 标注分组行 / 引用节点行模型
```

## 验证

```powershell
# 无头契约 / 降级探针
dotnet run --project platforms\windows\SciArk.NativeCore.Probe

# 可选：在一次性数据目录里跑 papers / drafts / 排版往返（会创建临时课题与草稿）
$env:SCIARK_CORE_DLL = '<repo>\core\target\release\sciark_core.dll'
$env:SCIARK_DATA_DIR = '<scratch dir>'
$env:SCIARK_PROBE_LIBRARY = '1'
$env:SCIARK_PROBE_LATEX = '1'
$env:SCIARK_PROBE_LATEX_CTEX = '1'
$env:SCIARK_PROBE_LATEX_TMP = '<scratch dir>\native-temp'
$env:SCIARK_PROBE_DEMO = '1'   # 额外造一个带两篇文献与一个 PDF 附件的演示课题，供写作舱 / PDF 截图使用
$env:SCIARK_TECTONIC = '<repo>\resources\tectonic\tectonic.exe'
$env:SCIARK_TECTONIC_CACHE = '<repo>\resources\tectonic\cache'
dotnet run --project platforms\windows\SciArk.NativeCore.Probe

# 退出码：0 = 全部通过；1 = 断言失败；2 = 核心未部署（其余检查通过，属预期）
```

探针覆盖：版本与 `contract == 1`、bootstrap 形状、列表一致性、设置读取、未知方法错误、
缺失课题错误、`.sciarkproj` 往返解析与错误格式拒绝、核心缺失时的搜索路径与可操作提示，
以及 M2 的 `storage_error.error.data`（目录/库文件/`storage.kind/writable/dbExists`/最近项目）、
`DataDirectoryPreference` 的可写校验与环境变量路由、可写目录重试后 bootstrap 成功、
`literature.sources` / `literature.search` 在 M1 核心上的 `unknown_method` 降级（M2 核心上为可用性检查）、
`PaperSummary` / `PaperListResult` 对缺省字段的容忍，以及 `papers.list` 的参数校验、
未知课题的空库行为与（设置 `SCIARK_PROBE_LIBRARY=1` 时的）导入 → 列表 → 重复导入 → limit/offset 往返。
M3 的 drafts 检查：`DraftSaveRequest` 不发送服务端字段（`id` 为空时不发 id、不发时间戳和字数）、
`DraftListResult` / `DraftDocument` 的 JSON 形状、0.3 核心上的 `unknown_method` 降级，以及
`SCIARK_PROBE_LIBRARY=1` 时 `drafts.save`（两章 + LaTeX）→ `drafts.list` → `drafts.get` →
无 id 取最新 → 带 id 原位更新的完整往返。
M3.1 的排版检查：`LatexStatus` / `LatexCompileResult` 的 JSON 形状（失败编译的 `line` 与 `log`、
只有成功才带 `pdfBase64`）、`latex.status` 的 `engine` / `binary` / `available` / `reason` 一致性、
空 source 的 `invalid_params`、0.4.0 核心上的 `unknown_method` 降级；设置
`SCIARK_PROBE_LATEX=1` 时用本机 Tectonic 真实编译最小 article，设置 `SCIARK_PROBE_LATEX_CTEX=1`
时再编译一份 ctexart 中文文档；`SCIARK_PROBE_LATEX_TMP` 可模拟应用运行时覆盖 `TMP` / `TEMP`。
M3.2 的写作工具检查：`DraftTemplateListResult` / `DraftVersionListResult` / `BibtexResult` 的 JSON
形状、`drafts.templates` 固定顺序与字段、0.4.1 核心上的 `unknown_method` 降级；设置
`SCIARK_PROBE_LIBRARY=1` 时创建一次性课题 → 按 `ctexart-zh` 保存草稿 → `drafts.snapshot` →
`drafts.versions` → 修改后用 `drafts.restore` 恢复标题 / 章节 / 模板、再确认历史仍保留 →
导入两篇文献 → `papers.bibtex` 空 ids 与两篇 ids 的键唯一性与 `thebibliography` 形状。设置
`SCIARK_PROBE_DEMO=1` 时再创建一个带两篇文献的「城市河流微塑料的沉降通量」课题，供
`artifacts/capture-writing-m32.ps1` 截取模板 / 引用 / 版本 / 恢复界面；其中第一篇文献还会通过
`papers.importPdf` 挂上一个内联生成的最小 PDF，供 `artifacts/capture-m22.ps1` 截取文献库徽标与
应用内查看器。
M2.2 的 PDF 附件检查：`PdfImportResult` / `PaperPdfResult` / `PaperListResult.hasPdf+pdfSize` 的
JSON 形状、0.5.0 核心上的 `unknown_method` 降级；设置 `SCIARK_PROBE_LIBRARY=1` 时创建一次性课题 →
导入一个真实最小 PDF → `papers.list` 的 `hasPdf` / `pdfSize` 一致 → `papers.pdf` 返回存在的
本机文件 / 大小 / `.pdf` 文件名 → 同 DOI 再导入得到 `duplicate:true` 且 paper 行数不变 →
未知 paper id 报错。
M2.4 / M2.5 的校园检查：`CampusSchoolSummary` / `CampusSchoolDetail` / `CampusSchoolSelection` /
`CampusPageProbe` / `CampusPageSchema` 的 JSON 形状与本地参数校验；真实入口库上的
`campus.searchSchools` 查询回显、精确校名优先、access / vpn / CARSI / 入口数量字段；`campus.school`
的 33 个模板（`campus-db-1` 起于该校 WebVPN）与未知学校的 `not_found`；只读的
`campus.proposePageSchema` 在合成 probe 上产出 10 个选择器、稳定 `page-` id、置信度与启发式中文
notes，登录墙会降低置信度并给出提示；设置 `SCIARK_PROBE_LIBRARY=1` 时再做 `campus.applySchool` →
`campus.selectedSchool` 回读、`campus.savePageSchema` 存储与按 id 更新、`campus.pageSchemas` 列表、
id / 选择器 / confidence 归一化、`campus.deletePageSchema` 删除与未知 id 空操作往返。
M2.3.0 的校园登录检查（全部无头、不联网、不落真实凭据）：`CampusOriginAllowlist` 从合成
`literature.campusSources` + 选中学校（根域名 `qust.edu.cn`、WebVPN 主机、模板 / 入口）派生后，
允许来源检索页与学校子域、拒绝无关来源与非 http(s)、忽略无 URL 的 manual 源、中文拒绝原因，
且用 `campus.school` 详情派生与用选择派生结果一致；`CampusLoginGate` 的允许 / 登录墙 / 验证码 /
越界 / 非 http / `about:blank` / 无 probe 七种结果；`CampusSessionStore` 写入 scratch
`campus-session.json` → 回读 → 断言 JSON 恰好四个键、无 cookie/token/password 字样、origin 去掉
路径与查询、sourceId 往返、拒绝未知状态与非 http 的已登录 origin；`CampusSessionPolicy` 新鲜确认 =
已登录、9 小时前 = 已过期、被拦截记录 = 被拦截、无记录 / 未知状态 = 未登录；`clear` 删除文件、
损坏 JSON 失败关闭；`CampusWebProfile.TryDeleteProfileDirectory` 在一次性 `*-campus-webview-*`
目录上真实删除，并拒绝对 `campus-webview` 之外的路径动手。循环不写 `%TEMP%`（本机探针子进程写
`%TEMP%` 会被拒绝），scratch 放在探针输出目录的 `probe-scratch/` 并在 `finally` 清理。

M3.3 的标注与结构化引用检查：`PaperAnnotation` 的归一化几何解析与 `ToWire`（只发客户端拥有的字段，
墨迹不带 `rect`、新建不带 `id`）、`papers.annotations` 空列表形状、`AnnotatedPdfResult` 的
`path/pages/annotations`、`CitationNode` 的 marker / key / 前缀 / 定位解析、`CitationSaveRequest.ToWire`
只发非空字段，以及 0.9.0 核心上两条 `unknown_method` 降级；设置 `SCIARK_PROBE_LIBRARY=1` 时再走
`papers.saveAnnotation` → `papers.annotations` → `papers.annotatedPdf`（文件存在、页数、绘制数）→
`papers.deleteAnnotation` 往返，并确认 `drafts.saveCitation` 对未知草稿报错。设置
`SCIARK_PROBE_DEMO=1` 时演示课题里会种一条荧光笔与一条备注标注（`SCIARK_PROBE_DEMO_PDF` 可换成
`artifacts/probe-paper.pdf` 这样的 3 页真实 PDF），供 `artifacts/capture-m33.ps1` 截图。

M4.1 的 AI 检查：`AiSettings` 的 camelCase 键、默认值与缺省字段解析；`AiChatRequest` 的 body
恰好是 `model` / `messages` / `temperature` / `max_tokens` / `stream=false`，不含密钥或 `apiKey`；
假处理器断言 `POST http://127.0.0.1:18765/v1/chat/completions` 与 `Authorization: Bearer`，并解析
`choices[0].message.content` / `usage`；401 / 403 / 404 / 429 / 500 的中文映射；provider / baseUrl /
model 预检与 `Normalize` 的夹取；`ai-key.bin` 候选目录顺序与 DPAPI 加密往返（密文不含明文）；
probe 摘要 ≤2500 字符且绝不含正文、只接受 probe 中出现过的选择器、0 个可用字段时返回启发式同一
引用并给出中文说明；设置 `SCIARK_PROBE_LIBRARY=1` 时再走 `ai.settings` → `ai.saveSettings` →
读回 → 非法 provider 的 `invalid_params` 往返，并在 `finally` 恢复原设置。密钥只写入本机
`ai-key.bin`，任何检查都不访问付费端点。

界面截图见 [`docs/screenshots/`](docs/screenshots/)（本机 200% DPI，按 1240×820 逻辑尺寸截取）：

- [启动页：核心就绪与最近课题（截图时核心 0.2.0）](docs/screenshots/launch.png)
- [新建课题浮层](docs/screenshots/new-project.png)
- [工作区壳（00 研究工作台）](docs/screenshots/workspace.png)
- [存储错误：结构化 `error.data` + 可写目录恢复面板](docs/screenshots/storage-error.png)
- [文献雷达：Crossref / OpenAlex 真实检索结果](docs/screenshots/radar.png)
- [文献雷达：勾选后收入当前课题](docs/screenshots/radar-import.png)
- [已收入文献库：收入后的课题库总数与文献列表](docs/screenshots/library.png)
- [写作舱：0.4.0 核心下已保存的草稿、LaTeX 源码编辑器与保存状态](docs/screenshots/writing.png)
- [写作舱排版预览：0.4.1 核心 + 本机 Tectonic 编译出的真实中文 PDF](docs/screenshots/writing-compile.png)
- [写作舱模板选择器（M3.2）：四套 `drafts.templates` 模板](docs/screenshots/native/winui-writing-m32-templates.png)
- [写作舱引用插入（M3.2）：`papers.bibtex` 生成的 `\cite` 与唯一参考文献块](docs/screenshots/native/winui-writing-m32-citation.png)
- [写作舱版本历史（M3.2）：带说明的快照、字数与时间](docs/screenshots/native/winui-writing-m32-versions.png)
- [写作舱恢复确认（M3.2）：说明恢复前自动快照](docs/screenshots/native/winui-writing-m32-restore.png)
- [写作舱恢复完成（M3.2）：历史保留、标题恢复、恢复前快照入列](docs/screenshots/native/winui-writing-m32-restored.png)
- [已收入文献库 PDF 徽标（M2.2）：导入 PDF 按钮、`PDF · 601 B` 与「打开 PDF」](docs/screenshots/m22-library.png)
- [应用内 PDF 查看器（M2.2）：WebView2 阅读 `papers.pdf` 返回的本机附件副本](docs/screenshots/m22-viewer.png)
- [FileOpenPicker 导入 PDF（M2.2）：导入成功提示、`PDF · 591 B` 徽标与新文献行](docs/screenshots/m22-import.png)
- [PDF 标注阅读器（M3.3）：`papers.annotations` 的两条标注、按页列表与「导出标注 PDF」](docs/screenshots/m33-annotate.png)
- [写作舱结构化引用（M3.3）：`drafts.citations` 节点、`[P2]` marker 与源码对照](docs/screenshots/m33-citations.png)

实测记录（2026-11-22，.NET SDK 9.0.321，M2.2 使用 `sciark_core.dll` **0.6.0** / contract 1，
`12,053,658` 字节，SHA256 `CB24BCD9F66E5C78F4ECBF48B265B721D99BB48E8E8ADCE58FE346ADEFA46938`；
M2.4 / M2.5 的行使用 `sciark_core.dll` **0.9.0**（`15,270,129` 字节，2026-11-22 构建）；
M3.3 使用 `sciark_core.dll` **0.10.0**（`17,375,076` 字节，SHA256
`da9ff630bc90c705b02daa9e6cfb0bcc22099cd9239c0c7e753d3017d4bbcf11`）；
M3.4 使用 **0.11.0**（`17,485,005` 字节，SHA256 前 12 位 `AF4E0DC57C50`，`core.version` 返回 0.11.0 / contract 1）；
M4.1 使用 **0.12.0**（`17,524,421` 字节，SHA256 `D10486CE938A…`，三处部署的 DLL 哈希一致）；
M3.2 / M3.1 / M3 的 0.5.0 / 0.4.1 / 0.4.0 记录保留在表中）：

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| 项目构建 | `dotnet build SciArk.WinUI\SciArk.WinUI.csproj -p:Platform=x64` | 0 警告 0 错误（全量约 14s，增量 5s） |
| 解决方案构建 | `dotnet build SciArk.Windows.sln -p:Platform=x64` | 0 警告 0 错误 |
| 探针（core 0.4.0） | `$env:SCIARK_CORE_DLL=<0.4.0 dll>; $env:SCIARK_DATA_DIR='<可写目录>'; $env:SCIARK_PROBE_LIBRARY='1'; dotnet run --project SciArk.NativeCore.Probe` | **54/54 通过，退出码 0**；含 `drafts.save`（两章 + LaTeX）→ `list` → `get` → 无 id 取最新 → 原位更新，以及 `papers.list` 往返 |
| 探针（core 0.4.1 + 排版） | 同上再加 `SCIARK_PROBE_LATEX='1'`、`SCIARK_PROBE_LATEX_CTEX='1'`、`SCIARK_PROBE_LATEX_TMP='<scratch>\native-temp'`、`SCIARK_TECTONIC`、`SCIARK_TECTONIC_CACHE` | **64/64 通过，退出码 0**；`papers` 12 项 + `drafts` 11 项 + `latex.status` / 空 source 校验 / 真实编译最小 article / ctexart 中文文档 |
| 探针（core 0.4.0 排版降级） | 0.4.0 DLL + `SCIARK_PROBE_LATEX='1'` | 39/39 通过；`latex.*` 为 JSON `unknown_method`，界面显示金色提示并禁用编译 |
| 探针（core 0.5.0 + M3.2） | `SCIARK_CORE_DLL=<0.5.0 dll>`、`SCIARK_DATA_DIR='<scratch>'`、`SCIARK_PROBE_LIBRARY='1'`、`SCIARK_PROBE_DEMO='1'` | **76/76 通过，退出码 0**；含 `drafts.templates` / `snapshot` / `versions` / `restore`、`papers.bibtex` 两篇键唯一与 `thebibliography`，以及演示课题两篇文献 |
| 探针（core 0.6.0 + PDF） | `SCIARK_CORE_DLL=<0.6.0 dll>`、`SCIARK_DATA_DIR='<scratch>'`、`SCIARK_PROBE_LIBRARY='1'`、`SCIARK_PROBE_DEMO='1'` | **88/88 通过，退出码 0**；含 `papers.importPdf` 新论文 + 附件、重复 DOI 复用同一 paper、`papers.list` 的 `hasPdf` / `pdfSize`、`papers.pdf` 的路径 / 大小 / 文件名、未知 paper 报错，以及演示课题的 PDF 挂载 |
| 探针（core 0.11.0 + M3.4） | `SCIARK_DATA_DIR=artifacts\data-m33`、`SCIARK_PROBE_LIBRARY='1'`、`SCIARK_PROBE_DEMO='1'`、`SCIARK_PROBE_DEMO_PDF=artifacts\probe-paper.pdf` | **196/196 通过，退出码 0**（默认只读 **120/120**，无 SKIP）；M3.3 十项之外新增 `papers.annotatedPdf` 的 `pages` 子集 / `includedPages` / `includeNotes`、`drafts.bibliography`（首次出现排序、别名合并、`thebibliography` 与 `plainText`）、`drafts.renumberCitations`（重排、映射、孤立标记、未保存草稿不报错），以及标注同 id 更新的 `createdAt` 断言 |
| 标注阅读器 | 02 → 已收入文献 → 打开 PDF → 「标注阅读」 | 3 页 PDF 逐页渲染，荧光笔金带与页边备注点来自核心（`2 条标注`），右栏按页列表 + 跳转 / 清空 / 导出标注 PDF（截图 `m33-annotate.png`） |
| 结构化引用 | 06 → 写作舱 → 插入引用 → 插入 [P#] | `drafts.saveCitation` 返回 `[P2]`，源码末尾插入 marker，面板显示「结构化引用 1 条」与删除按钮（截图 `m33-citations.png`） |
| 探针（core 0.5.0 PDF 降级） | 0.5.0 DLL、`SCIARK_PROBE_LIBRARY=0` | **51/51 通过，退出码 0**；`papers.importPdf` / `papers.pdf` 为 JSON `unknown_method`，界面显示金色「需要 core 0.6.0」提示，导入按钮禁用 |
| 文献库 PDF 徽标 | 02 → 已收入文献（演示课题，一篇带附件） | `PDF · 601 B` 绿色徽标、行内「打开 PDF」、「导入 PDF」按钮；`papers.list` 返回 `hasPdf:true` / `pdfSize:601`（截图 `m22-library.png`） |
| 应用内 PDF 查看 | 02 → 已收入文献 → 打开 PDF | 调用 `papers.pdf` 后 WebView2 显示本机附件副本（`SciArk M2.2 PDF attachment`），标题显示存储文件名 / 大小 / 「本机附件副本」，关闭按钮可用（截图 `m22-viewer.png`） |
| FileOpenPicker 导入 PDF | 02 → 已收入文献 → 导入 PDF → 选择本机 PDF | 系统文件选择器选中 `.pdf` 后调用 `papers.importPdf`；界面提示「已导入「m22-import-fixture」（PDF 591 B），文献库已刷新」，新行显示 `PDF · 591 B` 徽标与「打开 PDF」，库计数 3（截图 `m22-import.png`） |
| 写作舱模板选择器 | 06 → 「从模板新建」 | 四套模板卡片（English Article / 中文期刊论文 / Research Report / IEEE Conference Paper）与「使用」按钮；`使用模板 中文期刊论文` 创建 ctexart 草稿 |
| 写作舱自动保存 + 引用 | 模板创建 → 改标题 → 插入引用 → 选中 River microplastics → 插入 | 状态行「已插入 \cite{wei2024river}，并补充 1 条参考文献条目」；LaTeX 源码含 `\cite{wei2024river}` 与唯一 `\section*{References}` / `thebibliography`；页脚「已保存 … · 自动保存」 |
| 写作舱版本历史 | 版本历史 → 输入说明「初稿快照」→ 创建快照 | 列表显示「初稿快照 · 0 字 · 刚刚 · 短 id」；恢复按钮与「恢复前会自动创建快照」说明可见 |
| 写作舱恢复 | 快照「恢复演练前」→ 改标题 → 选「初稿快照」→ 恢复 | 历史变为 3 条（含恢复前自动快照）；标题恢复为原值；状态「已恢复到「初稿快照」；恢复前的文字保存在「恢复前自动快照」」 |
| 解决方案构建（M3.2 最终） | `dotnet build SciArk.Windows.sln -p:Platform=x64` | 0 警告 0 错误 |
| 探针（core 0.3.0 降级） | 同上，DLL 换回 0.3.0、`SCIARK_PROBE_LIBRARY=0` | 35/35 通过，退出码 0；`drafts.*` 为 JSON `unknown_method`，界面显示金色降级提示且不伪造保存 |
| 探针（核心未部署） | 移走 `sciark_core.dll` 后同上 | 降级检查通过，退出码 2（属预期） |
| 运行（默认目录） | `SciArk.WinUI.exe` | 核心 0.4.1 就绪；`%APPDATA%\SciArk\sciark.db` 只读 → 结构化存储面板 + 最近记录兜底 |
| 运行（可写目录） | `SCIARK_DATA_DIR=<writable>` | 最近课题可打开；工作台显示核心 0.4.1 / contract v1 |
| 写作舱空态 | 新课题 → 06 | 「这个课题还没有草稿」+「新建空白草稿」；`drafts.list` 返回空数组 |
| 写作舱保存（M3 记录） | 新建空白草稿 → 填标题 / LaTeX / 章节正文 → 保存 | 一次 `drafts.save` 创建并回写；列表显示 `80 字 · 1 章节`，页脚 `已保存 2026-11-21 19:27 · 80 字（核心） · 1 章节`；该轮未调用编译 |
| 写作舱重载 | 重启进程 → 打开同一课题 → 06 | 自动 `drafts.list` + `drafts.get`；1 份草稿、80 字、章节正文可见，未误标「未保存」 |
| 编译预览成功 | 06 → 编译预览 → 开始编译（ctexart 中文三节，Tectonic 0.15.0） | `排版成功`；`引擎 tectonic · 1.5 秒 · PDF 43 KB · 编译于 20:40:13`；WebView2 显示真实 PDF；截图 `writing-compile.png` |
| 编译失败保留预览 | 同一草稿输入 `\undefinedmacrohere` 后再次编译 | `排版失败`，红色 `第 3 行：Undefined control sequence` + 展开的 Tectonic 日志；上一次成功 PDF 仍在预览中；草稿未保存、页脚显示「● 未保存」 |
| 临时目录 / 清理 | 编译后离开工作区或重启 | `%TEMP%` 下被拒绝后自动使用 `SCIARK_DATA_DIR\native-temp`；旧预览 PDF 在重开写作舱时清理，强杀进程留下的 1 个文件也会在下次打开时删除 |
| 文献雷达 | 检索 `microplastic sedimentation`（M2 记录，0.3.0 DLL） | Crossref 20 条 / OpenAlex 20 条，合并重复 5 条，约 2.4–4.7s |
| 收入 | 勾选 1 条 → 收入当前课题（M2 记录，0.3.0 DLL） | 雷达结果保留；`已收入 1 篇，重复 0 篇；当前课题库中共 1 篇，本次会话累计收入 1 篇。` |
| 文献库重载 | 重新启动进程 → 打开同一课题 → 02（M2 记录，0.3.0 DLL） | 未检索也显示 `共 1 篇` 与已存文献行（`papers.list` 从库重载） |
| 空文献库 | 新建课题 → 02（M2 记录，0.3.0 DLL） | `共 0 篇` + 「还没有收入文献。检索后勾选结果并点击「收入当前课题」…」 |
| 解决方案构建（M2.5 最终） | `dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` | **0 警告 0 错误**（7.05s，core 0.9.0 DLL 已在输出目录） |
| 探针（core 0.9.0 + 校园 / 页面结构） | `SCIARK_CORE_DLL=<0.9.0 dll>`、`SCIARK_DATA_DIR='<workspace scratch>'`、`SCIARK_PROBE_LIBRARY='1'`、`SCIARK_PROBE_DEMO='1'` | **120/120 通过，退出码 0**；21 项校园检查全 PASS，含学校检索 / 精确排序 / 33 模板 / CARSI、propose 选择器与登录墙、apply → selectedSchool、save → upsert → list → normalize → delete 往返 |
| 探针（core 0.9.0，默认只读） | 同上但不设置 `SCIARK_PROBE_LIBRARY` | **69/69 通过，退出码 0**；校园只读检查全 PASS，apply / schema 写入往返按 NOTE 跳过 |
| 解决方案构建（M2.3.0 最终） | `dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` | **0 警告 0 错误**（20.41s，core 0.9.0 DLL 已在输出目录） |
| 探针（core 0.9.0 + 校园登录，M2.3.0） | `SCIARK_PROBE_LIBRARY='1'`、`SCIARK_PROBE_DEMO='1'`、`SCIARK_DATA_DIR='<repo>\.research\probe-scratch-m230'`，运行重新构建的 `SciArk.NativeCore.Probe\bin\Debug\net9.0\SciArk.NativeCore.Probe.exe` | **154/154 通过，退出码 0**；新增 M2.3.0 段 50 项全 PASS：白名单派生 / 允许 / 拒绝 / 中文原因、闸门七态、session 四字段白名单与无凭据断言、状态机四态、clear / 损坏 JSON / profile 目录真实删除 |
| 探针（core 0.9.0，默认只读，M2.3.0） | 同上但不设置 `SCIARK_PROBE_LIBRARY` / `SCIARK_PROBE_DEMO` | **104/104 通过，退出码 0**；M2.3.0 只读检查全 PASS，写入往返按 NOTE 跳过 |
| 应用内登录（M2.3.0，真实界面） | 02 校园 → 在应用内登录 → 打开浮层 | **本轮未做真实学校 SSO 手动验证**（只做了构建 + 无头探针）；界面路径、白名单拦截、会话状态与清除逻辑见下方「已知限制」 |
| 探针（core 0.12.0 + M4.1） | `SCIARK_DATA_DIR=platforms\windows\.probe-data-m41`、`SCIARK_PROBE_LIBRARY='1'`、`SCIARK_PROBE_DEMO='1'`，运行 `SciArk.NativeCore.Probe.exe` | **221/221 通过，退出码 0**；含 AI 25 项与 `ai.settings` / `ai.saveSettings` 真实 RPC 往返 |
| 探针（core 0.12.0，默认只读，M4.1） | 同上但去掉 `SCIARK_PROBE_LIBRARY` / `SCIARK_PROBE_DEMO`（空数据目录） | **144/144 通过，退出码 0**（复用已有校园选择的数据目录时 145/145，多一项 `live selected school` 检查） |
| AI 设置面板（M4.1，真实界面） | 00 → AI 设置 → 自定义 baseUrl / model / 参数 → 保存 | 「设置已保存到 settings.json（不含密钥）。 密钥已用 DPAPI 加密保存到本机。」；`settings.json` 的 `ai` 段无密钥，`ai-key.bin` 230 B 且无明文（截图 `m4_1-ai-settings.png`） |
| AI 连接测试（M4.1，真实界面） | 同一面板 → 连接测试（本地 stub `127.0.0.1:18765`） | 「连接成功 · 69 ms · 模型 stub-model · tokens 18 / 回复：pong from stub · request 13」；stub 日志含 POST、Bearer 与 `max_tokens` / `stream:false`（截图 `m4_1-ai-test.png`）；`stub-401` 显示中文 401 |
| AI 细化选择器过滤（M4.1） | 无头探针（真实校园页面未跑） | 只接受 probe 中出现过的选择器；0 个可用时返回原启发式并给出中文说明 |
| 探针（core 0.13.0 + M4.2） | `SCIARK_DATA_DIR=<repo>\.research\probe-m42`、`SCIARK_PROBE_LIBRARY='1'`、`SCIARK_PROBE_DEMO='1'`，运行 `SciArk.NativeCore.Probe.exe` | **247/247 通过，退出码 0**；新增 26 项：DTO、状态机非法转换、日志批次与 `logBytes`、取消、并发 1、真实 Python 3.13.18 的成功 / 2 s 超时 / 退出码 3 / 取消 / 产物扫描 |
| 探针（core 0.13.0，默认只读，M4.2） | 同上但去掉 `SCIARK_PROBE_LIBRARY` / `SCIARK_PROBE_DEMO`（空数据目录） | **164/164 通过，退出码 0**；写操作按 NOTE 跳过 |
| 计算任务（M4.2，真实界面） | 侧栏「计算任务」→ 选择 `scripts/analysis.py`、参数 `--demo 42` → 运行 | 2.0 s 完成，`result.csv` 102 B + `summary.json` 142 B，日志 1,226 B（截图 `m4_2-running.png`、`m4_2-succeeded.png`） |

> 本机默认数据目录 `%APPDATA%\SciArk` 的 `sciark.db` 当前只读，因此实际运行会走
> `storage_error` 恢复路径（核心 M2 会返回 `error.data`，客户端显示目录、库文件、可写性、
> 数据库是否存在与最近项目）；用 `SCIARK_DATA_DIR` 指向可写目录即可验证正常启动路径。
> 文献雷达已用核心 M2 DLL 做过真实联网检索与收入验证；无外网时核心仍返回 `ok:true`，
> 界面按 `reports` 逐来源显示失败原因。

## 调试辅助（仅 Debug）

无需部署核心即可检查界面：

```powershell
$env:SCIARK_WINUI_PREVIEW='form'      # 打开新建课题浮层
$env:SCIARK_WINUI_PREVIEW='workspace' # 用合成课题进入工作区壳
$env:SCIARK_WINUI_PREVIEW='radar'     # 直接进入 02 文献雷达
$env:SCIARK_WINUI_PREVIEW='writing'   # 直接进入 06 写作舱
```

Release 构建不包含这些分支。

## 已知限制 / 后续

- 未做 MSIX 打包；`WindowsPackageType=None` + `WindowsAppSDKSelfContained=true`，依赖 .NET 9 运行时
- `SCIARK_WINUI_PREVIEW` 是 Debug 专用；发布构建不包含
- 文献库当前一次读取最近 200 篇（`limit=200, offset=0`）；核心的 `papers.list` 已支持分页，
  界面暂未做翻页，超过 200 篇时会明确显示「共 N 篇 · 显示最近 200 篇」
- PDF 附件（M2.2）：只支持单文件 `.pdf`（上限 50 MiB，由核心校验），不做批量导入、重命名、
  删除附件或全文检索；查看器复用 WinUI 的 WebView2（需要系统 WebView2 运行时），关闭预览即
  释放文件占用，附件本身由 NativeCore 保存在 `<dataDir>/attachments/`，客户端不复制第二份
- 写作舱（M3.2）：LaTeX 源码 / 章节内容可编辑并由核心持久化；模板、1.5 秒自动保存、版本
  快照与恢复、引用插入均已接通。排版预览依赖本机 Tectonic（通过 `SCIARK_TECTONIC` /
  `SCIARK_TECTONIC_CACHE` 指定，未内嵌引擎），首次编译需要网络下载宏包；`.docx` 导出与协作
  尚未实现；草稿列表一次读取核心返回的全部草稿、版本历史最多 30 条，暂未分页
- 编译失败的完整日志只显示在界面中，不落盘；临时 PDF 的清理是 best-effort（WebView2 仍占用时
  会在下次打开写作舱时删除），不写入项目目录、不上传源码
- 01 研究航图 / 03 方案设计仍是占位页（M2/M3）；04–09 等 M3/M4
- 校园认证（M2.4 / M2.5）：清除选择只影响当前窗口（core 0.9.0 没有 clear 写入方法），重启会恢复
  上次选择；页面结构只做启发式建议，不自动填写或提交页面；登录、CARSI / WebVPN 跳转与验证码流程
  依赖学校页面本身。本次只做了构建与无头探针验证，**没有在真实窗口里逐校点击验证**，也没有校园 UI
  自动化测试；提取结果依赖页面 DOM，识别不到时按桥的中文提示要求用户改用 RIS 导入。校园浏览器同样
  需要系统 WebView2 运行时
- 应用内登录（M2.3.0）：本轮只完成构建 + 无头探针（白名单、闸门、会话状态机、目录删除），**没有在
  真实学校 SSO / WebVPN / CARSI 上手动跑通一次完整登录**，也没有校园 UI 自动化测试。白名单是全
  目录来源主机 + 该校根域名的保守超集，CARSI 身份提供方、出版社 / DOI 跳转等校外域名会被拦截，
  界面引导用户改用「系统浏览器」或 RIS 导入（这是有意的安全边界，不是缺陷）；「已登录」的判定依赖
  共享桥的启发式登录墙 / 验证码探测（`sciarkCampus.probe()`），页面结构特殊时可能误判为登录墙，
  此时只提示而不写已登录；「已过期」是客户端 8 小时启发式，不向学校服务器校验；「退出并清除」的
  目录删除是 best-effort（WebView2 进程延迟退出时先写 `campus-webview.reset` 标记，下次打开前重试），
  真实磁盘上是否删净取决于 WebView2 运行时；会话只存在 `%LOCALAPPDATA%\SciArk\campus-session.json`
  的四个字段里，不含任何 Cookie / 令牌 / 密码，但登录态本身仍由 WebView2 配置目录承载，清除前该目录
  里会有学校站点自己的 Cookie —— 这属于浏览器配置目录，不是 SciArk 的数据文件
- AI（M4.1）：只支持 OpenAI 兼容的 `POST /chat/completions` 非流式调用；没有会话历史、模型列表、
  计费统计、重试或流式渲染；本轮只用 `127.0.0.1:18765` 本地 stub 验证，**没有对 DeepSeek / OpenAI
  真实端点发起过付费请求**，真实延迟、限流与厂商返回差异未覆盖。
- AI 密钥：DPAPI `CurrentUser` + 本机，换 Windows 用户或换机不可解密；`ai-key.bin` 按
  `%LOCALAPPDATA%\SciArk` → 数据目录 → `%TEMP%\SciArk` 回退，权限受限时可能落在数据目录
  （本轮即如此）；界面只显示是否已保存，不提供导出 / 查看；密钥不进 settings.json、日志与截图；
  「清除密钥」只删本机文件，服务商侧的密钥仍需另行吊销。
- AI 细化（M4.1）：真实校园页面（含登录态）**未做手动验证**；摘要依赖 probe 成功，登录墙 /
  验证码或空 candidates 会让可用字段变少；模型返回非 JSON 或 0 个 probe 中出现过的选择器时保留
  启发式，不写入 AI 结果；不自动提交页面。AI 面板位于 00 研究工作台，不是独立设置页。
- 截图环境（M4.1）：本机桌面 1440×900 @192 DPI，用 `DPIUNAWARE` 让 1240×820 窗口完整可见，
  截图是 1240×772；M3.4 的 2200×1400 来自 200% DPI 的另一会话，两者不可直接比较。
- 协议 v1 没有 open-by-path：打开 `.sciarkproj` 时客户端读取描述符并以 `projects.open{id}` 打开；
  数据库不可用时核心会返回 `storage_error`，界面引导先修复存储
- 不做 SQLite 直连、不缓存凭据、不写 legacy desktop/Android/Linux 源码

## 更新检查（M5.1）

工作台（00）新增一张「更新」卡片：地址输入框、保存地址、检查更新、结果块与固定说明「不会自动下载、安装或启动任何文件」。内核升级到 0.15.0，`SciArk.NativeCore/UpdateContracts.cs` 与 `NativeCoreClient.Update.cs` 封装 `app.updateSettings` / `app.saveUpdateSettings` / `app.checkUpdate`；清单可来自本地绝对路径或 `http(s)`，上限 64 KiB，结果只渲染当前/最新/通道/资产/大小/sha256/检查时间，失败显示中文的 `not_found` / `network_error` 或字段级 `invalid_params`。

- Probe 用真实文件清单做端到端：写临时清单 → 保存地址 → 检查并断言 available/current/latest/asset → 不存在的路径断言 `not_found` → 清理并还原 settings。demo **288/288**（默认 **212/212**，library-only **283/283**）。
- 版本：`AssemblyVersion` / `FileVersion` 均为 0.15.0；自包含 x64 包与 `release/SciArk-0.15.0-win-x64.zip`（95,730,614 B，SHA256 `c9d3132a…`）由 `scripts/package-native.ps1` 产出。
- 诚实边界：产物未签名；无安装器、公证或自动更新；清单地址由用户提供，「有新版本」只说明存在更新，不代表已下载或安装。

## 打包（M5）

`pwsh -File scripts\package-native.ps1 -Platform windows` 生成
`release/SciArk-<version>-win-x64.zip`（默认未签名；`-Sign` 加 `SCIARK_SIGNTOOL` /
`SCIARK_SIGN_PFX` 才签名）。版本以 `release/version.json` 为准，完整流程见
`docs/native/M5-RELEASE.md`。

## 全文获取（M7）

工作区新增模块 `12`「全文获取」：`SciArk.NativeCore/FullTextContracts.cs` 与
`NativeCoreClient.FullText.cs` 封装 `fulltext.capabilities` / `fulltext.list` /
`fulltext.get` / `fulltext.attempts`；`Views/FullTextView.xaml` 只读展示 12 个来源的访问级别与
获取方式，以及当前课题的全文记录（页数、字符数、尝试次数、SHA-256 前 8 位、错误码与说明）
和逐次抓取尝试。选中记录会自动读取 attempts；页面不发起下载、不写库、不访问第三方服务。

- 验证：`dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` 0 警告 0 错误；
  core 0.17.0（18,366,741 B，SHA256 `765315E5…240701`）载入后，用真实 core 写入的演示课题
  「全文获取验证项目」跑通页面，截图 `docs/screenshots/native/winui-fulltext-m7.png`（12 个来源：开放全文 1 · 混合 2 · 仅题录 9；记录 `fe024294`
  已入库，15 页 / 887 字 / 尝试 2 次，尝试包含 1 次 HTTP 503 失败与 1 次成功）。
- Probe 为 304/304（demo）、283/283（library-only）；本页的端到端证据是上面两张真实 core 截图。
- 边界：只读；下载、校验与归档由桌面工作流完成，WinUI 的抓取入口尚未实现；不展示全文正文，
  也不把摘要冒充全文。

## 结构化分析（M8）

工作区新增模块 `13`「结构化分析」：`SciArk.NativeCore/AnalysisContracts.cs` 与
`NativeCoreClient.Analysis.cs` 封装 `analysis.get` / `analysis.run` / `analysis.list` /
`analysis.coverage`；`Views/AnalysisView.xaml` 左栏列出本课题文献（已分析/未分析），右栏展示
研究问题、研究设计、样本、方向、证据等级、可复现性、标签、方法/发现/局限与缺失项，底部是主题
覆盖表、缺口清单和 Markdown 声明。

- 「运行规则分析」调用真实的 `analysis.run` 并把结果写回课题库；运行期间按钮禁用，失败时在
  面板内显示错误。WinUI 不调用 `analysis.save`，也不调用任何模型供应商。
- 验证：`dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` 0 警告 0 错误；
  Probe demo **304/304**（新增 6 项：空记录、run/get/list、coverage 行与缺口、Markdown 非空、
  未知论文 `not_found`），library-only 283/283；core 0.18.0（18,649,868 B，SHA256
  `5cd1c8a2…69c70e`）。
- 截图：`docs/screenshots/native/winui-an-m8.png` 与 `winui-an-m8-detail.png`（5 篇文献、4 篇已分析、
  1 篇未分析；详情为「正念训练与学生焦虑」样本 n=80、标签 rct/mindfulness/supports/students/high）。
- 边界：规则分析只读题目、摘要与用户标签，不做全文理解；覆盖度按首个标签分组；未分析文献计入
  「不明确」与缺口；Android/GTK 的分析结果由同一 core 账本提供，跨端不合并标签。

## 人机共改（M9）

工作区新增模块 `14`「写作诊断」：`SciArk.NativeCore/EditorContracts.cs` 与
`NativeCoreClient.Editor.cs` 封装 `editor.diagnostics` / `editor.suggest` /
`editor.listSuggestions` / `editor.decide` / `editor.provenance` / `editor.events`；
`Views/EditorView.xaml` 左栏列草稿与章节，中栏按段落展示诊断（长句、叠用模糊限定、套语、
三项并列）与规则建议，右栏展示建议账本（接受/拒绝、原文过期提示）和逐段溯源。

- 建议由本机规则生成，不调用模型；接受前比对段落 baseHash，草稿在建议生成后被改动则返回
  `stale` 且不写回正文，界面显示「未应用（原文已改动）」。接受后只替换该段，重算字数，并写入
  `accepted_suggestion` 溯源与 `accepted` 事件。
- 验证：`dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` 0 警告 0 错误；
  Probe demo **308/308**（新增 4 项：诊断套语、生成建议、接受写回、溯源计数），library-only
  283/283；core 0.19.0（18,831,024 B，SHA256 `BA6EEF32…F57F3C9`）。
- 截图：`docs/screenshots/native/winui-editor-m9.png` 与 `winui-editor-m9-provenance.png`
  （「讨论初稿」3 段、2 段有诊断、接受 1 条；溯源「1 段有记录 / 共 3 段」、事件 2 条）。
- 边界：诊断只看段落文本，不判断研究内容；规则建议不做同义改写；最近 N 条与上限由内核设定；
  GTK/Android 的同一账本由各自页面读取，跨端不合并建议。
## 版本控制（M10）

工作区新增模块 `15`「版本控制」：`SciArk.NativeCore/VcsContracts.cs` 与
`NativeCoreClient.Vcs.cs` 封装 `vcs.status` / `vcs.init` / `vcs.commit` / `vcs.log` /
`vcs.diff` / `vcs.restore` / `vcs.events`；`Views/VcsView.xaml` 展示仓库状态（分支、HEAD、
提交数、工作区是否干净）、提交输入、历史列表（查看差异 / 恢复）、内联差异与最近事件。

- 每个课题一个仓库，位于内核的数据目录 `vcs/<projectId>`；唯一跟踪 `.sciark/state.json`
  （草稿导出）。数据库、附件、导出、快照与密钥被 `.gitignore` 排除，不会被提交。没有远端、
  不自动推送，也不合并分支。
- 恢复必须先确认：工作区脏时先做「恢复前自动提交」，再只把该提交里的草稿 UPSERT 回来；
  恢复后新建的草稿不会被删除。界面在按钮上标注「恢复」，点击即执行，失败时以内核消息显示。
- 验证：`dotnet build` 0 警告 0 错误；Probe demo **314/314**（新增 6 项：init、clean commit、
  dirty commit、log、diff、restore），library-only 283/283；core 0.20.0（18,964,661 B，
  SHA256 `e0991e3e…240edb`）。
- 截图：`docs/screenshots/native/winui-versions-m10.png` 与 `winui-versions-m10-events.png`
  （「版本控制演示」3 个提交、HEAD 433ea3b、工作区干净、事件 3 条）。
- 边界：只版本化草稿，不含文献、分析、建议与设置；没有冲突解决、无远端同步；恢复是增量
  UPSERT，不是数据库回滚；作者与时间来自提交参数，不是身份认证。