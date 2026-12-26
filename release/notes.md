SciArk 0.42.0 — Phase 18 本地可验证证据抽取表、多跳引文图谱与本地重排

- 版本统一 0.42.0（core / Windows / Android，Android versionCode 31）。native-core contract 保持 1，新增迁移 `018_extraction_tables`。
- **可验证证据抽取表（Elicit 范式）**：新增 `extract.table.create / list / get / setCell / verify / exportCsv`；标记为 `extracted` 的单元格强制要求原文 `exactQuote` 与 `passageId`，否则标为 `unverified`。
- **多跳引文图谱与共识仪表盘（PaperQA2 范式）**：新增 `citations.graph.upsert / traverse / consensus`（支持 1–3 跳本地 BFS 遍历、被引频次与项目级断言比例汇总）。
- **本地重排回退契约**：新增 `rerank.status`（诚实报告 `bge-reranker-v2-m3` 处于 `pending-pin`）与 `rerank.score` 确定性词法回退。
- 未配置签名时产物保持未签名。
