<div align="center">

# 智研方舟 · SciArk

**从问题到成稿，让每一步都能回到原文的一句证据。**

本地优先的跨平台科研工作台 — Windows 完整研究台 + Android 伴侣，共享 Rust 核心与单一 SQLite 课题库。

[![Latest Release](https://img.shields.io/github/v/release/CalciumSparks/SciArk?label=Release&color=2f6f62)](https://github.com/CalciumSparks/SciArk/releases)
[![CI/CD Build Release](https://github.com/CalciumSparks/SciArk/actions/workflows/ci-cd.yml/badge.svg)](https://github.com/CalciumSparks/SciArk/actions/workflows/ci-cd.yml)
[![Rust Core](https://img.shields.io/badge/core-Rust%20%2B%20SQLite-b7410e)](core/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20x64%20%7C%20Android-2563eb)](platforms/)
[![License](https://img.shields.io/badge/license-MIT-475569)](core/Cargo.toml)

</div>

---

## 为什么选择 SciArk？

- **本地优先，主权归你**：课题库、文献附件、修订历史、记忆条目与导出包均保存在用户本机；Rust 核心是唯一的 SQLite 写入者与确定性校验层，迁移仅做增量添加。
- **Meridian 2.0 六站研究航线 + 交互式新手引导**：用分段子标签条、实时导航计数徽标、`Ctrl+K` 全局命令面板、跨站伴随引导条（Coach Bar）与 4 页概念速览，把文献发现到投稿复核串成一条清晰航线。
- **证据闭环与确定性校验**：每张证据卡锚定原文段落与哈希，来源变动自动标记 `stale`；AI 建议只进收件箱并经过保真守卫（数字、引用、URL、限定语气），绝不静默改写正文。
- **可选三模 AI + MCP Agent 接口**：支持 **TokenDance**、**BYOK**（自带 API Key 直连服务商）与 **本地 CLI**（Windows 调用已登录的 Claude Code / Codex，无需额外账号）；提供 `sciark-mcp` 让外部智能体安全读取或协助操作本地课题库。

## Meridian 2.0 六站工作流

| 站点 | 核心目标 | Windows 完整研究台 | Android 伴侣 |
| --- | --- | --- | --- |
| **01 案头** | 定题、计划与引导 | 课题档案与目录、研究问题/阶段、计划日历与 ICS 导出、本地任务路由、交互式六步新手引导 | 欢迎区、航线读数、今日待办、新手清单与伴随引导条 |
| **02 发现** | 检索、校园库与筛选 | 9 个免费学术来源聚合检索、30 个校园网平台（隔离浏览器登录）、AI 扩写与排序、两轮筛选与 PRISMA SVG/CSV | 文献雷达、免费来源与校园数据库、AI 智能检索、PDF/RIS 导入 |
| **03 研读** | 原文段落与知识归档 | PDF/DOCX/MD/TXT/RIS/BibTeX 导入、快照差异、整段摘为证据、笔记/截图/术语表与逐句精讲 | 段落检索、证据卡增删改与重验、笔记/术语浏览、逐句精讲 |
| **04 综合** | 论证矩阵与确定性重算 | 证据矩阵、中性多源冲突、断言图谱、算式/百分比/样本量/`[P#]` 重算、研究地图快照对比 | 矩阵与断言确认/拒绝、冲突查看、确定性重算与地图摘要 |
| **05 成稿** | 安全写作、双语与排版 | 结构化章节、CAS 乐观锁、差异预览/部分采纳/撤回、长文蓝图审计、双语对照、10 项 LaTeX 语法检查、时间线回放 | 轻量章节编辑、自动保存、建议处理、修订查看/恢复、双语对照 |
| **06 复核** | 核查、对抗审稿与交付 | 确定性统计/完整性复核（GRIM/GRIMMER/p 值）、跨模型对抗审稿、可复现图表包与 PDF 预检、6 类交付物导出（含 SHA-256 清单与 AI/数据披露） | 同一套 `review.run` 规则、报告历史查看、统计/完整性与预检读数 |
| **工具** | 模型、隐私与工作流 | 三模连接配置、角色分工（执行者/评审者）、上下文用量 Chip、三层记忆、纯 Markdown 技能库、工作流检查点与更新 | 模型与隐私、上下文用量 Chip、记忆只读/固定、技能浏览与更新 |

## RoadMap V2 进度总览

完整规划与设计边界见 [`docs/ROADMAP-V2.md`](docs/ROADMAP-V2.md)（V1 归档见 [`docs/ROADMAP-VNEXT.md`](docs/ROADMAP-VNEXT.md)）。

| 阶段 | 版本 | 核心能力 | 状态 |
| --- | --- | --- | --- |
| **Phase 0–6** | `0.22–0.30.1` | 架构收敛、9 源+30 校园平台发现、材料快照与笔记/术语、证据矩阵/重算/研究地图、差异守卫/双语、统计复核/PDF 预检、入门引导、BYOK 与本地 CLI | ✅ 已发布 |
| **Meridian 2.0 + Phase 7** | `0.31.0` | 六站分段子标签、`Ctrl+K` 命令面板、跨站引导条、`ai.context.estimate`、三层可审阅记忆（`009_memory`）、澄清回合、7 个内置 Markdown Skill | ✅ 已发布 |
| **Phase 8** | `0.32.0` | 跨模型对抗审稿（`role`、`paper.adversarialReview`）与检查点工作流（`010_workflow_runs`，5 模板、选项框、单步重跑） | ✅ 已发布 |
| **Phase 9** | `0.33.0` | 计划日历与 ICS 导出（`011_plan_items`）、只读时间线回放（`trace.replay`）、可复现图表包（`012_figure_revisions`） | ✅ 已发布 |
| **Phase 10** | `0.34.0` | 文献筛选与 PRISMA SVG/CSV（`013_screening`）、6 类结构化交付物与披露清单、10 项 LaTeX 语法检查 | ✅ 已发布 |
| **Phase 11** | `0.35.0` | 复习卡间隔重复 SRS（`014_practice`）与块级笔记编辑建议 | ✅ 已发布 |
| **Phase 12** | `0.36.0` | Agent Handoff 根级 `SKILL.md` 与 `sciark-mcp` V2 只读资源/工具扩展 | ✅ 已发布 |
| **Phase 13** | `0.37.0` | 多轮对话历史（`015_chat_sessions`）、文献合并、批量 PDF 导入、自定义脱敏词库、打印就绪 HTML | ✅ 当前版本 |
| **Phase 14** | `0.38.0` | 多引文格式（APA/GB/IEEE/MLA）、批量建议应用、多格式导出（DOCX/MD/HTML/LaTeX）、投稿信与图表评审 | 🚧 开发中 |
| **Phase 15** | `0.39.0` | 隐私扫描/审计、数据库健康/备份/恢复、课题迁移包、本地只读令牌分享（`016_shares`） | ⏳ 规划中 |

## 快速开始

### 1. 下载安装（推荐）

前往 [GitHub Releases](https://github.com/CalciumSparks/SciArk/releases) 下载对应平台的构建包：

- **Windows**：`SciArk-<version>-win-x64.zip`（自包含包，解压即可运行；默认未签名）
- **Android**：`SciArk-<version>-android.apk`（arm64-v8a / x86_64；未配置签名 Secrets 时为未签名包）
- 校验文件：`manifest.json` 与 `CHECKSUMS.txt`

> 客户端内置更新检查：启动页折叠区或设置页可配置 GitHub Release（默认 `CalciumSparks/SciArk`），流式下载并校验字节数与 SHA-256，不会静默安装。

### 2. 本地构建与测试

#### Rust 核心（`core/`）

```bash
cd core
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
```

交叉编译 Windows 核心 DLL：

```bash
cd core
cargo build --release --locked -p sciark-core --target x86_64-pc-windows-gnu
# 复制 target/x86_64-pc-windows-gnu/release/sciark_core.dll 到 platforms/windows/SciArk.WinUI/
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

#### AI Agent 接口（MCP）

```bash
cd core
cargo build --release -p sciark-mcp
# stdio 模式（默认，兼容 Claude Code / Claude Desktop / Cursor / Codex）：
./target/release/sciark-mcp --data-dir /abs/path/to/sciark-data
# 只读模式 / 本地 HTTP：
./target/release/sciark-mcp --read-only --data-dir /abs/path/to/sciark-data
./target/release/sciark-mcp --http 127.0.0.1:8765 --data-dir /abs/path/to/sciark-data
```

详见 [`docs/MCP.md`](docs/MCP.md)。

## 系统架构

```text
Windows (WinUI 3) / Android (Jetpack Compose)
  Meridian 2.0 研究航线 UI · 隔离校园浏览器 · 出站确认 · DPAPI / Keystore 密钥
  ModelGateway（TokenDance / BYOK / 本地 CLI / 本地 ONNX 嵌入）
                    │  JSON over C ABI / JNI
Rust 核心（core/sciark-core）
  SQLite 唯一写入者（迁移 001–013）· CAS 文档与修订 · BM25 + 向量混合检索
  证据/断言/复核/统计账本 · 记忆/技能/工作流/计划/筛选/交付物/LaTeX Lint
                    │
             本地 SQLite + backups/ + workspaceDir/exports/
```

| 目录 | 说明 |
| --- | --- |
| `core/` | Rust workspace：`sciark-core`（JSON 分发、SQLite、C ABI）、`sciark-cli`、`sciark-jni`、`sciark-mcp` |
| `platforms/windows/` | WinUI 3 主研究台与 `SciArk.NativeCore.Probe` 无头校验器 |
| `platforms/android/` | Jetpack Compose 伴侣与 JUnit 单测 |
| `platforms/shared/` | 共享校园页面桥 `campus-page.js`、图标与夹具 |
| `resources/` | 编译期内嵌高校入口库、数据库目录与 7 个内置科研 Markdown Skills |
| `protocol/` | [`native-core-v1.md`](protocol/native-core-v1.md) 规范线协议 |
| `docs/` | 架构、隐私、数据源、设计规范、开发环境、MCP 与路线图 |
| `scripts/` | 打包、发布清单、校园夹具回归与 `release-phase.ps1` |
| `.github/workflows/` | CI/CD 构建、校验与 GitHub Release 自动发布工作流 |

## 隐私与安全边界

- **只在本机**：课题库、附件、备份、修订、记忆与导出包默认存放在本机目录，不自动上传云端，不用于模型训练。
- **核心不接触密钥**：`models.profiles.*` 只存非密钥字段；API Key 由 Windows DPAPI 或 Android Keystore 保管。
- **显式出站确认**：所有模型与网络请求仅允许 HTTPS（回环除外），发送前展示目标主机、模型、内容范围与字符数，先在本地脱敏。
- **绝对不做**：不绕过付费墙 / CAPTCHA / DRM / 登录限制；不保存校园账号密码与 Cookie 明文；不执行 Skill 或图表中的任意脚本；不将模型评审冒充同行评审或学术不端判定。

## CI/CD 与发布

[`.github/workflows/ci-cd.yml`](.github/workflows/ci-cd.yml) 覆盖：

- **fail-fast 版本校验**：核对 `core` / Windows / Android 版本一致、`v*` 标签匹配，以及 `release/notes.md` 非空且 ≤ 2000 字符（UTF-8 字符计数）。
- **核心与夹具**：校园页面桥一致性与 31 个适配器夹具回归、Rust `fmt` / `clippy -D warnings` / `test --workspace --locked`、Windows DLL 交叉编译。
- **双端构建与测试**：Android JNI 交叉编译（动态解析 NDK）、Windows Release 构建 + 全新目录 NativeCore Probe（失败时上传日志诊断）+ zip 打包、Android 单元测试 + APK 打包。
- **自动发布**：推送 `v*` 标签并在所有构建通过后，生成 `manifest.json` / `CHECKSUMS.txt` 并创建或更新 GitHub Release。详情见 [`.github/workflows/CI.md`](.github/workflows/CI.md)。

## 文档索引

- [开发路线图 V2](docs/ROADMAP-V2.md) · [V1 归档](docs/ROADMAP-VNEXT.md)
- [界面与交互设计规范（Meridian）](docs/design/UI-REDESIGN.md)
- [线协议 native-core-v1](protocol/native-core-v1.md)
- [系统架构](docs/ARCHITECTURE.md) · [隐私与数据边界](docs/PRIVACY.md)
- [MCP 服务（AI Agent 接口）](docs/MCP.md) · [数据源与校园网平台](docs/reference/data-sources.md)
- [开发环境与交叉编译](docs/DEV-SETUP.md) · [CI/CD 工作流说明](.github/workflows/CI.md)
