SciArk 0.43.0 — Phase 19 CSL 1.0 引文引擎、Zotero/NoteExpress 迁移与 Typst/DOCX/Obsidian 生态桥

- 版本统一 0.43.0（core / Windows / Android，Android versionCode 32）。native-core contract 保持 1。
- **CSL 1.0 引擎**：新增 `csl.styles / csl.validate / csl.render`，内置 GB/T 7714-2015（顺序编码与著者-出版年）、APA 7、IEEE、Nature 与 MLA 9；拒绝脚本与 DTD 实体。
- **只读迁移器**：新增 `migrate.zotero`（CSL-JSON 幂等导入，绝不改写原库）与 `migrate.noteexpress`。
- **多生态桥接**：新增 `drafts.exportTypst`、`drafts.exportDocx`（纯 Rust 生成标准 ZIP OOXML `.docx`）、`obsidian.exportVault` 与 `obsidian.diffImport`（差异预览不静默覆盖）。
- 未配置签名时产物保持未签名。
