# GitHub Actions CI/CD（Windows + Android）

工作流文件：`.github/workflows/ci-cd.yml`。

## 触发

- push 到任意分支、手动 `workflow_dispatch`：执行全部测试、构建并上传未签名构建产物。`workflow_dispatch` 支持 `run_full_build` 输入开关，按需仅跑 `core` 或跑全量构建。
- pull request：只运行 `core` job（版本一致性校验、校园夹具、Rust fmt/clippy/test、Windows DLL 交叉编译），跳过完整的原生库、Windows 打包与 Android 包构建，避免同一分支更新同时触发两遍全套 CI；`windows`、`android`、`native-android` 均带 `if: github.event_name != 'pull_request'`。
- 推送 `v*` 标签：执行全部 job 并额外执行 `release` job；`core` job 首步即 **fail-fast** 核对 core/Windows/Android 三端版本一致、`v*` 标签与 `core/Cargo.toml` 一致、且 `release/notes.md` 非空且 ≤ 2000 字符（按 Python UTF-8 字符数统计，避免 POSIX locale 字节误判）；通过后构建并上传 4 项资产创建/更新 GitHub Release（`gh release create` 使用 `--verify-tag`，`gh release edit` 不传该非法参数）。
- 并发与超时控制：分支与 PR 推送自动取消过时运行（`cancel-in-progress: ${{ !startsWith(github.ref, 'refs/tags/v') }}`），`v*` 标签发布永不取消；各 job 均配置 `timeout-minutes` 防止卡死；`windows` job 增加 NuGet 包缓存。
- 一键发版脚本：`scripts/release-phase.ps1` 校验三端版本与 `release/notes.md`、确认工作区干净后创建 annotated tag `v<version>` 并推送当前分支与 tag。
- `push` 与 `pull_request` 都忽略纯文档/交付类路径（`**.md`、`docs/**`、`.claude/**`、`deliverables/**`、`参考资料/**`）；GitHub 不对标签推送应用 `paths-ignore`，所以 `v*` 标签发布不受影响。

## 产物保留期

5 处 `actions/upload-artifact` 都显式设置 `retention-days`，统一由工作流顶层环境变量控制（非 tag 短保留、tag 发布产物长保留）：

- `ARTIFACT_RETENTION_DAYS: 7`：非 tag 的分支/手动构建中间产物（Windows DLL、Android JNI、Windows zip、Android APK）保留 7 天。
- `RELEASE_ARTIFACT_RETENTION_DAYS: 30`：`v*` 标签构建的 zip / APK / manifest 保留 30 天（GitHub Release 上的资产独立长期保存，不受 artifact 过期影响）。

## NDK 解析（`native-android`）

不再写死 NDK 路径：先检查 `ANDROID_NDK_HOME` / `ANDROID_NDK_ROOT` / `NDK_HOME`，再从 `$ANDROID_HOME/ndk/*` 中按版本号倒序（`sort -rV`）取第一个包含 clang 工具链的目录；只有都没有时才调用 `sdkmanager` 安装 `ndk;27.0.12077973`，最后才回退到官方压缩包下载。镜像中 NDK 补丁号/大版本变化时不会重复下载约 1 GB 压缩包。

## Job 说明

| Job | Runner | 内容 | 产物 |
| --- | --- | --- | --- |
| `core` | ubuntu-latest | 校验共享校园页面桥与脚本、Rust fmt/clippy/test，交叉编译 Windows `sciark_core.dll` | `sciark-core-windows` |
| `native-android` | ubuntu-latest | 安装 NDK 27.0.12077973，交叉编译 arm64-v8a / x86_64 的 `libsciark_jni.so` 与 `libsciark_env.so` | `sciark-android-jni` |
| `windows` | windows-latest | .NET 9 构建解决方案，在全新临时目录运行 NativeCore Probe（`SCIARK_PROBE_LIBRARY=1 SCIARK_PROBE_DEMO=1`，失败时提取 `FAIL` 摘要并上传 `nativecore-probe-log` artifact），用 `scripts/package-native.ps1` 生成 Windows 自包含包 | `sciark-windows-package` |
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
