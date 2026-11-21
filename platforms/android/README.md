# SciArk Android（M1–M2.1）

SciArk 原生迁移的 Android 客户端：Kotlin + Jetpack Compose，通过 `native-core-v1` JSON 契约访问共享 Rust 内核。

- **M1**：原生启动页（最近项目、打开项目文件、新建研究项目）与工作区壳。
- **M2**：JNI 接入真实共享内核，并在工作区加入「文献雷达」：读取数据源目录、跨源检索、
  展示逐源报告、选择条目并收入当前课题。
- **M2.1**：收入后通过 `papers.list` 从共享内核读回课题文献库，显示总篇数与已存题录
  （标题 / 年份 / 出版物 / 来源）；空库与读取失败都有明确状态。

应用优先加载随 APK 打包的 `libsciark_jni.so` 调用共享内核；原生库缺失或加载失败时自动回退到纯
Kotlin 的 `DemoCore`，界面顶部明确标注「预览内核 DemoCore · 项目仅存于内存」。DemoCore 只实现
M1 的项目/设置方法与 `core.version`；`literature.*`、`papers.import` 与 `papers.list` 会返回明确的
`unsupported` 错误，**不会伪造检索结果或文献库**。

## 目录

```
platforms/android/
├── settings.gradle.kts / build.gradle.kts / gradle.properties
├── gradle/wrapper/                     Gradle Wrapper 8.10.2
├── app/build.gradle.kts
├── app/src/main/
│   ├── AndroidManifest.xml             # 仅 INTERNET（由共享内核发起检索请求）
│   ├── cpp/sciark_env.c                # 把 SCIARK_DATA_DIR 指向应用私有目录
│   ├── jniLibs/arm64-v8a/              # libsciark_jni.so + libsciark_env.so
│   ├── jniLibs/x86_64/                 # 同上
│   ├── java/com/sciark/core/           # NativeCore（JNI 入口，包名固定 com.sciark.core）
│   ├── java/com/sciark/android/
│   │   ├── MainActivity.kt
│   │   ├── data/                       # 契约、仓库、DemoCore、内核选择
│   │   └── ui/                         # 启动页、新建、工作区、文献雷达、组件、主题
│   └── res/                            # 主题、颜色、图标
├── app/src/test/java/com/sciark/android/data/
│   ├── CoreContractTest.kt             # JSON 信封 / M2–M2.1 契约解析与编码
│   └── DemoRepositoryTest.kt           # DemoCore、仓库往返、unsupported 语义
└── README.md
```

## 前置要求

| 依赖 | 版本 |
| --- | --- |
| JDK | 17（AGP 8.7 要求；本机 Java 25 不作为构建 JDK） |
| Android SDK Platform | 35 |
| Android Build-Tools | 35.0.0 |
| Android Platform-Tools | 最新稳定版 |
| Gradle | 无需安装，仓库自带 Wrapper 8.10.2 |
| Android NDK（仅重建原生库时需要） | 27.0.12077973 |

### 1. 安装 JDK 17

Windows（二选一）：

```powershell
winget install --id Microsoft.OpenJDK.17 -e
# 或直接下载解压：
curl.exe -L -o "$env:TEMP\jdk17.zip" https://aka.ms/download-jdk/microsoft-jdk-17-windows-x64.zip
Expand-Archive "$env:TEMP\jdk17.zip" "$env:USERPROFILE\.jdks"
```

macOS：`brew install openjdk@17`；Ubuntu/Debian：`sudo apt install openjdk-17-jdk`。

构建时让 Gradle 使用 JDK 17（也可在 Android Studio 的 Gradle JDK 设置里选择）：

```powershell
$env:JAVA_HOME = "C:\Users\<you>\.jdks\jdk-17"
# 或临时只作用于一条命令：
# .\gradlew.bat assembleDebug -Dorg.gradle.java.home="C:\Users\<you>\.jdks\jdk-17"
```

### 2. 安装 Android SDK 命令行工具

Windows：

```powershell
$sdk = "$env:LOCALAPPDATA\Android\Sdk"
$zip = "$env:TEMP\cmdline-tools.zip"
curl.exe -L -o $zip https://dl.google.com/android/repository/commandlinetools-win-11076708_latest.zip
Expand-Archive $zip "$env:TEMP\cmdline-tools"
New-Item -ItemType Directory -Force "$sdk\cmdline-tools" | Out-Null
Move-Item "$env:TEMP\cmdline-tools\cmdline-tools" "$sdk\cmdline-tools\latest"
& "$sdk\cmdline-tools\latest\bin\sdkmanager.bat" --sdk_root=$sdk `
    "platform-tools" "platforms;android-35" "build-tools;35.0.0"
```

macOS / Linux：下载 `commandlinetools-mac-11076708_latest.zip` 或
`commandlinetools-linux-11076708_latest.zip` 后，将解压出的 `cmdline-tools` 目录放到
`$ANDROID_HOME/cmdline-tools/latest`，再执行：

```bash
sdkmanager --sdk_root="$ANDROID_HOME" "platform-tools" "platforms;android-35" "build-tools;35.0.0"
```

在 `platforms/android/local.properties`（已被 `.gitignore` 忽略）写入 SDK 路径，或设置
`ANDROID_HOME` / `ANDROID_SDK_ROOT` 环境变量：

```properties
sdk.dir=C\:\\Users\\<you>\\AppData\\Local\\Android\\Sdk
```

## 构建与测试

```bash
cd platforms/android

# JVM 单元测试（契约 + DemoCore，不需要模拟器）
./gradlew testDebugUnitTest        # Windows: .\gradlew.bat testDebugUnitTest

# Debug APK
./gradlew assembleDebug            # Windows: .\gradlew.bat assembleDebug

# 安装到已连接的设备
./gradlew installDebug
```

产物：`app/build/outputs/apk/debug/app-debug.apk`。
首次构建会下载 Gradle 8.10.2 与 AGP 依赖，需要网络访问 `services.gradle.org`、
`dl.google.com` 和 `repo.maven.apache.org`。

替换 `app/src/main/jniLibs/<abi>/` 里的原生库后，建议先执行 `clean` 再 `assembleDebug`：
增量打包会复用旧 APK，可能留下未被 ZIP 目录引用的旧库数据，使产物明显大于实际内容。

## native-core-v1 契约

请求与响应都是单行 JSON 字符串，经 `NativeCore.invoke` 进出：

```json
{"id":"...","method":"core.version","params":{}}
{"id":"...","ok":true,"result":{"version":"0.3.0","contract":1}}
{"id":"...","ok":false,"error":{"code":"not_found","message":"没有找到项目"}}
```

M1 方法：`core.version`、`app.bootstrap`、`projects.list`、`projects.open`、`projects.create`、
`settings.get`。M2 新增：

- `literature.sources` → 数据源目录（`id/name/enabled/campus/reason`）。
- `literature.search`（参数 `query/sources/limit`）→ `results/reports/totalBeforeDedupe/duplicatesRemoved`。
- `papers.import`（参数 `projectId/records`）→ `imported/duplicates`，由内核去重并写入 SQLite。

M2.1 新增：

- `papers.list`（参数 `projectId` 必填；`limit` 可选，默认 50，范围 1–200；`offset` 可选，默认 0）
  → `{"total": N, "papers": [...]}`。`total` 是该课题总篇数（不受分页影响）；每条文献固定包含
  `id/title/authors/year/venue/doi/abstract/source/citationCount/tags/addedAt`，缺失字段按
  `""` / `[]` / `null` / `0` 回退，`year`、`doi` 允许为 `null`。未知 `projectId` 返回空库而不是错误；
  参数非法由内核返回 `invalid_params`。仓库层 `ProjectRepository.listPapers(projectId, limit, offset)`
  负责编码请求与解析结果，Android 端不直接读取 SQLite。

模型与解析集中在 `app/src/main/java/com/sciark/android/data/CoreContract.kt`；仓库层
`ProjectRepository` 只负责构造请求、校验响应，不直接读写数据库。`storage_error` 的
`error.data`（`dataDir`、`dbPath`、`storage.kind`）会出现在错误提示里，便于定位设备上的存储问题。

## JNI 接线

- Kotlin 入口：`app/src/main/java/com/sciark/core/NativeCore.kt`，包名固定为 `com.sciark.core`。
  方法与 Rust 导出符号一一对应：
  - `external fun invoke(request: String): String` ↔ `Java_com_sciark_core_NativeCore_invoke`
  - `private external fun setDataDir(path: String)` ↔ `Java_com_sciark_core_NativeCore_setDataDir`
- 动态库：`System.loadLibrary("sciark_jni")`，对应 `libsciark_jni.so`；加载前先加载
  `libsciark_env.so` 并写入 `SCIARK_DATA_DIR`。
- `MainActivity` 在 `onCreate` 中调用
  `NativeCore.prepare(File(filesDir, "core").apply { mkdirs() }.absolutePath)`。
  Android 进程默认的 HOME/temp 目录不可写；共享内核按 `SCIARK_DATA_DIR` 解析 SQLite 路径，
  因此必须由 `libsciark_env.so` 先把环境变量指到应用私有目录。
- 任一原生库缺失或加载失败都不会崩溃：`DefaultCore` 自动使用 `DemoCore`，UI 显示实际内核来源。
  将两个 `.so` 放入 `app/src/main/jniLibs/<abi>/` 即切换到真实内核。

### 重建 libsciark_jni.so

原生源码在 `core/sciark-jni`，Android 目录不复制其逻辑，只打包产物。需要 Rust 的 Android 标准库
（`rustup target add aarch64-linux-android x86_64-linux-android`）和 NDK r27。以 Linux/WSL 为例：

```bash
cd core
NDK=$HOME/android-ndk-r27/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_DIR=$HOME/.cache/sciark-jni-target

CC_aarch64_linux_android=$NDK/aarch64-linux-android26-clang \
AR_aarch64_linux_android=$NDK/llvm-ar \
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/aarch64-linux-android26-clang \
cargo build --release -p sciark-jni --target aarch64-linux-android

CC_x86_64_linux_android=$NDK/x86_64-linux-android26-clang \
AR_x86_64_linux_android=$NDK/llvm-ar \
CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$NDK/x86_64-linux-android26-clang \
cargo build --release -p sciark-jni --target x86_64-linux-android
```

把产物复制到对应 ABI 目录：

```bash
cp $CARGO_TARGET_DIR/aarch64-linux-android/release/libsciark_jni.so \
   platforms/android/app/src/main/jniLibs/arm64-v8a/
cp $CARGO_TARGET_DIR/x86_64-linux-android/release/libsciark_jni.so \
   platforms/android/app/src/main/jniLibs/x86_64/
```

### 重建 libsciark_env.so

```powershell
$bin = "$env:LOCALAPPDATA\Android\Sdk\ndk\27.0.12077973\toolchains\llvm\prebuilt\windows-x86_64\bin"
& "$bin\aarch64-linux-android26-clang.cmd" -shared -fPIC -O2 `
  -o app\src\main\jniLibs\arm64-v8a\libsciark_env.so app\src\main\cpp\sciark_env.c
& "$bin\x86_64-linux-android26-clang.cmd" -shared -fPIC -O2 `
  -o app\src\main\jniLibs\x86_64\libsciark_env.so app\src\main\cpp\sciark_env.c
```

APK 仅打包 `arm64-v8a` 与 `x86_64` 两个 ABI；其他 ABI 的设备会因缺少原生库回退到 DemoCore。
如需 32 位支持，按同样方式交叉编译并放入 `armeabi-v7a` / `x86`。

> **当前 `libsciark_jni.so` 已按共享内核 0.3.0 重新交叉编译**（M2.1 收尾时在 WSL Fedora 43、
> Rust 1.96.0 与 Linux NDK r27 下完成），并替换了 `app/src/main/jniLibs/<abi>/`。产物为
> arm64-v8a 8,277,888 字节、x86_64 8,022,416 字节；`llvm-nm -D` 可见
> `Java_com_sciark_core_NativeCore_invoke`，`strings` 可检到 `papers.list`。APK 中经 strip
> 打包的两个 ABI 库同样包含 `papers.list`。Windows 本机没有 Rust Android target，构建此类
> `.so` 需要 Linux/WSL 加 Android 标准库与 NDK r27。若换回不含 `papers.list` 的旧库，界面会
> 显示「文献库读取失败」并提供重试，不会伪造数据。

## 权限说明

`AndroidManifest.xml` 只声明 `android.permission.INTERNET`。检索请求由共享内核发起，客户端
Kotlin 层不直接联网；项目文件通过系统文件选择器（SAF）导入，因此不需要存储权限。

## DemoCore

`data/DemoCore.kt` 是 `SciArkCoreClient` 的内存实现，覆盖 M1 的项目/设置方法与 `core.version`，
并带有三条演示项目用于 UI 预览。它不落盘，重启后恢复种子数据；输入校验与错误码（`invalid_params`、
`not_found`、`invalid_response`）和原生内核保持同一套契约。M2/M2.1 方法（`literature.*`、
`papers.import`、`papers.list`）在 DemoCore 中明确返回 `unsupported`，提示安装包含
`libsciark_jni.so` 的原生构建，而不会生成模拟文献。

## 设计

Material 3 浅色主题，取自桌面端 `src/renderer/src/styles/base.css` 的纸感中性色：
paper `#F2EFE6`、ink `#17201C`、pine `#244D40`、signal `#D9ED72`、gold `#B08D57`、
rust `#C84B31`，界面强调色为松绿而不是默认紫色。字体使用系统衬线/无衬线/等宽字体，
不打包第三方字体。

## 里程碑

- M1（已完成）：原生启动页、新建项目、工作区壳、设置展示、契约测试
- M2（已完成）：真实 JNI 内核接入、文献雷达（检索 / 逐源报告 / 收入课题）
- M2.1（本目录）：`papers.list` 读回课题文献库，收入后展示总篇数与已存题录
- M3 写作、M4 计算：等待共享内核对应方法
- AI 与协作：等待共享设置与凭据管理方案（客户端不存密钥）

## 构建验证

本仓库不声称未经执行的构建结果。以下为 M2.1 收尾（含 0.3.0 JNI 重建）的实际执行记录
（2026-11-21，Windows 11 + WSL）：

- 环境：Microsoft OpenJDK 17、Android SDK Platform 35、Build-Tools 35.0.0、
  platform-tools 37.0.3、NDK 27.0.12077973、Gradle 8.10.2；重建 JNI 使用
  WSL Fedora 43、Rust 1.96.0、Linux NDK r27 的 `aarch64-linux-android26-clang` /
  `x86_64-linux-android26-clang`，源码为工作区中的共享内核 0.3.0（`papers.rs` 与
  `dispatch.rs` 已含 `papers.list`）。
- JNI 重建：两个 ABI 的 `libsciark_jni.so` 均以 `cargo build --release -p sciark-jni`
  交叉编译；arm64-v8a 8,277,888 字节、x86_64 8,022,416 字节，均为 ELF64 对应架构，
  `llvm-nm -D` 显示导出 `Java_com_sciark_core_NativeCore_invoke`，两个库均能检到
  `papers.list`。
- 构建（含测试）：`gradle --no-daemon --console=plain clean testDebugUnitTest assembleDebug`
  → `BUILD SUCCESSFUL in 31s`（42 个任务，20 个执行、22 个来自缓存）。
- 单元测试：25 个全部通过，0 failures / 0 errors（`CoreContractTest` 13 个、
  `DemoRepositoryTest` 12 个）。覆盖 `papers.list` 的 11 个固定字段解析、
  默认/显式分页参数编码、请求方法名，以及 DemoCore 的 `unsupported` 语义。
- 产物：`app/build/outputs/apk/debug/app-debug.apk`，**22,635,951 字节**，
  `com.sciark.android`，versionCode 3 / versionName 0.3.0，minSdk 26 / targetSdk 35，
  声明 `android.permission.INTERNET`。该大小比替换旧库前的 22,162,607 字节只增加约
  0.47 MB，与两个 ABI 新库的增量相符。
- APK 内原生库（读取 ZIP 目录与条目字节验证）：`lib/arm64-v8a/libsciark_jni.so`
  6,131,064 字节、`lib/x86_64/libsciark_jni.so` 6,540,032 字节，二者均能检到
  `papers.list`（`libsciark_env.so` 与 AndroidX 的 `libandroidx.graphics.path.so`
  也在包内，前者按设计不含契约方法名）。
- 增量打包注意：先只执行 `assembleDebug`（未 clean）时，复用旧 APK 的打包过程会在
  新 arm64 库条目之前留下约 6.09 MB 未被 ZIP 目录引用的旧数据，APK 因此显示为
  28,705,835 字节；`clean` 后重新打包恢复为上述 22,635,951 字节。这也是上文建议替换
  原生库后先 clean 的原因。
- 未执行：模拟器/真机安装与界面截图验证。`adb devices -l` 无设备；SDK 内没有 `emulator`
  可执行文件，也没有 AVD（`~/.android/avd` 不存在），离线模拟器不可用。当前证据为编译、
  APK 打包与原生库检查（含 `papers.list` 字符串）、JVM 单元测试；`papers.list` 的
  端到端设备行为仍未验证。
- 网络说明：本机访问 `services.gradle.org` 会 307 跳转到 GitHub（当前网络不可达），
  因此首次 wrapper 引导改用腾讯镜像的同一份 Gradle 8.10.2 分发包（SHA-256
  `31C55713E40233A8303827CEB42CA48A47267A0AD4BAB9177123121E71524C26`，与官方发布一致），
  仓库内的 `gradle-wrapper.properties` 仍保留官方 URL。网络受限时可临时把
  `distributionUrl` 指向同一版本的镜像或本地分发包。
