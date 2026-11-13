import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  ArrowUp,
  Brain,
  Check,
  CircleNotch,
  Compass,
  MagnifyingGlass,
  NotePencil,
  Plus,
  Sparkle,
  Stop,
  Trash,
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
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { PageHead } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { Markdown } from '@/components/ui/Markdown'
import { EmptyState, Spinner } from '@/components/ui/Field'
import { cx, timeAgo } from '@/lib/format'
import './agent-page.css'

const SUGGESTIONS = [
  { icon: <MagnifyingGlass size={14} />, text: '梳理这个课题的文献脉络，指出三个尚未被回答的问题。' },
  { icon: <Compass size={14} />, text: '根据已收录文献，帮我设计一个可执行的验证方案，并说明样本量依据。' },
  { icon: <NotePencil size={14} />, text: '读一遍我的笔记和文稿，列出论证中最薄弱的三个环节。' }
]

function statusLabel(status: AgentSessionInfo['status']): string {
  if (status === 'running') return '思考中'
  if (status === 'error') return '出错'
  return '待命'
}

function ToolRow({ call }: { call: AgentToolCall }): React.JSX.Element {
  const [open, setOpen] = useState(false)
  const hasDetail = Boolean(call.output || call.error)
  return (
    <div className={cx('agent-tool', `agent-tool--${call.status}`)}>
      <button type="button" className="agent-tool__head" onClick={() => hasDetail && setOpen((value) => !value)}>
        {call.status === 'running' ? <CircleNotch size={12} className="spin" /> : <Wrench size={12} />}
        <span className="agent-tool__name">{call.label || call.name}</span>
        <span className="agent-tool__status">
          {call.status === 'running' ? '执行中' : call.status === 'error' ? '失败' : '完成'}
        </span>
        {hasDetail ? <span className="agent-tool__caret">{open ? '收起' : '输出'}</span> : null}
      </button>
      {open && hasDetail ? (
        <pre className="agent-tool__output">{call.error || call.output}</pre>
      ) : null}
    </div>
  )
}

function MessageBubble({ message }: { message: AgentMessage }): React.JSX.Element {
  if (message.role === 'user') {
    return (
      <div className="agent-msg agent-msg--user">
        <div className="agent-msg__body">{message.content}</div>
      </div>
    )
  }
  return (
    <div className="agent-msg agent-msg--assistant">
      <div className="agent-msg__avatar" aria-hidden>
        <Sparkle size={13} />
      </div>
      <div className="agent-msg__body">
        {message.reasoning ? (
          <details className="agent-reasoning">
            <summary>推理摘录</summary>
            <p>{message.reasoning}</p>
          </details>
        ) : null}
        {message.content ? (
          <Markdown>{message.content}</Markdown>
        ) : message.pending ? (
          <div className="agent-typing" aria-label="正在生成">
            <span />
            <span />
            <span />
          </div>
        ) : null}
        {message.toolCalls?.length ? (
          <div className="agent-tools">
            {message.toolCalls.map((call) => (
              <ToolRow key={call.id} call={call} />
            ))}
          </div>
        ) : null}
        {message.pending && message.content ? <span className="agent-cursor" /> : null}
      </div>
    </div>
  )
}

export function AgentPage(): React.JSX.Element {
  const project = useActiveProject()
  const settings = useAppStore((state) => state.settings)
  const setPage = useAppStore((state) => state.setPage)
  const [sessions, setSessions] = useState<AgentSessionInfo[]>([])
  const [activeId, setActiveId] = useState<string | null>(null)
  const [detail, setDetail] = useState<AgentSessionDetail | null>(null)
  const [draft, setDraft] = useState('')
  const [loading, setLoading] = useState(true)
  const [creating, setCreating] = useState(false)
  const [sending, setSending] = useState(false)
  const [error, setError] = useState('')
  const [deleteArmed, setDeleteArmed] = useState<string | null>(null)
  const scrollRef = useRef<HTMLDivElement | null>(null)
  const stayAtBottom = useRef(true)

  const hasKey = Boolean(settings?.ai.hasApiKey)
  const activeSession = useMemo(() => sessions.find((item) => item.id === activeId) ?? null, [sessions, activeId])

  const loadSessions = useCallback(async (): Promise<AgentSessionInfo[]> => {
    if (!project) return []
    const list = await getAPI().agent.list(project.id)
    setSessions(list)
    return list
  }, [project])

  const openSession = useCallback(async (sessionId: string): Promise<void> => {
    if (!project) return
    try {
      const next = await getAPI().agent.open(project.id, sessionId)
      setDetail(next)
      setActiveId(sessionId)
    } catch (err) {
      setError(readableError(err))
    }
  }, [project])

  useEffect(() => {
    let mounted = true
    setLoading(true)
    setError('')
    setDetail(null)
    setActiveId(null)
    loadSessions()
      .then((list) => {
        if (!mounted) return
        if (list.length) void openSession(list[0].id)
      })
      .catch((err) => mounted && setError(readableError(err)))
      .finally(() => mounted && setLoading(false))
    return () => {
      mounted = false
    }
  }, [loadSessions, openSession])

  useEffect(() => {
    const unsubscribe = getAPI().agent.onEvent((event: AgentEvent) => {
      if (!activeId || event.sessionId !== activeId) {
        if (event.type === 'status' || event.type === 'message') void loadSessions()
        return
      }
      if (event.type === 'status') {
        setSessions((list) =>
          list.map((item) => (item.id === event.sessionId ? { ...item, status: event.status } : item))
        )
        if (event.status === 'idle') setSending(false)
        if (event.status === 'error' && event.message) setError(event.message)
      }
      if (event.type === 'message') {
        setDetail((current) => {
          if (!current) return current
          const exists = current.messages.some((message) => message.id === event.message.id)
          const messages = exists
            ? current.messages.map((message) => (message.id === event.message.id ? event.message : message))
            : [...current.messages, event.message]
          return { ...current, messages }
        })
        void loadSessions()
      }
      if (event.type === 'delta') {
        setDetail((current) => {
          if (!current) return current
          return {
            ...current,
            messages: current.messages.map((message) =>
              message.id === event.messageId
                ? { ...message, pending: true, content: message.content + event.delta }
                : message
            )
          }
        })
      }
      if (event.type === 'reasoning') {
        setDetail((current) => {
          if (!current) return current
          return {
            ...current,
            messages: current.messages.map((message) =>
              message.id === event.messageId
                ? { ...message, reasoning: (message.reasoning ?? '') + event.delta }
                : message
            )
          }
        })
      }
      if (event.type === 'tool') {
        setDetail((current) => {
          if (!current) return current
          return {
            ...current,
            messages: current.messages.map((message) => {
              const calls = message.toolCalls ?? []
              const found = calls.some((call) => call.id === event.toolCall.id)
              return {
                ...message,
                toolCalls: found
                  ? calls.map((call) => (call.id === event.toolCall.id ? event.toolCall : call))
                  : [...calls, event.toolCall]
              }
            })
          }
        })
      }
      if (event.type === 'usage') {
        setSessions((list) =>
          list.map((item) => (item.id === event.sessionId ? { ...item, usage: event.usage } : item))
        )
      }
      if (event.type === 'error') {
        setError(event.message)
        setSending(false)
      }
    })
    return unsubscribe
  }, [activeId, loadSessions])

  useEffect(() => {
    const element = scrollRef.current
    if (!element || !stayAtBottom.current) return
    element.scrollTop = element.scrollHeight
  }, [detail?.messages])

  useEffect(() => {
    const element = scrollRef.current
    if (!element) return
    const onScroll = (): void => {
      stayAtBottom.current = element.scrollHeight - element.scrollTop - element.clientHeight < 120
    }
    element.addEventListener('scroll', onScroll, { passive: true })
    return () => element.removeEventListener('scroll', onScroll)
  }, [detail])

  const createSession = async (title?: string): Promise<AgentSessionInfo | null> => {
    if (!project) return null
    setCreating(true)
    try {
      const created = await getAPI().agent.create(project.id, { title })
      await loadSessions()
      await openSession(created.id)
      return created
    } catch (err) {
      setError(readableError(err))
      return null
    } finally {
      setCreating(false)
    }
  }

  const send = async (text?: string): Promise<void> => {
    const value = (text ?? draft).trim()
    if (!project || !value || sending) return
    if (!hasKey) {
      setPage('settings')
      toast.info('请先在设置中连接模型，再使用研究代理。')
      return
    }
    stayAtBottom.current = true
    setSending(true)
    setError('')
    setDraft('')
    try {
      let sessionId = activeId
      if (!sessionId) {
        const created = await createSession(value.slice(0, 28))
        if (!created) return
        sessionId = created.id
      }
      await getAPI().agent.prompt(project.id, sessionId, value)
    } catch (err) {
      setError(readableError(err))
      setSending(false)
    }
  }

  const stop = async (): Promise<void> => {
    if (!project || !activeId) return
    try {
      await getAPI().agent.abort(project.id, activeId)
    } catch (err) {
      setError(readableError(err))
    }
  }

  const removeSession = async (sessionId: string): Promise<void> => {
    if (!project) return
    try {
      await getAPI().agent.dispose(project.id, sessionId)
      setDeleteArmed(null)
      const list = await loadSessions()
      if (activeId === sessionId) {
        setDetail(null)
        setActiveId(list[0]?.id ?? null)
        if (list[0]) await openSession(list[0].id)
      }
    } catch (err) {
      setError(readableError(err))
    }
  }

  if (!project) {
    return (
      <div className="agent-page">
        <PageHead index="09" kicker="研究代理 / RESEARCH AGENT" title="先打开一个课题。" lede="研究代理只读取当前课题的文献、笔记与文稿。" />
        <EmptyState title="还没有打开的课题" description="回到研究航图创建或打开课题，再让代理接手。" />
      </div>
    )
  }

  const usage = activeSession?.usage

  return (
    <div className="agent-page">
      <PageHead
        index="09"
        kicker="研究代理 / RESEARCH AGENT"
        title="让代理先读，再回答。"
        lede="Pi 代理在本地项目里检索文献、笔记与数据；每个结论都给出处，改动由你确认。"
        actions={
          <div className="agent-head-actions">
            <span className={cx('agent-model', !hasKey && 'agent-model--off')}>
              <span className="agent-model__dot" />
              {hasKey ? settings?.ai.model : '未连接模型'}
            </span>
            <Button variant="ghost" onClick={() => void createSession()} disabled={creating}>
              {creating ? <CircleNotch size={14} className="spin" /> : <Plus size={14} />}
              新会话
            </Button>
          </div>
        }
      />

      {!hasKey ? (
        <div className="agent-notice">
          <Warning size={15} />
          <span>研究代理需要模型连接。Key 只保存在本机，代理不会把课题数据发到别处。</span>
          <Button variant="ghost" onClick={() => setPage('settings')}>去连接</Button>
        </div>
      ) : null}

      {error ? (
        <div className="agent-error" role="alert">
          <Warning size={14} /> {error}
          <button type="button" onClick={() => setError('')}>关闭</button>
        </div>
      ) : null}

      <div className="agent-shell">
        <aside className="agent-rail">
          <div className="agent-rail__head">
            <span>会话 / SESSIONS</span>
            <span className="agent-rail__count">{sessions.length}</span>
          </div>
          <div className="agent-rail__list">
            {loading ? (
              <div className="agent-rail__loading"><Spinner size={14} /> 读取会话…</div>
            ) : sessions.length === 0 ? (
              <p className="agent-rail__empty">还没有会话。发第一句话，代理会带着课题上下文开始工作。</p>
            ) : (
              sessions.map((session) => (
                <div key={session.id} className={cx('agent-session', session.id === activeId && 'is-active')}>
                  <button type="button" className="agent-session__main" onClick={() => void openSession(session.id)}>
                    <span className={cx('agent-session__dot', `is-${session.status}`)} />
                    <span className="agent-session__text">
                      <strong>{session.title}</strong>
                      <small>
                        {statusLabel(session.status)} · {session.messageCount} 条 · {timeAgo(session.updatedAt)}
                      </small>
                    </span>
                  </button>
                  <button
                    type="button"
                    className={cx('agent-session__delete', deleteArmed === session.id && 'is-armed')}
                    title={deleteArmed === session.id ? '再次点击确认删除' : '删除会话'}
                    onClick={() => (deleteArmed === session.id ? void removeSession(session.id) : setDeleteArmed(session.id))}
                  >
                    {deleteArmed === session.id ? <Check size={12} /> : <Trash size={12} />}
                  </button>
                </div>
              ))
            )}
          </div>
          {usage ? (
            <div className="agent-rail__usage">
              <span>本会话用量</span>
              <strong>{(usage.totalTokens / 1000).toFixed(1)}k tokens</strong>
              <small>≈ ${usage.costUsd.toFixed(4)}</small>
            </div>
          ) : null}
        </aside>

        <section className="agent-chat">
          <div className="agent-chat__head">
            <div>
              <span className="agent-chat__eyebrow">当前课题</span>
              <strong>{activeSession?.title ?? project.title}</strong>
            </div>
            <div className="agent-chat__meta">
              <span>只读检索</span>
              <span>·</span>
              <span>引用可核对</span>
            </div>
          </div>

          <div className="agent-scroll" ref={scrollRef}>
            {!detail || detail.messages.length === 0 ? (
              <div className="agent-empty">
                <div className="agent-empty__mark"><Brain size={22} /></div>
                <h2>先给它一个具体任务。</h2>
                <p>
                  代理会读取本课题的 {project.title} 文献与笔记，用只读工具检索，再给出带 [P] 编号的回答。
                </p>
                <div className="agent-suggestions">
                  {SUGGESTIONS.map((item) => (
                    <button key={item.text} type="button" onClick={() => void send(item.text)}>
                      {item.icon}
                      <span>{item.text}</span>
                    </button>
                  ))}
                </div>
                <p className="agent-empty__hint">代理不会修改文献库；写回文稿前会先征求你的确认。</p>
              </div>
            ) : (
              detail.messages.map((message) => <MessageBubble key={message.id} message={message} />)
            )}
          </div>

          <div className="agent-composer">
            <textarea
              value={draft}
              placeholder="让代理检索、比较、解释，或起草一段带引用的文字…"
              onChange={(event) => setDraft(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Enter' && !event.shiftKey) {
                  event.preventDefault()
                  void send()
                }
              }}
              rows={3}
              disabled={sending}
            />
            <div className="agent-composer__foot">
              <span>Enter 发送 · Shift+Enter 换行 · 结果需核对</span>
              {sending ? (
                <Button variant="ghost" onClick={() => void stop()}>
                  <Stop size={13} /> 停止
                </Button>
              ) : (
                <Button onClick={() => void send()} disabled={!draft.trim()}>
                  <ArrowUp size={14} /> 发送
                </Button>
              )}
            </div>
          </div>
        </section>
      </div>
    </div>
  )
}
