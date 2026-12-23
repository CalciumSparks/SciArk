SciArk 0.28.0 — 统计复核、审计报告、完整性报告与出版准备

- 版本统一 0.28.0（core / Windows / Android，Android versionCode 16）。
- 统计一致性（`review.run` 扩展 + `statcheck.run`，迁移 `008_review_reports`）：新增算式/百分比重算不匹配、GRIM（百分比 vs 整数样本量，仅 N≤1000，过大标为无法核验）、GRIMMER 近似（均值/标准差/样本量，仅整数型）、p 值越界、分组样本量求和检查，全部中性表述；`statcheck.run` 输出兼容/不相容/无法核验的独立条目与过滤；`review.run` 附加 `ruleVersion` 与可复现 `inputHash`。
- 复核报告导出与历史：`review.report` 生成 JSON（`sciark-report@1`）、自包含无脚本 HTML 与 Markdown，含摘要、发现、锚点、人工处置、规则版本与输入哈希，`contentHash` 排除时间戳使相同输入稳定；保存到本地 `review_reports`，可列出、查看与删除，HTML 可保存到工作区并打开。
- 完整性报告（`integrity.report`）：七段清单（证据/断言/证据状态/建议/复核/来源/PDF）汇总 warning 与已核验发现（stale 证据、待确认断言、未审阅建议、缺摘要/PDF 文献、需处理材料、复核线索与 PDF 预检提示），警告为零时状态为已核验；明确声明不替代同行评审或出版方检查。
- 图表溯源与配色近似检查（`figure.*`）：`figure.colorCheck` 用 WCAG 公式给出对比度（AA/AA_large/fail）与两两近似可区分性；`figure.save/list/get/delete` 记录图表来源数据、证据卡/材料/参数/配色并返回对比度摘要；双端提供配色检查、图表保存/列表/复制 JSON/删除。
- 本地 PDF 预检（`papers.preflight`）：检查可解析性、页数、A4/Letter±5pt 页面尺寸、字体嵌入、外部链接、标题/作者元数据与加密标记，返回 pass/warn/fail 清单与边界声明；不修改 PDF、不绕过加密、不替代出版社或官方预检。
- 验证：Rust fmt/clippy/test 全通过（619 项，含 `phase5_audit` 10 项）；Windows 构建 0 警告 0 错误，NativeCore Probe 559/559；Android JUnit 593 项与 release APK 构建通过；`campus-fixtures` 31/31 适配器 + 9/9 行为用例通过。
- 边界：复核、重算、完整性与预检均为本地确定性线索，不是同行评审、学术不端判定或出版保证；GRIM/GRIMMER 在输入不完整时只标「无法核验」；未配置签名时产物保持未签名。
