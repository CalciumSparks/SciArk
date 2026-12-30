SciArk 1.2.1 — 全平台安装包发布（Windows NSIS & MSI / macOS Universal DMG / Linux AppImage & DEB / Android APK）

- 版本统一升级至 1.2.1（core / Windows / macOS / Linux Tauri 2 / Android KMP，Android versionCode 38）；`native-core` 契约保持 `1`，累计 21 个增量迁移，与 `1.0.0`–`1.2.0` 本地数据库完全兼容。
- **全平台 Release 产物**：
  - Windows：`SciArk-1.2.1-win-x64-setup.exe`（NSIS 中文/英文安装向导）、`SciArk-1.2.1-win-x64.msi`（WiX MSI 安装包）与 `SciArk-1.2.1-win-x64.zip`（便携免安装版）；
  - macOS：`SciArk-1.2.1-macos-universal.dmg`（Apple Silicon + Intel 通用包，最低 macOS 11.0）；
  - Linux：`SciArk-1.2.1-linux-x64.AppImage` 与 `SciArk-1.2.1-linux-x64.deb`；
  - Android：`SciArk-1.2.1-android.apk`。
- **完整图标与打包配置**：新增 `@tauri-apps/cli`，由官方 `sciark-logo.svg` 生成全套跨平台图标（`32x32.png`、`128x128.png`、`128x128@2x.png`、`icon.icns`、`icon.ico`），启用 Tauri 2 `bundle.active`。
- **跨平台体验完善**：更新校验/下载适配当前系统平台，文件定位支持 Windows 资源管理器、macOS Finder（`open -R`）与 Linux `xdg-open`；`release-manifest.mjs` 同步纳入全部 7 个平台产物并生成 SHA-256 校验清单。
- 包含 `1.2.0` 全部修复（零控制台闪窗、论文检索、高校搜索与隔离校园登录修复、Meridian Studio 7 站与 `Ctrl+J` AI 助手抽屉）。未配置签名时产物保持未签名。
