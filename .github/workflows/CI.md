# GitHub Actions CI/CD（Core + Tauri 2 Desktop + Android KMP + WinUI 3）

工作流文件：`.github/workflows/ci-cd.yml`。

## 触发

- push 到任意分支、手动 `workflow_dispatch`：执行全部检查与构建并上传未签名构建产物。`workflow_dispatch` 支持 `run_full_build` 输入开关，按需仅跑轻量校验 job 或全量构建。
- pull request：运行 `core` 与 `desktop-checks` 两个轻量检查 job（六端版本一致性、校园夹具、Core fmt/clippy/test 与 DLL、桌面端前端构建与 `sciark-campus-core` fmt/clippy/test），跳过耗时的 Windows / Android 原生打包。
- 推送 `v*` 标签：执行全部 job 并额外执行 `release` job；`core` job 首步即 **fail-fast** 核对 **6 处版本号**一致（`core/Cargo.toml`、`platforms/windows/SciArk.WinUI/SciArk.WinUI.csproj`、`platforms/android/app/build.gradle.kts`、`platforms/desktop/Cargo.toml`、`platforms/desktop/package.json`、`platforms/desktop/src-tauri/tauri.conf.json`）、`v*` 标签与 `core/Cargo.toml` 一致、且 `release/notes.md` 非空且 ≤ 2000 个 UTF-8 字符。
- 并发与超时控制：分支与 PR 推送自动取消过时运行，`v*` 标签发布永不取消；各 job 均配置 `timeout-minutes` 与依赖缓存。
- 一键发版脚本：`scripts/release-phase.ps1` 同步核对上述 6 处版本号与 `release/notes.md`，确认工作区干净后创建 annotated tag `v<version>` 并推送。
- `push` 与 `pull_request` 忽略纯文档/交付类路径（`**.md`、`docs/**`、`.claude/**`、`deliverables/**`、`参考资料/**`）。

## Job 说明

| Job | Runner | 内容 | 产物 |
| --- | --- | --- | --- |
| `core` | ubuntu-latest | 6 处版本一致性校验、校园夹具 31/31 + 9/9、Rust fmt/clippy/test、交叉编译 Windows `sciark_core.dll` | `sciark-core-windows` |
| `desktop-checks` | ubuntu-latest | `campus-poc-server.mjs` 语法检查、Node 22 `npm ci && npm run build`、`sciark-campus-core` fmt/clippy/test | — |
| `desktop-windows` | windows-latest | 构建前端 `dist/`、`cargo build --release --locked` 编译 Tauri 2 `sciark-desktop.exe` 并打包 zip | `sciark-desktop-windows-package` |
| `native-android` | ubuntu-latest | 动态解析 NDK r27+，交叉编译 arm64-v8a / x86_64 的 `libsciark_jni.so` 与 `libsciark_env.so` | `sciark-android-jni` |
| `windows` | windows-latest | .NET 9 构建 WinUI 3 并行线解决方案、运行 NativeCore Probe 并生成自包含 zip | `sciark-windows-package` |
| `android` | ubuntu-latest | JDK 21 + Android SDK 35，安装 JNI 库，运行 `:shared:jvmTest :shared:testDebugUnitTest :app:testDebugUnitTest :app:assembleRelease` | `sciark-android-package` |
| `release` | ubuntu-latest | 仅 `v*` 标签；生成/校验 `manifest.json` + `CHECKSUMS.txt` 并上传 WinUI 3 zip、Tauri 2 Desktop zip、Android APK | Release assets + `sciark-release-manifest` |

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

# Tauri 2 桌面端（检查 + 纯 Rust 策略单测）
cd platforms/desktop
node --check scripts/campus-poc-server.mjs
npm ci && npm run build
cargo fmt --all -- --check
cargo clippy --locked -p sciark-campus-core --all-targets -- -D warnings
cargo test --locked -p sciark-campus-core

# Android KMP + CMP
cd platforms/android
./gradlew --no-daemon clean :shared:jvmTest :shared:testDebugUnitTest :app:testDebugUnitTest :app:assembleRelease

# WinUI 3 并行线（需先交叉编译并放置 sciark_core.dll）
dotnet build platforms/windows/SciArk.Windows.sln -c Release -p:Platform=x64
```
