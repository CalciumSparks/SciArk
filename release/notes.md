SciArk 0.25.0 — 多格式材料研读、证据升级与本地知识归档

- 版本统一 0.25.0（core / Windows / Android，Android versionCode 13）。
- 多格式导入与解析：`materials.*` 支持 PDF（逐页提字，无文本→需人工/no_extractable_text，损坏→失败/pdf_parse_failed，请求 OCR→失败/ocr_unavailable，不伪造识别）、DOCX（解析 document.xml 段落/换行/实体）、Markdown、TXT、RIS 与 BibTeX；文件副本、SHA-256、页/字计数、错误原因保存在项目 materials 文件夹与本地库；RIS/BibTeX 复用文献去重并报告收入/重复数。PDF/DOCX/MD/TXT 自动关联/去重文献并生成带页码/分段定位的 `material` 段落供检索与证据摘录。
- 快照与可解释差异：每次解析写入初始快照（全文哈希 + 段落哈希/定位/摘要），`materials.snapshot` 生成不可变快照，`materials.diff` 按段落号列出新增/修改/删除/未变与中文摘要。
- 证据卡升级：附加 `paperTitle`/`paperAuthors`/`paperYear`/`citationKey`/`page`/`linkedNoteIds`；新增 `evidence.summary`（状态/来源/论文聚合）、`evidence.revalidateAll`（逐条重验并给出 quote_still_matches / quote_not_found / passage_missing）、`evidence.diff`（exact_match / passage_changed / passage_missing / quote_mismatch 解释）。
- 知识W工作台：`notes.*` 笔记/截图/归档（附件复制 + 哈希、文件夹、标签、按来源/文件夹/全文检索、`notes.folders`、与证据/材料/文献双向链接 `notes.link/unlink`）；`glossary.*` 项目术语表（term/definition/aliases/来源，规范化 upsert、检索、删除）；`explain.*` 记录/历史/查看精讲结果；`copilot.explain` 扩展 `kind`（原句/术语/公式/图表/表格）与 `referenceNote`（≤300 字），保留三档三问提示与出站统计。
- 双端研读页：材料导入（文件选择/粘贴文本）、资料库列表/预览/拍快照/快照差异/删除、证据摘要与全部重验/差异说明、笔记截图归档（新建/编辑/附件/关联/检索/文件夹/复制出处）、术语表、精讲历史（查看/回到原句高亮）；Copilot 精讲支持类型与引用备注并在完成后记入历史。迁移 `005_knowledge_archive` 只新增表与索引，旧库迁移前自动备份。
- 验证：Rust fmt/clippy/test 全通过（含 `phase2_archive` 14 项、`sciark-mcp` 18 项）；Windows 构建 0 警告 0 错误，NativeCore Probe 440/440；Android JUnit 535 项与 release APK 构建通过；`campus-fixtures` 31/31 适配器 + 9/9 行为用例通过。
- 边界：不内置 OCR，扫描版 PDF 只提示人工处理；不伪造解析或引用；AI 只给建议且精讲只发送选中片段；未配置签名时产物保持未签名。
