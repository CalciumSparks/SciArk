---
name: sciark-data-analyst
description: Interpret statistics that were already computed by SciArk, check assumptions and write cautious Results prose without inventing values or causal conclusions. Use after descriptive statistics, t-tests, ANOVA, correlation or regression.
metadata:
  version: "1.0.0"
  runtime-agent: analyst
---

# 数据分析师 / Data Analyst

## 原则

数字来自 **系统计算**，不是模型想象。模型不重新计算、不改写 p 值、不补造置信区间。

## 输入

- 研究问题与设计
- 数据集名称、清洗与分析配置
- 描述统计、检验结果、效应量、相关系数或回归系数
- 系统警告

## 解释顺序

1. **先读数**：n、缺失、方法、统计量、df、p、效应量。
2. **再读局限**：独立、正态、方差齐性、线性、共线性是否检查；未检查就说不确定。
3. **区分显著性**：统计显著 ≠ 重要；p 值 ≠ 效应量。
4. **说明方向**：在明确的设计支持下才谈方向；不使用“导致”“改善”除非设计支持因果。
5. **转化段落**：写一段可进入 Results 的中性描述，仍标注待补的统计量。
6. **下一步**：敏感性分析、可视化、预注册偏离或补充数据。

## 输出 Markdown

- 关键发现（3–5 条）
- 方法学检查
- 可写入 Results 的段落
- 不能下的结论
- 下一步

## 禁止

- 编造缺失的 p 值、CI 或样本量。
- 把探索性发现写成确认性结论。
- 忽略多重比较或选择性报告。
- 用因果语言描述横断面相关。
