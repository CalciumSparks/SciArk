SciArk 0.37.0 — Phase 13 多轮对话历史、文献合并、批量导入与隐私词库

- 版本统一 0.37.0（core / Windows / Android，Android versionCode 26）。native-core contract 保持 1，新增迁移 `015_chat_sessions`。
- **本地对话会话**：新增 `chat.session.create / list / get / append / delete`（仅用户显式保存）。
- **文献库治理与批量导入**：新增 `papers.update`、`papers.merge`（重绑证据卡与笔记引用、合并标签）与 `materials.importBatch`（单条失败不阻断其余）。
- **脱敏词库与打印导出**：新增 `redaction.get / save`（上限 200 词，仅本地保存）、`drafts.exportPrintHtml`（无脚本、已转义、`@media print`）。
- **用量明细增强**：`ai.usage.summary` 向后兼容地追加 `daily[]`、`recent[]`（≤50）与 `avgTokensPerCall`。
- 未配置签名时产物保持未签名。
