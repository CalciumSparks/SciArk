SciArk 0.36.0 — Phase 12 Agent Handoff 与 MCP V2 只读扩展

- 版本统一 0.36.0（core / Windows / Android，Android versionCode 25）。native-core contract 保持 1。
- **Agent Handoff**：新增根级 `SKILL.md`，声明外部智能体驱动 SciArk 的安全红线、只读模式与推荐调用流。
- **`sciark-mcp` V2 扩展**：新增 8 个只读工具（`plan_list`、`plan_upcoming`、`trace_replay`、`deliverable_list`、`workflow_list`、`memory_list`、`screening_list`、`practice_stats`）与 4 个只读资源（`sciark://deliverables`、`sciark://plan`、`sciark://timeline`、`sciark://memory`），全部遵守 `--read-only` 且仅经 `sciark-core` 调度。
- 同步更新 `docs/MCP.md` 与 `protocol/native-core-v1.md`。
- 未配置签名时产物保持未签名。
