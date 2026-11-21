# SciArk.WinUI — Windows 原生壳（M1）

WinUI 3 / Windows App SDK 桌面客户端，通过 `protocol/native-core-v1.md` 的 JSON 信封调用 Rust 核心
`sciark_core.dll`。当前实现对应 `docs/platform-migration/ARCHITECTURE.md` 的 M1「原生启动器」：

- 最近课题列表、打开 `.sciarkproj`、新建课题（标题 / 领域 / 研究问题 / 研究类型 / 当前阶段）
- 工作区壳：左侧 00–09 模块导航 + 课题档案 + 原生核心状态
- 核心缺失时给出可操作的应用内提示（含搜索路径），不崩溃、不伪造数据
- 浅色纸感 / 松绿配色（对齐 Electron 端 `base.css` 的 paper/pine 设计变量），不使用默认紫色

> 平台状态：这是 M1 切片，不是功能对等版本。01–09 模块只显示真实状态，等 M2–M4 迁移。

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

成功构建的实测输出：`已成功生成。 0 个警告 0 个错误`（`dotnet build ... -p:Platform=x64`，约 12–13 秒）。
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
│  ├─ CoreContracts.cs      #   ProjectSummary / Settings / Bootstrap / CreateProjectRequest
│  ├─ ProjectFileReader.cs  #   .sciarkproj 描述符校验
│  └─ NativeCoreStatus.cs   #   状态模型（Unknown/Ready/MissingLibrary/Failed）
├─ SciArk.NativeCore.Probe/ # 无头验证：合约、降级路径、项目文件解析
└─ SciArk.WinUI/
   ├─ Styles/Theme.xaml     # paper/pine 调色板、字体、Light 主题覆盖
   ├─ Styles/Controls.xaml  # 文本/卡片/按钮/输入控件样式
   ├─ Views/LaunchPage.*    # 启动页 + 新建课题浮层 + .sciarkproj 选择器
   ├─ Views/WorkspacePage.* # 工作区壳（248px 侧栏 + 模块占位）
   └─ Models/UiText.cs      # 中文枚举标签、相对时间、导航参数
```

## 验证

```powershell
# 无头契约 / 降级探针
dotnet run --project platforms\windows\SciArk.NativeCore.Probe

# 退出码：0 = 全部通过；1 = 断言失败；2 = 核心未部署（其余检查通过，属预期）
```

探针覆盖：版本与 `contract == 1`、bootstrap 形状、列表一致性、设置读取、未知方法错误、
缺失课题错误、`.sciarkproj` 往返解析与错误格式拒绝，以及核心缺失时的搜索路径与可操作提示。

界面截图见 [`docs/screenshots/`](docs/screenshots/)（本机 200% DPI，按 1240×820 逻辑尺寸截取）：

- [启动页：核心未部署的降级状态](docs/screenshots/launch.png)
- [新建课题浮层](docs/screenshots/new-project.png)
- [工作区壳（00 研究工作台）](docs/screenshots/workspace.png)

实测记录（2026-11-21，.NET SDK 9.0.321）：

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| 项目构建 | `dotnet build SciArk.WinUI\SciArk.WinUI.csproj -p:Platform=x64` | 0 警告 0 错误，12.5s |
| 解决方案构建 | `dotnet build SciArk.Windows.sln -p:Platform=x64` | 0 警告 0 错误 |
| 探针 | `dotnet run --project SciArk.NativeCore.Probe` | 7/7 通过，退出码 2（核心未部署，属预期） |
| 运行 | `SciArk.WinUI.exe`（unpackaged） | 窗口正常渲染，启动页显示核心缺失提示；无 stderr |

> 本机 `core/target` 尚无构建产物，因此 Ready 路径经过编译与探针验证，但尚未在真实核心上做端到端点击验证；
> 当前截图启动页显示的就是“核心未部署”的降级状态。核心 DLL 就位后重新运行即可。

## 调试辅助（仅 Debug）

无需部署核心即可检查两块界面：

```powershell
$env:SCIARK_WINUI_PREVIEW='form'      # 打开新建课题浮层
$env:SCIARK_WINUI_PREVIEW='workspace' # 用合成课题进入工作区壳
```

Release 构建不包含这些分支。

## 已知限制 / 后续

- 未做 MSIX 打包；`WindowsPackageType=None` + `WindowsAppSDKSelfContained=true`，依赖 .NET 9 运行时
- 01–09 模块是占位页（M2 文献 / M3 写作 / M4 AI 与协作）
- 协议 v1 没有 open-by-path：打开 `.sciarkproj` 时客户端读取描述符并以 `projects.open{id}` 打开；
  若数据库尚无该课题会提示先在原应用中完成迁移
- 不做 SQLite 直连、不缓存凭据、不写 Electron/Android/Linux 源码
