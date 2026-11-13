import { randomUUID } from 'node:crypto'
import type { WebContents } from 'electron'
import type { AIRequest, AIStreamEvent } from '../shared/types'
import type { RunDetail, RunEvent, RunStartInput, RunSummary } from '../shared/runs'
import type { RunFrame, RunPartKind, RunState, RunUsage } from '../shared/runProtocol'
import {
  applyRunFrame,
  createRunState,
  framesAfter,
  isTerminal,
  makeSnapshot
} from '../shared/runProtocol'
import { buildRagMessages } from '../shared/rag'
import type { SciArkDB } from './db'
import type { AIService } from './ai'
import type { RagService } from './rag'
import type { ProjectStore } from './projectStore'

interface ActiveRun {
  projectId: string
  state: RunState
  requestId?: string
  cancelled: boolean
  finished: boolean
}

const ANSWER_PART = 'answer'
const REASONING_PART = 'reasoning'
const PLAN_PART = 'plan'
const EVIDENCE_PART = 'evidence'

/**
 * ClawsGo 式持久深度研究运行。
 *
 * 受理（start）只创建 run 并立即返回；执行在后台继续，所有输出都写成带 seq 的
 * 帧并落库。渲染层断线/切页后可以拿 snapshot + framesAfter 对账，关闭窗口也不会
 * 丢掉已产生的证据与正文。当前执行器是文献库 RAG + AIService 流式补全。
 */
export class RunService {
  private readonly active = new Map<string, ActiveRun>()

  constructor(
    private readonly db: SciArkDB,
    private readonly projects: ProjectStore,
    private readonly ai: AIService,
    private readonly rag: RagService,
    private readonly emit: (event: RunEvent) => void
  ) {}

  list(projectId: string): RunSummary[] {
    this.reconcile(projectId)
    return this.db.listRuns(projectId)
  }

  get(projectId: string, runId: string): RunDetail | null {
    const run = this.db.getRun(projectId, runId)
    if (!run) return null
    const frames = this.db.listRunFrames(projectId, runId)
    const state = frames.reduce(
      (current, frame) => applyRunFrame(current, frame),
      createRunState(runId)
    )
    return { run, snapshot: makeSnapshot(state) }
  }

  frames(projectId: string, runId: string, afterSeq = 0): RunFrame[] {
    return framesAfter(this.db.listRunFrames(projectId, runId), afterSeq)
  }

  start(projectId: string, input: RunStartInput): RunSummary {
    const question = (input.question ?? '').trim()
    if (!question) throw new Error('请先输入要研究的问题。')
    const run = this.db.createRun(projectId, {
      id: input.id || randomUUID(),
      kind: 'deep-research',
      title: (input.title || question).slice(0, 80)
    })
    const active: ActiveRun = {
      projectId,
      state: createRunState(run.id),
      cancelled: false,
      finished: false
    }
    this.active.set(run.id, active)
    this.push(active, { type: 'status', status: 'running' })
    void this.execute(active, question)
    return this.db.getRun(projectId, run.id) ?? run
  }

  cancel(projectId: string, runId: string): RunSummary | null {
    const active = this.active.get(runId)
    if (active && active.projectId === projectId && !active.finished) {
      active.cancelled = true
      if (active.requestId) this.ai.cancel(active.requestId)
      if (!active.requestId) this.finish(active, 'cancelled', '运行已取消。')
    }
    return this.db.getRun(projectId, runId)
  }

  ack(projectId: string, runId: string, seq: number): RunSummary | null {
    return this.db.ackRun(projectId, runId, seq)
  }

  private async execute(active: ActiveRun, question: string): Promise<void> {
    const project = this.projects.currentProject()
    const title = project?.title ?? ''
    try {
      this.pushPart(
        active,
        PLAN_PART,
        'text',
        `已受理「${question}」。正在检索课题“${title}”的文献库，随后会给出带 [R] 引用的研究答复。`
      )
      const hits = this.rag.hitsFor(active.projectId, question, 8)
      if (hits.length === 0) {
        this.finish(active, 'failed', '文献库里没有检索到与这个问题相关的段落。')
        return
      }
      const evidence = hits
        .map((hit, index) => `[R${index + 1}] ${hit.paperTitle}\n${hit.excerpt}`)
        .join('\n\n')
      this.pushPart(
        active,
        EVIDENCE_PART,
        'text',
        `已定位 ${hits.length} 段证据，覆盖 ${new Set(hits.map((hit) => hit.paperId)).size} 篇文献。`
      )

      const base = buildRagMessages(question, hits)
      const messages = base.map((message, index) =>
        index === 0
          ? {
              ...message,
              content:
                message.content +
                '\n\n【深度研究模式】请先给出结论与证据强度，再分点展开比较、分歧与空白，最后列出可执行的下一步；每个关键判断都要带 [R] 编号，证据不足时明确说明。'
            }
          : message
      )
      const request: AIRequest = {
        requestId: `run-${active.state.runId}`,
        messages,
        temperature: 0.35,
        maxTokens: 8192,
        metadata: { feature: 'deep-research', projectId: active.projectId, runId: active.state.runId }
      }
      const requestId = this.ai.start(request, this.senderFor(active))
      active.requestId = requestId
    } catch (error) {
      this.finish(active, 'failed', error instanceof Error ? error.message : String(error))
    }
  }

  private senderFor(active: ActiveRun): WebContents {
    const sender = {
      isDestroyed: () => false,
      send: (_channel: string, event: AIStreamEvent) => this.onAIEvent(active, event)
    }
    return sender as unknown as WebContents
  }

  private onAIEvent(active: ActiveRun, event: AIStreamEvent): void {
    if (active.finished) return
    switch (event.type) {
      case 'delta': {
        if (event.content) this.push(active, { type: 'delta', partId: ANSWER_PART, delta: event.content })
        return
      }
      case 'reasoning': {
        if (event.content) {
          this.push(active, {
            type: 'delta',
            partId: REASONING_PART,
            delta: event.content,
            meta: { kind: 'reasoning' }
          })
        }
        return
      }
      case 'done': {
        this.push(active, {
          type: 'done',
          status: active.cancelled ? 'cancelled' : 'succeeded',
          usage: this.toRunUsage(event.usage),
          error: active.cancelled ? '运行已取消。' : undefined
        })
        return
      }
      case 'error': {
        const message = event.error || '研究运行失败。'
        if (active.cancelled) {
          this.finish(active, 'cancelled', '运行已取消。')
        } else {
          this.finish(active, 'failed', message)
        }
        return
      }
      default:
        return
    }
  }

  private toRunUsage(usage: AIStreamEvent['usage']): RunUsage | undefined {
    if (!usage) return undefined
    return {
      inputTokens: usage.promptTokens ?? 0,
      outputTokens: usage.completionTokens ?? 0,
      totalTokens: usage.totalTokens ?? 0,
      cachedTokens: usage.cachedTokens ?? 0,
      reasoningTokens: usage.reasoningTokens ?? 0
    }
  }

  /** 写一帧：推进 seq、应用到本地状态、落库并推给渲染层。 */
  private push(
    active: ActiveRun,
    frame: Omit<RunFrame, 'runId' | 'seq' | 'ts'>
  ): void {
    if (active.finished) return
    const next: RunFrame = {
      ...frame,
      runId: active.state.runId,
      seq: active.state.seq + 1,
      ts: Date.now()
    }
    active.state = applyRunFrame(active.state, next)
    this.db.appendRunFrame(active.projectId, active.state.runId, next, active.state)
    this.emit({ type: 'frame', runId: active.state.runId, frame: next })
    if (next.type === 'done' || next.type === 'error' || isTerminal(active.state.status)) {
      active.finished = true
      active.requestId = undefined
      this.active.delete(active.state.runId)
    }
  }

  private pushPart(
    active: ActiveRun,
    partId: string,
    kind: RunPartKind,
    text: string
  ): void {
    this.push(active, { type: 'part', partId, text, meta: { kind } })
  }

  private finish(active: ActiveRun, status: 'failed' | 'cancelled', error: string): void {
    if (active.finished) return
    this.push(active, { type: 'error', status, error })
  }

  /** 应用重启后，把没有被本进程接管的 queued/running 标记为 interrupted。 */
  private reconcile(projectId: string): void {
    const activeIds = [...this.active.values()]
      .filter((run) => run.projectId === projectId && !run.finished)
      .map((run) => run.state.runId)
    this.db.markRunningRunsInterrupted(projectId, activeIds)
  }
}
