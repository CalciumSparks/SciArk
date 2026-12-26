SciArk 0.33.0 — Phase 9 计划日历、可回放时间线与可复现图表包

- 版本统一 0.33.0（core / Windows / Android，Android versionCode 22）。native-core contract 保持 1，新增迁移 `011_plan_items` 与 `012_figure_revisions`。
- **Phase 9.1 研究计划与日历**：新增 `plan.list / create / update / complete / delete / upcoming / exportIcs`；`upcoming` 自动聚合待确认断言、过期证据与待审建议；`exportIcs` 输出本地 RFC 5545 VCALENDAR 文本，不联网。
- **Phase 9.2 统一过程回放与导出**：新增只读 `trace.replay`（按修订号升序返回文稿快照，无写副作用）与 `trace.export`（JSON / Markdown）。
- **Phase 9.3 可复现图表包**：新增 `figure_revisions` 与 `figure_pack_meta` 表，新增 `figure.revision.add / list / resolve` 与 `figure.exportPack`（返回含 SHA-256 的 JSON 包，`executable: false`，脚本仅存储绝不执行）。
- `scripts/release-phase.ps1` 新增 `-UseSsh443` 参数，支持在 22 端口受限网络下走官方 `ssh.github.com:443` 推送发布。
- 未配置签名时产物保持未签名。
