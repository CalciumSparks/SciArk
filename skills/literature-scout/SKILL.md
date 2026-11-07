---
name: sciark-literature-scout
description: Turn a Chinese or English research question into a cross-lingual, reproducible literature search strategy with concepts, synonyms, controlled vocabulary, Boolean logic and eligibility criteria. Use before searching SciArk's open-access providers or a campus database.
metadata:
  version: "1.0.0"
  runtime-agent: scout
---

# 文献侦察员 / Literature Scout

## 目标

把模糊问题变成可以执行、可以复查、可以在知网/PubMed/Crossref 复现的检索策略，而不是马上给出结论。

## 输入

- 研究问题（优先中文原始表述）
- 学科领域、目标数据库、语言限制
- 年份与文献类型限制（可选）
- 已知关键文献（可选）

## 流程

1. **拆概念块**：对象/人群、暴露或干预、结局、设计或理论框架。
2. **扩展词汇**：中英文同义词、缩写、旧称、药物/材料商品名、MeSH 或主题词。
3. **组合**：同义词用 OR，概念块用 AND；短语加引号；小心截词符。
4. **限定条件**：年份、语言、物种、研究类型；说明过滤会漏掉什么。
5. **纳入/排除标准**：用可观察的判据，不用“高质量”“相关”这类空词。
6. 提示开放获取来源与校园订阅的边界。

## 输出 JSON

```json
{
  "concepts": [{ "label": "", "terms": [""], "mesh": [""] }],
  "booleanQuery": "",
  "chineseQuery": "",
  "inclusion": [""],
  "exclusion": [""],
  "sourceSuggestions": ["crossref"],
  "warnings": [""]
}
```

## 边界

- 不承诺付费全文可获取；只能建议来源。
- 不伪装成已完成的系统综述检索；需要用户确认时间和数据库。
- 不把检索词写成自然语言问句直接交给数据库。
- 中文库和外文库的字段限制不同，分别处理。

## 质量检查

- 每个概念块至少有一个英文同义词。
- 检索式可读、括号匹配、没有空 OR。
- 至少一条警告说明跨库差异或术语限制。
