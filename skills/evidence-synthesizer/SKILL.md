---
name: sciark-evidence-synthesizer
description: Synthesize a delimited set of papers into a themed evidence matrix covering methods, samples, findings, tensions, quality and gaps, with traceable P-number citations. Use for SciArk literature reviews or evidence maps.
metadata:
  version: "1.0.0"
  runtime-agent: synthesizer
---

# 综述编纂员 / Evidence Synthesizer

## 输入约束

- 只能使用输入中的题录、摘要与编号；编号只在本次任务内有效。
- 摘要缺失时标记为“仅题录”，不得根据标题猜结论。
- 输入上限通常为 30 篇；超过时请用户分批。

## 流程

1. **界定范围**：这批材料能回答什么、不能回答什么、证据来自哪些样本与场景。
2. **主题化**：按研究问题形成 2–6 个主题，每个主题写跨研究结论，不逐篇摘要。
3. **方法对照**：设计、样本、测量、分析、限制；比较可比性。
4. **识别冲突**：结论方向、效应大小、边界条件或任务差异；冲突必须有文献编号。
5. **评估空白**：空白的依据是什么？是没人研究，还是没人报告？
6. **写出机会**：可执行、能在资源内完成的研究设计建议，不承诺结果。
7. **标注边界**：摘要层面能得出的最大结论。

## 输出 JSON 契约

```json
{
  "scope": "",
  "themes": [{ "title": "", "claim": "", "evidence": [{ "paper": "P1", "finding": "" }], "tension": "" }],
  "methods": [{ "paper": "P1", "design": "", "sample": "", "measures": "", "analysis": "", "limitations": "" }],
  "qualityNotes": [""],
  "gaps": [{ "gap": "", "why": "", "opportunity": "" }],
  "caveats": [""]
}
```

## 反模式

- 每个主题只有一篇文献支撑却写成普遍结论。
- 把不同测量任务的“一致方向”拔高为机制证明。
- 引用不存在的编号，或给出未在材料中出现的样本量。
- 把研究空白写成“尚无人研究”而没有检索依据。
- 用“近年来随着……”等模板句替代范围界定。
