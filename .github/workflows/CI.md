# GitHub Actions CI/CD（无 C# 默认流水线：Core + Tauri 2 Desktop + Android KMP）

工作流文件：`.github/workflows/ci-cd.yml`。

## 触发

- push 到任意分支、手动 `workflow_dispatch`：默认运行 **纯 Rust / Node / KMP** 流水线（零 .NET / C# 依赖），上传 `SciArk-<version>-win-x64.zip`（Tauri 2 主线）与 `SciArk-<version>-android.apk`。
  - `run_full_build`（默认 `true`）：按需跳过耗时的 Windows / Android 原生打包。
  - `run_legacy_winui`（默认 `false`）：仅在手动需要维护已弃用的 C# WinUI 3 时开启，额外交叉编译 `sciark_core.dll` 并运行 `legacy-winui` job。
- pull request：运行 `core` 与 `desktop-checks` 两个轻量检查 job。
- 推送 `v*` 标签：执行主线全部 job 并额外执行 `release` job；`core` job 首步 fail-fast 核对 **5 处主线版本号**一致（`core/Cargo.toml`、`platforms/android/app/build.gradle.kts`、`platforms/desktop/Cargo.toml`、`platforms/desktop/package.json`、`platforms/desktop/src-tauri/tauri.conf.json`），若 `platforms/windows/SciArk.WinUI/SciArk.WinUI.csproj` 仍存在则一并核对。
- `push` 与 `pull_request` 忽略纯文档/交付类路径（`**.md`、`docs/**`、`.claude/**`、`deliverables/**`、`参考资料/**`）。

## Job 说明

| Job | Runner | 内容 | 产物 |
| --- | --- | --- | --- |
| `core` | ubuntu-latest | 5(+1) 处版本一致性校验、校园夹具 31/31 + 9/9、Rust fmt/clippy/test；仅 `run_legacy_winui=true` 时编 `sciark_core.dll` | `sciark-core-windows`（仅 legacy） |
| `desktop-checks` | ubuntu-latest | `campus-poc-server.mjs` 语法检查、Node 22 `npm ci && npm run build`、`sciark-campus-core` + `sciark-desktop-runtime` fmt/clippy/test | — |
| `desktop-windows` | windows-latest | **主线 Windows**：在真实 Windows 上运行 `sciark-campus-core` + `sciark-desktop-runtime`（含 DPAPI 真机往返测试）、编译 Tauri 2 `sciark-desktop.exe` 并通过 `scripts/package-native.ps1` 打包 | `sciark-desktop-windows-package`（`SciArk-*-win-x64.zip`） |
| `native-android` | ubuntu-latest | 动态解析 NDK r27+，交叉编译 arm64-v8a / x86_64 的 `libsciark_jni.so` 与 `libsciark_env.so` | `sciark-android-jni` |
| `android` | ubuntu-latest | JDK 21 + Android SDK 35，安装 JNI 库，运行 `:shared:jvmTest :shared:testDebugUnitTest :app:testDebugUnitTest :app:assembleRelease` | `sciark-android-package` |
| `legacy-winui` | windows-latest | **已弃用 / 仅手动 `run_legacy_winui=true`**：.NET 9 构建 WinUI 3 与 Probe | `sciark-legacy-winui-package`（`SciArk-*-winui-legacy-x64.zip`） |
| `release` | ubuntu-latest | 仅 `v*` 标签，`needs: [desktop-windows, android]`（零 C# 依赖）；生成/校验 `manifest.json` + `CHECKSUMS.txt` 并发布主线资产 | Release assets + `sciark-release-manifest` |

## 产物保留期

- `ARTIFACT_RETENTION_DAYS: 7`：非 tag 分支/手动构建中间产物保留 7 天。
- `RELEASE_ARTIFACT_RETENTION_DAYS: 30`：`v*` 标签发布构建产物保留 30 天（Release 资产长期保留）。

## 签名配置（可选）

仓库默认构建未签名包。需要签名时在 GitHub 仓库 `Settings → Secrets and variables → Actions` 配置：

- Windows：`WINDOWS_PFX_BASE64`、`WINDOWS_PFX_PASSWORD`（可选）。
- Android：`ANDROID_KEYSTORE_BASE64`、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD`。

## 本地复现

```bash
# 共享 Rust 核心
cd core
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked

# Tauri 2 桌面端（主线）
cd platforms/desktop
node --check scripts/campus-poc-server.mjs
npm ci && npm run build
cargo fmt --all -- --check
cargo clippy --locked -p sciark-campus-core -p sciark-desktop-runtime --all-targets -- -D warnings
cargo test --locked -p sciark-campus-core -p sciark-desktop-runtime

# Android KMP + CMP
cd platforms/android
./gradlew --no-daemon clean :shared:jvmTest :shared:testDebugUnitTest :app:testDebugUnitTest :app:assembleRelease
```
