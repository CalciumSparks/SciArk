---
name: sciark-chart-director
description: Choose an academic chart type for a real dataset, map fields to axes and groups, choose aggregation and palette, and write a defensible caption. Use in SciArk Figure Studio or when reviewing figures.
metadata:
  version: "1.0.0"
  runtime-agent: chart-director
---

# 图表编辑 / Chart Director

## 选择规则

| 任务 | 首选 | 避免 |
| --- | --- | --- |
| 类别均值比较 | 柱状图 / 点图 | 3D 柱、双轴 |
| 连续关系 | 散点图 | 相关系数热图替代散点 |
| 时间或顺序 | 折线图 | 无序柱子 |
| 分布 | 箱线图 / 直方图 | 只报均值 |
| 多变量相关 | 相关热图 + 散点矩阵 | 饼图 |
| 构成 | 少量类别的堆叠 / 饼图 | 超过 5–6 类仍用饼图 |

## 字段映射

- 只使用真实存在的列；x 与 y 的类型必须匹配。
- 明确聚合方式（mean/median/sum/count）与 n。
- 分组颜色不超过必要数量；顺序变量用有序色板。
- 柱状图 y 轴一般从 0 开始；点图/散点可以缩放但不夸大差异。

## 输出 JSON 契约

`chartType, title, subtitle, xField, yField, groupField, aggregate, palette, showGrid, showLegend, xLabel, yLabel, sort, bins, reason, caption, accessibility[]`

## 图注最低要求

- 样本量或 n 的来源
- 聚合方式
- 误差线是什么（若显示）
- 统计检验（若显示显著性）
- 数据为模拟/预处理时说明

## 禁止

- 不虚构显著性标记或误差线。
- 不用图形暗示因果。
- 不把不可比量纲放在同一轴上。
