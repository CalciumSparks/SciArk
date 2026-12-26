SciArk 0.31.0 — Meridian 2.0 信息架构、交互式新手引导与 Phase 7（上下文透明、记忆、澄清与技能）

- 版本统一 0.31.0（core / Windows / Android，Android versionCode 20）。native-core contract 保持 1，新增迁移 `009_memory`。
- **Meridian 2.0 UI 与工作流重构（双端）**：
  · 六站引入分段子标签条（保留「全部」展开开关），避免长页卡片堆叠，并为 Phase 8–15 预留清晰槽位。
  · Windows 启动页将「最近课题」置顶，GitHub Release 更新配置默认折叠；左栏增加 3px 激活条与实时待办计数徽标；顶栏新增 `Ctrl+K` 全局命令面板。
  · 升级跨站伴随引导条（Coach Bar，6 个可点击步骤圆点与本页操作提示）与 4 页交互式概念速览向导。
- **Phase 7.1 上下文透明**：核心新增 `ai.context.estimate` 确定性离线估算 RPC（CJK/ASCII 加权、`ok / near_limit / over_limit` 与建议，不自动截断），Windows/Android Copilot 顶栏实时显示上下文用量 Chip。
- **Phase 7.2 三层可审阅记忆**：迁移 `009_memory` 与 `memory.refresh / list / update / delete / graph / export`；L1 镜像仅从本机课题库确定性生成且幂等（只允许固定），L2 摘要与 L3 综合/偏好仅经显式确认写入；新增 `memory.summarize` 任务与 `sourceRefs` 校验。
- **Phase 7.3 澄清回合**：新增 `copilot.clarify` 任务与校验（`needClarification` 布尔、1–3 问、可选 2–5 项）。
- **Phase 7.4 本地 Markdown Skill 库**：新增 `skills.list / get / save / delete / validate` 与 7 个内置只读科研技能；严格限制 frontmatter 白名单，严禁执行脚本或外部进程。
- **CI/CD 优化**：`core` job 首步 fail-fast 校验三端版本与 tag/release notes，分支/PR 自动取消过时运行，增加 NuGet 缓存与 job 超时保护，新增 `scripts/release-phase.ps1`。
- 未配置签名时产物保持未签名。
