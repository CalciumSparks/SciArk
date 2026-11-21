# SciArk Android（M1）

SciArk 原生迁移的 Android 客户端：Kotlin + Jetpack Compose，通过 `native-core-v1` JSON 契约访问共享内核。
M1 范围是原生启动页（最近项目、打开项目文件、新建研究项目）和工作区壳；文献（M2）、写作（M3）、计算（M4）
模块只呈现入口与边界，能力随后续内核契约逐步接入，Android 端不复制桌面端逻辑。

JNI 原生库尚未产出时应用会自动回退到纯 Kotlin 的 `DemoCore`，启动页顶部会明确标注
「预览内核 DemoCore · 项目仅存于内存」。

## 目录

```
platforms/android/
├── settings.gradle.kts / build.gradle.kts / gradle.properties
├── gradle/wrapper/                 Gradle Wrapper 8.10.2
├── app/build.gradle.kts
├── app/src/main/
│   ├── AndroidManifest.xml         # 无 INTERNET / 存储权限
│   ├── java/com/sciark/android/
│   │   ├── MainActivity.kt
│   │   ├── data/                   # 契约、仓库、DemoCore、JNI 入口
│   │   └── ui/                     # 启动页、新建、工作区、组件、主题
│   └── res/                        # 主题、颜色、图标
├── app/src/test/java/com/sciark/android/data/
│   ├── CoreContractTest.kt         # JSON 信封解析 / 编码
│   └── DemoRepositoryTest.kt       # DemoCore + 仓库往返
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

## native-core-v1 契约

请求与响应都是单行 JSON 字符串，经 `NativeCore.invoke` 进出：

```json
{"id":"...","method":"core.version","params":{}}
{"id":"...","ok":true,"result":{"version":"0.1.0","contract":1}}
{"id":"...","ok":false,"error":{"code":"not_found","message":"没有找到项目"}}
```

M1 使用的方法：`core.version`、`app.bootstrap`、`projects.list`、`projects.open`、
`projects.create`、`settings.get`。模型与解析集中在
`app/src/main/java/com/sciark/android/data/CoreContract.kt`；仓库层
`ProjectRepository` 只负责构造请求、校验响应，不直接读写数据库。

JNI 接线：

- Kotlin 声明：`object NativeCore { external fun invoke(request: String): String }`
- 期望的库名：`libsciark_core.so`（`System.loadLibrary("sciark_core")`）
- 对应 JNI 符号：`Java_com_sciark_android_data_NativeCore_invoke`（Kotlin `object` 对应
  `jobject`，参数 `jstring`，返回 `jstring`）；本地实现应调用 C ABI
  `sciark_core_invoke`，并用 `sciark_core_free` 释放内核返回的内存。
- 加载失败（例如 M1 阶段库尚未随 APK 打包）不会崩溃：`DefaultCore` 自动使用 `DemoCore`，
  UI 明确显示内核来源。将 `.so` 放入 `app/src/main/jniLibs/<abi>/` 即可切换。

Android 客户端不申请网络权限，也不读写 SQLite；项目数据由共享内核持有。

## DemoCore

`data/DemoCore.kt` 是 `SciArkCoreClient` 的内存实现，覆盖 phase 1 的六个方法，并带有三条
演示项目用于 UI 预览。它不落盘，重启后恢复种子数据；输入校验与错误码（`invalid_params`、
`not_found`、`invalid_response`）和原生内核保持同一套契约。它只用于 JNI 就绪前的开发预览，
不会替代共享内核。

## 设计

Material 3 浅色主题，取自桌面端 `src/renderer/src/styles/base.css` 的纸感中性色：
paper `#F2EFE6`、ink `#17201C`、pine `#244D40`、signal `#D9ED72`、gold `#B08D57`、
rust `#C84B31`，界面强调色为松绿而不是默认紫色。字体使用系统衬线/无衬线/等宽字体，
不打包第三方字体。

## 里程碑

- M1（本目录）：原生启动页、新建项目、工作区壳、设置展示、契约测试
- M2 文献、M3 写作、M4 计算：等待共享内核对应方法
- AI 与协作：等待共享设置与凭据管理方案（客户端不存密钥）

## 构建验证

本仓库不声称未经执行的构建结果。以下为实际执行记录（2026-11-21，Windows 11）：

- 环境：Microsoft OpenJDK 17.0.21.1、Android SDK Platform 35、Build-Tools 35.0.0、
  platform-tools 37.0.3、Gradle 8.10.2。
- 构建：`gradle --no-daemon --console=plain testDebugUnitTest assembleDebug`
  → `BUILD SUCCESSFUL in 7m 36s`（41 个任务）。Wrapper 路径同样验证：
  `.\gradlew.bat --no-daemon --console=plain assembleDebug`
  → `BUILD SUCCESSFUL in 36s`（增量构建，35 个任务 up-to-date）。
- 单元测试：14 个测试全部通过（`CoreContractTest` 6 个、`DemoRepositoryTest` 8 个），
  0 failures / 0 errors。
- 产物：`app/build/outputs/apk/debug/app-debug.apk`（9,847,661 字节，
  `com.sciark.android`，versionName 0.1.0，minSdk 26 / targetSdk 35）。
- 未执行：模拟器/真机安装与界面截图验证。APK 尚未打包 `libsciark_core.so`，
  启动后使用 DemoCore 并在界面顶部明确标注“预览内核 DemoCore”。
- 网络说明：本机访问 `services.gradle.org` 会 307 跳转到 GitHub（当前网络不可达），
  因此首次 wrapper 引导改用腾讯镜像的同一份 Gradle 8.10.2 分发包（SHA-256
  `31C55713E40233A8303827CEB42CA48A47267A0AD4BAB9177123121E71524C26`，与官方发布一致），
  仓库内的 `gradle-wrapper.properties` 仍保留官方 URL。网络受限时可临时把
  `distributionUrl` 指向同一版本的镜像或本地分发包。
