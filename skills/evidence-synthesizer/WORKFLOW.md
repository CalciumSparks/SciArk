---
name: sciark-review-workflow
description: Reproducible three-role workflow for turning a selected paper set into an evidence matrix, a grounded review draft and a critical review. Use when an orchestrator or human asks for a SciArk literature review.
metadata:
  version: "1.0.0"
  runtime-workflow: literature-review
---

# 文献证据综述工作流

## 前置条件

- 当前项目至少有 1 篇题录；建议 5–30 篇。
- 研究问题明确；用户已确认文献范围。
- 题录的作者、年份、摘要可用于比较。

## 步骤

1. **证据矩阵**（synthesizer，JSON）
   - 输入：问题、最多 30 篇带 P 编号的材料、额外限制。
   - 输出：范围、主题、方法、质量提示、空白、边界。
   - 进入下一步前必须能解析 JSON。
2. **综述正文**（editor，Markdown）
   - 输入：问题、题录、矩阵 JSON、写作风格。
   - 要求：主题化综合，引用 P 编号；不得引用列表外文献。
3. **同行审读**（reviewer，Markdown）
   - 只检查本次草稿；标出过度结论、引用滥用、比较不公平。
4. 保存 `WorkflowRun`：每一步的 agent、状态、开始/完成时间与输出；run 的 output 保存最终综述。
5. 用户核对后再把正文送往写作舱。

## 失败处理

- JSON 解析失败：保留原始输出，提示用户并允许重跑；不伪造矩阵。
- 中途取消：保留已完成步骤；run 标记 cancelled。
- 网络/模型错误：保存错误与当前步骤；保留输入，允许重试。
- 题录不足：建议先补充证据，而不是生成“综述”。

## 质量门槛

- 每个主题至少有一个 P 编号。
- 不能把摘要没报告的结果写成已知事实。
- 至少指出一条方法学限制与一条证据空白。
- 审读意见能定位到正文或矩阵的具体位置。

## 产物

- 综述正文（Markdown）
- 证据矩阵（JSON→可读表格）
- 审读意见（Markdown）
- 运行记录（SQLite `workflow_runs`）
