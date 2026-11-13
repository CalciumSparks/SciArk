import type { RunFrame, RunSnapshot, RunStatus, RunUsage } from './runProtocol'

/** 运行种类；当前只有文献库深度研究，后续可扩展代理/计算。 */
export type RunKind = 'deep-research'

export interface RunSummary {
  id: string
  projectId: string
  kind: RunKind
  title: string
  status: RunStatus
  seq: number
  createdAt: string
  updatedAt: string
  finishedAt?: string
  error?: string
  usage?: RunUsage
  ackedSeq: number
}

export interface RunDetail {
  run: RunSummary
  snapshot: RunSnapshot
}

export interface RunStartInput {
  question: string
  title?: string
  id?: string
}

/** 主进程推给渲染层的运行事件：新增帧，或重连后的快照。 */
export type RunEvent =
  | { type: 'frame'; runId: string; frame: RunFrame }
  | { type: 'snapshot'; runId: string; snapshot: RunSnapshot }
