# SciArk.WinUI — Windows 原生壳（M1 + M2 + M3 / M3.1 写作舱）

WinUI 3 / Windows App SDK 桌面客户端，通过 `protocol/native-core-v1.md` 的 JSON 信封调用 Rust 核心
`sciark_core.dll`。当前实现对应 `docs/platform-migration/ARCHITECTURE.md` 的 M1「原生启动器」，
并接入了 M2 的切片：**可恢复的存储错误**、**文献雷达**、**已收入文献库**，以及 M3 / M3.1 的
**写作舱草稿编辑器与本机 LaTeX 排版预览**。

- 最近课题列表、打开 `.sciarkproj`、新建课题（标题 / 领域 / 研究问题 / 研究类型 / 当前阶段）
- 工作区壳：左侧 00–09 模块导航 + 课题档案 + 原生核心状态
- **存储恢复**：`app.bootstrap` 返回 `storage_error` 时展示数据目录 / 数据库路径 / 错误详情，
  可打开系统目录选择器、校验写入、记住选择并原地重试；绝不把打不开的库显示成空库
- **文献雷达**（02）：Crossref / OpenAlex 检索、逐来源状态报告、结果卡片、勾选后收入当前课题
- **已收入文献库**（02）：收入后调用 `papers.list`，显示当前课题库总篇数和按时间倒序的
  已收入文献（标题 / 年份 / 期刊 / 来源）；打开课题时自动重读，可手动刷新；空库、分页截断、
  核心未部署、存储不可写都有独立文案
- **写作舱**（06）：`drafts.list / get / save` 的草稿列表与标题、章节列表、LaTeX 源码编辑器
  （等宽、主 tab）与章节内容编辑器（次 tab）、保存按钮；打开课题时重读，空课题可创建空白草稿；
  显示核心返回的保存时间与字数；核心没有 drafts 契约时明确降级
- **编译预览**（06，M3.1）：`latex.status` 检测本机 Tectonic，`latex.compile` 编译当前 LaTeX 源码，
  WebView2 显示真实 PDF；显示引擎、耗时、PDF 大小与编译时间，编译失败保留上一次成功预览并给出
  行列错误与完整日志；引擎缺失 / 不支持 / 超时都有独立提示，不伪造 PDF
- 核心缺失 / M2 / M3.1 方法未部署 / 网络失败都有可操作的应用内提示，不崩溃、不伪造数据
- 浅色纸感 / 松绿配色（对齐 Electron 端 `base.css` 的 paper/pine 设计变量），不使用默认紫色

> 平台状态：这不是功能对等版本。01 研究航图、03 方案设计仍是占位页，04–09 等 M3/M4 迁移。
> 06 写作舱已接通 M3.1 的本机排版预览；引用插入、`.docx` 导出、协作等仍留待后续里程碑。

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
- 兼容老库和 Electron 表结构：`citationCount` 缺失或 NULL 时为 0，`tags` 缺失时为 `[]`，
  `source` 缺失时空列按核心规则回退为 `manual`，`addedAt` 可能为空字符串
- 未知 / 空课题按契约返回 `total=0, papers=[]`（而不是报错），所以新建课题不会出现假数据或错误弹窗

`papers.list` 需要 **core 0.3.0**。若部署的仍是 0.2.0，文献库卡片会显示「当前核心还没有
papers.list」，雷达检索和收入本身仍可使用。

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
│  ├─ CoreContracts.cs      #   ProjectSummary / Settings / Bootstrap / Create / M2 雷达与文献库类型
│  ├─ DraftContracts.cs     #   drafts.list/get/save 的草稿、章节、保存请求模型
│  ├─ LatexContracts.cs     #   latex.status / latex.compile 的状态、错误与编译结果模型
│  ├─ NativeCoreExceptions.cs #  code/message/method + error.data
│  ├─ DataDirectoryPreference.cs # 可写数据目录偏好与环境变量
│  ├─ ProjectFileReader.cs  #   .sciarkproj 描述符校验
│  └─ NativeCoreStatus.cs   #   状态模型（Unknown/Ready/MissingLibrary/Failed）
├─ SciArk.NativeCore.Probe/ # 无头验证：合约、降级路径、项目文件解析、papers/drafts/latex 往返
└─ SciArk.WinUI/
   ├─ Styles/Theme.xaml     # paper/pine 调色板、字体、Light 主题覆盖
   ├─ Styles/Controls.xaml  # 文本/卡片/按钮/输入控件样式
   ├─ Views/LaunchPage.*    # 启动页 + 新建课题浮层 + 存储恢复面板
   ├─ Views/WorkspacePage.* # 工作区壳（248px 侧栏 + 00 工作台 + 02 文献雷达 / 文献库 + 06 写作舱）
   ├─ Views/WritingCabinView.* # 06 写作舱：草稿列表、LaTeX/章节编辑、编译预览、保存与降级
   ├─ Models/UiText.cs      # 中文枚举标签、相对时间、导航参数
   ├─ Models/LiteratureItems.cs # 雷达结果 / 已收入文献 / 来源报告行模型
   └─ Models/DraftItems.cs  # 草稿列表行 / 章节行 / 本地字数估算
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

实测记录（2026-11-21，.NET SDK 9.0.321，`sciark_core.dll` **0.4.1** / contract 1，
`11,820,822` 字节，SHA256 `2DDC5D61121B1BF8B8A7E2996EDF5007710A6F536D8985B400223D21B125EF90`；
M3 阶段的 0.4.0 记录保留在表中）：

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| 项目构建 | `dotnet build SciArk.WinUI\SciArk.WinUI.csproj -p:Platform=x64` | 0 警告 0 错误（全量约 14s，增量 5s） |
| 解决方案构建 | `dotnet build SciArk.Windows.sln -p:Platform=x64` | 0 警告 0 错误 |
| 探针（core 0.4.0） | `$env:SCIARK_CORE_DLL=<0.4.0 dll>; $env:SCIARK_DATA_DIR='<可写目录>'; $env:SCIARK_PROBE_LIBRARY='1'; dotnet run --project SciArk.NativeCore.Probe` | **54/54 通过，退出码 0**；含 `drafts.save`（两章 + LaTeX）→ `list` → `get` → 无 id 取最新 → 原位更新，以及 `papers.list` 往返 |
| 探针（core 0.4.1 + 排版） | 同上再加 `SCIARK_PROBE_LATEX='1'`、`SCIARK_PROBE_LATEX_CTEX='1'`、`SCIARK_PROBE_LATEX_TMP='<scratch>\native-temp'`、`SCIARK_TECTONIC`、`SCIARK_TECTONIC_CACHE` | **64/64 通过，退出码 0**；`papers` 12 项 + `drafts` 11 项 + `latex.status` / 空 source 校验 / 真实编译最小 article / ctexart 中文文档 |
| 探针（core 0.4.0 排版降级） | 0.4.0 DLL + `SCIARK_PROBE_LATEX='1'` | 39/39 通过；`latex.*` 为 JSON `unknown_method`，界面显示金色提示并禁用编译 |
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
- 写作舱（M3.1）：LaTeX 源码 / 章节内容可编辑并由核心持久化；排版预览依赖本机 Tectonic
  （通过 `SCIARK_TECTONIC` / `SCIARK_TECTONIC_CACHE` 指定，未内嵌引擎），首次编译需要网络下载宏包；
  引用插入与 `.docx` 导出尚未实现；草稿列表一次读取核心返回的全部草稿，暂未分页
- 编译失败的完整日志只显示在界面中，不落盘；临时 PDF 的清理是 best-effort（WebView2 仍占用时
  会在下次打开写作舱时删除），不写入项目目录、不上传源码
- 01 研究航图 / 03 方案设计仍是占位页（M2/M3）；04–09 等 M3/M4
- 协议 v1 没有 open-by-path：打开 `.sciarkproj` 时客户端读取描述符并以 `projects.open{id}` 打开；
  数据库不可用时核心会返回 `storage_error`，界面引导先修复存储
- 不做 SQLite 直连、不缓存凭据、不写 Electron/Android/Linux 源码
