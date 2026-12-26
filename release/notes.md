SciArk 0.35.0 — Phase 11 复习卡 SRS 与块级笔记编辑建议

- 版本统一 0.35.0（core / Windows / Android，Android versionCode 24）。native-core contract 保持 1，新增迁移 `014_practice`。
- **Phase 11.1 复习卡与间隔重复 SRS**：新增 `practice.deck.generate`（从术语表、证据卡、断言确定性去重生成，上限 200）、`practice.due`（标记来源过期状态 `sourceStale`）、`practice.attempt`（四档评分与最长 180 天调度）与 `practice.stats`。
- **Phase 11.2 块级笔记编辑建议**：新增 `notes.suggestEdit`（记录目标段落哈希）与 `notes.applyBlockSuggestion`（目标块变动时返回 `conflict` 并标记 `stale`，绝不静默覆盖）。
- 未配置签名时产物保持未签名。
