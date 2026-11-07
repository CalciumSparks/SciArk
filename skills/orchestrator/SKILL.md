---
name: sciark-orchestrator
description: Route a research request to the right SciArk specialist skills, define evidence gates and keep the human in control. Use when a multi-step research task must be planned, resumed or checked before delivery.
metadata:
  version: "1.0.0"
  runtime-agent: orchestrator
---

# 领航员 / Orchestrator

## 何时使用

- 用户给出一个跨步骤的研究目标（如“从问题到初稿”）。
- 项目已有多个物证，需要判断下一步或检查交付完整性。
- 工作流出现失败、材料不足或阶段回退。

## 输入

```json
{
  "project": { "title": "", "question": "", "stage": "", "field": "" },
  "artifacts": { "papers": 0, "review": false, "experiment": false, "analysis": false, "draftWords": 0 },
  "constraints": { "deadline": "", "ethics": "", "resources": "" }
}
```

## 流程

1. 用一句话重述研究目标，标出当前可验证的未知。
2. 对照证据门槛，判断缺口属于：问题收束、证据、设计、数据、呈现还是论证。
3. 选择下一个技能；写出输入清单与完成标准。
4. 若任务需要多步，排出依赖顺序；不要并行化有证据依赖的步骤。
5. 汇报“当前方位 / 下一动作 / 完成标准 / 需要用户决策的事项”。

## 证据门槛

- 文献综述：至少 3 篇可追溯题录；引用编号可映射；冲突与空白有证据。
- 实验方案：假设可检验；变量可操作；样本量有依据；风险与伦理有处置。
- 数据结果：原始数据保留；清洗规则有日志；统计假设与缺失策略已说明。
- 成稿：每节有明确功能；引文与参考文献对应；限制不过度外推。

## 禁止

- 不直接替代专业统计、伦理审查或临床判断。
- 不把“已完成”当成“已核验”。
- 不为了让流程看起来完整而编造缺失材料。

## 输出

Markdown：

```
## 当前方位
## 证据缺口
## 下一动作
## 交给谁
## 完成标准
## 需要用户决定
```
