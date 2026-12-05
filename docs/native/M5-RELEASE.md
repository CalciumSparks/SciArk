# M5.1 打包、签名与发布清单

M5.1 把三端原生客户端做成可重复复现的发布包，并给更新检查提供一份机器可读的清单。
本文只覆盖原生 Windows / Linux / Android；legacy desktop 桌面包仍走原有的 legacy desktop-builder
流程，macOS 不在本轮范围内。

版本唯一来源是 `release/version.json`：

```json
{ "version": "0.15.0", "channel": "stable" }
```

打包脚本会先核对它与 `core/Cargo.toml`、Android `versionName`、GTK `Cargo.toml`
和 WinUI csproj 的 `<Version>`；任何一处不一致都会以中文列出全部来源并停止，
不会打出“壳里 0.15.0、内核 0.14.0”的包。

## 前置条件

| 平台 | 本机依赖 |
| --- | --- |
| Windows | .NET 9 SDK、PowerShell 7；WinUI 3 自包含发布（Windows App SDK 由包内提供） |
| Linux | WSL 发行版 `FedoraLinux-43`、cargo、GTK 4.22 / WebKitGTK 6.0 开发包；运行时也需要对应的 GTK 4 + WebKitGTK 6.0 + libsoup3 |
| Android | JDK 21（默认 `D:\Program Files\Java\jdk-21`）、Android SDK 35（默认 `D:\Android\sdk`）、仓库内 Gradle Wrapper |
| 清单 | Node.js 18+（本机为 v24） |

Windows 发布前脚本会自动结束正在运行的 `SciArk.WinUI`；这是本项目自己的进程，
不处理别的应用程序。

## 一条命令

```powershell
# 三端全打
pwsh -File scripts/package-native.ps1 -Platform all

# 单平台
pwsh -File scripts/package-native.ps1 -Platform windows
pwsh -File scripts/package-native.ps1 -Platform linux
pwsh -File scripts/package-native.ps1 -Platform android

# 只重新组装已有构建输出（不编译）
pwsh -File scripts/package-native.ps1 -Platform all -SkipBuild
```

版本号没有命令行覆盖参数，改版本就改 `release/version.json` 和四个构建文件，
再重跑脚本。中间目录在 `release/stage/`，可以随时删除。

### Windows

脚本执行：

```powershell
dotnet publish platforms\windows\SciArk.WinUI\SciArk.WinUI.csproj `
  -c Release -r win-x64 --self-contained true -p:Platform=x64 `
  -o release\stage\win-x64
```

`dotnet publish` 不负责原生核心：如果输出目录没有 `sciark_core.dll`，脚本会从
`platforms\windows\SciArk.WinUI\sciark_core.dll` 复制；两处都没有则直接报错。
整个发布目录（含 `SciArk.WinUI.exe`、`sciark_core.dll`、Windows App SDK 运行时文件）
压成 `release/SciArk-<version>-win-x64.zip`，zip 根目录就是发布目录内容。

签名是可选的，默认不签：

```powershell
$env:SCIARK_SIGNTOOL = 'C:\Program Files (x86)\Windows Kits\10\bin\...\signtool.exe'
$env:SCIARK_SIGN_PFX = 'D:\certs\sciark.pfx'
$env:SCIARK_SIGN_PASSWORD = '...'                # 可选
$env:SCIARK_SIGN_TIMESTAMP = 'http://timestamp.digicert.com'  # 可选
pwsh -File scripts/package-native.ps1 -Platform windows -Sign
```

只有同时设置了 `SCIARK_SIGNTOOL` 和 `SCIARK_SIGN_PFX` 且传了 `-Sign` 才会对
`SciArk.WinUI.exe` 与 `sciark_core.dll` 调用 `signtool sign /fd SHA256`；缺少
任一条件时打印“保持未签名”，不会伪造签名。

### Linux

脚本通过 WSL 构建：

```bash
wsl -d FedoraLinux-43 -- bash -lc \
  "cd /mnt/d/Users/wenyu/Documents/Dev/SciArk/platforms/linux/sciark-gtk && cargo build --release"
```

产物 `target/release/sciark-gtk` 与 `.desktop` 文件、该 crate 的 README 一起放进
`release/stage/linux-x64/`，再在 WSL 里 `chmod +x` 后用 `tar -czf` 打包为
`release/SciArk-<version>-linux-x64.tar.gz`（保留可执行位）。压缩包只含这三个文件；
GTK 4、WebKitGTK 6.0、libsoup3 等系统库不随包分发，目标机需要自行安装（Fedora 43
的包名见 `platforms/linux/sciark-gtk/README.md`）。Linux 包不做 GPG 签名。

### Android

脚本固定使用 JDK 21（默认 `D:\Program Files\Java\jdk-21`，可用 `SCIARK_JAVA_HOME`
覆盖），并设置/沿用 `ANDROID_HOME` 后执行。Gradle 8.10.2 不支持 Java 25，若环境里
`JAVA_HOME` 指向更高版本，直接跑 `gradlew` 会失败，脚本必须把版本钉住：

```powershell
cd platforms\android
.\gradlew.bat --no-daemon assembleRelease
```

- 配置了 `SCIARK_KEYSTORE_PATH`、`SCIARK_KEYSTORE_PASSWORD`、`SCIARK_KEY_ALIAS`、
  `SCIARK_KEY_PASSWORD` 时，gradle 使用 release signingConfig 产出已签名 APK。
- 没有 keystore 时 release 构建仍然成功，但 APK 是 `app-release-unsigned.apk`；
  脚本按原名复制为 `release/SciArk-<version>-android.apk` 并明确报告“未签名”。
- 只有 `assembleRelease` 整体失败时才回退 `assembleDebug`，此时会打印警告：
  debug 签名不能当正式发布包。
- 仓库不存放任何 keystore，也不生成假证书。

## 发布清单

```powershell
# 生成 release/manifest.json + release/CHECKSUMS.txt
node scripts/release-manifest.mjs

# 发布说明默认取 release/notes.md；也可临时覆盖
node scripts/release-manifest.mjs --notes "本次修复 ..."
node scripts/release-manifest.mjs --notes-file path\to\notes.md

# 校验已有清单：schema、版本、文件存在、字节数、SHA-256、CHECKSUMS.txt
node scripts/release-manifest.mjs --check
```

生成逻辑只收纳与 `release/version.json` 同版本的三个命名产物：

```
release/SciArk-<version>-win-x64.zip
release/SciArk-<version>-linux-x64.tar.gz
release/SciArk-<version>-android.apk
```

`release/` 里旧版本或别的命名（包括 legacy desktop 时代的 `SciArk-2.10.0-*.zip`）会被
打印为“忽略”，不会写进清单。清单格式与 `protocol/native-core-v1.md` 的
`## M5 additions` 一致：

```json
{
  "schema": "sciark-release@1",
  "version": "0.15.0",
  "channel": "stable",
  "generatedAt": "2026-12-01T12:00:00Z",
  "notes": "……最多 2000 字符……",
  "assets": {
    "windows": { "file": "SciArk-0.15.0-win-x64.zip", "bytes": 123, "sha256": "64 位小写十六进制" },
    "linux":   { "file": "SciArk-0.15.0-linux-x64.tar.gz", "bytes": 456, "sha256": "..." },
    "android": { "file": "SciArk-0.15.0-android.apk", "bytes": 789, "sha256": "..." }
  }
}
```

`CHECKSUMS.txt` 是标准的 `sha256sum` 两空格格式，可人工复核：

```bash
cd release && sha256sum -c CHECKSUMS.txt
```

清单只描述本机生成的包，不会上传到任何服务器；发布时把 zip / tar.gz / apk 与
`manifest.json` 一起放到下载地址即可。`--check` 在任一文件缺失、字节数或哈希
不符时以非零退出。

## 本地更新检查

`app.checkUpdate` 接受 `http(s)` URL 或绝对文件路径。三端设置页都有“更新”卡片：
保存清单地址后点检查，显示当前版本、最新版本、channel、notes 和对应平台的
文件 / 字节数 / SHA-256。

本机联调可以直接指向清单文件：

- Windows：`D:\Users\wenyu\Documents\Dev\SciArk\release\manifest.json`
- WSL / Linux：`/mnt/d/Users/wenyu/Documents/Dev/SciArk/release/manifest.json`
- Android：把清单推到设备可读的位置（例如 `adb push release/manifest.json /sdcard/Download/`），
  再填 `/sdcard/Download/manifest.json`

当前包与清单同为 `0.15.0` 时检查结果是“已是最新”。要验证“有新版本”分支，
复制一份清单把 `version` 改成 `0.15.1`（并可用占位 asset），检查那一份；
不要为了测试改真实的 `release/manifest.json`。核心只读清单，不下载、不安装、
不启动任何程序，`checkedAt` 是检查完成时间。

## 本机实跑记录（2026-12-01）

下面是在本机 `D:\Users\wenyu\Documents\Dev\SciArk` 真实构建并生成清单的结果，
可直接用 `node scripts/release-manifest.mjs --check` 复核：

| 平台 | 产物 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| Windows | `SciArk-0.15.0-win-x64.zip` | 95,730,614 | `c9d3132a9d3fde7bab58a1e51d9f7bb7865c40dade6faf5b841002d540c2df83` |
| Linux | `SciArk-0.15.0-linux-x64.tar.gz` | 6,101,839 | `71a9c4a41cc1c4e004b37b123fb23495f510dbc1d2d570779668afbeb91e3d79` |
| Android | `SciArk-0.15.0-android.apk` | 29,612,829 | `80a5ecd817f636e95547563bd7c6af48b0ab9bc69670bc061dba6cab3693a3a8` |

- `release/manifest.json`（1,468 字节，`sciark-release@1`，version 0.15.0，stable）与
  `release/CHECKSUMS.txt`（3 行）由 `node scripts/release-manifest.mjs` 生成，
  `--check` 通过。
- 三个包都未签名：Windows 未调用 signtool；Android 为 unsigned release APK
  （无 `META-INF/*.RSA`，APK 内无签名块）；Linux 不做 GPG 签名。
- Windows 包内 `sciark_core.dll` 为 18,048,954 字节，SHA-256
  `edb3ca106a493a96bcc2bbeee3a3b2b0163465a7fb05f1d92de47f6fa283a9dc`。
- GTK 发布二进制由 `cargo build --release` 生成；包内只含 `sciark-gtk`、
  `sciark-gtk.desktop`、`README.md` 三个文件。
- Android 打包时 `gradlew assembleRelease` 成功；APK 内 `lib/<abi>/libsciark_jni.so`
  由 0.15.0 的 jniLibs 经 `stripReleaseDebugSymbols` 处理，源码库不随包分发。
- 本机 `D:` 曾因构建缓存写满导致 WinUI 的 `GenerateAppManifestFromAppx` 读到 0 字节
  的 `AppxManifest.xml`（`XmlException: Root element is missing`）；清理
  `obj/bin` 与可再生的 cargo `incremental` 缓存后重新 publish 即恢复。遇到同类
  MSB4018 时先删对应项目的 `obj` 再重试，不要改 csproj。

## 诚实边界

- 只有 zip / tar.gz / APK，没有 MSI、MSIX、AppImage、Flatpak、公证或安装器脚本。
- 默认不签名：Windows 是未签名 exe/dll，Android 是 unsigned release 或回退的
  debug APK；签名需要自备证书，仓库不含私钥。
- 没有自动更新：更新检查只比较版本并展示下载信息，下载、校验、替换都要人工完成。
- Linux 包不捆绑 GTK/WebKitGTK，跨发行版兼容性取决于系统库版本。
- 只构建 win-x64 / linux-x64 / Android 通用 APK；没有 Windows arm64、Linux arm64
  或 macOS 包。
- `release/` 产物留在本机，是否上传、发布到哪个渠道由人工决定；`manifest.json`
  与 `CHECKSUMS.txt` 只在执行脚本后存在。
