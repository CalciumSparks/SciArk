import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import {
  ArrowClockwise,
  ArrowUp,
  Brain,
  CheckCircle,
  CircleNotch,
  Clock,
  Command,
  Check,
  Database,
  FileText,
  Flask,
  Lightning,
  MagnifyingGlass,
  PaperPlaneRight,
  Plus,
  Robot,
  Sparkle,
  Square,
  TerminalWindow,
  UsersThree,
  Warning,
  Wrench
} from '@phosphor-icons/react'
import type {
  AgentEvent,
  AgentMessage,
  AgentSessionDetail,
  AgentSessionInfo,
  AgentToolCall
} from '@shared/agentKernel'
import type { RunEvent, RunSummary } from '@shared/runs'
import { applyRunFrame, type RunPart, type RunState } from '@shared/runProtocol'
import type { ContextBreakdown, UsageRecord, UsageSummary } from '@shared/usage'
import type { ClusterResult, ManuscriptResult, ResearchCapability, ResearchInvokeResult } from '@shared/research'
import type { ImportRecord, SmartSearchResult } from '@shared/types'
import { parseSlash, slashArgs, slashMatches, type SlashCommand } from '@shared/slashCommands'
import { RESEARCH_CATEGORY_LABEL } from '@shared/research'
import type { DashboardSummary } from '@shared/types'
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { Markdown } from '@/components/ui/Markdown'
import { EmptyState, Spinner } from '@/components/ui/Field'
import { cx, timeAgo } from '@/lib/format'
import './workbench.css'

type Selection = { kind: 'session'; id: string } | { kind: 'run'; id: string }

type Mode = 'chat' | 'research'

const RUN_LABEL: Record<string, string> = {
  queued: '已受理',
  running: '执行中',
  succeeded: '已完成',
  failed: '失败',
  cancelled: '已停止',
  interrupted: '已中断'
}

const AGENT_LABEL: Record<string, string> = {
  idle: '待命',
  running: '执行中',
  error: '出错'
}

const SUGGESTIONS = [
  '把这个课题的文献脉络梳理成一条可验证的论证线。',
  '比较已收录文献的方法差异，指出最值得复现的一条路线。',
  '根据现有资料，列出下一步最关键的三个研究动作。'
]

function statusTone(status: string): string {
  if (status === 'running' || status === 'queued') return 'live'
  if (status === 'succeeded' || status === 'idle') return 'ok'
  if (status === 'failed' || status === 'error') return 'bad'
  return 'muted'
}

function emptyBreakdown(): ContextBreakdown {
  return { system: 0, tools: 0, user: 0, injected: 0, assistant: 0, toolResults: 0, reserved: 0, window: 128000 }
}

function snapshotToState(snapshot: RunSummary, seq: number): RunState {
  return {
    runId: snapshot.id,
    status: snapshot.status,
    seq,
    parts: [],
    usage: snapshot.usage,
    error: snapshot.error,
    lastEventAt: 0,
    ackedSeq: 0
  }
}

function ToolCallRow({ call }: { call: AgentToolCall }): React.JSX.Element {
  const [open, setOpen] = useState(false)
  const detail = call.error || call.output
  return (
    <div className={cx('wb-tool', `wb-tool--${call.status}`)}>
      <button type="button" className="wb-tool__head" onClick={() => detail && setOpen((value) => !value)}>
        {call.status === 'running' ? <CircleNotch size={12} className="spin" /> : <Wrench size={12} />}
        <span className="wb-tool__name">{call.label || call.name}</span>
        <span className="wb-tool__state">{call.status === 'running' ? '执行中' : call.status === 'error' ? '失败' : '完成'}</span>
        {detail ? <span className="wb-tool__more">{open ? '收起' : '输出'}</span> : null}
      </button>
      {open && detail ? <pre className="wb-tool__output">{detail}</pre> : null}
    </div>
  )
}

function AgentMessageBlock({ message }: { message: AgentMessage }): React.JSX.Element {
  if (message.role === 'user') {
    return (
      <div className="wb-msg wb-msg--user">
        <div className="wb-msg__meta">YOU · {timeAgo(message.createdAt)}</div>
        <div className="wb-msg__text">{message.content}</div>
      </div>
    )
  }
  return (
    <div className="wb-msg wb-msg--assistant">
      <div className="wb-msg__avatar"><Sparkle size={13} /></div>
      <div className="wb-msg__main">
        <div className="wb-msg__meta">SCIAK AGENT · {timeAgo(message.createdAt)}</div>
        {message.reasoning ? (
          <details className="wb-reasoning">
            <summary>推理过程</summary>
            <p>{message.reasoning}</p>
          </details>
        ) : null}
        {message.content ? <Markdown>{message.content}</Markdown> : null}
        {message.pending && !message.content ? (
          <div className="wb-typing"><span /><span /><span /></div>
        ) : null}
        {message.pending && message.content ? <span className="wb-cursor" /> : null}
        {message.toolCalls?.length ? (
          <div className="wb-tools">
            {message.toolCalls.map((call) => <ToolCallRow key={call.id} call={call} />)}
          </div>
        ) : null}
      </div>
    </div>
  )
}

function RunPartBlock({ part }: { part: RunPart }): React.JSX.Element {
  if (part.kind === 'tool') {
    return (
      <div className="wb-tool wb-tool--done">
        <div className="wb-tool__head wb-tool__head--static">
          <Wrench size={12} />
          <span className="wb-tool__name">工具输出</span>
          <span className="wb-tool__state">{part.clipped ? '已截断预览' : '完成'}</span>
        </div>
        <pre className="wb-tool__output">{part.text || '（无输出）'}</pre>
      </div>
    )
  }
  if (part.kind === 'reasoning') {
    return (
      <details className="wb-reasoning">
        <summary>推理过程 · {part.text.length} 字</summary>
        <p>{part.text}</p>
      </details>
    )
  }
  return (
    <div className="wb-run-answer">
      <Markdown>{part.text}</Markdown>
    </div>
  )
}

export function WorkbenchPage(): React.JSX.Element {
  const project = useActiveProject()
  const [sessions, setSessions] = useState<AgentSessionInfo[]>([])
  const [runs, setRuns] = useState<RunSummary[]>([])
  const [selection, setSelection] = useState<Selection | null>(null)
  const [detail, setDetail] = useState<AgentSessionDetail | null>(null)
  const [run, setRun] = useState<{ summary: RunSummary; state: RunState } | null>(null)
  const [mode, setMode] = useState<Mode>('chat')
  const [draft, setDraft] = useState('')
  const [busy, setBusy] = useState(false)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')
  const [usage, setUsage] = useState<UsageSummary | null>(null)
  const [records, setRecords] = useState<UsageRecord[]>([])
  const [dashboard, setDashboard] = useState<DashboardSummary | null>(null)
  const [runtimes, setRuntimes] = useState<{ kind: 'python' | 'r'; available: boolean; version: string }[]>([])
  const [capabilities, setCapabilities] = useState<ResearchCapability[]>([])
  const [capabilitiesOpen, setCapabilitiesOpen] = useState(false)
  const [clusterBusy, setClusterBusy] = useState(false)
  const [clusterResult, setClusterResult] = useState<ClusterResult | null>(null)
  const [manuscriptBusy, setManuscriptBusy] = useState(false)
  const [manuscriptResult, setManuscriptResult] = useState<ManuscriptResult | null>(null)
  const [paletteOpen, setPaletteOpen] = useState(false)
  const [commandBusy, setCommandBusy] = useState(false)
  const [smartResult, setSmartResult] = useState<SmartSearchResult | null>(null)
  const [smartSelected, setSmartSelected] = useState<Set<string>>(new Set())
  const [commandResult, setCommandResult] = useState<{ label: string; summary: string; data: unknown } | null>(null)
  const setPage = useAppStore((state) => state.setPage)
  const selectionRef = useRef<Selection | null>(null)
  const scrollRef = useRef<HTMLDivElement | null>(null)
  const atBottom = useRef(true)

  selectionRef.current = selection

  const activeTitle = selection?.kind === 'session'
    ? sessions.find((item) => item.id === selection.id)?.title ?? '研究对话'
    : selection?.kind === 'run'
      ? runs.find((item) => item.id === selection.id)?.title ?? run?.summary.title ?? '深度研究'
      : '新的研究任务'

  const activeStatus = selection?.kind === 'session'
    ? sessions.find((item) => item.id === selection.id)?.status ?? 'idle'
    : selection?.kind === 'run'
      ? run?.state.status ?? runs.find((item) => item.id === selection.id)?.status ?? 'queued'
      : 'idle'

  const latestBreakdown = useMemo(() => {
    for (const record of records) if (record.breakdown && record.breakdown.window > 0) return record.breakdown
    return emptyBreakdown()
  }, [records])

  const tasks = useMemo(() => {
    const merged: ({ kind: 'session'; session: AgentSessionInfo } | { kind: 'run'; run: RunSummary })[] = [
      ...sessions.map((session) => ({ kind: 'session' as const, session })),
      ...runs.map((run) => ({ kind: 'run' as const, run }))
    ]
    return merged.sort((a, b) => {
      const left = a.kind === 'session' ? a.session.updatedAt : a.run.updatedAt
      const right = b.kind === 'session' ? b.session.updatedAt : b.run.updatedAt
      return right.localeCompare(left)
    })
  }, [sessions, runs])

  const usedContext = latestBreakdown.system + latestBreakdown.tools + latestBreakdown.user + latestBreakdown.injected +
    latestBreakdown.assistant + latestBreakdown.toolResults
  const windowSize = latestBreakdown.window || 128000
  const contextPct = Math.min(100, Math.round((usedContext / windowSize) * 100))

  const loadSide = useCallback(async (): Promise<void> => {
    if (!project) return
    const api = getAPI()
    const [usageSummary, usageRecords, dash, runtimeList] = await Promise.all([
      api.usage.summary(project.id, 30).catch(() => null),
      api.usage.records(project.id, 40).catch(() => []),
      api.projects.dashboard(project.id).catch(() => null),
      api.jobs.runtimes().catch(() => [])
    ])
    setUsage(usageSummary)
    setRecords(usageRecords)
    setDashboard(dash)
    setRuntimes(runtimeList)
  }, [project])

  const loadLists = useCallback(async (): Promise<void> => {
    if (!project) return
    const [sessionList, runList] = await Promise.all([
      getAPI().agent.list(project.id),
      getAPI().runs.list(project.id)
    ])
    setSessions(sessionList)
    setRuns(runList)
    return
  }, [project])

  const openSession = useCallback(async (sessionId: string): Promise<void> => {
    if (!project) return
    const next = await getAPI().agent.open(project.id, sessionId)
    setDetail(next)
    setRun(null)
    setSelection({ kind: 'session', id: sessionId })
    setMode('chat')
    setError('')
    setBusy(next.session.status === 'running')
  }, [project])

  const openRun = useCallback(async (runId: string): Promise<void> => {
    if (!project) return
    const next = await getAPI().runs.get(project.id, runId)
    if (!next) throw new Error('这条运行记录已不存在。')
    const state = snapshotToState(next.run, next.snapshot.seq)
    const restored: RunState = {
      ...state,
      status: next.snapshot.status,
      parts: next.snapshot.parts,
      usage: next.snapshot.usage,
      error: next.snapshot.error
    }
    setRun({ summary: next.run, state: restored })
    setDetail(null)
    setSelection({ kind: 'run', id: runId })
    setMode('research')
    setError('')
    if (next.snapshot.seq > 0) void getAPI().runs.ack(project.id, runId, next.snapshot.seq)
  }, [project])

  useEffect(() => {
    let alive = true
    if (!project) return
    setLoading(true)
    setDetail(null)
    setRun(null)
    setSelection(null)
    setError('')
    Promise.all([loadLists(), loadSide()])
      .then(async () => {
        if (!alive) return
        const nextSessions = await getAPI().agent.list(project.id)
        const nextRuns = await getAPI().runs.list(project.id)
        if (!alive) return
        const recentSession = [...nextSessions].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt))[0]
        const recentRun = [...nextRuns].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt))[0]
        if (recentSession && (!recentRun || recentSession.updatedAt >= recentRun.updatedAt)) void openSession(recentSession.id)
        else if (recentRun) void openRun(recentRun.id)
      })
      .catch((err) => alive && setError(readableError(err)))
      .finally(() => alive && setLoading(false))
    return () => { alive = false }
  }, [project, loadLists, loadSide, openSession, openRun])

  useEffect(() => {
    if (!project) return
    const unsubscribe = getAPI().agent.onEvent((event: AgentEvent) => {
      setSessions((list) => {
        const found = list.find((item) => item.id === event.sessionId)
        if (!found) return list
        if (event.type === 'status') return list.map((item) => item.id === event.sessionId ? { ...item, status: event.status } : item)
        if (event.type === 'usage') return list.map((item) => item.id === event.sessionId ? { ...item, usage: event.usage } : item)
        if (event.type === 'message') return list.map((item) => item.id === event.sessionId ? { ...item, messageCount: item.messageCount + 0, updatedAt: new Date().toISOString() } : item)
        return list
      })
      const active = selectionRef.current
      if (!active || active.kind !== 'session' || active.id !== event.sessionId) {
        if (event.type === 'status' || event.type === 'message') void loadLists()
        return
      }
      if (event.type === 'status') {
        if (event.status !== 'running') setBusy(false)
        if (event.status === 'error' && event.message) setError(event.message)
        setSessions((list) => list.map((item) => item.id === event.sessionId ? { ...item, status: event.status } : item))
      }
      if (event.type === 'message') {
        setDetail((current) => {
          if (!current) return current
          const exists = current.messages.some((message) => message.id === event.message.id)
          const messages = exists
            ? current.messages.map((message) => message.id === event.message.id ? event.message : message)
            : [...current.messages, event.message]
          return { ...current, messages }
        })
        // The first prompt also renames the session; refresh the rail so the title and count stay current.
        void loadLists()
      }
      if (event.type === 'delta') {
        setDetail((current) => current ? {
          ...current,
          messages: current.messages.map((message) => message.id === event.messageId
            ? { ...message, pending: true, content: message.content + event.delta }
            : message)
        } : current)
      }
      if (event.type === 'reasoning') {
        setDetail((current) => current ? {
          ...current,
          messages: current.messages.map((message) => message.id === event.messageId
            ? { ...message, reasoning: (message.reasoning ?? '') + event.delta }
            : message)
        } : current)
      }
      if (event.type === 'tool') {
        setDetail((current) => current ? {
          ...current,
          messages: current.messages.map((message) => {
            const calls = message.toolCalls ?? []
            const found = calls.some((call) => call.id === event.toolCall.id)
            return {
              ...message,
              toolCalls: found
                ? calls.map((call) => call.id === event.toolCall.id ? event.toolCall : call)
                : [...calls, event.toolCall]
            }
          })
        } : current)
      }
      if (event.type === 'usage') {
        setDetail((current) => current ? { ...current, session: { ...current.session, usage: event.usage } } : current)
      }
      if (event.type === 'error') {
        setError(event.message)
        setBusy(false)
      }
      if (event.type === 'compaction') {
        toast.info(event.summary ? `上下文已压缩：${event.summary}` : '较早的对话已压缩。')
      }
    })
    return unsubscribe
  }, [project, loadLists])

  useEffect(() => {
    if (!project) return
    const unsubscribe = getAPI().runs.onEvent((event: RunEvent) => {
      const active = selectionRef.current
      if (active?.kind !== 'run' || active.id !== event.runId) {
        void loadLists()
        return
      }
      if (event.type === 'snapshot') {
        setRun((current) => current ? {
          summary: { ...current.summary, status: event.snapshot.status, seq: event.snapshot.seq },
          state: {
            ...current.state,
            status: event.snapshot.status,
            seq: event.snapshot.seq,
            parts: event.snapshot.parts,
            usage: event.snapshot.usage,
            error: event.snapshot.error
          }
        } : current)
        return
      }
      setRun((current) => {
        if (!current) return current
        const next = applyRunFrame(current.state, event.frame)
        const summary = {
          ...current.summary,
          status: next.status,
          seq: next.seq,
          usage: next.usage,
          error: next.error,
          updatedAt: new Date().toISOString()
        }
        return { summary, state: next }
      })
      if (event.frame.type === 'done' || (event.frame.status && ['succeeded', 'failed', 'cancelled', 'interrupted'].includes(event.frame.status))) {
        setBusy(false)
        void getAPI().runs.ack(project.id, event.runId, event.frame.seq).catch(() => undefined)
        void loadLists()
        void loadSide()
      }
    })
    return unsubscribe
  }, [project, loadLists, loadSide])

  useEffect(() => {
    if (!atBottom.current || !scrollRef.current) return
    scrollRef.current.scrollTop = scrollRef.current.scrollHeight
  }, [detail, run, busy])

  useEffect(() => {
    const outcome = useAppStore.getState().consumeSmartSearchOutcome()
    if (outcome) {
      setCommandResult({ label: '文献雷达', summary: outcome, data: null })
      setError('')
    }
  }, [])

  const createChat = useCallback(async (): Promise<string | null> => {
    if (!project) return null
    const info = await getAPI().agent.create(project.id, { title: '新的研究任务' })
    setSessions((list) => [info, ...list])
    const next = await getAPI().agent.open(project.id, info.id)
    setDetail(next)
    setRun(null)
    setSelection({ kind: 'session', id: info.id })
    setMode('chat')
    return info.id
  }, [project])

  const runSlash = async (command: SlashCommand, args: string): Promise<void> => {
    if (!project) return
    setPaletteOpen(false)
    setDraft('')
    setCommandBusy(true)
    setError('')
    try {
      if (command.workflow === 'literature') {
        const result = await getAPI().research.invoke(project.id, 'literature.smartSearch', {
          query: args || draft.trim()
        })
        const data = result.data as SmartSearchResult
        setSmartResult(null)
        setSmartSelected(new Set())
        useAppStore.getState().setSmartSearch(data)
        toast.success(`${result.summary} 正在前往文献雷达…`)
        setPage('literature', { target: 'search' })
      } else if (command.workflow === 'cluster') {
        await runCluster(args)
      } else if (command.workflow === 'manuscript') {
        await runManuscript(args)
      } else {
        const result: ResearchInvokeResult = await getAPI().research.invoke(
          project.id,
          command.capability,
          slashArgs(command, args)
        )
        setCommandResult({ label: command.label, summary: result.summary, data: result.data })
        toast.success(result.summary)
      }
    } catch (err) {
      const message = readableError(err)
      setError(message)
      toast.error(message)
    } finally {
      setCommandBusy(false)
    }
  }

  const importSmart = async (): Promise<void> => {
    if (!project || !smartResult) return
    const chosen = smartResult.items.filter((item) => smartSelected.has(item.doi || `${item.title}|${item.year ?? ''}`))
    if (!chosen.length) {
      toast.info('先勾选要收入的文献。')
      return
    }
    const records: ImportRecord[] = chosen.map((item) => ({
      title: item.title,
      authors: item.authors,
      year: item.year,
      venue: item.venue,
      doi: item.doi,
      abstract: item.abstract,
      url: item.url,
      pdfUrl: null,
      source: item.source,
      openAccess: false,
      metadata: { smartQuery: smartResult.rawQuery, relevance: item.score, relevanceReason: item.reason }
    }))
    try {
      const result = await getAPI().papers.addRecords(project.id, records)
      setCommandResult({
        label: '文献雷达',
        summary: `已收入 ${result.added.length} 篇（重复 ${result.duplicates}）。本轮检索结束。`,
        data: null
      })
      setSmartResult(null)
      toast.success(`已收入 ${result.added.length} 篇文献。`)
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const send = useCallback(async (): Promise<void> => {
    const text = draft.trim()
    const parsed = parseSlash(text)
    if (parsed) {
      await runSlash(parsed.command, parsed.args)
      return
    }
    if (text.startsWith('/')) {
      setError('未知斜杠命令。输入 / 查看可用命令。')
      return
    }
    if (!project || !text || busy) return
    setDraft('')
    setError('')
    setBusy(true)
    try {
      if (mode === 'research') {
        const id = crypto.randomUUID()
        setRuns((list) => [{
          id,
          projectId: project.id,
          kind: 'deep-research',
          title: text.length > 42 ? `${text.slice(0, 42)}…` : text,
          status: 'queued',
          seq: 0,
          ackedSeq: 0,
          createdAt: new Date().toISOString(),
          updatedAt: new Date().toISOString()
        }, ...list])
        const summary = await getAPI().runs.start(project.id, { id, question: text })
        const state = snapshotToState(summary, 0)
        setRun({ summary, state })
        setDetail(null)
        setSelection({ kind: 'run', id })
        toast.success('深度研究已受理；离开页面也不会中断。')
      } else {
        let id = selection?.kind === 'session' ? selection.id : null
        if (!id) id = await createChat()
        if (!id) throw new Error('无法创建研究对话。')
        await getAPI().agent.prompt(project.id, id, text)
        setDetail((current) => current)
      }
    } catch (err) {
      setBusy(false)
      const message = readableError(err)
      setError(message)
      toast.error(message)
    }
  }, [busy, createChat, draft, mode, project, selection])

  const stop = useCallback(async (): Promise<void> => {
    if (!project || !selection) return
    try {
      if (selection.kind === 'session') await getAPI().agent.abort(project.id, selection.id)
      else await getAPI().runs.cancel(project.id, selection.id)
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setBusy(false)
    }
  }, [project, selection])

  const openCapabilities = async (): Promise<void> => {
    setCapabilitiesOpen(true)
    if (!project || capabilities.length) return
    try {
      setCapabilities(await getAPI().research.capabilities(project.id))
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const runCluster = async (questionOverride?: string): Promise<void> => {
    if (!project || clusterBusy) return
    const question = questionOverride?.trim() || draft.trim() || `围绕「${project.title}」给出下一步研究判断。`
    setClusterBusy(true)
    setClusterResult(null)
    try {
      const result = await getAPI().research.cluster(project.id, question)
      setClusterResult(result)
      toast.success(`四个研究角色已完成，${result.roles.length} 份意见。`)
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setClusterBusy(false)
    }
  }

  const runManuscript = async (focusOverride?: string): Promise<void> => {
    if (!project || manuscriptBusy) return
    setManuscriptBusy(true)
    setManuscriptResult(null)
    try {
      const result = await getAPI().research.manuscript(project.id, undefined, focusOverride?.trim() || draft.trim())
      setManuscriptResult(result)
      toast.success(`文稿已生成：${result.title}`)
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setManuscriptBusy(false)
    }
  }

  const visibleParts = run ? run.state.parts.filter((part) => part.text.trim().length > 0) : []

  if (!project) {
    return (
      <div className="page workbench-empty">
        <EmptyState title="先打开一个课题" description="研究工作台以课题为工作区；打开课题后，对话、深度运行与上下文都会留在这里。" />
      </div>
    )
  }

  return (
    <div className="workbench">
      <aside className="wb-left">
        <button type="button" className="wb-new" onClick={() => { setDetail(null); setRun(null); setSelection(null); setMode('chat'); setError('') }}>
          <Plus size={15} /> 新任务
        </button>
        <div className="wb-left__head">
          <span>任务流</span>
          <button type="button" className="wb-icon-btn" title="刷新" onClick={() => { void loadLists(); void loadSide() }}>
            <ArrowClockwise size={13} />
          </button>
        </div>
        <div className="wb-list">
          {loading ? <div className="wb-list__loading"><Spinner /> 正在读取任务…</div> : null}
          {!loading && sessions.length === 0 && runs.length === 0 ? (
            <p className="wb-list__empty">还没有研究任务。写下问题，SciArk 会在这里保留完整过程。</p>
          ) : null}
          {tasks.map((task) => task.kind === 'session' ? (
            <button
              key={`session-${task.session.id}`}
              type="button"
              className={cx('wb-item', selection?.kind === 'session' && selection.id === task.session.id && 'is-active')}
              onClick={() => { setBusy(task.session.status === 'running'); void openSession(task.session.id) }}
            >
              <span className={cx('wb-dot', `wb-dot--${statusTone(task.session.status)}`)} />
              <span className="wb-item__main">
                <span className="wb-item__title">{task.session.title}</span>
                <span className="wb-item__meta">
                  <Robot size={10} /> 对话 · {task.session.messageCount} 条 · {timeAgo(task.session.updatedAt)}
                </span>
              </span>
              {task.session.status === 'running' ? <CircleNotch size={12} className="spin" /> : null}
            </button>
          ) : (
            <button
              key={`run-${task.run.id}`}
              type="button"
              className={cx('wb-item', selection?.kind === 'run' && selection.id === task.run.id && 'is-active')}
              onClick={() => { setBusy(task.run.status === 'running' || task.run.status === 'queued'); void openRun(task.run.id) }}
            >
              <span className={cx('wb-dot', `wb-dot--${statusTone(task.run.status)}`)} />
              <span className="wb-item__main">
                <span className="wb-item__title">{task.run.title}</span>
                <span className="wb-item__meta">
                  <Lightning size={10} /> 深度研究 · {RUN_LABEL[task.run.status] ?? task.run.status} · {timeAgo(task.run.updatedAt)}
                </span>
              </span>
              {task.run.status === 'running' || task.run.status === 'queued' ? <CircleNotch size={12} className="spin" /> : null}
            </button>
          ))}
        </div>
        <div className="wb-left__foot">
          <span className="wb-dot wb-dot--ok" /> 本地工作区 · 任务与产物保存在当前课题
        </div>
      </aside>

      <section className="wb-center">
        <header className="wb-center__head">
          <div className="wb-center__title">
            <span className="wb-eyebrow">
              <span>RESEARCH WORKBENCH</span>
              <span className="wb-kind">{selection?.kind === 'run' ? '深度研究' : '研究对话'}</span>
            </span>
            <h1 title={activeTitle}>{activeTitle}</h1>
          </div>
          <div className="wb-center__status">
            <div className="wb-actions">
              <button type="button" className="wb-action" onClick={() => void openCapabilities()}>
                <Command size={13} /> 能力
              </button>
              <button type="button" className="wb-action" onClick={() => void runCluster()} disabled={clusterBusy}>
                {clusterBusy ? <CircleNotch size={13} className="spin" /> : <UsersThree size={13} />} 集群
              </button>
              <button type="button" className="wb-action" onClick={() => void runManuscript()} disabled={manuscriptBusy}>
                {manuscriptBusy ? <CircleNotch size={13} className="spin" /> : <FileText size={13} />} 一键成稿
              </button>
            </div>
            <span className={cx('wb-pill', `wb-pill--${statusTone(activeStatus)}`)}>
              {activeStatus === 'running' || activeStatus === 'queued' ? <CircleNotch size={11} className="spin" /> : <span className="wb-pill__dot" />}
              {RUN_LABEL[activeStatus] ?? AGENT_LABEL[activeStatus] ?? activeStatus}
            </span>
            <span className="wb-mono">{usage ? `${usage.totalTokens.toLocaleString()} tok / 30d` : '—'}</span>
          </div>
        </header>

        <div
          className="wb-stream"
          ref={scrollRef}
          onScroll={(event) => {
            const element = event.currentTarget
            atBottom.current = element.scrollHeight - element.scrollTop - element.clientHeight < 90
          }}
        >
          {!selection && !detail && !run ? (
            <div className="wb-start">
              <div className="wb-start__mark"><Sparkle size={26} /></div>
              <span className="wb-eyebrow">PERSISTENT RESEARCH WORKBENCH</span>
              <h2>把问题留在这里，<br />然后去做别的事。</h2>
              <p>
                对话与研究运行都持久保存在课题中。关掉页面不会中断执行；回来时从快照继续。
              </p>
              <div className="wb-starters">
                {SUGGESTIONS.map((text) => (
                  <button key={text} type="button" onClick={() => setDraft(text)}>
                    <ArrowUp size={13} /> {text}
                  </button>
                ))}
              </div>
            </div>
          ) : null}

          {clusterResult ? (
            <div className="wb-cluster">
              <div className="wb-cluster__head">
                <UsersThree size={15} />
                <span>多智能体集群</span>
                <span className="wb-eyebrow">{clusterResult.roles.length} ROLES · {clusterResult.model}</span>
              </div>
              <div className="wb-cluster__question">{clusterResult.question}</div>
              <div className="wb-run-answer"><Markdown>{clusterResult.synthesis}</Markdown></div>
              <details className="wb-cluster__roles">
                <summary>查看各角色意见</summary>
                {clusterResult.roles.map((role) => (
                  <div key={role.role} className="wb-cluster__role">
                    <h4>{role.label}</h4>
                    <Markdown>{role.content}</Markdown>
                  </div>
                ))}
              </details>
            </div>
          ) : null}

          {manuscriptResult ? (
            <div className="wb-manuscript">
              <div className="wb-manuscript__head">
                <FileText size={15} />
                <span>一键成稿完成</span>
                <span className="wb-eyebrow">{manuscriptResult.chars.toLocaleString()} 字</span>
              </div>
              <h3>{manuscriptResult.title}</h3>
              <p>{manuscriptResult.sections.map((section) => section.title).join(' · ')}</p>
              <button type="button" className="wb-action" onClick={() => setPage('writing')}>
                <FileText size={13} /> 打开写作舱
              </button>
            </div>
          ) : null}

          {selection?.kind === 'session' && detail ? (
            <div className="wb-messages">
              {detail.messages.map((message) => <AgentMessageBlock key={message.id} message={message} />)}
              {detail.messages.length === 0 ? (
                <div className="wb-start wb-start--compact">
                  <h2>这个对话已经就位。</h2>
                  <p>它拥有当前课题的只读资料访问权限，可以检索文献、读笔记、查看统计结果。</p>
                </div>
              ) : null}
            </div>
          ) : null}

          {selection?.kind === 'run' && run ? (
            <div className="wb-run">
              <div className="wb-run__head">
                <span className={cx('wb-pill', `wb-pill--${statusTone(run.state.status)}`)}>
                  {run.state.status === 'running' || run.state.status === 'queued' ? <CircleNotch size={11} className="spin" /> : <span className="wb-pill__dot" />}
                  {RUN_LABEL[run.state.status] ?? run.state.status}
                </span>
                <span className="wb-mono">seq {run.state.seq} · {run.summary.kind}</span>
              </div>
              {run.state.error ? <div className="wb-error"><Warning size={14} /> {run.state.error}</div> : null}
              {run.state.status === 'queued' ? <p className="wb-run__hint">已受理，正在建立运行环境与证据集…</p> : null}
              {visibleParts.map((part) => <RunPartBlock key={part.id} part={part} />)}
              {run.state.status === 'running' && visibleParts.length === 0 ? (
                <div className="wb-run__thinking"><CircleNotch size={14} className="spin" /> 正在检索文献库…</div>
              ) : null}
              {run.state.status === 'running' ? <span className="wb-cursor" /> : null}
            </div>
          ) : null}

          {smartResult ? (
            <div className="wb-smart">
              <div className="wb-smart__head">
                <MagnifyingGlass size={15} />
                <span>智能文献检索</span>
                <span className="wb-eyebrow">{smartResult.items.length} 条 · 已按相关度排序</span>
              </div>
              <div className="wb-smart__queries">
                {smartResult.queries.english ? <span>EN · {smartResult.queries.english}</span> : null}
                {smartResult.queries.chinese ? <span>中文 · {smartResult.queries.chinese}</span> : null}
              </div>
              {smartResult.warnings.length ? (
                <div className="wb-smart__warnings">
                  {smartResult.warnings.map((warning) => <span key={warning}>{warning}</span>)}
                </div>
              ) : null}
              <div className="wb-smart__list">
                {smartResult.items.map((item) => {
                  const key = item.doi || `${item.title}|${item.year ?? ''}`
                  return (
                    <label key={key} className="wb-smart__item">
                      <input
                        type="checkbox"
                        checked={smartSelected.has(key)}
                        onChange={(event) => {
                          setSmartSelected((current) => {
                            const next = new Set(current)
                            if (event.target.checked) next.add(key)
                            else next.delete(key)
                            return next
                          })
                        }}
                      />
                      <span className="wb-smart__body">
                        <b>{item.title}</b>
                        <span className="wb-smart__meta">
                          {item.authors.slice(0, 3).join(' / ')}{item.authors.length > 3 ? ' 等' : ''} · {item.year ?? '—'} · {item.venue || item.source}
                        </span>
                        <span className="wb-smart__reason">相关度 {Math.round(item.score * 100)}% · {item.reason}</span>
                      </span>
                    </label>
                  )
                })}
              </div>
              <div className="wb-smart__actions">
                <button type="button" className="wb-action" onClick={() => void importSmart()}>
                  <Check size={13} /> 收入已选（{smartSelected.size}）
                </button>
                <button type="button" className="wb-action" onClick={() => setPage('literature')}>
                  <FileText size={13} /> 去文献雷达
                </button>
                <button type="button" className="wb-action" onClick={() => setSmartResult(null)}>
                  结束本轮
                </button>
              </div>
            </div>
          ) : null}

          {commandResult ? (
            <div className="wb-command-result">
              <div className="wb-command-result__head">
                <Command size={15} />
                <span>{commandResult.label}</span>
                <span className="wb-eyebrow">本轮命令结果</span>
              </div>
              <p>{commandResult.summary}</p>
              {commandResult.data ? <pre>{JSON.stringify(commandResult.data, null, 2).slice(0, 6000)}</pre> : null}
              <button type="button" className="wb-action" onClick={() => setCommandResult(null)}>
                结束本轮
              </button>
            </div>
          ) : null}

          {error ? <div className="wb-error"><Warning size={14} /> {error}</div> : null}
        </div>

        <div className="wb-composer">
          <div className="wb-composer__top">
            <div className="wb-mode" role="tablist" aria-label="任务模式">
              <button type="button" role="tab" aria-selected={mode === 'chat'} className={cx(mode === 'chat' && 'is-active')} onClick={() => setMode('chat')}>
                <Robot size={13} /> 研究对话
              </button>
              <button type="button" role="tab" aria-selected={mode === 'research'} className={cx(mode === 'research' && 'is-active')} onClick={() => setMode('research')}>
                <Lightning size={13} /> 深度研究
              </button>
            </div>
            <span className="wb-composer__hint">
              {mode === 'research' ? '持久运行 · 断线可用快照恢复' : '输入 / 调用能力 · 可读文献 / 笔记 / 项目数据'}
            </span>
          </div>
          {paletteOpen && draft.startsWith('/') && !draft.includes(' ') ? (
            <div className="wb-slash">
              <div className="wb-slash__head"><Command size={13} /> 可用斜杠命令 · 输入关键词筛选</div>
              <div className="wb-slash__list">
                {slashMatches(draft).slice(0, 12).map((command) => (
                  <button
                    key={command.slash}
                    type="button"
                    className="wb-slash__item"
                    onClick={() => {
                      setDraft(`/${command.slash} `)
                      setPaletteOpen(false)
                    }}
                  >
                    <code>/{command.slash}</code>
                    <span>{command.label}</span>
                    <em>{command.description}</em>
                  </button>
                ))}
              </div>
            </div>
          ) : null}
          <div className="wb-composer__box">
            <textarea
              value={draft}
              onChange={(event) => {
                const value = event.target.value
                setDraft(value)
                setPaletteOpen(value.trimStart().startsWith('/') && !value.includes(' '))
              }}
              placeholder={mode === 'research' ? '提出一个需要多篇文献交叉论证的问题… 或输入 / 使用命令' : '描述你要推进的研究动作… 或输入 / 使用命令'}
              rows={3}
              onKeyDown={(event) => {
                if (event.key === 'Escape') {
                  setPaletteOpen(false)
                  return
                }
                if (event.key === 'Enter' && !event.shiftKey) {
                  event.preventDefault()
                  void send()
                }
              }}
            />
            <div className="wb-composer__actions">
              <span className="wb-composer__foot">Enter 发送 · Shift+Enter 换行</span>
              {busy || activeStatus === 'running' || activeStatus === 'queued' ? (
                <button type="button" className="wb-send wb-send--stop" onClick={() => void stop()}>
                  <Square size={13} /> 停止
                </button>
              ) : (
                <button type="button" className="wb-send" disabled={!draft.trim()} onClick={() => void send()}>
                  <PaperPlaneRight size={14} /> 发送
                </button>
              )}
            </div>
          </div>
        </div>
      </section>

      <aside className="wb-right">
        <section className="wb-card">
          <div className="wb-card__head">
            <span><Brain size={13} /> 当前上下文</span>
            <span className="wb-mono">{contextPct}%</span>
          </div>
          <div className="wb-context-bar" title={`${usedContext.toLocaleString()} / ${windowSize.toLocaleString()} tokens`}>
            {(['system', 'tools', 'user', 'injected', 'assistant', 'toolResults'] as const).map((key) => (
              <span
                key={key}
                className={`wb-seg wb-seg--${key}`}
                style={{ width: `${Math.max(0, (latestBreakdown[key] / windowSize) * 100)}%` }}
              />
            ))}
          </div>
          <div className="wb-legend">
            <span><i className="wb-seg--system" />系统 {Math.round(latestBreakdown.system / 1000)}k</span>
            <span><i className="wb-seg--tools" />工具 {Math.round(latestBreakdown.tools / 1000)}k</span>
            <span><i className="wb-seg--user" />消息 {Math.round(latestBreakdown.user / 1000)}k</span>
            <span><i className="wb-seg--assistant" />回答 {Math.round(latestBreakdown.assistant / 1000)}k</span>
          </div>
          <div className="wb-kpis">
            <div><span>近 30 天</span><strong>{usage ? usage.totalTokens.toLocaleString() : '—'}</strong><small>tokens</small></div>
            <div><span>缓存命中</span><strong>{usage ? `${Math.round(usage.cacheHitRate * 100)}%` : '—'}</strong><small>prompt</small></div>
            <div><span>估算成本</span><strong>{usage ? `$${usage.costUsd.toFixed(3)}` : '—'}</strong><small>USD</small></div>
          </div>
        </section>

        <section className="wb-card">
          <div className="wb-card__head"><span><TerminalWindow size={13} /> 运行环境</span><span className="wb-mono">LOCAL</span></div>
          <div className="wb-env">
            <div><span>AI 引擎</span><b className={cx(usage ? 'is-ok' : 'is-muted')}>{usage ? '已连接' : '未调用'}</b></div>
            <div><span>研究代理</span><b className="is-ok">Pi · 持久会话</b></div>
            <div><span>Python</span><b className={cx(runtimes.find((item) => item.kind === 'python')?.available ? 'is-ok' : 'is-muted')}>{runtimes.find((item) => item.kind === 'python')?.version || '未检测'}</b></div>
            <div><span>R</span><b className={cx(runtimes.find((item) => item.kind === 'r')?.available ? 'is-ok' : 'is-muted')}>{runtimes.find((item) => item.kind === 'r')?.version || '未检测'}</b></div>
          </div>
        </section>

        <section className="wb-card">
          <div className="wb-card__head"><span><Database size={13} /> 课题资料</span><button type="button" className="wb-icon-btn" title="刷新" onClick={() => void loadSide()}><ArrowClockwise size={12} /></button></div>
          <div className="wb-stats">
            <div><FileText size={13} /><strong>{dashboard?.papers ?? 0}</strong><span>文献</span></div>
            <div><FileText size={13} /><strong>{dashboard?.notes ?? 0}</strong><span>笔记</span></div>
            <div><Flask size={13} /><strong>{dashboard?.experiments ?? 0}</strong><span>方案</span></div>
            <div><CheckCircle size={13} /><strong>{dashboard?.artifacts ?? 0}</strong><span>产物</span></div>
          </div>
          <div className="wb-recent">
            {(dashboard?.recentActivity ?? []).slice(0, 4).map((activity) => (
              <div key={activity.id} className="wb-recent__row">
                <Clock size={10} />
                <span>{activity.title}</span>
                <time>{timeAgo(activity.createdAt)}</time>
              </div>
            ))}
            {!dashboard?.recentActivity?.length ? <p className="wb-muted">课题活动会出现在这里。</p> : null}
          </div>
        </section>

        <section className="wb-card wb-card--quiet">
          <div className="wb-card__head"><span><MagnifyingGlass size={13} /> 失败与恢复</span></div>
          <p className="wb-muted">
            运行失败会保留已产生的内容；重开任务即可从快照继续。停止只结束当前轮，不删除工作区。
          </p>
        </section>
      </aside>

      {capabilitiesOpen ? createPortal((
        <div className="wb-capabilities" role="dialog" aria-modal="true" aria-label="科研能力 API">
          <div className="wb-capabilities__sheet">
            <header>
              <div>
                <span className="wb-eyebrow">RESEARCH CAPABILITY API</span>
                <h2>Pi 可调用的科研能力</h2>
              </div>
              <button type="button" className="wb-action" onClick={() => setCapabilitiesOpen(false)}>关闭</button>
            </header>
            <p className="wb-muted">
              直接用自然语言吩咐 Pi，例如“用 RAG 查一下首效证据，再启动深度研究”。Pi 会先列出能力，再通过 <code>sciark_call</code> 调用。
            </p>
            <div className="wb-capabilities__list">
              {capabilities.map((item) => (
                <div key={item.id} className="wb-capability">
                  <div className="wb-capability__top">
                    <span className="wb-capability__id">{item.id}</span>
                    {item.dangerous ? <span className="wb-capability__warn">需确认</span> : null}
                    <span className="wb-eyebrow">{RESEARCH_CATEGORY_LABEL[item.category]}</span>
                  </div>
                  <strong>{item.label}</strong>
                  <p>{item.description}</p>
                  {item.argumentsHint ? <code>{item.argumentsHint}</code> : null}
                </div>
              ))}
              {!capabilities.length ? <p className="wb-muted">正在读取能力注册表…</p> : null}
            </div>
          </div>
        </div>
      ), document.body) : null}
    </div>
  )
}




