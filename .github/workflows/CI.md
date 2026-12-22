# GitHub Actions CI/CD（Windows + Android）

工作流文件：`.github/workflows/ci-cd.yml`。

## 触发

- push 到任意分支、pull request、手动 `workflow_dispatch`：执行全部测试、构建并上传未签名构建产物。
- 推送 `v*` 标签：额外执行 `release` job；工作流会核对标签与 `core/Cargo.toml` 的 `[workspace.package].version` 一致，再生成 `release/manifest.json` 与 `release/CHECKSUMS.txt` 并创建/更新 GitHub Release。

## Job 说明

| Job | Runner | 内容 | 产物 |
| --- | --- | --- | --- |
| `core` | ubuntu-latest | 校验共享校园页面桥与脚本、Rust fmt/clippy/test，交叉编译 Windows `sciark_core.dll` | `sciark-core-windows` |
| `native-android` | ubuntu-latest | 安装 NDK 27.0.12077973，交叉编译 arm64-v8a / x86_64 的 `libsciark_jni.so` 与 `libsciark_env.so` | `sciark-android-jni` |
| `windows` | windows-latest | .NET 9 构建解决方案，运行 NativeCore Probe（`SCIARK_PROBE_LIBRARY=1 SCIARK_PROBE_DEMO=1`），用 `scripts/package-native.ps1` 生成 Windows 自包含包 | `sciark-windows-package` |
| `android` | ubuntu-latest | JDK 21 + Android SDK 35，安装 CI 编译的 JNI 库，运行 `testDebugUnitTest assembleRelease`，输出 `SciArk-<version>-android.apk` | `sciark-android-package` |
| `release` | ubuntu-latest | 仅 `v*` 标签；校验版本、生成 manifest/checksums、发布 GitHub Release | Release assets + `sciark-release-manifest` |

## 签名配置（可选）

仓库默认构建未签名包。需要签名时在 GitHub 仓库 `Settings → Secrets and variables → Actions` 添加以下 secrets：

- Windows：`WINDOWS_PFX_BASE64`（PFX 的 Base64）、`WINDOWS_PFX_PASSWORD`（可选）。工作流会写入临时 PFX，查找 `signtool.exe` 并给打包脚本传 `-Sign`。
- Android：`ANDROID_KEYSTORE_BASE64`（keystore 的 Base64）、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD`。工作流会写入临时 keystore 并设置 Gradle 现有的 `SCIARK_KEYSTORE_*` 环境变量。

密钥只作为 GitHub Actions secret 存在，工作流日志不会打印口令；不要把签名文件或口令提交到仓库。

## 注意事项

- CI 不提交生成的 `jniLibs/*.so`、`sciark_core.dll`、`release/*.zip`、`release/*.apk`；它们通过 Actions artifact 上传，并在 `v*` 标签时挂到 GitHub Release。
- Windows Release 包依赖 `scripts/package-native.ps1` 的 `SciArk.WinUI.pri` 补回逻辑。
- 本地若 push 被 GitHub SSH 认证拦住，先确认 `ssh-add` 已解锁密钥再推送；CI 配置本身只在 `.github/workflows/` 中。

## 本地复现

```bash
# Core
cd core
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked

# Windows（需先交叉编译并放置 sciark_core.dll）
dotnet build platforms/windows/SciArk.Windows.sln -c Release -p:Platform=x64
pwsh -File scripts/package-native.ps1 -Platform windows

# Android（需先构建 JNI 并放入 jniLibs）
cd platforms/android
./gradlew --no-daemon clean testDebugUnitTest assembleRelease
```
