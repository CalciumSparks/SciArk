<div align="center">

<img src="platforms/shared/sciark-logo.svg" width="96" height="96" alt="SciArk Logo" />

# 智研方舟 · SciArk

**可验证的个人科研操作系统与出版级证据中枢（1.0.0 GA · Meridian Studio 3.0）**

*从问题到成稿，让每一个数字、引用与修改都能回到原文的一句证据。*

[![Latest Release](https://img.shields.io/github/v/release/CalciumSparks/SciArk?label=Release&color=2f6f62)](https://github.com/CalciumSparks/SciArk/releases)
[![CI/CD Build Release](https://img.shields.io/github/actions/workflow/status/CalciumSparks/SciArk/ci-cd.yml?label=CI%2FCD&color=1f6feb)](https://github.com/CalciumSparks/SciArk/actions/workflows/ci-cd.yml)
[![Rust Core](https://img.shields.io/badge/core-Rust%20%2B%20SQLite-b7410e)](core/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20x64%20%7C%20Android-2563eb)](platforms/)
[![MCP Ready](https://img.shields.io/badge/MCP-Agent%20Handoff-6f42c1)](docs/MCP.md)
[![License](https://img.shields.io/badge/license-MIT-475569)](core/Cargo.toml)

[为什么选择 SciArk](#为什么选择-sciark) · [差异化对比](#与现有工具的本质区别) · [六站工作流](#meridian-20-六站工作流) · [RoadMap V3](#roadmap-v30400--100-ga) · [快速开始](#快速开始) · [隐私红线](#不可妥协的六条红线) · [文档索引](#文档索引)

</div>

---

## 为什么选择 SciArk？

2025–2026 年，科研软件陷入了四个结构性困局：

1. **工具拼接税**：研究者被迫串联 5–6 款互不相通的工具（文献管理 + 笔记 + AI 搜索 + LaTeX/Word + 润色插件），管道脆弱且维护耗时。
2. **“AI 垃圾”与幻觉反噬**：通用 AI 写作工具频发幽灵引用、伪造参数与空洞套话，而 Nature / Elsevier / IEEE / NeurIPS 已收紧 AI 披露与撤稿审计。
3. **本地主权 vs. 协作悖论**：学者渴望把未发表手稿与实验数据掌握在本机，却又需要跨端阅读、兼容 Word/LaTeX 并与合作者共享可核查摘要。
4. **中文高校生态割裂**：海外 AI 科研工具普遍不适配国内高校 WebVPN / CARSI 校园网订阅库，也缺乏对 GB/T 7714 学位论文规范的原生支持。

**SciArk 的答案**：以 **Rust 确定性核心 + 单一本地 SQLite 课题库**为基座，结合 **Windows 完整研究台 + Android 随身伴侣**，打造一套 **本地优先、证据逐字可追溯、高校校园网合规、可生成出版级 AI 合规声明**的个人科研操作系统。

## 与现有工具的本质区别

> 详尽的 2025–2026 全球与中国竞品对比见 [`docs/research/MARKET-AND-COMPETITORS-2026.md`](docs/research/MARKET-AND-COMPETITORS-2026.md)。

| 维度 | 通用云端 AI SaaS | 传统文献管理器 | 智研方舟 SciArk |
| --- | --- | --- | --- |
| **数据主权** | 云端托管、订阅锁定 | 本地为主 | **本地优先 + BYO-Storage 零知识 E2EE 同步**（规划中 V3） |
| **AI 角色** | 黑盒代写 / 积分消耗 | 依赖第三方插件拼装 | **受保真守卫约束的可核查协同者**（TokenDance / BYOK / 本地 CLI / ONNX） |
| **证据可靠性** | 概率生成、偶发幻觉 | 仅存题录与 PDF | **逐字子串哈希锚点 + 过期检测 + GRIM/GRIMMER/p 值重算 + 活数据绑定** |
| **中国高校适配** | 弱（多为海外英文库） | 强（GB/T 7714 生态） | **30 个校园网订阅平台隔离浏览器 + 中英文混排 + 国标引文格式** |
| **出版与诚信合规** | 多由作者自行手写声明 | 空白 | **本地不可变账本 + AI/数据真实性披露清单 + 出版级合规护照** |
| **Agent 与生态** | 封闭网页孤岛 | 插件随版本易碎 | **开放 `sciark-mcp` + 根级 `SKILL.md` + Zotero/Typst/DOCX/Obsidian 互通** |

## 四大核心支柱

- **确定性 Rust 内核（唯一 SQLite 写入者）**：增量迁移（迁移前自动 `VACUUM INTO` 备份）、CAS 乐观锁修订、BM25 + 向量混合检索、字面子串证据校验、Token 级差异预览与保真守卫（数字、引用、URL、否定/限定语气）。
- **Meridian Studio 3.0 全新视觉与三阶段导航**：全新 **Prism-Ark + 四芒星** 品牌 Logo 与深空蓝/科研青/靛紫现代工作室色板，左侧栏按「一 · 选题与文献」「二 · 综合与成稿」「三 · 复核与交付」清晰组织六大研究站点，搭配 KPI 指标瓷砖、分段子标签、`Ctrl+K` 命令面板与启动页**一键体验离线示范课题**（`sandbox.seedDemo`）。
- **自由可选 AI + 严格出站透明**：支持 **TokenDance 授权**、**BYOK**（自带 API Key 直连兼容服务商）、**本地 CLI**（Windows 直接调用本机已登录的 Claude Code / Codex，只读沙箱且禁用工具）与 **本地 ONNX 嵌入**（SHA-256 逐文件校验）。所有请求先脱敏、展示目标/模型/范围并逐次确认。
- **开放 Agent Handoff（MCP）**：内置 `sciark-mcp`（stdio / 本机回环 HTTP、`--read-only`）与仓库根级 [`SKILL.md`](SKILL.md)，让 Claude Code、Cursor、Codex 等外部智能体安全读取课题库、计划、时间线、记忆与交付物模板。

## Meridian 2.0 六站工作流

| 站点 | 目标 | Windows 完整研究台 | Android 伴侣 |
| --- | --- | --- | --- |
| **01 案头** | 定题、计划与复习 | 课题档案与目录、研究问题/阶段、本地任务路由、**计划与复习卡（ICS 导出 + 离线示范课题）** | 欢迎区、航线读数、今日待办、新手清单与伴随引导条 |
| **02 发现** | 检索、校园库与筛选 | 9 个免费学术源聚合、30 个校园网平台（隔离浏览器）、AI 扩写与排序、**两轮筛选与 PRISMA SVG/CSV** | 文献雷达、免费源与校园数据库、AI 智能检索、PDF/RIS 导入 |
| **03 研读** | 原文段落与知识归档 | PDF/DOCX/MD/TXT/RIS/BibTeX 导入、快照差异、证据卡与批量重验、笔记/术语/逐句精讲 | 段落检索、证据卡增删改与重验、笔记/术语浏览、逐句精讲 |
| **04 综合** | 论证矩阵与重算 | 证据矩阵、中性多源冲突、断言图谱、算式/百分比/样本量/`[P#]` 重算、研究地图快照对比 | 矩阵与断言确认/拒绝、冲突查看、确定性重算与地图摘要 |
| **05 成稿** | 写作、双语与排版 | CAS 章节编辑、差异预览/部分采纳/撤回、长文审计、双语对照、**10 项 LaTeX 语法检查 + 5 种引文格式渲染** | 轻量章节编辑、自动保存、建议处理、修订查看/恢复、双语对照 |
| **06 复核** | 核查、交付与运维 | GRIM/GRIMMER/p 值检查、对抗审稿、图表溯源与 PDF 预检、**6 类交付物包、隐私/健康审计、一键备份与本地只读分享** | 同一套 `review.run` 规则、报告历史、统计/完整性与预检读数 |
| **工具** | 模型、技能与工作流 | 三模模型配置（执行者/评审者角色）、上下文用量 Chip、三层记忆、7 个内置 Markdown Skill、检查点工作流 | 模型与隐私、上下文用量 Chip、记忆只读/固定、技能浏览与更新 |

## RoadMap V3（`0.40.0 → 1.0.0` GA）

> **V1（Phase 0–6，`0.22–0.30.1`）** 与 **V2（Phase 7–15，`0.31.0–0.39.0`）** 已全部完成并推送发布，归档于 [`docs/ROADMAP-VNEXT.md`](docs/ROADMAP-VNEXT.md) 与 [`docs/ROADMAP-V2.md`](docs/ROADMAP-V2.md)。
> 完整 V3 战略规划与量化验收指标见 [`docs/ROADMAP-V3.md`](docs/ROADMAP-V3.md)。

| 阶段 | 版本 | 战略主题 | 核心交付 | 状态 |
| --- | --- | --- | --- | --- |
| **Phase 16** | `0.40.0` | 体验兑现（还 UI 债） | Windows V2 全槽位原生 UI 接线（计划/复习/筛选/LaTeX/引文/交付物/隐私备份/分享）+ 离线示范课题 `sandbox.seedDemo` | ✅ 已发布 |
| **Phase 17** | `0.41.0` | 深度 PDF 与极速采集 | 可插拔 PDF 解析适配器（Docling / MinerU / PaddleOCR + `lopdf` 回退）、坐标级高亮锚点（`017_bbox_anchors`）、浏览器剪藏扩展 (MV3) | ✅ 已发布 |
| **Phase 18** | `0.42.0` | 智能研究引擎 | 本地可验证证据抽取表（`018_extraction_tables`）、2 跳引文图谱与共识仪表盘、本地重排状态与评分契约 | ✅ 已发布 |
| **Phase 19** | `0.43.0` | 开放生态互通 | CSL 1.0 引文引擎（含 GB/T 7714-2015）、Zotero/NoteExpress 只读迁移、Typst / 标准 ZIP `.docx` / Obsidian 双向桥 | ✅ 已发布 |
| **Phase 20** | `0.44.0` | E2EE 同步与活数据溯源 | BYO-Storage 零知识增量同步账本（`019_sync_ledger`）+ CSV/Marimo/Quarto 活数据绑定与过期检测（`020_data_bindings`） | ✅ 已发布 |
| **Phase 21** | `1.0.0` GA | AI 合规护照与 Meridian Studio 3.0 | 6 大出版/基金 AI 合规模板与护照、受审批回环 MCP 客户端注册表（`021_mcp_clients`）、性能自检、全新 Prism-Ark Logo 与 UI 3.0 | ✅ 当前版本 |

## 快速开始

### 方式一：下载安装包（推荐）

前往 [GitHub Releases](https://github.com/CalciumSparks/SciArk/releases) 获取最新构建：

- **Windows**：`SciArk-<version>-win-x64.zip`（解压即用；未配置签名 Secrets 时为未签名包）
- **Android**：`SciArk-<version>-android.apk`（`arm64-v8a` / `x86_64`；未配置签名 Secrets 时为未签名包）
- **校验清单**：`manifest.json` 与 `CHECKSUMS.txt`

> 首次打开不知从哪开始？在 **「01 案头 → 计划与复习」** 点击 **「创建离线示范课题」**，即可在不联网、不填任何 API Key 的情况下完整体验六站研究流程。

### 方式二：本地构建与测试

#### Rust 核心（`core/`）

```bash
cd core
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked

# 交叉编译 Windows 核心 DLL（Linux/WSL 环境）
cargo build --release --locked -p sciark-core --target x86_64-pc-windows-gnu
# 将 target/x86_64-pc-windows-gnu/release/sciark_core.dll 复制到 platforms/windows/SciArk.WinUI/
```

#### Windows（WinUI 3 + .NET）

```powershell
dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64
$env:DOTNET_ROLL_FORWARD='Major'
$env:SCIARK_DATA_DIR="$PWD\.research\probe-scratch"
$env:SCIARK_PROBE_LIBRARY='1'
$env:SCIARK_PROBE_DEMO='1'
dotnet run --project platforms\windows\SciArk.NativeCore.Probe -c Debug
```

#### Android（Kotlin + Jetpack Compose）

```powershell
$env:JAVA_HOME='C:\Android\tools\jdk21'
$env:ANDROID_HOME='C:\Android\sdk'
cd platforms\android
.\gradlew.bat --no-daemon testDebugUnitTest assembleDebug
```

#### MCP 服务（让 AI Agent 驱动 SciArk）

```bash
cd core
cargo build --release -p sciark-mcp

# 只读 stdio 模式（推荐用于文献检索与审稿分析）
./target/release/sciark-mcp --read-only --data-dir /abs/path/to/sciark-data

# 本机回环 HTTP 模式
./target/release/sciark-mcp --read-only --http 127.0.0.1:8765 --data-dir /abs/path/to/sciark-data
```

详细工具清单、资源 URI 与安全策略见 [`docs/MCP.md`](docs/MCP.md) 与 [`SKILL.md`](SKILL.md)。

## 系统架构

```text
Windows (WinUI 3) / Android (Jetpack Compose)
  Meridian 2.0 六站航线 UI · 隔离校园浏览器 · 出站确认 · DPAPI / Keystore 密钥
  ModelGateway（TokenDance / BYOK / 本地 CLI / 本地 ONNX 嵌入）
                    │  JSON over C ABI / JNI
Rust 核心（core/sciark-core）
  SQLite 唯一写入者（迁移 001–016+）· CAS 修订 · BM25 + 向量混合检索
  证据/断言/复核/统计/记忆/技能/工作流/计划/筛选/交付物/LaTeX/隐私/备份/分享
                    │
         本地 SQLite + backups/ + workspaceDir/exports/
```

| 目录 | 说明 |
| --- | --- |
| `core/` | Rust workspace：`sciark-core`（JSON 分发、SQLite、C ABI）、`sciark-cli`、`sciark-jni`、`sciark-mcp` |
| `platforms/windows/` | WinUI 3 主研究台与 `SciArk.NativeCore.Probe` 无头契约校验器 |
| `platforms/android/` | Jetpack Compose 伴侣与 JUnit 单元测试 |
| `platforms/shared/` | 共享校园页面桥 `campus-page.js`、图标与合成 DOM 夹具 |
| `resources/` | 编译期内嵌高校入口库、数据库目录与 7 个内置科研 Markdown Skills |
| `protocol/` | [`native-core-v1.md`](protocol/native-core-v1.md) 规范线协议 |
| `docs/` | 市场调研、V1/V2/V3 路线图、架构、隐私、MCP、设计规范与开发指南 |
| `scripts/` | 打包、发布清单、校园夹具回归与 `release-phase.ps1` |
| `.github/workflows/` | GitHub Actions 自动校验、双端打包与 Release 发布 |

## 不可妥协的六条红线

1. **本地优先**：课题库、附件、修订、记忆与备份默认保存在本机，绝不偷偷上传，绝不拿用户数据训练模型。
2. **核心零密钥**：`models.profiles.*` 与核心数据库不存 API Key；密钥由 Windows DPAPI / Android Keystore 按 `profileId + origin` 绑定保存。
3. **显式出站确认**：仅允许 HTTPS（本机回环除外），发送前展示目标主机、模型、内容范围与字符数，并先在本地脱敏。
4. **不绕过访问控制**：不绕过付费墙、CAPTCHA、DRM 或校园认证；不保存校园账号密码与 Cookie 明文。
5. **不执行任意脚本**：Markdown Skills 与可复现图表脚本仅作纯文本/源码保存，绝不在核心或客户端静默执行。
6. **诚实与人工负责**：不编造文献或数据，不将本地复核冒充同行评审，不提供“绕过 AI 检测降重”或无人值守代写投稿。

## CI/CD 与自动发布

[`.github/workflows/ci-cd.yml`](.github/workflows/ci-cd.yml) 在每次提交与 `v*` 标签推送时自动执行：

- **fail-fast 版本核验**：确保 core / Windows / Android 版本一致、`v*` 标签匹配且 `release/notes.md` ≤ 2000 个 UTF-8 字符。
- **核心与夹具回归**：31 个校园适配器夹具、Rust `fmt` / `clippy -D warnings` / `test --workspace --locked` 与 Windows DLL 交叉编译。
- **双端构建与打包**：Android JNI 交叉编译（动态解析 NDK）、Windows Release 构建 + 干净临时目录 NativeCore Probe（失败自动上传诊断日志）+ zip 打包、Android 单元测试 + APK。
- **自动 Release**：`v*` 标签全部通过后自动生成 `manifest.json` 与 `CHECKSUMS.txt`，创建或更新 GitHub Release。详见 [`.github/workflows/CI.md`](.github/workflows/CI.md)。

## 文档索引

- **战略与调研**：[市场调研与竞品分析（2026）](docs/research/MARKET-AND-COMPETITORS-2026.md) · [路线图 V3（0.40 → 1.0.0）](docs/ROADMAP-V3.md) · [路线图 V2（已交付）](docs/ROADMAP-V2.md) · [路线图 V1（归档）](docs/ROADMAP-VNEXT.md)
- **架构与协议**：[系统架构](docs/ARCHITECTURE.md) · [线协议 native-core-v1](protocol/native-core-v1.md) · [隐私与数据边界](docs/PRIVACY.md) · [界面设计规范 Meridian](docs/design/UI-REDESIGN.md)
- **Agent 与数据源**：[MCP 服务文档](docs/MCP.md) · [Agent Handoff `SKILL.md`](SKILL.md) · [数据源与校园网平台](docs/reference/data-sources.md)
- **工程与发布**：[开发环境与交叉编译](docs/DEV-SETUP.md) · [CI/CD 工作流说明](.github/workflows/CI.md)
