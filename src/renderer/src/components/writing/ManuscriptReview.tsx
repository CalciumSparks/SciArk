import { ArrowRight, Check, ChatCircleText, CircleNotch, Sparkle, X } from '@phosphor-icons/react'
import { useMemo, useState } from 'react'

import type { Draft } from '@shared/types'
import { toast } from '@/store/toast'
import { runAI, isAborted } from '@/lib/ai'
import './manuscript-review.css'

type ReviewDecision = 'pending' | 'accepted' | 'rejected' | 'commented'

interface ReviewRound {
  id: string
  before: string
  after: string
  instruction: string
  status: ReviewDecision
  comment: string
  createdAt: string
}

interface ManuscriptReviewProps {
  projectId: string
  draft: Draft
  sectionIndex: number
  onApply: (content: string, note: string) => void
}

function paragraphsOf(content: string): string[] {
  return content
    .split(/\n{2,}/)
    .map((item) => item.trim())
    .filter(Boolean)
}

function short(text: string, max = 180): string {
  const value = text.replace(/\s+/g, ' ').trim()
  return value.length > max ? `${value.slice(0, max)}…` : value
}

export function ManuscriptReview({ projectId, draft, sectionIndex, onApply }: ManuscriptReviewProps): React.JSX.Element {
  const section = draft.sections[sectionIndex]
  const paragraphs = useMemo(() => paragraphsOf(section?.content ?? ''), [section?.content])
  const [selected, setSelected] = useState(0)
  const [note, setNote] = useState('')
  const [busy, setBusy] = useState(false)
  const [rounds, setRounds] = useState<ReviewRound[]>([])
  const [commentDraft, setCommentDraft] = useState<Record<string, string>>({})

  const active = paragraphs[Math.min(selected, Math.max(0, paragraphs.length - 1))] ?? ''
  const pendingCount = rounds.filter((round) => round.status === 'pending').length
  const acceptedCount = rounds.filter((round) => round.status === 'accepted').length

  if (!section) {
    return <div className="mr-empty">当前文稿还没有章节。先建立章节结构，再进入逐段审阅。</div>
  }

  const revise = async (): Promise<void> => {
    if (!active.trim()) {
      toast.info('先选择一段正文。')
      return
    }
    if (!note.trim()) {
      toast.info('写下这一处要改什么，再让 AI 修订。')
      return
    }
    setBusy(true)
    try {
      const after = await runAI({
        messages: [
          {
            role: 'system',
            content:
              '你是论文审阅代理。只重写用户圈定的这一段，不要重写整节，不要添加原文没有的数据、引文或结论。保持学术中文、具体、克制。只输出修订后的段落正文，不要解释，不要 Markdown 代码块。'
          },
          {
            role: 'user',
            content: [
              `章节：${section.title}`,
              `圈定段落：\n${active}`,
              `审阅意见：${note.trim()}`,
              `同一章节的其余段落（仅作语气与论证衔接参考，不要改写）：\n${paragraphs
                .filter((_, index) => index !== selected)
                .map((item) => `- ${short(item, 220)}`)
                .join('\n')}`
            ].join('\n\n')
          }
        ],
        temperature: 0.3,
        maxTokens: 4096,
        metadata: { feature: 'polish', projectId, surface: 'manuscript-review' }
      })
      const cleaned = after.replace(/^```(?:markdown|text)?\s*/i, '').replace(/```\s*$/i, '').trim()
      if (!cleaned) {
        toast.error('模型没有返回修订文本。可以调整意见后再试。')
        return
      }
      setRounds((current) => [
        {
          id: crypto.randomUUID(),
          before: active,
          after: cleaned,
          instruction: note.trim(),
          status: 'pending',
          comment: '',
          createdAt: new Date().toISOString()
        },
        ...current
      ])
      setNote('')
    } catch (error) {
      if (isAborted(error)) toast.info('已停止本轮修订。')
      else toast.error(error instanceof Error ? error.message : '修订失败。')
    } finally {
      setBusy(false)
    }
  }

  const decide = (round: ReviewRound, status: Exclude<ReviewDecision, 'pending'>): void => {
    if (round.status !== 'pending') return
    setRounds((current) => current.map((item) => (item.id === round.id ? { ...item, status } : item)))
    if (status === 'accepted') {
      const nextParagraphs = paragraphs.map((item, index) => (index === selected ? round.after : item))
      onApply(nextParagraphs.join('\n\n'), `审阅接受：${round.instruction}`)
      toast.success('已接受这一处修订，并写回当前章节。')
    } else if (status === 'rejected') {
      toast.info('已拒绝这一处修订，原文保持不变。')
    } else {
      setCommentDraft((current) => ({ ...current, [round.id]: current[round.id] ?? '' }))
    }
  }

  const saveComment = (round: ReviewRound): void => {
    const comment = (commentDraft[round.id] ?? '').trim()
    if (!comment) {
      toast.info('先写评论内容。')
      return
    }
    setRounds((current) => current.map((item) => (item.id === round.id ? { ...item, comment } : item)))
    toast.success('评论已记录在本轮审阅中。')
  }

  return (
    <div className="manuscript-review">
      <header className="mr-head">
        <div>
          <span className="eyebrow">PAPILOT REVIEW · 逐段审阅</span>
          <h3>{section.title}</h3>
        </div>
        <div className="mr-head__meta">
          <span>{paragraphs.length} 段</span>
          <span>{pendingCount} 待决定</span>
          <span>{acceptedCount} 已接受</span>
        </div>
      </header>

      <div className="mr-layout">
        <div className="mr-paper" aria-label="排版预览">
          <div className="mr-paper__page">
            <div className="mr-paper__kicker">MANUSCRIPT · {draft.title}</div>
            <h2>{section.title}</h2>
            {paragraphs.length ? (
              paragraphs.map((paragraph, index) => (
                <button
                  key={`${index}-${paragraph.slice(0, 16)}`}
                  type="button"
                  className={`mr-paragraph ${index === selected ? 'is-active' : ''}`}
                  onClick={() => setSelected(index)}
                  aria-pressed={index === selected}
                >
                  <span className="mr-paragraph__index">{String(index + 1).padStart(2, '0')}</span>
                  {paragraph}
                </button>
              ))
            ) : (
              <p className="mr-empty">这一节还没有正文。先在编辑视图里起草，再回来审阅。</p>
            )}
          </div>
        </div>

        <aside className="mr-rail">
          <div className="mr-card">
            <div className="mr-card__head">
              <Sparkle size={14} />
              <strong>审阅意见</strong>
            </div>
            <p className="mr-hint">选中左侧任意一段，写下要改的地方。AI 只重写这一段，其他段落保持原样。</p>
            <textarea
              className="mr-note"
              value={note}
              onChange={(event) => setNote(event.target.value)}
              placeholder="例如：把这一段改成先给判别标准，再说明本研究的做法；不要新增数字。"
              rows={4}
            />
            <button type="button" className="mr-primary" disabled={busy} onClick={() => void revise()}>
              {busy ? <CircleNotch className="spin" size={14} /> : <ArrowRight size={14} />}
              {busy ? '修订中…' : '生成修订'}
            </button>
          </div>

          <div className="mr-rounds">
            <div className="mr-rounds__head">
              <strong>审阅记录</strong>
              <span>{rounds.length}</span>
            </div>
            {rounds.length ? (
              rounds.map((round) => (
                <article key={round.id} className={`mr-round is-${round.status}`}>
                  <div className="mr-round__head">
                    <span>{round.status === 'pending' ? '待决定' : round.status === 'accepted' ? '已接受' : round.status === 'rejected' ? '已拒绝' : '已评论'}</span>
                    <time>{new Date(round.createdAt).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })}</time>
                  </div>
                  <p className="mr-round__instruction">{round.instruction}</p>
                  <div className="mr-round__before">
                    <span>原文</span>
                    <p>{round.before}</p>
                  </div>
                  <div className="mr-round__after">
                    <span>修订</span>
                    <p>{round.after}</p>
                  </div>
                  {round.status === 'pending' ? (
                    <>
                      <div className="mr-round__actions">
                        <button type="button" className="mr-accept" onClick={() => decide(round, 'accepted')}>
                          <Check size={13} /> 接受
                        </button>
                        <button type="button" className="mr-reject" onClick={() => decide(round, 'rejected')}>
                          <X size={13} /> 拒绝
                        </button>
                        <button type="button" className="mr-comment" onClick={() => decide(round, 'commented')}>
                          <ChatCircleText size={13} /> 评论
                        </button>
                      </div>
                    </>
                  ) : null}
                  {round.status === 'commented' ? (
                    <div className="mr-comment-box">
                      <textarea
                        value={commentDraft[round.id] ?? round.comment}
                        onChange={(event) => setCommentDraft((current) => ({ ...current, [round.id]: event.target.value }))}
                        placeholder="写下需要作者或下一轮修订处理的问题…"
                        rows={2}
                      />
                      <button type="button" className="mr-secondary" onClick={() => saveComment(round)}>
                        保存评论
                      </button>
                    </div>
                  ) : null}
                  {round.comment && round.status !== 'commented' ? <p className="mr-round__comment">{round.comment}</p> : null}
                </article>
              ))
            ) : (
              <p className="mr-empty">还没有修订记录。第一轮只改你圈定的段落，接受后才会写回文稿。</p>
            )}
          </div>
        </aside>
      </div>
    </div>
  )
}
