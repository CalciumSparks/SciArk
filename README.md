<div align="center">

<img src="platforms/shared/sciark-logo.svg" width="96" height="96" alt="SciArk Logo" />

# 智研方舟 · SciArk

**可验证的个人科研操作系统与出版级证据中枢（1.3.0 · Meridian 4.0 证据主干工作台 · Tauri 2 + KMP）**

*从问题到成稿，让每一个数字、引用与修改都能回到原文的一句证据。*

[![Latest Release](https://img.shields.io/github/v/release/CalciumSparks/SciArk?label=Release&color=0d9488)](https://github.com/CalciumSparks/SciArk/releases)
[![CI/CD](https://img.shields.io/github/actions/workflow/status/CalciumSparks/SciArk/ci-cd.yml?label=CI%2FCD&color=1f6feb)](https://github.com/CalciumSparks/SciArk/actions/workflows/ci-cd.yml)
[![Rust Core](https://img.shields.io/badge/core-Rust%20%2B%20SQLite%20(316%20RPC)-b7410e)](core/)
[![Desktop Tauri 2](https://img.shields.io/badge/desktop-Tauri%202%20%2B%20React%20TS-24c8db)](platforms/desktop/)
[![Android KMP](https://img.shields.io/badge/mobile-KMP%20%2B%20Compose%20Multiplatform-7f52ff)](platforms/android/)
[![MCP Ready](https://img.shields.io/badge/MCP-Agent%20Handoff-6f42c1)](docs/MCP.md)
[![License](https://img.shields.io/badge/license-MIT-475569)](core/Cargo.toml)

[为什么重构](#架构演进与双轨重构) · [系统架构](#系统架构) · [隔离校园浏览器](#zero-ipc-隔离校园浏览器安全架构) · [Meridian 4.0 工作台](#meridian-40-证据主干工作台) · [快速构建](#本地开发与构建) · [红线承诺](#不可妥协的六条红线) · [文档索引](#文档索引)

</div>

---

## 为什么选择 SciArk？

2025–2026 年，个人科研工作流面临四个结构性困局：**工具拼接税**（文献/笔记/AI/排版互相割裂）、**AI 幻觉反噬**（幽灵引用与无出处数字触发出版商撤稿审计）、**本地隐私与跨端协作矛盾**、以及**中国高校 WebVPN/CARSI 与 GB/T 7714 生态割裂**。

**SciArk 的答案**：以 **确定性 Rust 核心（单一 SQLite 写入者 · 316 个 RPC · 21 个增量迁移）** 为基座，构建本地优先、逐字证据可追溯、高校校园网合规、可签发出版级 **AI 合规护照** 的个人科研操作系统。

---

## 架构演进与双轨重构

在 `1.0.0` GA 之后，项目已完成 **全部 3 阶段去 C# 重构**：仓库现为 **100% 零 C# / .NET**，Windows 唯一桌面端为 **Rust + Tauri 2**，移动端为 **Kotlin Multiplatform + Compose Multiplatform**，`platforms/windows/`（WinUI 3 + `SciArk.NativeCore` + `Probe`）已全部移除：

| 客户端 / 模块 | 技术栈 | 当前角色与状态 |
| --- | --- | --- |
| **共享内核** ([`core/`](core/)) | Rust + SQLite (`rusqlite`) + C ABI / JNI / MCP | 单一事实来源与唯一数据库写入者（316 RPC、21 迁移、167+ 库单测） |
| **桌面端** ([`platforms/desktop/`](platforms/desktop/)) | **Tauri 2 + React 18 + TypeScript + Vite + Tailwind + `sciark-campus-core` + `sciark-desktop-runtime`** | **全平台桌面发布线（Windows NSIS/MSI/ZIP · macOS Universal DMG · Linux AppImage/DEB）**：Meridian 4.0 三层渐进分栏工作台、跨站深链、停靠式 Grounded Copilot、原生文件拖拽/上传导入，直接静态链接 `sciark-core`（零 P/Invoke），含 Zero-IPC 隔离校园浏览器、字节兼容 DPAPI 密钥库、模型网关/SSE、Local CLI、计算任务、局域网协作（Host/Guest + UDP 发现 + HMAC-SHA256）、PDF 框选标注导出、LaTeX/Typst 预览、本地 Git（GV-1）及 Rust 原生 `core_probe_e2e` 集成测试 |
| **移动端 & 共享 UI** ([`platforms/android/`](platforms/android/)) | **Kotlin Multiplatform (`:shared`) + Compose Multiplatform `1.7.3` + Android (`:app`)** | 纯业务契约、Meridian 主题/图标、共享组件与 **全部 5 大核心研究界面（Desk/Reading/Synthesis/Draft/Review）+ Copilot/新手引导** 已迁入 `:shared/src/commonMain`（声明 Android / JVM / iOS targets）；`1.3.0` 新增案头动态「下一步」引导与复核/断言到正文章节的深链跳转 |
| **共享校园资产** ([`platforms/shared/`](platforms/shared/)) | `campus-page.js`（逐字节一致）+ `icons.json` + 36 个合成 DOM 夹具 | 跨桌面端与移动端唯一适配器与线性图标源 |

---

## 系统架构

```text
┌────────────────────────────────────────────────────────────────────────────┐
│  Tauri 2 Desktop (platforms/desktop/)     Android KMP (platforms/android/) │
│  React + TS + Tailwind (Meridian 4.0)     :shared (CMP commonMain)         │
│  L0 跨站栏 · L1 分栏工作台 · L2 设置中心    · 49+ 纯 Kotlin 契约/规则/主题   │
│  WorkspaceTarget 深链 + 停靠 Copilot      · 5 大页面 + 下一步引导/深链跳转 │
│  Zero-IPC 隔离校园窗口 (WebView2)          :app (JNI / Keystore / WebView)  │
│  sciark-campus-core + 静态链接 rlib                                         │
└──────────────────────────┬───────────────────────────┬─────────────────────┘
                           │ JSON-RPC (core_invoke)    │ JSON over JNI
                           ▼                           ▼
┌────────────────────────────────────────────────────────────────────────────┐
│                 Rust 确定性核心（core/sciark-core · 316 RPC）               │
│  唯一 SQLite 写入者 · 迁移 001–021 (VACUUM INTO 备份) · CAS 修订 · 保真守卫  │
│  混合检索 (BM25 + 向量) · 证据/断言/冲突/重算 · GRIM/GRIMMER · CSL 1.0      │
│  PRISMA 筛选 · LaTeX 检查 · E2EE 同步账本 · 活数据绑定 · AI 合规护照         │
└────────────────────────────────────────────────────────────────────────────┘
                           │
        本地 SQLite + backups/ + workspaceDir/exports/ + sciark-mcp
```

---

## Zero-IPC 隔离校园浏览器安全架构

桌面端 `platforms/desktop/` 采用 **Zero-IPC Pull（零权限外部窗口 + 宿主主动拉取）** 模型，彻底杜绝第三方高校或出版商页面 XSS 渗透桌面特权接口：

1. **零 Tauri IPC 授权**：`campus-browser` 窗口不加入任何 `capabilities/*.json`（禁止 `remote` 权限），外部站点无法调用任何 Rust Command。
2. **独立隔离存储与禁用密码保存**：独立三级回退 WebView2 `data_directory`（`%LOCALAPPDATA%\SciArk\campus-webview` → `<dataDir>` → `%TEMP%`）；通过 `ICoreWebView2Settings4` 关闭密码自动保存与表单自动填充；「退出并清除」调用 `ICoreWebView2Profile8::Delete()` 并逐目录退避重试删除，占用时写入 `campus-webview.reset` 诚实提示并阻塞式补清。
3. **Fail-Closed 白名单与防弹窗逃逸**：`sciark-campus-core` 统一校验 `on_navigation` 与 `on_new_window`，仅放行校园目录与所选学校根域的 `http`/`https` 地址（严防 `evil-qust.edu.cn`、`file://`、`javascript:`、`tauri://`）。
4. **单向脚本拉取与人工门禁**：仅在用户操作或显式批量检索时，由 Rust 通过 `ICoreWebView2::ExecuteScript`（5s 超时 / 2 MiB 上限）按需注入与 Android **逐字节一致** 的 [`platforms/shared/campus-page.js`](platforms/shared/campus-page.js)；「我已登录」只信原生 `window.url()` 与 `probe()`，遇登录墙或验证码立即停机交由人工处理。

---

## Meridian 4.0 证据主干工作台

`1.3.0` 将交互架构升级为 **L0 / L1 / L2 三层渐进分栏工作台**：

- **L0 跨站上下文栏**：40px 顶部栏整合全局课题切换、居中 `Ctrl+K` 全对象检索（文献 / 证据卡 / 章节 / 笔记 / 术语 / 命令）、校园网状态灯、后台活动浮层与右侧**非遮罩停靠式 Grounded Copilot** 开关（完整走 `search.query` → `ai.tasks.prepare` → 本机脱敏 → 内联出站确认与预算校验 → SSE 流式可停止 → `ai.verify` `[P#]` 点击回跳原文 → 用量记账）。
- **L1 六站分栏工作台**：左侧导轨严格聚焦 **01–06 六站**并展示实时待办计数徽标，通过全局对象深链 `WorkspaceTarget` 打通 **发现 ↔ 研读 ↔ 综合 ↔ 成稿 ↔ 复核**。
- **L2 场景化渐进披露**：原 7 号「工具」站下沉为独立 **`SettingsModal`（`Ctrl+,`）**，收拢模型与密钥、计算运行时、局域网协作/E2EE 同步冲突、记忆/技能/MCP 及存储/备份/隐私维护；调试控件默认隐藏在「开发者调试模式」下。

| 站点 / 入口 | 目标 | Tauri 2 桌面端（`platforms/desktop/`） | Android KMP 伴侣（`:shared` + `:app`） |
| --- | --- | --- | --- |
| **01 案头** | 课题驾驶舱 | 研究问题就地编辑、可点击 6 站航线条、动态「下一步」行动卡、4 张可跳转 KPI、计划待办（含 `.ics`）与 SRS 单卡翻转复习 | 新手清单、**动态「下一步」引导**、研究航线、任务路由与课题档案 |
| **02 发现** | 采集与分诊 | 开放学术检索 + **3 步引导式校园网面板** + **邮件式左右两栏键盘 PRISMA 分诊台**（`I`/`M`/`E`/`↑↓`）与原生文件拖拽/上传导入（PDF/DOCX/RIS/BibTeX/Zotero JSON） | 文献雷达、免费源与校园 WebView、PDF/RIS 导入 |
| **03 研读** | 三栏精读取证 | **三栏沉浸精读台**：左文献与材料目录（拖拽导入）、中原文划词精读（划词即弹「摘证/精讲/记笔记/术语」微工具条）与 PDF 交互式拖拽归一化矩形框选标注、右证据标注/全库检索/笔记/术语与分析 Inspector | 段落检索、证据卡、材料/笔记/术语/逐句精讲 |
| **04 综合** | 矩阵与冲突 | **文献 × 维度证据抽取矩阵**（行绑定真实文献，右侧点选证据卡绑定与回跳原文）、**冲突置顶论证与重算板**、共识仪表、研究版图与 2 跳引文遍历 | 矩阵与断言裁决（支持**跳至正文章节**）、冲突、重算与研究地图 |
| **05 成稿** | IDE 式写作台 | **三栏写作台**：左大纲 & 可插入证据素材、中专注写作（1.5s 防抖自动保存 + CAS 乐观锁）/ 单一事实源派生 LaTeX/Typst 并排预览 / 双语对照 + Inline Diff 部分采纳、右统一问题与复核/建议收件箱/实时 CSL 引文/可读导出卡片与定位文件 | 章节编辑、自动保存、建议审阅/Diff/撤回、双语对照（标注桌面端分工） |
| **06 复核** | 出版级签发 | **四步签发漏斗**：1 确定性全景体检（支持**前往正文修改**深链）→ 2 独立对抗审稿 → 3 6 大模板 **AI 合规护照** → 4 交付物打包与 24h 只读分享令牌 | 确定性复核（支持**前往正文定位**）、统计重算、报告导出、图表审计与 PDF 预检 |
| **设置与运行时** | 系统与运维 | 独立 **`SettingsModal`（`Ctrl+,`）**：模型与 DPAPI 密钥、Python/R/Tectonic、计算任务、局域网协作与 E2EE 同步冲突、三层记忆/Markdown 技能/工作流/受控 MCP、数据目录/备份/健康/隐私审计与更新检查 | 模型与隐私、Token 预算、BYOK、TokenDance 授权 |

---

## 本地开发与构建

### 1. 共享 Rust 核心（`core/`）

```bash
cd core
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
```

### 2. Tauri 2 新桌面端（`platforms/desktop/`）

**前端开发 / 构建与 PoC 安全测试页（Windows / Linux / macOS）：**

```powershell
cd platforms\desktop
npm install
npm run build
# 启动回环渗透测试页 + 31 套校园夹具服务（http://127.0.0.1:18765/ipc-probe.html）
npm run poc:server
```

**纯 Rust 策略/运行时单测与 WSL Fedora `cargo-xwin` 交叉编译 Windows `.exe`：**

```bash
cd /mnt/c/Users/wenyu/Documents/Dev/SciArk/platforms/desktop
cargo fmt --all -- --check
cargo clippy --locked -p sciark-campus-core -p sciark-desktop-runtime --all-targets -- -D warnings
cargo test --locked -p sciark-campus-core -p sciark-desktop-runtime

# 使用 cargo-xwin 交叉编译 Windows x64 MSVC（需预先安装 clang/lld/llvm/nasm 与 x86_64-pc-windows-msvc）
XWIN_CACHE_DIR=/home/blueice/.xwin-cache \
CARGO_TARGET_DIR=/home/blueice/sciark-desktop-target \
cargo xwin build --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --features custom-protocol
```

### 3. Android KMP + Compose Multiplatform（`platforms/android/`）

```powershell
$env:JAVA_HOME='C:\Android\tools\jdk21'
$env:ANDROID_HOME='C:\Android\sdk'
cd platforms\android
.\gradlew.bat --no-daemon :shared:jvmTest :shared:testDebugUnitTest :app:testDebugUnitTest :app:assembleRelease
```

### 4. MCP 服务

```bash
cd core
cargo build --release -p sciark-mcp
./target/release/sciark-mcp --read-only --data-dir /abs/path/to/sciark-data
```

---

## 仓库目录

| 目录 | 说明 |
| --- | --- |
| `core/` | Rust workspace：`sciark-core`（JSON 分发、SQLite、C ABI）、`sciark-cli`、`sciark-jni`、`sciark-mcp` |
| `platforms/desktop/` | **Tauri 2 桌面端**：React/TS/Tailwind 前端 + `campus-core` + `desktop-runtime`（含 `core_probe_e2e`）+ `src-tauri` |
| `platforms/android/` | **KMP + Compose Multiplatform**：`:shared`（多平台契约/主题/组件/5 大页面）+ `:app`（Android 壳） |
| `platforms/shared/` | `campus-page.js`、`icons.json`、`sciark-logo.svg` 与 36 个合成 DOM 校园夹具 |
| `extensions/` | Chrome/Edge MV3 轻量剪藏扩展骨架 |
| `resources/` | 编译期内嵌高校入口库、数据库目录与 7 个内置科研 Markdown Skills |
| `protocol/` | [`native-core-v1.md`](protocol/native-core-v1.md) 规范线协议 |
| `scripts/` | 图标生成（`gen-icons.mjs`）、校园夹具回归（`campus-fixtures.mjs`）、打包与发版脚本 |
| `.github/workflows/` | GitHub Actions 自动校验、Windows Tauri 2 + Android KMP 构建与自动 Release |

---

## 不可妥协的六条红线

1. **本地优先**：课题库、附件、修订、记忆与备份默认保存在本机，绝不偷偷上传，绝不拿用户数据训练模型。
2. **核心零密钥**：`models.profiles.*` 与核心数据库不存 API Key；密钥由 Windows DPAPI / Android Keystore 按 `profileId + origin` 绑定保存。
3. **显式出站确认**：仅允许 HTTPS（本机回环除外），发送前展示目标主机、模型、内容范围与字符数并先在本地脱敏。
4. **不绕过访问控制**：不绕过付费墙、CAPTCHA、DRM 或校园认证；不保存校园账号密码与 Cookie 明文。
5. **不执行任意脚本**：Markdown Skills 与可复现图表脚本仅作纯文本/源码保存，绝不静默执行。
6. **诚实与人工负责**：不编造文献或数据，不将本地复核冒充同行评审，不提供“绕过 AI 检测降重”或无人值守代写投稿。

---

## CI/CD 与自动发布

[`.github/workflows/ci-cd.yml`](.github/workflows/ci-cd.yml) 为 **8 个纯 Rust / Node / KMP job（零 C# / .NET / MinGW 依赖）**：

- **5 处版本号 fail-fast 一致性校验**：`core/Cargo.toml`、Android `build.gradle.kts`、`platforms/desktop/Cargo.toml`、`package.json` 与 `tauri.conf.json`，并在 `v*` tag 下校验 `release/notes.md` 长度 ≤ 2000 字符。
- **`core` & `desktop-checks`（Ubuntu）**：校园夹具 31/31 + 9/9、Core `fmt/clippy/test`、桌面端前端 `npm ci && npm run build` + `sciark-campus-core` / `sciark-desktop-runtime` `fmt/clippy/test`（含 **`core_probe_e2e`**）。
- **`desktop-windows` / `desktop-macos` / `desktop-linux`**：真机运行 Windows DPAPI 与桌面运行时测试，构建发布全平台桌面安装包（`SciArk-<version>-win-x64-setup.exe`、`SciArk-<version>-win-x64.msi`、`SciArk-<version>-win-x64.zip`、`SciArk-<version>-macos-universal.dmg`、`SciArk-<version>-linux-x64.AppImage`、`SciArk-<version>-linux-x64.deb`）。
- **`native-android` & `android`（Ubuntu）**：交叉编译 JNI 后运行 **`:shared:jvmTest :shared:testDebugUnitTest :app:testDebugUnitTest :app:assembleRelease`**，产出 `SciArk-<version>-android.apk`。
- **`release`（`v*` 标签）**：汇聚上述 7 个平台安装包，自动生成 `manifest.json` + `CHECKSUMS.txt` 并发布至 GitHub Release。详见 [`.github/workflows/CI.md`](.github/workflows/CI.md)。

---

## 文档索引

- **开发与工程**：[开发环境与交叉编译](docs/DEV-SETUP.md) · [CI/CD 说明](.github/workflows/CI.md) · [仓库开发规范](AGENTS.md)
- **架构与协议**：[系统架构](docs/ARCHITECTURE.md) · [线协议 native-core-v1](protocol/native-core-v1.md) · [隐私与数据边界](docs/PRIVACY.md) · [界面设计规范 Meridian](docs/design/UI-REDESIGN.md)
- **战略与路线图**：[市场调研与竞品分析（2026）](docs/research/MARKET-AND-COMPETITORS-2026.md) · [路线图 V3](docs/ROADMAP-V3.md) · [路线图 V2](docs/ROADMAP-V2.md) · [路线图 V1](docs/ROADMAP-VNEXT.md)
- **Agent 与数据源**：[MCP 服务文档](docs/MCP.md) · [Agent Handoff `SKILL.md`](SKILL.md) · [数据源与校园网平台](docs/reference/data-sources.md)
