SciArk 0.27.0 — 写作安全、差异部分采纳、长文审计与双语对照

- 版本统一 0.27.0（core / Windows / Android，Android versionCode 15）。
- 建议差异与部分采纳（`editor.previewDiff` / `editor.applyPartial` / `editor.revert`，迁移 `007_writing_guard`）：本地确定性 token diff（equal/insert/delete hunk、字符统计、保真校验摘要）；只采纳所选改动 hunk，合并后重跑数字/引文/URL/否定与限定词保真守卫；段落变化标记 stale 且不改正文；完整采纳与部分采纳都记录应用记录，撤回时校验段落哈希与修订号（否则返回 conflict + `currentRevision`），恢复原段并追加「撤回已采纳建议」恢复修订。
- 写作诊断扩展：在原有长句/限定词/套语/三段式之外新增模板化表达、重复句、重复词组（中文四字片段/英文双词组）、段落过长（>800 字）提示，只给线索不自动改写。
- 长文可靠性：`longform.audit` 逐章给出实际字数/目标百分比、证据/引用/图表预算与实际值、未完成/字数偏离/预算不足警告、全局 `completeBlocked`（未生成蓝图或存在未完成章节都不可视为完稿）与摘要；双端成稿页提供蓝图生成/重建、章节状态切换、摘要检查点与历史、预算不足提示。
- 双语写作（`bilingual.*`）：段落译文与草稿锚点/原文哈希关联；`bilingual.compare` 标出缺失译文、源段落已修改、数字/引用/链接差异、否定/可能性/报道/限定语气变化与项目术语未用约定译法，状态仅 missing/aligned/needs_review；双端支持语言选择、对照卡片、译文编辑/保存/删除与回到原段，只提示待人工复核。
- 参考文献线索核查（`reference.check`）：仅在用户确认后联网查询 Crossref 与 arXiv 公开题录，按归一化 DOI/标题给出 doi_match/title_match/unconfirmed 候选与固定边界提示「仅作线索提示」，可保存为本地发现报告；不自动写入或补造参考文献。
- 验证：Rust fmt/clippy/test 全通过（599 项，含 `phase4_writing` 12 项）；Windows 构建 0 警告 0 错误，NativeCore Probe 507/507；Android JUnit 569 项与 release APK 构建通过；`campus-fixtures` 31/31 适配器 + 9/9 行为用例通过。
- 边界：写作诊断、重算、双语与线索核查均为本地/线索型提示，不替代作者判断与同行评审；双语不静默合并主张；未配置签名时产物保持未签名。
