import { useEffect, useMemo, useState } from 'react'
import {
  ArrowRight,
  BookOpen,
  CheckCircle,
  MagnifyingGlass,
  Sparkle,
  WarningCircle,
  X
} from '@phosphor-icons/react'
import type { AIMessage, Paper } from '@shared/types'
import { getAPI, readableError } from '@/lib/api'
import { Button } from '@/components/ui/Button'
import '@/styles/flowing-assistant.css'

type Tab = 'cite' | 'evidence' | 'ask'

interface Props {
  open: boolean
  papers: Paper[]
  contextText: string
  onClose: () => void
  onInsert: (text: string) => void
}

interface EvidenceResult {
  verdict: 'support' | 'partial' | 'unsupported'
  reason: string
  suggestion?: string
}

const VERDICT = {
  support: { label: '有证据支持', icon: CheckCircle, tone: 'ok' },
  partial: { label: '部分支持', icon: WarningCircle, tone: 'warn' },
  unsupported: { label: '证据不足', icon: WarningCircle, tone: 'bad' }
} as const

function tokens(text: string): string[] {
  return Array.from(
    new Set(
      text
        .toLowerCase()
        .split(/[^a-z0-9\u4e00-\u9fff]+/)
        .filter((word) => word.length >= 2)
    )
  )
}

function extractJson(raw: string): unknown {
  const cleaned = raw.replace(/```(?:json)?/gi, '').trim()
  const start = cleaned.indexOf('{')
  const end = cleaned.lastIndexOf('}')
  if (start < 0 || end <= start) throw new Error('模型没有返回可解析的 JSON。')
  return JSON.parse(cleaned.slice(start, end + 1))
}

async function askAI(messages: AIMessage[], json = false): Promise<string> {
  const api = getAPI()
  const requestId = crypto.randomUUID()
  return new Promise<string>((resolve, reject) => {
    let text = ''
    let settled = false
    const finish = (fn: () => void): void => {
      if (settled) return
      settled = true
      clearTimeout(timer)
      off()
      fn()
    }
    const timer = window.setTimeout(() => finish(() => reject(new Error('AI 响应超时。'))), 75_000)
    const off = api.ai.onEvent((event) => {
      if (event.requestId !== requestId) return
      if (event.type === 'delta') text += event.content ?? ''
      if (event.type === 'done') {
        const content = event.content || text
        finish(() => (content.trim() ? resolve(content) : reject(new Error('模型没有返回正文。'))))
      }
      if (event.type === 'error') {
        finish(() => reject(new Error(event.error || 'AI 调用失败。')))
      }
    })
    void api.ai
      .stream({
        requestId,
        messages,
        temperature: json ? 0.1 : 0.45,
        maxTokens: 1600,
        json,
        metadata: { feature: 'writing-flowing' }
      })
      .catch((error: unknown) => finish(() => reject(error instanceof Error ? error : new Error(readableError(error)))))
  })
}

export function FlowingAssistant({ open, papers, contextText, onClose, onInsert }: Props): React.JSX.Element | null {
  const [tab, setTab] = useState<Tab>('cite')
  const [query, setQuery] = useState('')
  const [evidence, setEvidence] = useState<EvidenceResult | null>(null)
  const [answer, setAnswer] = useState('')
  const [question, setQuestion] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  useEffect(() => {
    if (!open) {
      setError('')
      setBusy(false)
    }
  }, [open])

  const matches = useMemo<Array<{ paper: Paper; score: number }>>(() => {
    const terms = tokens(query || contextText)
    if (!terms.length) return papers.slice(0, 8).map((paper) => ({ paper, score: 0 }))
    return papers
      .map((paper) => {
        const haystack = `${paper.title} ${paper.abstract ?? ''} ${paper.tags.join(' ')} ${paper.venue ?? ''}`.toLowerCase()
        const score = terms.reduce((sum, term) => sum + (haystack.includes(term) ? 1 : 0), 0)
        return { paper, score }
      })
      .filter((item) => item.score > 0)
      .sort((a, b) => b.score - a.score)
      .slice(0, 8)
  }, [contextText, papers, query])

  const insertCitation = (paper: Paper): void => {
    const index = papers.findIndex((item) => item.id === paper.id)
    if (index < 0) return
    onInsert(`[${index + 1}]`)
  }

  const runEvidence = async (): Promise<void> => {
    setBusy(true)
    setError('')
    setEvidence(null)
    try {
      const cards = matches
        .slice(0, 5)
        .map(({ paper }) => `- ${paper.title}（${paper.year ?? 'n.d.'}）\n  摘要：${(paper.abstract ?? '无摘要').slice(0, 600)}`)
        .join('\n')
      const raw = await askAI(
        [
          {
            role: 'system',
            content:
              '你是学术写作证据审查员。只根据给定文献摘要判断当前段落的主张是否被证据支持，不要补造数据。只输出 JSON：{"verdict":"support|partial|unsupported","reason":"一句话判断","suggestion":"如何补充或收缩主张"}。'
          },
          { role: 'user', content: `当前段落：\n${contextText.slice(0, 4000)}\n\n候选文献：\n${cards}` }
        ],
        true
      )
      const parsed = extractJson(raw) as Partial<EvidenceResult>
      const verdict = parsed.verdict === 'support' || parsed.verdict === 'partial' || parsed.verdict === 'unsupported' ? parsed.verdict : 'unsupported'
      setEvidence({
        verdict,
        reason: typeof parsed.reason === 'string' ? parsed.reason : '模型没有给出判断理由。',
        suggestion: typeof parsed.suggestion === 'string' ? parsed.suggestion : undefined
      })
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const runAsk = async (continueWriting = false): Promise<void> => {
    if (!continueWriting && !question.trim()) return
    setBusy(true)
    setError('')
    setAnswer('')
    try {
      const instruction = continueWriting
        ? '沿着当前段落续写一到两句，保持学术严谨、只使用给定文献线索，不添加未提供的引用编号，直接输出正文。'
        : question.trim()
      const cards = matches
        .slice(0, 5)
        .map(({ paper }) => `- ${paper.title}（${paper.year ?? 'n.d.'}）${paper.abstract?.slice(0, 500) ?? ''}`)
        .join('\n')
      const raw = await askAI([
        {
          role: 'system',
          content:
            '你是论文写作助手。回答必须克制、可核验；不要编造文献、数据、DOI 或引用。用中文输出，正文片段不加前缀。'
        },
        { role: 'user', content: `任务：${instruction}\n\n当前段落：\n${contextText.slice(0, 4000)}\n\n可用文献：\n${cards}` }
      ])
      setAnswer(raw.trim())
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  if (!open) return null

  return (
    <aside className="flowing-panel" aria-label="Flowing 写作助手">
      <header className="flowing-panel__head">
        <div>
          <span className="eyebrow">FLOWING ASSIST</span>
          <strong>写作助手</strong>
        </div>
        <button type="button" className="flowing-panel__close" onClick={onClose} aria-label="关闭">
          <X size={16} />
        </button>
      </header>
      <div className="flowing-tabs">
        <button type="button" className={tab === 'cite' ? 'is-active' : ''} onClick={() => setTab('cite')}>
          <BookOpen size={14} /> 文献
        </button>
        <button type="button" className={tab === 'evidence' ? 'is-active' : ''} onClick={() => setTab('evidence')}>
          <CheckCircle size={14} /> 证据
        </button>
        <button type="button" className={tab === 'ask' ? 'is-active' : ''} onClick={() => setTab('ask')}>
          <Sparkle size={14} /> 续写 / 提问
        </button>
      </div>

      {tab === 'cite' ? (
        <div className="flowing-body">
          <label className="flowing-search">
            <MagnifyingGlass size={14} />
            <input value={query} onChange={(event) => setQuery(event.currentTarget.value)} placeholder="按关键词找本文库文献" />
          </label>
          <p className="flowing-hint">从当前课题的 {papers.length} 篇文献中检索；插入的是当前参考文献顺序的编号。</p>
          <div className="flowing-papers">
            {matches.map(({ paper }) => (
              <article key={paper.id} className="flowing-paper">
                <b>{paper.title}</b>
                <span>
                  {paper.authors.slice(0, 2).join(', ')}
                  {paper.year ? ` · ${paper.year}` : ''}
                  {paper.venue ? ` · ${paper.venue}` : ''}
                </span>
                <Button size="sm" variant="ghost" onClick={() => insertCitation(paper)}>
                  插入引用
                </Button>
              </article>
            ))}
            {!matches.length ? <p className="flowing-empty">没有匹配到文献。</p> : null}
          </div>
        </div>
      ) : null}

      {tab === 'evidence' ? (
        <div className="flowing-body">
          <p className="flowing-hint">用当前段落和本地文献摘要做一次“是否被支持”的审查；这是提示，不是统计结论。</p>
          <Button size="sm" loading={busy} onClick={() => void runEvidence()}>
            审查当前段落
          </Button>
          {evidence ? (
            <div className={`flowing-evidence is-${VERDICT[evidence.verdict].tone}`}>
              <strong>{VERDICT[evidence.verdict].label}</strong>
              <p>{evidence.reason}</p>
              {evidence.suggestion ? <small>{evidence.suggestion}</small> : null}
            </div>
          ) : null}
          {error ? <p className="flowing-error">{error}</p> : null}
        </div>
      ) : null}

      {tab === 'ask' ? (
        <div className="flowing-body">
          <label className="flowing-search">
            <Sparkle size={14} />
            <input
              value={question}
              onChange={(event) => setQuestion(event.currentTarget.value)}
              placeholder="问当前段落：证据够不够？如何收窄？"
            />
          </label>
          <div className="flowing-actions">
            <Button size="sm" variant="ghost" loading={busy} onClick={() => void runAsk(false)}>
              提问
            </Button>
            <Button size="sm" variant="ghost" loading={busy} onClick={() => void runAsk(true)}>
              续写下一句
            </Button>
          </div>
          {answer ? (
            <div className="flowing-answer">
              <p>{answer}</p>
              <Button size="sm" onClick={() => onInsert(answer)}>
                插入到光标 <ArrowRight size={13} />
              </Button>
            </div>
          ) : null}
          {error ? <p className="flowing-error">{error}</p> : null}
        </div>
      ) : null}
    </aside>
  )
}
