# SciArk GTK 4 客户端（Linux，M1）

智研方舟 SciArk 的 Linux 原生客户端。纯 Rust + gtk4-rs（GTK 4.22），
没有 WebView、没有 Electron；界面是浅色纸感的 SciArk 视觉，而非默认 Adwaita 紫。

当前里程碑对应 `docs/platform-migration/ARCHITECTURE.md` 的 **M1 原生启动器**：

- 启动器：最近课题列表、新建课题、打开课题、刷新；
- 新建课题表单：标题、方向、核心问题、摘要、研究类型、初始阶段；
- 工作区：课题侧栏 + 11 个模块入口，M1 接通「研究工作台」，其余模块为
  M2–M5 占位页；
- 数据默认来自共享 Rust core（`core/sciark-core`，SQLite），请求/响应使用
  `protocol/native-core-v1.md` 的 JSON envelope；
- 也可用 `--fixture` 或 `--no-default-features` 以本地 JSON 样例独立运行。

![启动器](screenshots/launch.png)

| 新建课题 | 工作区 |
| --- | --- |
| ![新建课题](screenshots/create-project.png) | ![工作区](screenshots/workspace.png) |

> 截图使用样例数据（`--fixture`），以便展示多条课题；默认启动为真实 core 的空库。

Native core 实际启动（空课题库，`sciark.db` 由 core 创建）：

![native core 启动器](screenshots/launch-native.png)

## Fedora 依赖

在 Fedora 43/44（含 WSL 的 FedoraLinux-43）上：

```bash
sudo dnf install gtk4-devel pkg-config gcc rust cargo
# 中文界面所需的 CJK 字体
sudo dnf install google-noto-sans-cjk-fonts google-noto-serif-cjk-fonts
```

- `gtk4-devel` 会带入 glib/pango/gdk-pixbuf/graphene 的 pkg-config 文件；
  本项目由 cargo 直接构建，不额外调用 meson/ninja。
- `gcc` 同时用于 `rusqlite` 的 bundled SQLite（core 依赖），因此无需系统 sqlite-devel。
- 已验证版本：Fedora 44、GTK 4.22.1、rustc/cargo 1.96、Rust 2021 edition
  （本 crate `rust-version = 1.92`，对应 gtk4 0.11）。

检查环境：

```bash
pkg-config --modversion gtk4      # 4.22.1
cargo --version                   # 1.96.0
```

## 构建与运行

仓库布局：本 crate 在 `platforms/linux/sciark-gtk`，共享 core 在
`core/sciark-core`，通过相对路径依赖链接。

```bash
cd platforms/linux/sciark-gtk
cargo build                        # debug，链接 native core
cargo build --release              # 发布
cargo run                          # 启动图形界面
```

仅用内嵌样例、完全不依赖 `core/`（例如 core 尚未落地的干净检出）：

```bash
cargo build --no-default-features
cargo run   --no-default-features
```

在 WSL 里从 Windows 终端构建（仓库挂载在 `/mnt/d`）：

```bash
wsl -d FedoraLinux-43 -- bash -lc \
  'cd /mnt/d/Users/wenyu/Documents/Dev/SciArk/platforms/linux/sciark-gtk && cargo build'
```

无网络时可加 `--offline`（依赖已在 `~/.cargo/registry` 缓存）。

### 验证

```bash
cargo test --offline     # 21 passed：envelope / fixture / native core 往返
```

其中 `backend::native::tests::native_core_round_trips_contract_methods` 会在临时目录
创建真实 `sciark.db`，走完 `version → bootstrap → create → list → open`，验证客户端
序列化与 core 方法表一致。

### 命令行参数

| 参数 | 作用 |
| --- | --- |
| `--fixture <path>` | 改用本地 JSON 样例（默认走 native core） |
| `--capture <dir>` | 截图模式：依次保存 `launch.png`、`create-project.png`、`workspace.png` 后退出 |
| `--capture-delay <ms>` | 截图前等待首帧的时间，默认 1200 |
| `--keep-open` | 截图后不退出，便于人工检查 |
| `--help` / `--version` | 帮助 / 版本 |

截图模式使用 GTK 自身的 `GskRenderer::render_texture`，不依赖 `grim`、
`gnome-screenshot` 等外部工具，方便在 WSLg 中做冒烟验证：

```bash
cargo run -- --fixture ../shared/linux/bootstrap.fixture.json \
  --capture /tmp/sciark-capture
```

### 数据位置

native core 从环境变量解析数据库位置（与 Windows/Android 客户端一致）：

1. `SCIARK_DB_PATH`（显式数据库文件）；
2. `SCIARK_DATA_DIR` / `SCIARK_USER_DATA`（目录下的 `sciark.db` 与 `settings.json`）；
3. 默认平台数据目录。

冒烟测试可以用临时目录，避免污染真实课题库：

```bash
SCIARK_DATA_DIR=/tmp/sciark-data cargo run
```

### WSLg

需要 WSLg 提供 `DISPLAY=:0` 或 `WAYLAND_DISPLAY=wayland-0`。没有图形会话时，
程序会给出明确错误而不是 panic。Vulkan 软渲染可能打印
`libvulkan_powervr_mesa` / `MESA: error: Zink ...` 警告，属于 WSLg 环境噪音，
不影响 GL/软件渲染与截图。

## 数据后端

`Transport` 是唯一的数据出入口，界面只依赖 `backend::CoreClient`：

- **Native**（默认）：`src/backend/native.rs` 把请求交给
  `sciark_core::Core::dispatch`，由 core 解析方法、读写 SQLite。GTK 层没有任何
  业务逻辑，也不直接打开数据库。
- **Fixture**（`--fixture` / `--no-default-features`）：`src/backend/fixture.rs`
  实现同一套 envelope，数据来自 `platforms/shared/linux/bootstrap.fixture.json`
  （编译期内嵌，可用 `SCIARK_GTK_FIXTURE` 覆盖）。新建课题只在该进程内可见。

两种后端使用相同的 `Protocol v1` 信封与方法表：

`core.version`、`app.bootstrap`、`projects.list`、`projects.open`、
`projects.create`、`settings.get`。

## 代码结构

```
src/
  main.rs              入口
  theme.rs             SciArk 浅色主题（GTK CSS，非 Adwaita 默认）
  format.rs            阶段/研究类型/模块目录、ISO-8601 时间格式化
  backend/
    envelope.rs        JSON 信封编解码
    mod.rs             契约类型、CoreError、Transport、CoreClient
    native.rs          core/sciark-core 适配（默认）
    fixture.rs         本地样例传输层
  app/
    mod.rs             Options、AppState、后端选择、窗口控件、全局错误对话框
    launch.rs          启动器：最近课题 + 新建/打开
    create_dialog.rs   新建课题表单
    workspace.rs       工作区：模块侧栏 + 研究工作台
    capture.rs         截图模式编排
```

## 已知限制

- 模块 01–09、11 为 M2–M5 占位，点击只展示里程碑说明。
- 打开本地 `.sciark` 工程文件：M1 启动器只接受课题库中已登记 `filePath`
  的条目；导入/解析工程文件由 core 负责，待后续里程碑接线。
- 未实现打包（RPM/Flatpak），M5 发布阶段处理。
