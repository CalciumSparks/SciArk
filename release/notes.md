SciArk 1.1.0 — 零 C# · Tauri 2 桌面端与 Android KMP 双轨重构正式版

- 版本统一升级至 1.1.0（core / Windows Tauri 2 / Android KMP，Android versionCode 35）；`native-core` 契约保持 `1`，累计 21 个增量迁移，与 `1.0.0` 本地数据库完全兼容。
- **Windows Tauri 2 桌面端（彻底移除 C# / .NET / WinUI 3）**：切换为 Rust + Tauri 2 + React/TS，直接静态链接 `sciark-core`（零 P/Invoke）；内置 Zero-IPC 隔离校园浏览器、字节兼容 DPAPI 密钥库、模型网关/SSE、Local CLI、计算任务、局域网协作（Host/Guest + UDP 发现 + HMAC-SHA256）、PDF 阅读/标注导出、LaTeX 编译预览与本地 Git（GV-1）。
- **Android KMP + Compose Multiplatform**：纯业务契约、Meridian 3.0 主题/图标、共享组件与 5 大研究界面迁入 `:shared/src/commonMain`（声明 Android / JVM / iOS targets）。
- **安全与体验修复**：为 Tauri 2 独立/发布构建启用 `custom-protocol`（内嵌 `dist/` 而非连接 `devUrl`）；修复 WebView2 CSP（放行 `frame-src`/`object-src 'self' blob:`）以支持本地 PDF 与 LaTeX 预览；`data_dir::apply_saved()` 不再覆盖显式 `SCIARK_DATA_DIR` / `SCIARK_DB_PATH`；LAN 发现回退版本改用 `CARGO_PKG_VERSION`。
- **CI/CD 与回归测试**：重构为 6 个纯 Rust / Node / KMP job，新增 Rust 原生 `core_probe_e2e` 端到端测试；`package-lock.json` 切回官方 `registry.npmjs.org`。
- 未配置签名时产物保持未签名。
