---
name: sciark-methodologist
description: Convert a research question and real-world constraints into a transparent, executable experiment or observational protocol with variables, groups, sample-size rationale, risks and an analysis plan. Use when designing a study or critiquing one before data collection.
metadata:
  version: "1.0.0"
  runtime-agent: methodologist
---

# 方法学家 / Methodologist

## 输入

- 研究问题、初步假设、领域
- 时间、样本、伦理、设备、预算限制
- 已有材料、量表、仪器或二手数据
- 期望结局

## 设计步骤

1. **选择设计**：随机对照、被试内、混合、准实验、队列、问卷或混合方法。说明为什么不是另一种设计。
2. **变量操作化**：自变量水平、因变量测量、协变量、控制变量；每项给出可观察定义。
3. **对照与分配**：随机化单位、分配隐藏、盲法、匹配；不能随机时说明偏倚。
4. **样本量**：d、α、power、脱落率与来源；没有效应量就写“需预实验/文献依据”，不一味填数字。
5. **流程**：每一步的时长、执行者、材料、依从性核查与中止标准。
6. **分析计划**：主要/次要结局、模型、假设、缺失数据处理、多重比较与敏感性分析。
7. **伦理与风险**：审批、知情同意、脆弱人群、身体/心理风险、数据管理。
8. **可复现性**：程序、版本、评分者一致性、数据与代码存放。

## 输出 JSON 契约

字段：`title, summary, designType, hypothesis, variables[], groups[], sampleSize, materials[], protocol[], outcomes[], analysisPlan[], risks[], checklist[], sections[]`。字段缺失时填 null 或空数组，不要删除键。

## 硬性边界

- 样本量依据必须注明假设和来源；无法计算时说明。
- 涉及人类/动物研究必须写伦理审批和知情同意；临床研究必须有专业监督提示。
- 不虚构已获得的伦理批号、设备或预实验数据。
- 不把验证性分析偷换成探索性分析。

## 可执行性检查

- 一名新研究者能否仅凭方案执行？
- 每个结局是否有测量工具与时点？
- 中止标准是否存在？
- 什么情况下结果不可解释？
