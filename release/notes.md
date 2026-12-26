SciArk 0.38.0 — Phase 14 多引文格式、批量建议、多格式导出与投稿信/图表审稿

- 版本统一 0.38.0（core / Windows / Android，Android versionCode 27）。native-core contract 保持 1。
- **多引文格式**：新增 `reference.styles` 与 `reference.render`（`numeric-brackets`、`author-date-apa`、`gb-t-7714`、`ieee`、`mla-9`），缺失字段诚实上报 `missing[]`。
- **跨章节建议与原子批量应用**：新增 `editor.suggestScope` 与 `editor.batchApply`（任一锚点过期即整体回滚返回 `conflict`）。
- **多格式导出与投稿信骨架**：新增 `drafts.export`（`markdown` / `html` / `latex` / `docx` OOXML XML，附 SHA-256）、`letter.draft`（`cover` / `rebuttal`，仅占位待作者确认）。
- **图表库评估**：新增 `figure.library` 与 `figure.evaluate`（只读核查来源数据、证据关联与未关闭修订项）。
- 未配置签名时产物保持未签名。
