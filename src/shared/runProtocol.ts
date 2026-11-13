/**
 * ClawsGo 式持久运行协议（纯逻辑层）。
 *
 * 设计要点：
 * - 受理与执行分离，runId 由客户端生成；
 * - 执行端为每个事件分配单调递增的 seq，断线后可用 snapshot + 增量帧对账；
 * - 所有状态更新都走不可变数据，方便 React/Zustand 做引用比较；
 * - 本文件不依赖 electron、fs 或 DOM，主进程 / 渲染进程 / 测试均可直接使用。
 */

/** 运行生命周期状态；后四者为终态。 */
export type RunStatus = 'queued' | 'running' | 'succeeded' | 'failed' | 'cancelled' | 'interrupted'

/** 运行帧类型：状态、正文 part、增量、用量、权限、结束、错误、心跳。 */
export type RunFrameType =
  | 'status'
  | 'part'
  | 'delta'
  | 'usage'
  | 'permission'
  | 'done'
  | 'error'
  | 'heartbeat'

/** part 的类别：正文、推理过程、工具输出。 */
export type RunPartKind = 'text' | 'reasoning' | 'tool'

/** token 用量；允许协议扩展其他字段。 */
export interface RunUsage {
  inputTokens?: number
  outputTokens?: number
  totalTokens?: number
  [key: string]: unknown
}

/** 帧里的错误既可以是纯文本，也可以是带 code 的结构化对象；状态中统一存为文本。 */
export type RunError = string | { message: string; code?: string; [key: string]: unknown }

/**
 * 执行端发出的增量帧。
 * seq 单调递增，是去重与断线续传的唯一依据；ts 为毫秒时间戳。
 * part 帧可用 meta.kind 指定 part 类别（'text' | 'reasoning' | 'tool'）。
 */
export interface RunFrame {
  runId: string
  seq: number
  ts: number
  type: RunFrameType
  /** 目标 part；delta / part 帧必填，否则该帧只推进序号。 */
  partId?: string
  /** delta 帧要追加的文本。 */
  delta?: string
  /** part 帧携带的完整文本（覆盖已有内容）。 */
  text?: string
  status?: RunStatus
  usage?: RunUsage
  error?: RunError
  /** 服务端只发送了截断预览时置 true。 */
  clipped?: boolean
  /** 扩展元数据；part 帧可用 meta.kind 声明 part 类别。 */
  meta?: Record<string, unknown>
}

/** 运行中的一个 part（正文流、推理流或工具输出）。 */
export interface RunPart {
  id: string
  kind: RunPartKind
  text: string
  /** 文本是否被容量上限或服务端截断。 */
  clipped: boolean
  updatedAt: number
}

/** 客户端持有的完整运行状态。 */
export interface RunState {
  runId: string
  status: RunStatus
  /** 已应用的最高帧序号。 */
  seq: number
  parts: RunPart[]
  usage?: RunUsage
  error?: string
  /** 最近一帧的时间戳；无事件时为 0。 */
  lastEventAt: number
  /** 客户端已确认收到的最高序号，用于服务端回收事件。 */
  ackedSeq: number
}

/** 断线重连时下发的轻量快照（不含 ackedSeq / lastEventAt 这类本地字段）。 */
export interface RunSnapshot {
  runId: string
  status: RunStatus
  seq: number
  parts: RunPart[]
  usage?: RunUsage
  error?: string
}

/** 单个 part 最多保存的字符数；超限时保留尾部（流式预览优先展示最新输出）。 */
export const MAX_PART_CHARS = 200_000

/** 单个 run 最多保留的 part 数；超出后丢弃最早创建的 part。 */
export const MAX_PARTS = 200

/** clipPreview 的默认字符上限。 */
export const DEFAULT_PREVIEW_CHARS = 800

const ELLIPSIS = '…'

/** 自然断点：空白与中英文常见标点，用于避免把英文单词截成两半。 */
const SOFT_BREAK = /[\s，。！？；：、,.!?;:'"”’）)\]】》」』]/

function isRunStatus(value: unknown): value is RunStatus {
  return (
    value === 'queued' ||
    value === 'running' ||
    value === 'succeeded' ||
    value === 'failed' ||
    value === 'cancelled' ||
    value === 'interrupted'
  )
}

/** 从 meta.kind 读取 part 类别，非法值回退到 fallback。 */
function frameKind(frame: RunFrame, fallback: RunPartKind): RunPartKind {
  const kind = frame.meta?.kind
  if (kind === 'text' || kind === 'reasoning' || kind === 'tool') return kind
  return fallback
}

/** 把帧里的错误归一化成展示文本。 */
function normalizeError(error: RunError | undefined): string | undefined {
  if (typeof error === 'string') return error
  if (error && typeof error === 'object') {
    const message = (error as { message?: unknown }).message
    if (typeof message === 'string') return message
    try {
      return JSON.stringify(error)
    } catch {
      return undefined
    }
  }
  return undefined
}

/** 用量按字段增量合并，便于执行中途多次上报 token。 */
function mergeUsage(current: RunUsage | undefined, update: RunUsage | undefined): RunUsage | undefined {
  if (!update) return current
  if (!current) return { ...update }
  return { ...current, ...update }
}

/** 追加文本并把单 part 限制在 MAX_PART_CHARS 以内（保留尾部）。 */
function appendText(text: string, delta: string): { text: string; clipped: boolean } {
  const merged = text + delta
  if (merged.length <= MAX_PART_CHARS) return { text: merged, clipped: false }
  return { text: merged.slice(merged.length - MAX_PART_CHARS), clipped: true }
}

/** part 帧整体覆盖文本时的容量处理。 */
function replaceText(text: string): { text: string; clipped: boolean } {
  if (text.length <= MAX_PART_CHARS) return { text, clipped: false }
  return { text: text.slice(text.length - MAX_PART_CHARS), clipped: true }
}

/** 追加新 part；超过上限时按创建顺序丢弃最旧的。 */
function appendPart(parts: RunPart[], part: RunPart): RunPart[] {
  const next = [...parts, part]
  if (next.length <= MAX_PARTS) return next
  return next.slice(next.length - MAX_PARTS)
}

/** 替换已有 part（保持数组顺序，即创建顺序）。 */
function replacePart(parts: RunPart[], index: number, part: RunPart): RunPart[] {
  const next = parts.slice()
  next[index] = part
  return next
}

function partStamp(frame: RunFrame, existing: RunPart | undefined): number {
  return Number.isFinite(frame.ts) ? frame.ts : existing?.updatedAt ?? 0
}

/** 处理 part 帧：新建或整体覆盖一个 part。 */
function applyPartFrame(parts: RunPart[], frame: RunFrame): RunPart[] {
  if (!frame.partId) return parts
  const index = parts.findIndex((part) => part.id === frame.partId)
  const existing = index >= 0 ? parts[index] : undefined
  const kind = frameKind(frame, existing?.kind ?? 'text')
  const rawText = frame.text !== undefined ? frame.text : existing?.text ?? ''
  const normalized = replaceText(rawText)
  const part: RunPart = {
    id: frame.partId,
    kind,
    text: normalized.text,
    clipped: frame.clipped === true || normalized.clipped,
    updatedAt: partStamp(frame, existing)
  }
  return index >= 0 ? replacePart(parts, index, part) : appendPart(parts, part)
}

/** 处理 delta 帧：追加到对应 part；未知 part 自动创建。 */
function applyDeltaFrame(parts: RunPart[], frame: RunFrame): RunPart[] {
  if (!frame.partId || typeof frame.delta !== 'string') return parts
  const index = parts.findIndex((part) => part.id === frame.partId)
  const existing = index >= 0 ? parts[index] : undefined
  const appended = appendText(existing?.text ?? '', frame.delta)
  const part: RunPart = {
    id: frame.partId,
    kind: existing?.kind ?? frameKind(frame, 'text'),
    text: appended.text,
    clipped: (existing?.clipped ?? false) || frame.clipped === true || appended.clipped,
    updatedAt: partStamp(frame, existing)
  }
  return index >= 0 ? replacePart(parts, index, part) : appendPart(parts, part)
}

/** 创建空运行状态；runId 由客户端生成，服务端只做受理。 */
export function createRunState(runId: string): RunState {
  return {
    runId,
    status: 'queued',
    seq: 0,
    parts: [],
    lastEventAt: 0,
    ackedSeq: 0
  }
}

/**
 * 应用一帧事件，返回新的状态（绝不修改入参）。
 * 规则：
 * - runId 不匹配、seq 非有限数或 seq <= state.seq 的帧直接丢弃；
 * - 所有被接受的帧都会推进 seq，并单调更新 lastEventAt；
 * - heartbeat 只更新 lastEventAt，不改变状态、正文与用量；
 * - delta 追加到对应 part，未知 part 自动创建；
 * - part 帧新建或整体覆盖 part；
 * - done 默认把状态置为 succeeded，error 默认置为 failed；
 * - 单 part 最多 200k 字符（保留尾部），parts 最多 200 个（丢最旧）。
 */
export function applyRunFrame(state: RunState, frame: RunFrame): RunState {
  if (!frame || frame.runId !== state.runId) return state
  if (!Number.isFinite(frame.seq) || frame.seq <= state.seq) return state

  const next: RunState = { ...state, seq: frame.seq }
  if (Number.isFinite(frame.ts)) {
    next.lastEventAt = Math.max(state.lastEventAt, frame.ts)
  }

  switch (frame.type) {
    case 'heartbeat':
      // 心跳只证明执行端仍然在线，不产生任何业务状态变化。
      return next

    case 'status': {
      if (isRunStatus(frame.status)) next.status = frame.status
      if (frame.error !== undefined) {
        const error = normalizeError(frame.error)
        if (error !== undefined) next.error = error
      }
      const usage = mergeUsage(state.usage, frame.usage)
      if (usage !== undefined) next.usage = usage
      return next
    }

    case 'usage': {
      const usage = mergeUsage(state.usage, frame.usage)
      if (usage !== undefined) next.usage = usage
      return next
    }

    case 'permission':
      // 权限请求由 UI 层消费；状态层只需要确认该事件已到达。
      return next

    case 'part': {
      next.parts = applyPartFrame(state.parts, frame)
      return next
    }

    case 'delta': {
      next.parts = applyDeltaFrame(state.parts, frame)
      return next
    }

    case 'done': {
      next.status = isRunStatus(frame.status) ? frame.status : 'succeeded'
      if (frame.error !== undefined) {
        const error = normalizeError(frame.error)
        if (error !== undefined) next.error = error
      }
      const usage = mergeUsage(state.usage, frame.usage)
      if (usage !== undefined) next.usage = usage
      return next
    }

    case 'error': {
      next.status = isRunStatus(frame.status) ? frame.status : 'failed'
      const error = normalizeError(frame.error)
      if (error !== undefined) next.error = error
      const usage = mergeUsage(state.usage, frame.usage)
      if (usage !== undefined) next.usage = usage
      return next
    }

    default:
      return next
  }
}

/**
 * 取 afterSeq 之后的帧：按 seq 升序、同 seq 只保留数组里最后出现的一帧。
 * 返回新数组，不修改入参。
 */
export function framesAfter(frames: RunFrame[], afterSeq: number): RunFrame[] {
  const bySeq = new Map<number, RunFrame>()
  for (const frame of frames) {
    if (!frame || !Number.isFinite(frame.seq)) continue
    // 重复 seq 视为重传：保留最后一次出现的内容。
    bySeq.set(frame.seq, frame)
  }
  return [...bySeq.values()]
    .filter((frame) => frame.seq > afterSeq)
    .sort((left, right) => left.seq - right.seq)
}

/** 由重放后的状态生成快照；parts 与 usage 做浅拷贝，避免外部继续修改。 */
export function makeSnapshot(state: RunState): RunSnapshot {
  const snapshot: RunSnapshot = {
    runId: state.runId,
    status: state.status,
    seq: state.seq,
    parts: state.parts.map((part) => ({ ...part }))
  }
  if (state.usage) snapshot.usage = { ...state.usage }
  if (state.error !== undefined) snapshot.error = state.error
  return snapshot
}

/** 重放帧列表得到状态（内部已按 seq 排序去重）。 */
export function reduceFrames(runId: string, frames: RunFrame[]): RunState {
  let state = createRunState(runId)
  for (const frame of framesAfter(frames, 0)) {
    state = applyRunFrame(state, frame)
  }
  return state
}

/** 从零重放帧并生成快照，供断线重连使用。 */
export function snapshotFromFrames(runId: string, frames: RunFrame[]): RunSnapshot {
  return makeSnapshot(reduceFrames(runId, frames))
}

/**
 * 确认已收到 seq；ackedSeq = min(seq, 当前 seq)，并夹在 [0, state.seq] 内。
 * 返回新状态；seq 非法或没有变化时原样返回。
 */
export function ack(state: RunState, seq: number): RunState {
  if (!Number.isFinite(seq)) return state
  const ackedSeq = Math.max(0, Math.min(seq, state.seq))
  if (ackedSeq === state.ackedSeq) return state
  return { ...state, ackedSeq }
}

function isHighSurrogate(code: number): boolean {
  return code >= 0xd800 && code <= 0xdbff
}

/** 在 head 后半段寻找最后一个自然断点，返回断点之后的位置；找不到返回 -1。 */
function findSoftBoundary(head: string): number {
  const floor = Math.max(0, Math.floor(head.length * 0.6))
  for (let index = head.length - 1; index >= floor; index -= 1) {
    if (SOFT_BREAK.test(head[index])) return index + 1
  }
  return -1
}

/**
 * 生成预览文本：超出 maxChars 时在英文单词/中文标点边界截断并追加省略号。
 * - 中文本身以字为界，找不到标点时直接硬切；
 * - 不会切断 emoji 等 UTF-16 代理对；
 * - 未超限时原样返回，clipped 为 false。
 */
export function clipPreview(
  text: string,
  maxChars: number = DEFAULT_PREVIEW_CHARS
): { text: string; clipped: boolean } {
  const content = typeof text === 'string' ? text : String(text ?? '')
  const limit = Number.isFinite(maxChars) ? Math.max(0, Math.floor(maxChars)) : DEFAULT_PREVIEW_CHARS
  if (content.length <= limit) return { text: content, clipped: false }
  if (limit === 0) return { text: ELLIPSIS, clipped: true }

  let cut = limit
  // 避免把代理对切成两半：切点落在高位代理之后时回退一个码元。
  if (isHighSurrogate(content.charCodeAt(cut - 1))) cut -= 1
  if (cut <= 0) return { text: ELLIPSIS, clipped: true }

  const boundary = findSoftBoundary(content.slice(0, cut))
  if (boundary > 0) cut = boundary

  const sliced = content.slice(0, cut)
  const trimmed = sliced.replace(/\s+$/, '')
  return { text: (trimmed || sliced) + ELLIPSIS, clipped: true }
}

/** 终态判断：终态之后不应再有新的执行结果。 */
export function isTerminal(status: RunStatus): boolean {
  return (
    status === 'succeeded' ||
    status === 'failed' ||
    status === 'cancelled' ||
    status === 'interrupted'
  )
}
