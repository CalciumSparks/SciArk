# SciArk Android（M1–M3.1）

SciArk 原生迁移的 Android 客户端：Kotlin + Jetpack Compose，通过 `native-core-v1` JSON 契约访问共享 Rust 内核。

- **M1**：原生启动页（最近项目、打开项目文件、新建研究项目）与工作区壳。
- **M2**：JNI 接入真实共享内核，并在工作区加入「文献雷达」：读取数据源目录、跨源检索、
  展示逐源报告、选择条目并收入当前课题。
- **M2.1**：收入后通过 `papers.list` 从共享内核读回课题文献库，显示总篇数与已存题录
  （标题 / 年份 / 出版物 / 来源）；空库与读取失败都有明确状态。
- **M3（基础版）**：新增「06 写作舱」，通过 `drafts.list/get/save` 读写共享内核中的
  LaTeX 草稿：草稿列表与新建、章节页签、章节正文编辑、LaTeX 源码编辑、保存、
  字数统计与未保存/已保存状态。
- **M3.1**：写作舱读取 `latex.status`，新增「桌面端排版」能力卡片；Android 内核固定报告
  `available=false`（`typesetting is desktop-only in M3.1`），因此界面只展示桌面端专属的
  禁用状态，不编译、不渲染、不伪造 PDF。源码编辑与保存保持可用，界面继续标注
  「LaTeX 源码模式，排版预览 M3.1」。

应用优先加载随 APK 打包的 `libsciark_jni.so` 调用共享内核；原生库缺失或加载失败时自动回退到纯
Kotlin 的 `DemoCore`，界面顶部明确标注「预览内核 DemoCore · 项目仅存于内存」。DemoCore 只实现
M1 的项目/设置方法与 `core.version`；`literature.*`、`papers.import`、`papers.list`、
`drafts.list/get/save` 与 `latex.status/compile` 会返回明确的 `unsupported` 错误，
**不会伪造检索结果、文献库、草稿或排版能力**。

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
│   │   ├── data/                       # 契约、仓库、DemoCore、草稿/排版状态模型、内核选择
│   │   └── ui/                         # 启动页、新建、工作区、文献雷达、写作舱、组件、主题
│   └── res/                            # 主题、颜色、图标
├── app/src/test/java/com/sciark/android/data/
│   ├── CoreContractTest.kt             # JSON 信封 / M2–M3.1 契约解析与编码
│   ├── DemoRepositoryTest.kt           # DemoCore、仓库往返、unsupported 语义
│   ├── TypesettingTest.kt              # latex.status 状态模型与禁用语义
│   └── WritingDraftsTest.kt            # 草稿本地模型：字数、脏标记、保存请求
└── README.md
```

## 前置要求

| 依赖 | 版本 |
| --- | --- |
| JDK | 17–21（AGP 8.7 支持；本次验证使用 JDK 21，系统 Java 25 不作为构建 JDK） |
| Android SDK Platform | 35 |
| Android Build-Tools | 35.0.0 |
| Android Platform-Tools | 最新稳定版 |
| Gradle | 8.10.2（仓库自带 Wrapper；网络受限时可用本机同版本安装） |
| Android NDK（仅重建原生库时需要） | 27.0.12077973 |

### 1. 安装 JDK 17 或 21

Windows（二选一）：

```powershell
winget install --id Microsoft.OpenJDK.17 -e
# 或直接下载解压：
curl.exe -L -o "$env:TEMP\jdk17.zip" https://aka.ms/download-jdk/microsoft-jdk-17-windows-x64.zip
Expand-Archive "$env:TEMP\jdk17.zip" "$env:USERPROFILE\.jdks"
```

macOS：`brew install openjdk@17`；Ubuntu/Debian：`sudo apt install openjdk-17-jdk`。

构建时让 Gradle 使用 JDK 17 或 21（也可在 Android Studio 的 Gradle JDK 设置里选择；若本机已装 21，直接把 `JAVA_HOME` 指向其安装目录即可）：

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

# JVM 单元测试（契约 + DemoCore + 草稿模型，不需要模拟器）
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
{"id":"...","ok":true,"result":{"version":"0.4.1","contract":1}}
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

M3 新增（共享内核 0.4.0）：

- `drafts.list`（参数 `projectId`）→ `{"drafts":[{id,title,updatedAt,templateId?,wordCount,sectionCount}]}`，
  按 `updatedAt` 倒序、同时间按 id 升序。未知课题、数据库尚未建立或没有草稿表时返回空列表，
  不视为错误。
- `drafts.get`（参数 `projectId`，`draftId` 可省略）→ 单篇草稿：
  `{id,projectId,title,sections:[{key,title,content,wordCount}],latexSource?,templateId?,createdAt,updatedAt}`。
  省略或留空 `draftId` 时返回最新一篇；草稿不存在、不属于该课题或参数为空时返回 `not_found`。
  `sections` 损坏时按空数组回退。
- `drafts.save`（参数 `projectId` + `draft`）→ 保存后的同一份草稿文档。`draft` 为
  `{id?,title,sections,latexSource?,templateId?}`：省略 `id` 时新建并由内核生成 UUID；
  更新时保留 `createdAt` 并刷新 `updatedAt`；标题为空时回退为「未命名文稿」。
  响应中的每个 section 带内核计算的字数，文档不额外提供顶层 `wordCount`。
- 字数规则：CJK 汉字/假名每字计 1，其他字母数字连续串计 1，标点与空白不计；只统计
  section 的 `content`，LaTeX 源码不计入；客户端提交的 `wordCount` 会被内核忽略并重算。
  草稿列表中的 `wordCount` 为各 section 字数之和，`sectionCount` 为章节数。

草稿模型、参数编码与响应解析同样集中在 `CoreContract.kt`，仓库方法为
`ProjectRepository.listDrafts/getDraft/saveDraft`；界面状态与纯模型（空白草稿、字数、脏标记、
保存请求映射）在 `data/WritingDrafts.kt`，便于 JVM 单元测试覆盖，不依赖 Android 运行时。

M3.1 新增（共享内核 0.4.1）：

- `latex.status`（参数 `{}`）→ `{available,engine,binary,cacheDir,reason}`。Android 构建在编译期
  排除 Tectonic，内核固定返回 `available:false`、`binary:null`、
  `reason:"typesetting is desktop-only in M3.1"`，`cacheDir` 仍为应用私有目录下的
  `tectonic-cache`。客户端不得据此推断可以预览 PDF。
- `latex.compile`（参数 `source` 必填，可选 `documentId`）→ `{compiled,engine,pdfBase64?,log,errors,durationMs}`；
  Android 端不调用该方法，也没有 PDF 渲染实现。参数为空由内核返回 `invalid_params`，引擎不可用
  返回 `engine_unavailable`，编译过程不会改写草稿。
- 排版状态模型与文案在 `data/Typesetting.kt`（`TypesetUiState`、`Typesetting`），仓库方法为
  `ProjectRepository.latexStatus()`；`latex.status` 调用失败（例如旧 JNI 返回 `unknown_method`）
  会显示真实错误与重试，而不是伪造可用状态。

模型与解析集中在 `app/src/main/java/com/sciark/android/data/CoreContract.kt`；仓库层
`ProjectRepository` 只负责构造请求、校验响应，不直接读写数据库。`storage_error` 的
`error.data`（`dataDir`、`dbPath`、`storage.kind`）会出现在错误提示里，便于定位设备上的存储问题。

## M3 写作舱

工作区导航中的「写作舱」接入共享内核的 `drafts.list` / `drafts.get` / `drafts.save`：

- 打开项目时自动载入草稿列表；无草稿时立即创建一份本地空白草稿（标题「未命名文稿」，
  含「第 1 节」），无需先手动点击新建。已有草稿时读取最新一份，并在草稿列表中点选切换。
- 编辑器包含草稿标题、章节页签与「＋ 新增一节」、章节正文编辑框、LaTeX 源码编辑框，
  以及「LaTeX 源码模式，排版预览 M3.1」的明确提示。M3.1 仍只编辑源码，Android 端不编译、
  不渲染 PDF；排版能力见下一节。
- 「保存草稿」通过 `drafts.save` 整篇提交（标题 + 全部章节 + LaTeX 源码 + 模板 id），
  内核返回更新后的文档与权威字数；保存中禁用按钮，成功后刷新草稿列表并把编辑状态标记为
  已保存。修改标题/章节/源码会立即标为「未保存修改」；保存请求在途时继续编辑，
  返回后仍保留新的未保存内容，不会用旧响应覆盖。
- 字数与节数显示在标题下方：优先采用内核对章节正文计算的 CJK 感知字数，未保存的本地
  修改则用同一套规则的客户端实现即时估算；LaTeX 源码本身的字符数单独显示，不计入正文字数。
- 草稿读取失败、列表读取失败、保存失败都显示带重试或错误说明的状态，不会清空本地正在
  编辑的内容。草稿列表为空、内核未返回数据、DemoCore 预览内核等分支各有独立提示。
- 草稿标题为空时保存会被客户端拦下并提示先填写标题；内核侧同样会把空标题回退为
  「未命名文稿」。切换草稿前若存在未保存修改，会提示先保存，避免丢失编辑内容。

## M3.1 排版状态（桌面端专属）

写作舱在「保存草稿」下方显示「桌面端排版」卡片，数据只来自 `latex.status`：

- 打开项目或进入写作模块时自动探测一次；卡片显示检查中、桌面端专属、内核报告可用或
  调用失败四种真实状态，并提供「检查/重新检查排版状态」。
- Android 内核返回 `available:false` 时，卡片明确写出内核的 `reason`（即
  `typesetting is desktop-only in M3.1`）以及 Android 不内置 Tectonic 的说明；
  「编译并预览 PDF（桌面端可用）」按钮始终保持禁用。
- 即使内核报告 `available:true`，Android 客户端 M3.1 也没有 `latex.compile` 调用与 PDF
  渲染实现，按钮仍然禁用，只展示引擎与可执行文件路径，不伪造预览。
- 旧 JNI 或尚未实现该方法的内核返回 `unknown_method` 时，卡片显示「无法读取排版状态」并
  保留重试；不会把未知能力当作可用，也不影响 LaTeX 源码编辑与 `drafts.save`。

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

> **当前 `libsciark_jni.so` 已按共享内核 0.4.1 重新交叉编译**（M3.1，在 WSL Fedora 43、
> Rust 1.96.0 与 Linux NDK r27 下完成），并替换了 `app/src/main/jniLibs/<abi>/`。产物为
> arm64-v8a 8,471,288 字节、x86_64 8,223,288 字节；`nm -D` 可见
> `Java_com_sciark_core_NativeCore_invoke`，`strings` 可检到
> `invalid drafts.list/get/save params`、`invalid latex.compile params` 与
> `typesetting is desktop-only in M3.1`。APK 中经 strip 打包的两个 ABI 库同样包含这些字符串。
> Windows 本机没有 Rust Android target，构建此类 `.so` 需要 Linux/WSL 加 Android
> 标准库与 NDK r27。若换回不含 `latex.status` 的旧库，写作舱会显示「无法读取排版状态」
> 并保留重试，不会伪造排版能力；`drafts.*` 亦保持同样的诚实降级。

## 权限说明

`AndroidManifest.xml` 只声明 `android.permission.INTERNET`。检索请求由共享内核发起，客户端
Kotlin 层不直接联网；项目文件通过系统文件选择器（SAF）导入，因此不需要存储权限。

## DemoCore

`data/DemoCore.kt` 是 `SciArkCoreClient` 的内存实现，覆盖 M1 的项目/设置方法与 `core.version`，
并带有三条演示项目用于 UI 预览。它不落盘，重启后恢复种子数据；输入校验与错误码（`invalid_params`、
`not_found`、`invalid_response`）和原生内核保持同一套契约。M2/M2.1 方法（`literature.*`、
`papers.import`、`papers.list`）、M3 草稿方法（`drafts.list/get/save`）与 M3.1 排版方法
（`latex.status/compile`）在 DemoCore 中明确返回 `unsupported`，提示安装包含
`libsciark_jni.so` 的原生构建，而不会生成模拟文献、草稿或排版能力。

## 设计

Material 3 浅色主题，取自桌面端 `src/renderer/src/styles/base.css` 的纸感中性色：
paper `#F2EFE6`、ink `#17201C`、pine `#244D40`、signal `#D9ED72`、gold `#B08D57`、
rust `#C84B31`，界面强调色为松绿而不是默认紫色。字体使用系统衬线/无衬线/等宽字体，
不打包第三方字体。

## 里程碑

- M1（已完成）：原生启动页、新建项目、工作区壳、设置展示、契约测试
- M2（已完成）：真实 JNI 内核接入、文献雷达（检索 / 逐源报告 / 收入课题）
- M2.1（已完成）：`papers.list` 读回课题文献库，收入后展示总篇数与已存题录
- M3（基础版已完成）：写作舱的草稿列表/新建/章节正文/LaTeX 源码/保存与字数状态
- M3.1（已完成）：`latex.status` 桌面端排版能力探测与禁用状态；Android 不编译、不渲染 PDF
- M4 计算：等待共享内核对应方法
- AI 与协作：等待共享设置与凭据管理方案（客户端不存密钥）

## 构建验证

本仓库不声称未经执行的构建结果。以下为 M3.1（含 0.4.1 JNI 重建）的实际执行记录
（2026-11-21，Windows 11 + WSL）：

- 环境：Microsoft OpenJDK 21（`D:\Program Files\Java\jdk-21`；系统默认 Java 25 不能用于
  Gradle）、Android SDK Platform 35、Build-Tools 35.0.0、platform-tools 37.0.3、
  NDK 27.0.12077973、Gradle 8.10.2。因当前网络无法下载 wrapper 分发包，本次构建直接使用
  本机已安装的 Gradle 8.10.2；`gradle-wrapper.properties` 未改动。重建 JNI 使用
  WSL Fedora 43、Rust 1.96.0、Linux NDK r27 的 `aarch64-linux-android26-clang` /
  `x86_64-linux-android26-clang`，源码为工作区中的共享内核 0.4.1（`drafts.rs`、`latex.rs`
  与 `dispatch.rs` 已含 `drafts.list/get/save` 和 `latex.status/compile`）。
- JNI 重建：设置 `SCIARK_NO_TECTONIC=1` 后执行
  `cargo build --release -p sciark-jni --offline`，分别为 arm64-v8a 与 x86_64 交叉编译；
  arm64-v8a `libsciark_jni.so` 8,471,288 字节、x86_64 8,223,288 字节。
  `readelf -h` 确认 ELF64 AArch64 / x86-64，`file` 标注 Android 26、NDK r27；
  `nm -D` 显示导出 `Java_com_sciark_core_NativeCore_invoke`，两个库均可检到
  `invalid drafts.list/get/save params`、`invalid latex.compile params` 与
  `typesetting is desktop-only in M3.1` 字符串。
- 构建（含测试）：`gradle --no-daemon --console=plain clean testDebugUnitTest assembleDebug`
  → `BUILD SUCCESSFUL in 46s`（42 个任务，29 个执行、13 个来自缓存）。
- 单元测试：54 个全部通过，0 failures / 0 errors（`CoreContractTest` 20 个、
  `DemoRepositoryTest` 18 个、`TypesettingTest` 7 个、`WritingDraftsTest` 9 个）。
  覆盖 `drafts.list/get/save` 与 `latex.status` 的请求编码与响应解析（含旧数据缺省字段、
  空 `draftId` 省略、正文与 LaTeX 空白保留、章节 `wordCount` 不提交、Android 的
  `binary:null` 与桌面端 `reason`）、DemoCore 对草稿/排版方法的 `unsupported` 语义，
  以及空白草稿、CJK 字数、脏标记、保存请求映射、草稿列表合并排序和排版状态机
  （加载/桌面端专属/可用仍禁用/失败重试/缺省 reason）。
- 产物：`app/build/outputs/apk/debug/app-debug.apk`，**23,011,071 字节**，
  SHA-256 `5DB9407C4C6EEC541C196C5E61E7FB300697ED19FE0048D9DE3E2206F3A1AA2B`；
  `aapt dump badging` 显示 `com.sciark.android`，versionCode 5 / versionName 0.4.1，
  minSdk 26 / targetSdk 35，声明 `android.permission.INTERNET`。
- APK 内原生库（读取 ZIP 目录与条目字节验证）：`lib/arm64-v8a/libsciark_jni.so`
  6,272,208 字节、`lib/x86_64/libsciark_jni.so` 6,702,160 字节；从 APK 解出后用
  `strings` 均能检到 `invalid drafts.list/get/save params`、`invalid latex.compile params`
  与 `typesetting is desktop-only in M3.1`。`libsciark_env.so`（约 4.2 KB）
  与 AndroidX 的 `libandroidx.graphics.path.so` 也在包内。
- 跨端参考：`platforms/shared/native-m3_1.sample.json` 的 `latex.status` Android 示例
  （`available:false`、`binary:null`、`reason` 精确匹配）与 `CoreContract.kt` 的
  `LatexStatus`/`Typesetting` 模型一致；`native-m3.sample.json` 的 `drafts.*` 示例继续
  与草稿模型、字数规则一致（「数字转型改变了创新生态。」= 11、
  「Hello, AI 驱动的世界！」= 7）。
- 未执行：模拟器/真机安装与界面截图验证。`adb devices -l` 无设备；SDK 内没有 `emulator`
  可执行文件，也没有 AVD（`~/.android/avd` 不存在），离线模拟器不可用。当前证据为编译、
  APK 打包与原生库检查（含 `drafts.*` / `latex.*` 字符串）、JVM 单元测试和共享内核 0.4.1
  的同契约样例；Android 上的端到端草稿读写与 `latex.status` 仍未在设备上验证。
- 增量打包注意：替换 `jniLibs` 后先 `clean` 再 `assembleDebug`；未 clean 的增量打包可能
  复用旧 APK 并留下未被 ZIP 目录引用的旧库数据，使产物异常增大（M2.1 曾观察到
  28,705,835 字节，clean 后恢复）。
