# GitHub Actions CI/CD（纯 Rust / Tauri 2 / Android KMP — 零 C# / .NET）

工作流文件：`.github/workflows/ci-cd.yml`。

## 触发

- push 到任意分支、手动 `workflow_dispatch`：运行全部 **6 个 job**（零 C# / .NET / MinGW 依赖），产出 `SciArk-<version>-win-x64.zip`（Tauri 2）与 `SciArk-<version>-android.apk`（Android KMP）。
  - `run_full_build`（默认 `true`）：按需跳过耗时的 Windows / Android 原生打包。
- pull request：运行 `core` 与 `desktop-checks` 两个轻量检查 job。
- 推送 `v*` 标签：执行全部 6 个 job 并由 `release` job 发布 GitHub Release；`core` job 首步 fail-fast 核对 **5 处版本号**一致（`core/Cargo.toml`、`platforms/android/app/build.gradle.kts`、`platforms/desktop/Cargo.toml`、`platforms/desktop/package.json`、`platforms/desktop/src-tauri/tauri.conf.json`）。
- `push` 与 `pull_request` 忽略纯文档/交付类路径（`**.md`、`docs/**`、`.claude/**`、`deliverables/**`、`参考资料/**`）。

## Job 说明

| Job | Runner | 内容 | 产物 |
| --- | --- | --- | --- |
| `core` | ubuntu-latest | 5 处版本一致性校验、校园夹具 31/31 + 9/9、Core Rust fmt/clippy/test | — |
| `desktop-checks` | ubuntu-latest | `campus-poc-server.mjs` 语法检查、Node 22 `npm ci && npm run build`、`sciark-campus-core` + `sciark-desktop-runtime` fmt/clippy/unit + **`core_probe_e2e`** | — |
| `desktop-windows` | windows-latest | 在真实 Windows 上运行 `sciark-campus-core` + `sciark-desktop-runtime`（含真机 DPAPI 与 **`core_probe_e2e`**）、编译 Tauri 2 `sciark-desktop.exe` 并通过 `scripts/package-native.ps1` 打包 | `sciark-desktop-windows-package`（`SciArk-*-win-x64.zip`） |
| `native-android` | ubuntu-latest | 动态解析 NDK r27+，交叉编译 arm64-v8a / x86_64 的 `libsciark_jni.so` 与 `libsciark_env.so` | `sciark-android-jni` |
| `android` | ubuntu-latest | JDK 21 + Android SDK 35，安装 JNI 库，运行 `:shared:jvmTest :shared:testDebugUnitTest :app:testDebugUnitTest :app:assembleRelease` | `sciark-android-package` |
| `release` | ubuntu-latest | 仅 `v*` 标签，`needs: [desktop-windows, android]`；生成/校验 `manifest.json` + `CHECKSUMS.txt` 并发布资产 | Release assets + `sciark-release-manifest` |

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

# Tauri 2 桌面端 + 端到端 Probe（取代原 C# NativeCore.Probe）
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
