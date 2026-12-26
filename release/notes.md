SciArk 1.0.0 GA — Meridian Studio 3.0 品牌重塑、UI 3.0 与 Phase 21 正式发布

- 版本统一升级至 1.0.0（core / Windows / Android，Android versionCode 34）。native-core contract 保持 1，累计 21 个增量迁移（新增 `021_mcp_clients`）。
- **全新品牌 Logo（Prism-Ark + Meridian Star）**：新增矢量主源 `platforms/shared/sciark-logo.svg`，同步更新 `icons.json`、Windows `BrandMark.xaml`、抗锯齿多尺寸 `SciArk.ico`（16/32/48/256）及 Android `ic_launcher_foreground.xml`。
- **Meridian Studio 3.0 UI 与模块重组**：Windows 与 Android 同步切换至清爽高对比度科研工作室色板（Scientific Teal `#0D9488` + Slate `#0F172A` + AI Indigo `#6366F1`）；Windows 左侧导航栏按「一 · 选题与文献 / 二 · 综合与成稿 / 三 · 复核与交付」分组，启动页新增「一键体验示范课题」与三栏工作流导览条，四大 Hub 卡片全面升级为结构化 KPI 瓷砖与可读摘要。
- **Phase 21 正式版核心能力**：
  - **AI 合规护照**：内置 6 大模板（Nature / Elsevier / IEEE / ACM / NSFC / 通用中文学位论文），新增 `compliance.templates` 与 `compliance.passport`（含确定性 SHA-256 哈希与零密钥声明）。
  - **受控 MCP 客户端注册表**：新增 `mcp.client.approve / list / revoke`，仅允许回环 HTTP 或 `stdio://` 端点。
  - **性能微基准自检**：新增 `perf.benchmark`，在本地验证 SQLite 目录读取与哈希计算耗时预算。
- 未配置签名时产物保持未签名。
