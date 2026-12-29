# 本机开发环境（Windows 11 + Fedora WSL）

本文记录 SciArk 完整开发环境在这台机器上的实际配置，便于复现与排障。所有路径均为本机真实路径；换机器时按同名变量替换。

## 1. 工具链一览

| 组件 | 位置 / 版本 | 用途 |
| --- | --- | --- |
| Git Bash / PowerShell 5.1 | 系统自带 | Windows 侧命令与打包脚本 |
| Node.js | `v26.14.0`（npm `12.2.3`） | `platforms/desktop` 前端构建、`scripts/gen-icons.mjs`、`scripts/release-manifest.mjs` |
| JDK | Temurin 21 `C:\Android\tools\jdk21`（另有 Temurin 17 在 `C:\Users\wenyu\.jdks\temurin17`） | Gradle 8.10.2 / AGP 8.7 构建 Android |
| Android SDK | `C:\Android\sdk`（platforms;android-35、build-tools;35.0.0、platform-tools、cmdline-tools） | Android 构建 |
| WSL 发行版 | `FedoraLinux-45`（用户 `blueice`） | Rust 核心测试、`cargo-xwin` 交叉编译、Android NDK 编译 |
| rustup / Rust | rustup 1.29.4，stable `rustc 1.100.1`，组件 `rustfmt`、`clippy` | 核心与桌面端 Rust 开发 |
| Rust 目标 | `x86_64-unknown-linux-gnu`、`x86_64-pc-windows-msvc`、`aarch64-linux-android`、`x86_64-linux-android` | 核心测试 / Tauri 2 Windows exe / Android JNI |
| `cargo-xwin` | `clang` / `lld` / `llvm` / `nasm`（缓存 `/home/blueice/.xwin-cache`） | 在 Linux WSL 中交叉编译 Tauri 2 `x86_64-pc-windows-msvc` |
| Android NDK | r27（27.0.12077973）`/home/blueice/android-ndk-r27`（Linux 版） | 交叉编译 `libsciark_jni.so` / `libsciark_env.so` |

## 2. Windows 用户环境变量

通过 `[Environment]::SetEnvironmentVariable(..., "User")` 持久化：

| 变量 | 值 |
| --- | --- |
| `JAVA_HOME` | `C:\Android\tools\jdk21` |
| `SCIARK_JAVA_HOME` | `C:\Android\tools\jdk21`（`scripts/package-native.ps1` 使用） |
| `ANDROID_HOME` / `ANDROID_SDK_ROOT` | `C:\Android\sdk` |

`platforms/android/local.properties` 已写入 `sdk.dir=C:/Android/sdk`（被 `.gitignore` 忽略）。

## 3. WSL Fedora 配置

### 3.1 rustup

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
source "$HOME/.cargo/env"
rustup component add rustfmt clippy
rustup target add x86_64-pc-windows-msvc aarch64-linux-android x86_64-linux-android
```

`~/.bashrc` 与 `~/.profile` 已包含 `. "$HOME/.cargo/env"`。

### 3.2 `~/.cargo/config.toml`

```toml
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"

[target.aarch64-linux-android]
linker = "/home/blueice/android-ndk-r27/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang"

[target.x86_64-linux-android]
linker = "/home/blueice/android-ndk-r27/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android26-clang"

[env]
CC_aarch64_linux_android = "/home/blueice/android-ndk-r27/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang"
AR_aarch64_linux_android = "/home/blueice/android-ndk-r27/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar"
CC_x86_64_linux_android = "/home/blueice/android-ndk-r27/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android26-clang"
AR_x86_64_linux_android = "/home/blueice/android-ndk-r27/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar"
```

### 3.3 Android NDK r27（Linux 版）

```bash
cd ~
curl -L --fail -o android-ndk-r27-linux.zip https://dl.google.com/android/repository/android-ndk-r27-linux.zip
unzip -q android-ndk-r27-linux.zip   # 解压为 ~/android-ndk-r27
```

## 4. 常用命令

Windows（Git Bash）：

```bash
# 桌面端前端构建（Windows）
cd platforms/desktop
npm ci && npm run build

# Android KMP + CMP（新开终端已自动带 JAVA_HOME/ANDROID_HOME；也可显式指定）
cd platforms/android
JAVA_HOME='C:\Android\tools\jdk21' ./gradlew.bat --no-daemon :shared:jvmTest :shared:testDebugUnitTest :app:testDebugUnitTest :app:assembleRelease

# 打包（Windows Tauri 2 zip + Android apk + manifest）
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-native.ps1 -Platform all
node scripts/release-manifest.mjs
node scripts/release-manifest.mjs --check
```

WSL Fedora（`wsl -d FedoraLinux-45 -- bash -lc '…'`）：

```bash
# 核心检查（fmt / clippy / test）
cd /mnt/c/Users/wenyu/Documents/Dev/SciArk/core
CARGO_TARGET_DIR=/home/blueice/sciark-target cargo fmt --all -- --check
CARGO_TARGET_DIR=/home/blueice/sciark-target cargo clippy --workspace --locked --all-targets -- -D warnings
CARGO_TARGET_DIR=/home/blueice/sciark-target cargo test --workspace --locked

# 桌面端策略/运行时与 core_probe_e2e + Windows MSVC 交叉编译
cd /mnt/c/Users/wenyu/Documents/Dev/SciArk/platforms/desktop
CARGO_TARGET_DIR=/home/blueice/sciark-desktop-target cargo test --locked -p sciark-campus-core -p sciark-desktop-runtime
XWIN_CACHE_DIR=/home/blueice/.xwin-cache CARGO_TARGET_DIR=/home/blueice/sciark-desktop-target \
  cargo xwin build --release --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --features custom-protocol

# Android JNI（输出到 ~/sciark-target/<abi>/release/libsciark_jni.so）
cd /mnt/c/Users/wenyu/Documents/Dev/SciArk/core
CARGO_TARGET_DIR=/home/blueice/sciark-target cargo build --release -p sciark-jni --target aarch64-linux-android --offline
CARGO_TARGET_DIR=/home/blueice/sciark-target cargo build --release -p sciark-jni --target x86_64-linux-android --offline
```

部署 Android JNI 交叉编译产物：

```bash
cp /home/blueice/sciark-target/aarch64-linux-android/release/libsciark_jni.so \
   /mnt/c/Users/wenyu/Documents/Dev/SciArk/platforms/android/app/src/main/jniLibs/arm64-v8a/
cp /home/blueice/sciark-target/x86_64-linux-android/release/libsciark_jni.so \
   /mnt/c/Users/wenyu/Documents/Dev/SciArk/platforms/android/app/src/main/jniLibs/x86_64/
```

替换 `jniLibs/*.so` 后，Android 构建建议先 `gradlew.bat clean` 再打包，避免增量缓存留下旧原生库。

## 5. 本机验证结果

- 工作区全量验证：Windows `dotnet clean` 后重建（SDK 9.0.321，0 警告 / 0 错误）、Android `gradlew.bat --no-daemon clean testDebugUnitTest assembleDebug`（JDK 21）、`scripts/package-native.ps1 -Platform all` 与 `node scripts/release-manifest.mjs --check` 均通过。
- 干净检出验证：使用 `git worktree` 在 `.research/repro-head` 检出 `b35c324` 验证——Windows 解决方案 0 警告 / 0 错误；Fedora WSL 中 `cargo test --workspace --offline` 全部通过；Android `gradlew --no-daemon --no-build-cache clean testDebugUnitTest` 实际编译通过，442 项测试 / 0 失败。
- 2026-12-21 检查发现 0.22 重构改动原先未提交（干净检出缺 `ai_usage` / `model_profiles`、`Models/ResearchDeskModels.cs`、`LongformContracts.kt` / `EndpointPolicy.kt` 等）；已拆分提交后三端可从 HEAD 干净复现。
- 原生二进制（`sciark_core.dll`、`jniLibs/**/libsciark_jni.so`）按仓库规则不提交，新检出的机器需按第 4 节重新交叉编译并部署；因此干净检出中的 Android 测试与构建可用，但运行时需先替换为新 `.so` 才能使用 `review.*` / `copilot.explain`。

见 `docs/design/UI-REDESIGN.md` 第 11 节与根 `README.md`；核心命令均已在上述配置下实际运行通过。

## 6. Android 仪器化验收与发布签名（0.29.0）

- 仪器化验收：`platforms/android/app/src/androidTest/java/com/sciark/android/` 下提供 `CoreFlowSmokeTest`（真机/模拟器启动 `MainActivity` 走查启动页与研究工作台入口）与 Compose 组件验收（研究入门清单、Windows 完成提示）。本机无模拟器时可用：
  `cd platforms/android && JAVA_HOME='C:\Android\tools\jdk21' ./gradlew.bat --no-daemon connectedDebugAndroidTest`（需已连接设备或运行中的 AVD；CI 默认不运行仪器化测试以保持离线可复现）。
- 发布签名配置：`build.gradle.kts` 仅从环境变量读取 `SCIARK_KEYSTORE_PATH`、`SCIARK_KEYSTORE_PASSWORD`、`SCIARK_KEY_ALIAS`、`SCIARK_KEY_PASSWORD`；四个齐全时 `assembleRelease` 生成已签名 APK，否则保持未签名。可运行 `./gradlew.bat --no-daemon verifyReleaseSigningConfig` 查看当前签名状态（只输出是否配置与缺失变量名，不打印口令）；CI 通过 `ANDROID_KEYSTORE_BASE64` 等 Secrets 配置正式签名，签名文件与口令永不进入仓库。
- 本地模型包：Windows 可选重排包 `bge-reranker-v2-m3` 尚未固定模型文件 SHA-256，因此当前状态为 `pending-pin`，不提供下载也不冒充已交付；检索排序自动回退到本地词法重排（`LocalRerank.RerankCandidates`），界面在「模型与隐私」如实说明。嵌入包 `multilingual-e5-small-qint8` 保持原有固定 SHA-256 下载与校验。

> 注：原 C# / .NET 9 / WinUI 3 客户端（`platforms/windows/`）已于去 C# 重构阶段 3 彻底移除，本仓库不再需要 .NET SDK 或 MinGW。桌面端请见第 7.1 节（Tauri 2 + WSL `cargo-xwin`）。

## 7. 桌面端 Tauri 2 与 Android KMP（`:shared` + `:app`）

### 7.1 Tauri 2 桌面端（`platforms/desktop/`）

- 架构：React + TypeScript + Vite + Tailwind CSS 前端 + Tauri 2 Rust 后端（直接静态链接 `core/sciark-core` `rlib`）+ 纯跨平台安全策略 crate `sciark-campus-core` + 桌面运行时 crate `sciark-desktop-runtime`（已承接 DPAPI 密钥库、模型网关/SSE、Local CLI、计算任务、局域网协作 Host/Guest/UDP 发现/HMAC-SHA256、数据目录偏好与校验更新下载，并附 `core_probe_e2e` 端到端集成测试）。
- 隔离校园浏览器：采用 **Zero-IPC Pull** 模型——`campus-browser` 窗口不在任何 `capabilities/*.json` 中（零 Tauri IPC），使用三级回退独立 WebView2 `data_directory`，禁用密码自动保存与表单自动填充，顶层跳转与 `window.open` / `target="_blank"` 均由 `CampusOriginAllowlist` 在 Rust 侧 Fail-Closed 拦截；仅由宿主经 `ICoreWebView2::ExecuteScript` 按需单向拉取编译期内嵌的 `platforms/shared/campus-page.js`。
- 前端构建与 PoC 夹具服务（Windows）：

```powershell
cd platforms\desktop
npm install
npm run build
# 启动回环 PoC 安全渗透页与 31 夹具服务（http://127.0.0.1:18765/ipc-probe.html）
npm run poc:server
```

- 纯 Rust 策略与桌面运行时单测与 Windows MSVC 交叉编译（WSL Fedora，`cargo-xwin` + `clang`/`lld`/`llvm`/`nasm`）：

```bash
# 纯 Rust 策略与桌面运行时单测（无需 GTK/WebKitGTK）
cd /mnt/c/Users/wenyu/Documents/Dev/SciArk/platforms/desktop
CARGO_TARGET_DIR=/home/blueice/sciark-desktop-target cargo test -p sciark-campus-core -p sciark-desktop-runtime

# 交叉编译 Windows x64 MSVC 可执行文件（产物在 WSL ext4，不提交到仓库）
XWIN_CACHE_DIR=/home/blueice/.xwin-cache \
CARGO_TARGET_DIR=/home/blueice/sciark-desktop-target \
cargo xwin build --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --features custom-protocol
```

### 7.2 Android KMP + Compose Multiplatform（`platforms/android/`）

- 模块结构：`:shared`（KMP `androidTarget` + `jvm()` + `iosX64/iosArm64/iosSimulatorArm64` + Compose Multiplatform `1.7.3`，承载纯多平台契约 DTO/规则、Meridian 3.0 主题、共享图标、`SciArkComponents`、`CopilotDialog`、`OnboardingChecklistCard` 与 `EditorLabels`）+ `:app`（保留 Android JNI `NativeCore`、Keystore、WebView 校园浏览器、`PdfRenderer` 及全部既有单测与 APK 产物路径）。
- `scripts/gen-icons.mjs` 的 Compose 输出路径已指向 `platforms/android/shared/src/commonMain/kotlin/com/sciark/android/ui/theme/SciArkIcons.kt`。
- 验证命令：

```powershell
$env:JAVA_HOME='C:\Android\tools\jdk21'
$env:ANDROID_HOME='C:\Android\sdk'
cd platforms\android
.\gradlew.bat --no-daemon :shared:jvmTest :shared:testDebugUnitTest :app:testDebugUnitTest :app:assembleDebug
```
