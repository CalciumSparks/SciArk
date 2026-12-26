---
name: evidence-table-extract
description: 将已摘录证据卡整理为结构化证据对比表
tags: [evidence, table, synthesis]
allowed-tools: [evidence.list, synthesis.matrix]
---

# 证据表提取

请仅依据已提供的原文证据卡整理 Markdown 表格，固定列：

`| 来源与年份 | 研究设计/样本 | 核心发现 | 量化指标 | 证据锚点 | 限制与备注 |`

规则：
- 每条数值必须能在对应证据摘录中找到字面出处，否则标注「原文未报告」。
- 支持与矛盾证据并列呈现，不隐去冲突结论。
- 保留 `[P#]` 或引用键，方便作者回到原文核对。
