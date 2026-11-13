import { useEffect, useMemo, useRef, useState } from 'react'
import ReactMarkdown from 'react-markdown'
import remarkGfm from 'remark-gfm'
import {
  ArrowRight,
  Books,
  CircleNotch,
  ClockCounterClockwise,
  MagnifyingGlass,
  Quotes,
  Sparkle,
  Stop
} from '@phosphor-icons/react'
import type { Project } from '@shared/types'
import type { RagAskResult, RagSearchResult } from '@shared/ragApi'
import type { RagHit } from '@shared/rag'
import type { RunSummary } from '@shared/runs'
import {
  applyRunFrame,
  createRunState,
  isTerminal,
  type RunState
} from '@shared/runProtocol'
import { getAPI, readableError } from '@/lib/api'
import { PageHead } from '@/components/layout/Sidebar'
import '@/styles/rag.css'

interface RagViewProps {
  project: Project
  paperCount: number
}

const RUN_STATUS_LABEL: Record<string, string> = {
  queued: '排队中',
  running: '运行中',
  succeeded: '已完成',
  failed: '失败',
  cancelled: '已取消',
  interrupted: '已中断'
}

const SUGGESTIONS = [
  '这批文献在研究方法上有什么共同点和分歧？',
  '哪些文献支持钠离子电池硬碳阳极的高首效？',
  '总结纳入标准与样本量信息，并指出证据缺口。'
]

export function RagView({ project, paperCount }: RagViewProps): React.JSX.Element {
  const api = getAPI()
  const [stats, setStats] = useState<RagSearchResult['stats'] | null>(null)
  const [question, setQuestion] = useState('')
  const [result, setResult] = useState<RagAskResult | null>(null)
  const [search, setSearch] = useState<RagSearchResult | null>(null)
  const [mode, setMode] = useState<'answer' | 'search' | 'deep'>('answer')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [recent, setRecent] = useState<string[]>([])
  const [runs, setRuns] = useState<RunSummary[]>([])
  const [runState, setRunState] = useState<RunState | null>(null)
  const [runBusy, setRunBusy] = useState(false)
  const runIdRef = useRef<string | null>(null)

  useEffect(() => {
    let cancelled = false
    setResult(null)
    setSearch(null)
    setError('')
    api.rag
      .stats(project.id)
      .then((next) => {
        if (!cancelled) setStats(next)
      })
      .catch(() => {
        if (!cancelled) setStats(null)
      })
    api.runs
      .list(project.id)
      .then((next) => {
        if (!cancelled) setRuns(next)
      })
      .catch(() => {
        if (!cancelled) setRuns([])
      })
    return () => {
      cancelled = true
    }
  }, [api, project.id, paperCount])

  useEffect(() => {
    const off = api.runs.onEvent((event) => {
      if (!runIdRef.current || event.runId !== runIdRef.current) return
      if (event.type === 'snapshot') {
        const snapshot = event.snapshot
        setRunState((state) => ({
          ...createRunState(snapshot.runId),
          status: snapshot.status,
          seq: snapshot.seq,
          parts: snapshot.parts,
          usage: snapshot.usage,
          error: snapshot.error,
          lastEventAt: state?.lastEventAt ?? 0
        }))
        if (isTerminal(snapshot.status)) setRunBusy(false)
        return
      }
      setRunState((state) => (state ? applyRunFrame(state, event.frame) : createRunState(event.runId)))
      if (event.frame.type === 'done' || event.frame.type === 'error') {
        setRunBusy(false)
        void api.runs.list(project.id).then(setRuns).catch(() => undefined)
        void api.runs.ack(project.id, event.runId, event.frame.seq).catch(() => undefined)
      }
    })
    return off
  }, [api, project.id])

  const coverage = useMemo(() => {
    if (!stats) return null
    return `${stats.papers} 篇 · ${stats.passages} 段 · ${Math.round(stats.chars / 1000)}k 字`
  }, [stats])

  const fallback = '还可以换一个更具体的问法，例如点名方法、样本、指标或某篇文献。'

  const run = async (kind: 'answer' | 'search' | 'deep', value = question): Promise<void> => {
    const trimmed = value.trim()
    if (!trimmed || busy || runBusy) return
    setError('')
    setMode(kind)
    setRecent((items) => [trimmed, ...items.filter((item) => item !== trimmed)].slice(0, 5))
    if (kind === 'deep') {
      const id = crypto.randomUUID()
      runIdRef.current = id
      setRunState(createRunState(id))
      setRunBusy(true)
      try {
        const started = await api.runs.start(project.id, { id, question: trimmed })
        setRuns((items) => [started, ...items.filter((item) => item.id !== started.id)])
      } catch (cause) {
        setRunBusy(false)
        setError(readableError(cause))
      }
      return
    }
    setBusy(true)
    try {
      if (kind === 'answer') {
        const next = await api.rag.ask(project.id, trimmed)
        setResult(next)
        setStats(next.stats)
        setSearch(null)
      } else {
        const next = await api.rag.search(project.id, trimmed, 10)
        setSearch(next)
        setStats(next.stats)
        setResult(null)
      }
    } catch (cause) {
      setError(readableError(cause))
    } finally {
      setBusy(false)
    }
  }

  const openRun = async (runId: string): Promise<void> => {
    if (runBusy) return
    try {
      const detail = await api.runs.get(project.id, runId)
      if (!detail) return
      runIdRef.current = runId
      setRunState({
        ...createRunState(runId),
        status: detail.run.status,
        seq: detail.run.seq,
        parts: detail.snapshot.parts,
        usage: detail.snapshot.usage,
        error: detail.snapshot.error
      })
    } catch (cause) {
      setError(readableError(cause))
    }
  }

  const cancelRun = async (): Promise<void> => {
    if (!runIdRef.current) return
    try {
      await api.runs.cancel(project.id, runIdRef.current)
    } catch (cause) {
      setError(readableError(cause))
    }
  }

  return (
    <div className="rag-view">
      <PageHead
        index="02"
        kicker="LITERATURE RAG / 文献问答"
        title="让证据先开口。"
        lede="在本地文献库中检索段落，再由模型基于命中材料回答；每个结论都带 [R] 引用，方便回到原文核对。"
      />

      <div className="rag-status">
        <div className="rag-status__icon">
          <Books size={18} />
        </div>
        <div>
          <strong>{coverage ?? '索引尚未建立'}</strong>
          <span>
            {stats
              ? `索引时间 ${new Date(stats.builtAt).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })} · 增删文献后自动重建`
              : '导入文献后会自动建立本地 BM25 + 标题加权索引。'}
          </span>
        </div>
      </div>

      <div className="rag-composer">
        <div className="rag-composer__label">
          <Sparkle size={15} weight="fill" />
          向文献库提问
        </div>
        <textarea
          className="rag-composer__input"
          value={question}
          placeholder="例如：硬碳阳极的首效提升主要来自哪些结构调控？请给出证据与分歧。"
          rows={4}
          onChange={(event) => setQuestion(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
              event.preventDefault()
              void run('answer')
            }
          }}
        />
        <div className="rag-composer__actions">
          <div className="rag-modes" role="group" aria-label="回答方式">
            <button
              type="button"
              className={`rag-mode ${mode === 'answer' ? 'is-active' : ''}`}
              onClick={() => setMode('answer')}
            >
              综合回答
            </button>
            <button
              type="button"
              className={`rag-mode ${mode === 'search' ? 'is-active' : ''}`}
              onClick={() => setMode('search')}
            >
              只检索片段
            </button>
            <button
              type="button"
              className={`rag-mode ${mode === 'deep' ? 'is-active' : ''}`}
              onClick={() => setMode('deep')}
            >
              深度研究 · 持久
            </button>
          </div>
          <span className="rag-composer__hint">Ctrl/⌘ + Enter 发送</span>
          <button
            type="button"
            className="btn btn--primary rag-send"
            disabled={busy || runBusy || !question.trim()}
            onClick={() => void run(mode)}
          >
            {busy || runBusy ? <CircleNotch className="spin" size={16} /> : <ArrowRight size={16} />}
            {runBusy
              ? '研究运行中…'
              : busy
                ? mode === 'answer'
                  ? '正在读文献…'
                  : '正在检索…'
                : mode === 'answer'
                  ? '基于文献回答'
                  : mode === 'search'
                    ? '检索片段'
                    : '开始持久研究'}
          </button>
        </div>
      </div>

      {!paperCount ? (
        <div className="rag-empty">
          <Books size={18} />
          文献库还是空的。先到「检索题录」抓取或导入文献，再回来做证据问答。
        </div>
      ) : null}

      {recent.length && !result && !search ? (
        <div className="rag-recent">
          <span>最近问过</span>
          {recent.map((item) => (
            <button
              key={item}
              type="button"
              className="rag-recent__chip"
              onClick={() => {
                setQuestion(item)
                void run('answer', item)
              }}
            >
              {item.length > 28 ? `${item.slice(0, 28)}…` : item}
            </button>
          ))}
        </div>
      ) : null}

      {error ? (
        <div className="rag-error" role="alert">
          <strong>这次没有问成</strong>
          <p>{error}</p>
          <span>{fallback}</span>
        </div>
      ) : null}

      {runState ? (
        <section className="rag-run" aria-live="polite">
          <div className="rag-run__head">
            <div>
              <span className="rag-run__kicker">DEEP RESEARCH / 持久研究运行</span>
              <strong>{runState.status === 'running' ? '研究代理正在读你的文献库。' : '这次研究运行已结束。'}</strong>
            </div>
            <div className="rag-run__actions">
              <span className={`rag-run__status is-${runState.status}`}>
                {RUN_STATUS_LABEL[runState.status] ?? runState.status}
              </span>
              {!isTerminal(runState.status) ? (
                <button type="button" className="rag-run__stop" onClick={() => void cancelRun()}>
                  <Stop size={13} weight="fill" /> 停止
                </button>
              ) : null}
            </div>
          </div>

          <div className="rag-run__parts">
            {runState.parts
              .filter((part) => part.id !== 'answer' && part.kind !== 'reasoning')
              .map((part) => (
                <div className="rag-run__meta" key={part.id}>
                  <span>{part.id === 'plan' ? '受理' : part.id === 'evidence' ? '证据' : '进度'}</span>
                  <p>{part.text}</p>
                </div>
              ))}
            {runState.parts
              .filter((part) => part.kind === 'reasoning')
              .map((part) => (
                <details className="rag-run__reasoning" key={part.id}>
                  <summary>推理过程 · {part.text.length} 字</summary>
                  <pre>{part.text}</pre>
                </details>
              ))}
            {runState.parts
              .filter((part) => part.id === 'answer')
              .map((part) => (
                <div className="rag-answer prose" key={part.id}>
                  <ReactMarkdown remarkPlugins={[remarkGfm]}>{part.text || '正在组织答复…'}</ReactMarkdown>
                </div>
              ))}
            {runState.error ? <div className="rag-run__error">{runState.error}</div> : null}
          </div>

          <div className="rag-run__foot">
            <span>
              运行 {runState.runId.slice(0, 8)} · 最新 seq {runState.seq}
              {runState.usage ? ` · ${runState.usage.totalTokens ?? 0} tokens` : ''}
            </span>
            <span>关闭页面不会中断；重新打开后可从这里接着看。</span>
          </div>
        </section>
      ) : null}

      {runs.length > 0 ? (
        <div className="rag-runs">
          <div className="rag-runs__title">
            <ClockCounterClockwise size={14} /> 最近的研究运行
          </div>
          <div className="rag-runs__list">
            {runs.slice(0, 6).map((item) => (
              <button
                type="button"
                className="rag-runs__item"
                key={item.id}
                onClick={() => void openRun(item.id)}
              >
                <span className={`rag-runs__dot is-${item.status}`} />
                <span className="rag-runs__name">{item.title}</span>
                <span className="rag-runs__status">{RUN_STATUS_LABEL[item.status] ?? item.status}</span>
              </button>
            ))}
          </div>
        </div>
      ) : null}

      {result ? (
        <div className="rag-result">
          <div className="rag-result__head">
            <span className="rag-result__badge">综合回答</span>
            {result.model ? <span className="rag-result__model">{result.model}</span> : null}
            <span className="rag-result__meta">{result.citations.length} 条引用</span>
          </div>
          <div className="rag-answer prose">
            <ReactMarkdown remarkPlugins={[remarkGfm]}>{result.answer}</ReactMarkdown>
          </div>

          <div className="rag-citations">
            <div className="rag-citations__title">
              <Quotes size={15} weight="fill" />
              证据出处
            </div>
            {result.citations.map((citation) => {
              const hit = result.hits[Math.max(0, Number(citation.ref.replace(/[^0-9]/g, '')) - 1)]
              return (
                <article className="rag-citation" key={`${citation.ref}-${citation.paperId}`}>
                  <div className="rag-citation__ref">[{citation.ref}]</div>
                  <div className="rag-citation__body">
                    <div className="rag-citation__paper">{citation.paperTitle}</div>
                    <p>{citation.excerpt}</p>
                    {hit ? (
                      <div className="rag-citation__terms">
                        {hit.matchedTerms.slice(0, 6).map((term) => (
                          <span key={term}>{term}</span>
                        ))}
                        <em>score {hit.score.toFixed(2)}</em>
                      </div>
                    ) : null}
                  </div>
                </article>
              )
            })}
          </div>
        </div>
      ) : null}

      {search ? (
        <div className="rag-result">
          <div className="rag-result__head">
            <span className="rag-result__badge">检索片段</span>
            <span className="rag-result__meta">{search.hits.length} 段命中 · 未调用模型</span>
          </div>
          {search.hits.length === 0 ? (
            <div className="rag-empty">
              <MagnifyingGlass size={18} />
              没有命中。试试更短的关键词，或先补充文献摘要与全文。
            </div>
          ) : (
            <div className="rag-hits">
              {search.hits.map((hit) => (
                <HitCard key={hit.passageId} hit={hit} />
              ))}
            </div>
          )}
        </div>
      ) : null}

      {!result && !search && !error && paperCount ? (
        <div className="rag-suggestions">
          <div className="rag-suggestions__title">可以这样问</div>
          {SUGGESTIONS.map((item) => (
            <button
              key={item}
              type="button"
              className="rag-suggestion"
              onClick={() => {
                setQuestion(item)
                setMode('answer')
                void run('answer', item)
              }}
            >
              <span>{item}</span>
              <ArrowRight size={14} />
            </button>
          ))}
        </div>
      ) : null}
    </div>
  )
}

function HitCard({ hit }: { hit: RagHit }): React.JSX.Element {
  return (
    <article className="rag-hit">
      <div className="rag-hit__top">
        <span className="rag-hit__section">{hit.section === 'abstract' ? '摘要' : `正文 · 第 ${hit.index + 1} 段`}</span>
        <span className="rag-hit__score">{hit.score.toFixed(2)}</span>
      </div>
      <div className="rag-hit__paper">{hit.paperTitle}</div>
      <p>{hit.excerpt}</p>
      <div className="rag-hit__terms">
        {hit.matchedTerms.slice(0, 8).map((term) => (
          <span key={term}>{term}</span>
        ))}
      </div>
    </article>
  )
}
