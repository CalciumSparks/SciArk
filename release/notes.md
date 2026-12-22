SciArk 0.24.0 — GitHub Release 自动更新、MCP 接口与项目文件夹

- 版本统一 0.24.0（core / Windows / Android，Android versionCode 12）。
- GitHub Release 检查更新与自动更新：`app.updateSettings`/`app.saveUpdateSettings` 新增 `githubRepo`（默认提示 `CalciumSparks/SciArk`）、`autoCheck`、`autoUpdate`；`app.checkUpdate` 新增 `source`（auto/manifest/github）、`refresh`、`githubRepo`，返回 `source`、`downloadUrl`、`releaseUrl`、`sourceNote`。核心仍只读清单、不下载不安装。
- 双端自动更新：启动时按 `autoCheck` 自动检查一次；`autoUpdate` 开启且发现 GitHub 新版本资产时后台下载到 `.part`，仅当字节数与 SHA-256 与清单一致才保留，失败删除并保留当前版本。Windows 校验 zip 路径与关键文件后解压到 `%LOCALAPPDATA%\SciArk\updates\<version>\app`，用户确认后启动新版本并退出；Android 将已校验 APK 存入应用缓存，经 FileProvider 交给系统安装器（需允许安装未知应用），不静默安装。
- MCP 接口（`core/sciark-mcp`）：stdio 与本地 Streamable HTTP（`--http 127.0.0.1:8765`）、`--read-only`、`--data-dir`/`--db`；39 个工具（27 只读 + 12 写入）、资源与提示全部经共享核心 JSON RPC 执行；核心仍是唯一 SQLite 写入者，不保存密钥、不调用模型、不绕过登录/付费墙。文档见 `docs/MCP.md`。
- 「发现」收入反馈：Windows/Android 点击「收入课题」后在结果列表旁显示进行中/成功（已收入 N 篇、跳过 M 篇重复、当前文献库共 X 篇）/失败提示；已收入条目按钮变为「已收入课题 ✓」并同步刷新文献库计数与列表。
- 项目文件夹：`ProjectSummary.workspaceDir`（默认 `<dataDir>/projects/<id>`）；`projects.create` 接受可选绝对 `workspaceDir` 并创建目录，`projects.update` 可移动（旧文件不搬移）或空串恢复默认。Windows 新建课题与案头可选择/编辑/打开/恢复默认文件夹，启动页卡片与工作区侧栏显示文件夹及数据目录；Android 新建课题、启动页与案头支持填写绝对路径或留空默认，并展示数据目录（`sciark.db`/`settings.json` 位置）。
- 验证：Rust fmt/clippy/test 全通过（含 `sciark-mcp` 18 项、`project_workspace` 5 项）；Windows 构建 0 警告 0 错误、NativeCore Probe 396/396；Android 497 项 JUnit 测试与 release APK 构建通过；`campus-fixtures` 31/31 适配器 + 9/9 行为用例通过。
- 边界：未配置签名时 Windows/Android 产物保持未签名；校园夹具为合成 DOM 回归；自动更新仅安装校验通过的官方资产且需用户确认。
