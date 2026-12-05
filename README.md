# 智研方舟 SciArk

**从问题到成稿，把散落的研究工作收束成一条可回看的航线。**

<p>
  <strong>0.20.0</strong> · Windows / Linux / Android 三端原生客户端 ·
  Rust 共享内核 · 本地优先 · 证据可追溯
</p>

<p>
  <code>WinUI 3 + Windows App SDK (C#)</code> ·
  <code>Kotlin + Jetpack Compose</code> ·
  <code>GTK 4 (Rust)</code> ·
  <code>Rust core + SQLite</code>
</p>

> **单栈说明（2026-12-04）**：项目已整体迁移到三端原生客户端，仓库只保留 `core` 与
> `platforms` 下的原生实现。当前发布版本为 `0.20.0`，共享内核 `core 0.20.0 / contract 1`。
> 逐项台账见 [`docs/native/PARITY.md`](docs/native/PARITY.md)。

---

## 它解决什么问题

SciArk 不是通用聊天窗口，而是一张把研究过程串起来的工作台：检索、筛读、证据、分析、写作、审阅、协作都在同一个课题里完成，每一步留下可回看的输入与产物。

| 真实问题 | SciArk 的回应 |
| --- | --- |
| 文献散落在不同数据库、导出格式各异 | 统一文献雷达与题录库；RIS/BibTeX/DOI 导入；33 个校园来源目录与 3,278 所高校的 WebVPN 入口库 |
| 读了就忘、观点与原文对不上 | 证据矩阵、`[P#]` 引用、PDF 原位标注与圈选提问；引用只从题录库与已验证文本选择 |
| 写作与材料脱节、返工 | LaTeX 源码为真源、模板与编译预览、版本快照与恢复、参考文献与重编号 |
| AI 不可信、成本不可控 | 核心不接触密钥、不代理调用；各端自持密钥；AI 输出只是草稿，必须人工确认 |

## 架构

```text
┌──────────────┐   ┌──────────────┐   ┌──────────────┐
│ WinUI 3 (C#) │   │ GTK 4 (Rust) │   │ Android      │
│ WebView2     │   │ WebKitGTK 6  │   │ Compose      │
└──────┬───────┘   └──────┬───────┘   └──────┬───────┘
       │  JSON envelope   │                  │ JNI
       └──────────────┬───┴──────────────────┘
                      ▼
        ┌──────────────────────────────┐
        │ Rust core (sciark-core)      │
        │ SQLite · 迁移只增不删 · 审计 │
        │ 唯一写入者；无网络、无密钥   │
        └──────────────────────────────┘
```

- **契约**：[`protocol/native-core-v1.md`](protocol/native-core-v1.md)。请求/响应为 UTF-8 JSON，
  错误码在 v1 内稳定，客户端按 `code` 分支，不解析英文 `message`。
- **内核**：`core/`。项目、文献、PDF 字节与标注、写作草稿/模板/快照、引用、校园目录、
  计算任务账本、协作记录、更新检查。数据库迁移纯增量，缺列报 `storage_error` 而不重建。
- **三端**：`platforms/windows`、`platforms/android`、`platforms/linux/sciark-gtk`。
  每端独立处理 UI、窗口、密钥保管与网络；当内核没有对应能力时，界面上明确标“未实现”，
  不伪造能力。

## 已落地能力（M1–M8）

| 里程碑 | 内容 | 验证 |
| --- | --- | --- |
| M1 | 启动、课题导入/新建、工作区骨架 | 三端可构建，Windows 存储回退路径实测 |
| M2 | 文献雷达（Crossref/OpenAlex）、题录导入、文献库 | 三端真实检索与导入 |
| M2.2 | PDF 导入、读取、PDF 徽标 | WinUI WebView2、GTK 应用内阅读器、Android PdfRenderer |
| M2.3a | RIS 交接、33 个校园来源目录 | 三端同一契约；真实 RIS 记录入库 |
| M2.3.0 / M2.3.2 / M2.3.3 | 应用内校园登录窗口（WebView2 / WebView / WebKitGTK 6）、白名单、四键会话、8 h 过期、退出清除 | Windows 与 Android 用真实账号跑通 CAS → 门户 → IEEE Xplore → 提取 21 条入库；GTK 内嵌窗口与拦截路径 |
| M2.4 | 全国高校 WebVPN 入口库、选校、派生 30 个数据库入口 | 3,278 校 / 835 WebVPN / 8,730 条；派生公式与协议向量核对 |
| M2.5 | Gate M4 页面结构提议/保存/删除、页内桥接提取 | 7 字段归一化、8 源夹具检查 8/8 |
| M3.1–M3.2 | Tectonic 编译预览、模板、版本快照、自动保存、引用插入 | Windows/Linux 真实编译；Android 明示桌面专属 |
| M3.3–M3.4 | PDF 四类标注与压平导出、结构化引用、参考文献、引用重编号 | 三端；导出用第三方解析器复核 |
| M4.1 | 非密钥 AI 设置；各端自持密钥（DPAPI / Keystore / 0600 文件）并发起调用 | 三端连接测试与页面结构细化（本地 stub） |
| M4.2 | 计算任务账本；桌面端执行 Python/R/Shell，Android 只读 | WinUI/GTK 真实脚本与超时/取消路径 |
| M4.3 | 局域网协作记录、UDP 发现、配对、HMAC 签名的只读摘要 | 三端；GTK/WinUI 回环配对，Android 加入读取 |
| M5.1 | 打包、版本门禁、发布清单、只读更新检查 | Windows zip、GTK tar.gz、未签名 APK；三端检查更新 |
| M6 | 连接器注册表、外部工具审计事件、运行轨迹（内核 + WinUI/GTK/Android 只读页） | core 14 项测试；Probe 298/298；GTK 231；Android 337；`winui-trace-m6.png` / `m6-trace.png` / `m6-trace-timeline.png` |
| M7 | 全文能力矩阵、抓取账本与尝试记录；GTK 端到端开放获取下载、PDF 校验与文本提取 | core 10 项测试；GTK 237；Android 342；WinUI/GTK/Android 只读页；`winui-fulltext-m7.png` / `m7-fulltext.png` / `m7-fulltext-record.png` |
| M8 | 结构化论文分析（问题/设计/样本/方向/证据/可复现性/标签、缺失不编造）与主题覆盖（缺口/声明）；WinUI 规则分析、GTK 规则分析、Android 只读 | core 18 项测试；GTK 245；Android 349；Probe 304/304；`winui-an-m8.png` / `m8-analysis.png` / `m8-analysis-detail.png` |
| M9 | 段落诊断（长句/叠用模糊限定/套语/三项并列）、建议账本（生成、接受、拒绝、原文过期校验）、逐段溯源与事件；WinUI 生成与接受、GTK 生成与接受、Android 只读 | core 6 项测试；Probe 308/308；GTK 251；Android 356；`winui-editor-m9.png` / `winui-editor-m9-provenance.png` / `m9-editor.png` / `m9-editor-provenance.png` |
| M10 | 课题级本地 Git：草稿导出 `.sciark/state.json`、提交、历史、差异、确认恢复与 `vcs_events`；WinUI 完整面板、GTK 完整页、Android 只读取状态与事件 | core 7 项 M10 测试；Probe 314/314；GTK 258；Android 363；`winui-versions-m10.png` / `m10-vcs.png` / `m10-versions-events.png` |

**当前验证基线**：

- core `0.20.0`：`cargo test --offline` **443 passed**（26 个套件，含 M10 版本历史 7 项），`clippy -D warnings` 干净。
- Windows：`dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` **0 警告 0 错误**；
  Probe **314/314**（demo）、**283/283**（library-only）。
- Linux：`cargo test --offline` **258 passed**（M10 新增 7 项），`cargo build` 0 警告。
- Android：**363 JVM tests**，调试 APK 45,214,485 B（SHA256 `CD293F9A…D63E4DF7`），release APK 29,612,829 B（仍未签名，SHA256 `80A5ECD8…3A3A8`）。

## 仓库结构

```text
core/                  Rust 内核（sciark-core、FFI、JNI、CLI）
protocol/              native-core-v1 契约与错误码
platforms/windows/     WinUI 3 + Windows App SDK
platforms/android/     Kotlin + Jetpack Compose
platforms/linux/       GTK 4 + WebKitGTK 6
platforms/shared/      C 头文件与页面辅助脚本
docs/                  原生架构、迁移台账、路线图
docs/native/           PARITY 台账、认证桥与安全评审、发布清单
docs/research/         外部产品复核与长文架构研究笔记
resources/campus/      编译期内嵌的高校目录（core 读取）
scripts/               原生打包与发布清单脚本
release/               版本源、发布清单与校验和（产物不入库）
deliverables/          本地交付文档（不入库）
```

## 构建与测试

### Windows（.NET 9 SDK）

```powershell
copy core\target\release\sciark_core.dll platforms\windows\SciArk.WinUI\
dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64

# Probe（请用可写的数据目录；默认 %APPDATA% 在受管主机上可能被拒绝）
$env:SCIARK_PROBE_LIBRARY='1'; $env:SCIARK_PROBE_DEMO='1'
$env:SCIARK_DATA_DIR="$PWD\.research\probe-scratch"
dotnet run --project platforms\windows\SciArk.NativeCore.Probe -c Debug
```

### Linux（WSL / Fedora）

```powershell
wsl -d FedoraLinux-43 -- bash -lc 'cd /mnt/d/Users/wenyu/Documents/Dev/SciArk/platforms/linux/sciark-gtk &&
  CARGO_HOME=/home/blueice/.cargo-sciark CARGO_TARGET_DIR=/home/blueice/.cache/sciark-gtk-target
  cargo build --offline && cargo test --offline'
```

GTK 阅读器依赖运行期的 `poppler-utils`（`pdfinfo`/`pdftoppm`）；缺失时给出中文提示并可回退外部打开。

### Android（JDK 21 + SDK）

```powershell
$env:JAVA_HOME='D:\Program Files\Java\jdk-21'
$env:ANDROID_HOME='D:\Android\sdk'
cd platforms\android
.\gradlew.bat --no-daemon testDebugUnitTest assembleDebug
```

APK：`platforms\android\app\build\outputs\apk\debug\app-debug.apk`。

### 数据目录

各端首次启动会让你选择或确认数据目录；Windows 还支持 `native-data-dir.txt` 重定向。
课题是普通文件夹，里面是 `sciark.db`、`attachments/`、`snapshots/` 等，可直接备份或迁移。

## 打包与更新

`release/version.json` 是唯一版本源。`scripts/package-native.ps1` 先做四平台版本门禁，
再产出自包含 Windows 包、GTK `tar.gz` 与未签名 Android release APK；只有显式提供
`SCIARK_SIGNTOOL` / `SCIARK_SIGN_PFX` 时才调用签名。`scripts/release-manifest.mjs`
生成并 `--check` `release/manifest.json` 与 `CHECKSUMS.txt`。

`app.checkUpdate` 只读清单并显示当前/最新/资产，**不下载、不安装、不启动**。

## 数据、隐私与合规边界

- 不设云端账户，不依赖自建后端；课题数据在本地。
- 密钥不进内核、不进 SQLite、不进日志：Windows DPAPI、Android Keystore、GTK 0600 文件。
- 校园登录在应用内窗口由用户完成；只记 `state/origin/sourceId/lastCheckedAt` 四键，
  不保存密码、Cookie、MFA；「退出并清除」删除会话与站点数据。
- 不绕过付费墙、订阅、验证码或 DRM；不抓知网/万方/Web of Science 全文；
  全文获取只走开放获取或用户手动下载。
- 引用、页码、文献只从题录库、证据矩阵与已验证全文选择；不生成不存在的 DOI、URL、样本量或 p 值。
- 局域网配对与摘要是**明文 HTTP**，同网段可观察；beacon 会暴露设备名、可选邮箱与课题数。
- 发布产物**未签名**，无安装器、公证、增量更新或自动更新；Android release 仍需自备 keystore。

## 截图

<p>
  <img src="docs/screenshots/native/winui-writing-m32-templates.png" width="49%" alt="WinUI 3 写作舱">
  <img src="docs/screenshots/native/gtk-writing-m32-template.png" width="49%" alt="GTK 4 写作舱">
</p>
<p align="center"><sub>同一契约下的 Windows（左）与 Linux（右）写作舱</sub></p>

<p>
  <img src="docs/screenshots/native/android-campus-sources.png" width="32%" alt="Android 校园来源">
  <img src="platforms/android/docs/screenshots/m3_4-17-export-options.png" width="32%" alt="Android 标注导出">
  <img src="platforms/android/docs/screenshots/m5_1-update-check.png" width="32%" alt="Android 更新检查">
</p>
<p align="center"><sub>Android：33 个校园来源目录 · 标注导出选项 · 只读更新检查</sub></p>

<p>
  <img src="platforms/windows/docs/screenshots/m4_3-pair-code.png" width="49%" alt="WinUI 局域网配对">
  <img src="platforms/linux/sciark-gtk/screenshots/m4_3-grants-summary.png" width="49%" alt="GTK 局域网摘要">
</p>
<p align="center"><sub>局域网协作：邀请码配对与签名只读摘要（Windows / GTK）</sub></p>

<p>
  <img src="docs/screenshots/native/winui-trace-m6.png" width="49%" alt="WinUI 连接器与轨迹">
  <img src="platforms/linux/sciark-gtk/screenshots/m6-trace.png" width="49%" alt="GTK 连接器与轨迹">
</p>
<p align="center">
  <img src="platforms/android/docs/screenshots/m6-trace.png" width="24%" alt="Android 连接器目录">
  <img src="platforms/android/docs/screenshots/m6-trace-timeline.png" width="24%" alt="Android 课题时间线">
</p>
<p align="center"><sub>M6：14 个内置连接器与课题操作时间线（只读，Windows / GTK / Android）</sub></p>

<p>
  <img src="docs/screenshots/native/winui-fulltext-m7.png" width="49%" alt="WinUI 全文获取">
  <img src="platforms/linux/sciark-gtk/screenshots/m7-fulltext.png" width="49%" alt="GTK 全文获取">
</p>
<p align="center">
  <img src="platforms/android/docs/screenshots/m7-fulltext.png" width="24%" alt="Android 全文能力矩阵">
  <img src="platforms/android/docs/screenshots/m7-fulltext-record.png" width="24%" alt="Android 全文记录与尝试">
</p>
<p align="center"><sub>M7：来源能力矩阵、全文记录与抓取尝试（Windows / GTK / Android）</sub></p>

<p align="center">
  <img src="docs/screenshots/native/winui-an-m8.png" width="49%" alt="WinUI 结构化分析">
  <img src="platforms/linux/sciark-gtk/screenshots/m8-analysis.png" width="49%" alt="GTK 结构化分析">
</p>

<p align="center">
  <img src="platforms/android/docs/screenshots/m8-analysis.png" width="24%" alt="Android 主题覆盖">
  <img src="platforms/android/docs/screenshots/m8-analysis-detail.png" width="24%" alt="Android 分析详情">
</p>

<p align="center"><sub>M8：结构化分析与主题覆盖；规则引擎在原生内核内运行，缺失字段写“未记录”而不编造（Windows / GTK / Android）</sub></p>

<p align="center">
  <img src="docs/screenshots/native/winui-versions-m10.png" width="49%" alt="WinUI 版本控制">
  <img src="platforms/linux/sciark-gtk/screenshots/m10-vcs.png" width="49%" alt="GTK 版本控制">
</p>

<p align="center">
  <img src="platforms/android/docs/screenshots/m10-versions.png" width="24%" alt="Android 版本状态">
  <img src="platforms/android/docs/screenshots/m10-versions-events.png" width="24%" alt="Android 版本事件">
</p>

<p align="center"><sub>M10：课题本地 Git 的提交、差异与确认恢复；Android 只读，且在没有 Git 可执行文件时只展示事件账本（Windows / GTK / Android）</sub></p>

## 文档

- 路线图与近期/中期/远期拆分：[`docs/ROADMAP-VNEXT.md`](docs/ROADMAP-VNEXT.md)
- 原生迁移与逐项证据：[`docs/native/PARITY.md`](docs/native/PARITY.md)
- 架构：[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)；迁移决策：
  [`docs/native/migration-architecture.md`](docs/native/migration-architecture.md)
- 契约：[`protocol/native-core-v1.md`](protocol/native-core-v1.md)
- 校园认证桥与安全评审：[`docs/native/M2.3-AUTH-BRIDGE.md`](docs/native/M2.3-AUTH-BRIDGE.md)、
  [`M2.3-SECURITY-REVIEW.md`](docs/native/M2.3-SECURITY-REVIEW.md)
- 数据、隐私与安全边界：[`docs/PRIVACY.md`](docs/PRIVACY.md)
- 文献来源目录：[`docs/reference/data-sources.md`](docs/reference/data-sources.md)
- 外部产品复核与研究笔记：[`docs/research/`](docs/research/)
- 各端说明：[`platforms/windows/README.md`](platforms/windows/README.md)、
  [`platforms/android/README.md`](platforms/android/README.md)、
  [`platforms/linux/sciark-gtk/README.md`](platforms/linux/sciark-gtk/README.md)

## RoadMap vNext 的位置

RoadMap vNext 的六条能力线（FT 全文、AN 分类分析、ED 人机共改、GV 版本控制、LG 长文、
BL 双语）是**原生客户端之后**的开发计划，而不是既有功能的宣传口径。当前原生客户端完成到
M10（GV-1）：M6 落下“连接器 + 轨迹”的内核基座，M7 落下全文能力矩阵与抓取账本，M8 落下结构化
分析与主题覆盖，M9 落下段落诊断、建议账本与逐段溯源，M10 落下课题本地 Git 的提交、差异与确认
恢复。其余路线图能力（LG 长文、BL 双语）会在 `core` 新增 `longform/bilingual` 域并保持 v1 兼容后
逐条落地。

## 许可

MIT License，见 [`LICENSE`](LICENSE)。
