import { useEffect, useMemo, useRef, useState } from 'react'
import {
  ArrowRight,
  BookOpenText,
  ChatCircleText,
  Check,
  Copy,
  Files,
  MagnifyingGlass,
  NotePencil,
  Plus,
  Sparkle,
  Trash,
  Warning
} from '@phosphor-icons/react'
import type { DashboardSummary, KnowledgeHit, Note } from '@shared/types'
import { buildKnowledgeMessages, buildQueryExpansionMessages } from '@shared/prompts'
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { runAI, startAI, isAborted, type AIStreamHandle } from '@/lib/ai'
import { copyToClipboard } from '@/lib/clipboard'
import { toast } from '@/store/toast'
import { PageHead } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { Tabs } from '@/components/ui/Tabs'
import { Markdown } from '@/components/ui/Markdown'
import { EmptyState } from '@/components/ui/Field'
import { AgentBadge } from '@/components/ui/AgentBadge'
import { cx, formatDate, timeAgo, wordCount } from '@/lib/format'

type KnowledgeTab = 'ask' | 'notes'

const TYPE_LABEL: Record<KnowledgeHit['type'], string> = {
  paper: '文献',
  note: '笔记',
  dataset: '数据',
  chart: '图表',
  experiment: '方案',
  draft: '文稿',
  workflow: '工作流'
}

export function KnowledgePage(): React.JSX.Element {
  const project = useActiveProject()
  const intent = useAppStore((s) => s.intent)
  const clearIntent = useAppStore((s) => s.clearIntent)
  const setPage = useAppStore((s) => s.setPage)
  const hasKey = useAppStore((s) => Boolean(s.settings?.ai.hasApiKey))
  const [tab, setTab] = useState<KnowledgeTab>('ask')
  const [notes, setNotes] = useState<Note[]>([])
  const [summary, setSummary] = useState<DashboardSummary | null>(null)
  const [loading, setLoading] = useState(true)
  const [question, setQuestion] = useState('')
  const [hits, setHits] = useState<KnowledgeHit[]>([])
  const [indexSize, setIndexSize] = useState(0)
  const [searchMs, setSearchMs] = useState(0)
  const [searchBusy, setSearchBusy] = useState(false)
  const [answer, setAnswer] = useState('')
  const [answerBusy, setAnswerBusy] = useState(false)
  const [askError, setAskError] = useState('')
  const [askedQuestion, setAskedQuestion] = useState('')
  const [noteQuery, setNoteQuery] = useState('')
  const [retrievalMode, setRetrievalMode] = useState<'hybrid' | 'keyword'>('hybrid')
  const [expansionTerms, setExpansionTerms] = useState<string[]>([])
  const [indexMode, setIndexMode] = useState('')
  const [activeNoteId, setActiveNoteId] = useState<string | null>(null)
  const [noteTitle, setNoteTitle] = useState('')
  const [noteContent, setNoteContent] = useState('')
  const [noteTags, setNoteTags] = useState<string[]>([])
  const [tagInput, setTagInput] = useState('')
  const [notePreview, setNotePreview] = useState(false)
  const [noteState, setNoteState] = useState<'saved' | 'dirty' | 'saving'>('saved')
  const [noteDeleteArmed, setNoteDeleteArmed] = useState(false)
  const askInputRef = useRef<HTMLInputElement | null>(null)
  const answerHandleRef = useRef<(() => void) | null>(null)
  const activeNote = notes.find((note) => note.id === activeNoteId) ?? null

  const load = async (): Promise<void> => {
    if (!project) return
    setLoading(true)
    try {
      const [nextNotes, nextSummary] = await Promise.all([
        getAPI().notes.list(project.id),
        getAPI().projects.dashboard(project.id)
      ])
      setNotes(nextNotes)
      setSummary(nextSummary)
      if (!activeNoteId && nextNotes[0]) void openNote(nextNotes[0], false)
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void load()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project?.id])

  useEffect(() => {
    if (intent?.target === 'ask') {
      setTab('ask')
      window.setTimeout(() => askInputRef.current?.focus(), 260)
    } else if (intent?.target === 'notes') {
      setTab('notes')
    }
    clearIntent()
  }, [intent, clearIntent])

  const notesFiltered = useMemo(() => {
    const q = noteQuery.trim().toLowerCase()
    if (!q) return notes
    return notes.filter((note) => note.title.toLowerCase().includes(q) || note.content.toLowerCase().includes(q) || note.tags.some((tag) => tag.toLowerCase().includes(q)))
  }, [notes, noteQuery])

  if (!project) return <div className="page" />

  const suggestions = [
    '这个项目目前有哪些互相冲突的证据？',
    '我的方案里，样本量依据和主要风险是什么？',
    '把已保存的统计结果总结成三条发现。',
    '哪些文献可以支持或反对核心假设？'
  ]

  const ask = async (text = question, withAnswer = true): Promise<void> => {
    const q = text.trim()
    if (!q) return
    setQuestion(q)
    setAskedQuestion(q)
    setAskError('')
    setSearchBusy(true)
    setHits([])
    setAnswer('')
    setExpansionTerms([])
    try {
      let expandedTerms: string[] = []
      if (retrievalMode === 'hybrid' && hasKey) {
        try {
          const raw = await runAI({
            messages: buildQueryExpansionMessages(q, project.field),
            agentId: 'scout',
            json: true
          })
          const match = raw.match(/\{[\s\S]*\}/)
          if (match) {
            const parsed = JSON.parse(match[0]) as { terms?: string[] }
            expandedTerms = (parsed.terms ?? []).map((term) => String(term).trim()).filter(Boolean).slice(0, 20)
            setExpansionTerms(expandedTerms)
          }
        } catch {
          // Expansion is an enhancement; the local hybrid index still runs.
        }
      }
      const result = await getAPI().knowledge.search(project.id, q, { expandedTerms })
      setHits(result.hits)
      setIndexSize(result.indexSize)
      setSearchMs(result.tookMs)
      setIndexMode(result.mode ?? 'hybrid')
      if (!result.hits.length) {
        setSearchBusy(false)
        setAskError('项目材料中没有检索到相关片段。可以换一个更具体的词，或先补充文献摘要与笔记。')
        return
      }
      if (withAnswer && hasKey) {
        setAnswerBusy(true)
        setSearchBusy(false)
        const handle: AIStreamHandle = startAI({
          messages: buildKnowledgeMessages(q, result.hits),
          agentId: 'librarian',
          onDelta: (_chunk, full) => setAnswer(full)
        })
        answerHandleRef.current = () => handle.cancel()
        try {
          await handle.promise
        } catch (error) {
          if (!isAborted(error)) setAskError(readableError(error))
          else setAskError('已停止生成。')
        } finally {
          setAnswerBusy(false)
          answerHandleRef.current = null
        }
      } else {
        setSearchBusy(false)
      }
    } catch (error) {
      setAskError(readableError(error))
      setSearchBusy(false)
    }
  }

  const stopAnswer = (): void => {
    answerHandleRef.current?.()
  }

  const saveAnswer = async (): Promise<void> => {
    if (!answer || !askedQuestion) return
    try {
      const stamp = new Date().toISOString()
      const note: Note = {
        id: crypto.randomUUID(),
        projectId: project.id,
        title: `项目问答 · ${askedQuestion.slice(0, 42)}`,
        content: `## 问题\n\n${askedQuestion}\n\n## 回答\n\n${answer}\n\n## 引用来源\n\n${hits.map((hit, index) => `- [K${index + 1}] ${hit.title}`).join('\n')}`,
        tags: ['项目问答'],
        sourceType: 'note',
        sourceId: null,
        createdAt: stamp,
        updatedAt: stamp
      }
      const saved = await getAPI().notes.save(project.id, note)
      setNotes((prev) => [saved, ...prev])
      toast.success('问答已存入笔记。')
    } catch (error) {
      toast.error(readableError(error))
    }
  }

  async function openNote(note: Note, clearDirty = true): Promise<void> {
    if (clearDirty && noteState === 'dirty' && activeNote) await saveNote(activeNote, true)
    setActiveNoteId(note.id)
    setNoteTitle(note.title)
    setNoteContent(note.content)
    setNoteTags(note.tags)
    setNoteState('saved')
    setNoteDeleteArmed(false)
    setTagInput('')
  }

  const newNote = async (): Promise<void> => {
    if (!project) return
    if (noteState === 'dirty' && activeNote) await saveNote(activeNote, true)
    const stamp = new Date().toISOString()
    const note: Note = {
      id: crypto.randomUUID(),
      projectId: project.id,
      title: '未命名笔记',
      content: '',
      tags: [],
      sourceType: 'note',
      sourceId: null,
      createdAt: stamp,
      updatedAt: stamp
    }
    try {
      const saved = await getAPI().notes.save(project.id, note)
      setNotes((prev) => [saved, ...prev])
      setActiveNoteId(saved.id)
      setNoteTitle(saved.title)
      setNoteContent('')
      setNoteTags([])
      setNoteState('dirty')
      setTab('notes')
    } catch (error) {
      toast.error(readableError(error))
    }
  }

  async function saveNote(note: Note, silent = false): Promise<void> {
    if (!project) return
    setNoteState('saving')
    try {
      const saved = await getAPI().notes.save(project.id, {
        ...note,
        title: noteTitle.trim() || '未命名笔记',
        content: noteContent,
        tags: noteTags
      })
      setNotes((prev) => prev.map((item) => (item.id === saved.id ? saved : item)))
      setActiveNoteId(saved.id)
      setNoteState('saved')
      if (!silent) toast.success('笔记已保存。')
    } catch (error) {
      setNoteState('dirty')
      if (!silent) toast.error(readableError(error))
    }
  }

  const deleteNote = async (): Promise<void> => {
    if (!activeNote) return
    if (!noteDeleteArmed) {
      setNoteDeleteArmed(true)
      return
    }
    try {
      await getAPI().notes.remove(project.id, activeNote.id)
      setNotes((prev) => prev.filter((note) => note.id !== activeNote.id))
      const next = notes.find((note) => note.id !== activeNote.id)
      setActiveNoteId(next?.id ?? null)
      if (next) {
        setNoteTitle(next.title)
        setNoteContent(next.content)
        setNoteTags(next.tags)
      } else {
        setNoteTitle('')
        setNoteContent('')
        setNoteTags([])
      }
      toast.success('笔记已删除。')
    } catch (error) {
      toast.error(readableError(error))
    }
  }

  const addTag = (): void => {
    const tag = tagInput.trim()
    if (!tag || noteTags.includes(tag)) {
      setTagInput('')
      return
    }
    setNoteTags((prev) => [...prev, tag.slice(0, 24)])
    setTagInput('')
    setNoteState('dirty')
  }

  return (
    <div className="page knowledge-page">
      <PageHead
        index="07"
        kicker="PROJECT KNOWLEDGE · LOCAL RETRIEVAL"
        title={<>知识库<span className="dot">.</span></>}
        lede="文献摘要、方案、统计、图表和笔记都在本地建立索引。提问时先检索项目证据，再交给知识馆员综合回答。"
        actions={
          <>
            <Button variant="ghost" icon={<NotePencil size={15} />} onClick={() => void newNote()}>新建笔记</Button>
            <Button variant="primary" icon={<ChatCircleText size={15} />} onClick={() => { setTab('ask'); askInputRef.current?.focus() }}>问项目</Button>
          </>
        }
      />

      <div className="knowledge-stats">
        <div><span className="display">{summary?.papers ?? 0}</span><small>篇文献</small></div>
        <div><span className="display">{notes.length}</span><small>条笔记</small></div>
        <div><span className="display">{summary?.experiments ?? 0}</span><small>份方案</small></div>
        <div><span className="display">{summary?.datasets ?? 0}</span><small>组数据</small></div>
        <div><span className="display">{summary?.charts ?? 0}</span><small>张图表</small></div>
        <div><span className="display">{summary?.words ? (summary.words / 1000).toFixed(1) : '0'}</span><small>千字文稿</small></div>
      </div>

      <div className="knowledge-tabs">
        <Tabs
          items={[
            { id: 'ask', label: '问项目' },
            { id: 'notes', label: '笔记与材料', count: notes.length }
          ]}
          value={tab}
          onChange={(next) => setTab(next as KnowledgeTab)}
        />
        <span className="knowledge-index-note"><span className="status-dot status-dot--live" /> 本地检索索引 · 不上传全文</span>
      </div>

      {tab === 'ask' ? (
        <div className="ask-layout">
          <div className="ask-main">
            <section className="ask-panel">
              <div className="ask-panel__head">
                <div className="row" style={{ gap: 9 }}><AgentBadge agentId="librarian" /><span className="eyebrow">PROJECT RETRIEVAL / 项目检索</span></div>
                <span className="mono text-xs muted">{indexSize ? `${indexSize} 条素材命中索引` : '只读取当前项目'}</span>
              </div>
              <form
                className="ask-bar"
                onSubmit={(event) => {
                  event.preventDefault()
                  void ask()
                }}
              >
                <MagnifyingGlass size={19} style={{ color: 'var(--pine)', flex: '0 0 auto' }} />
                <input
                  ref={askInputRef}
                  className="ask-input"
                  value={question}
                  onChange={(event) => setQuestion(event.currentTarget.value)}
                  placeholder="问一个项目内材料能回答的问题…"
                  aria-label="向项目知识库提问"
                />
                <Button type="submit" variant="primary" loading={searchBusy || answerBusy} onClick={() => undefined}>
                  {searchBusy || answerBusy ? '检索中' : hasKey ? '检索并回答' : '检索'}
                </Button>
              </form>
              <div className="retrieval-mode-row">
                <div className="segmented">
                  {(['hybrid', 'keyword'] as const).map((mode) => (
                    <button
                      key={mode}
                      type="button"
                      className={cx('segmented__item', retrievalMode === mode && 'is-active')}
                      onClick={() => setRetrievalMode(mode)}
                    >
                      {mode === 'hybrid' ? '语义向量' : '关键词'}
                    </button>
                  ))}
                </div>
                <span className="hint">
                  {retrievalMode === 'hybrid'
                    ? '本地哈希向量（256 维）+ BM25 混合排序；连接 AI 时自动扩展同义词。不是神经网络 embedding，不上传全文。'
                    : 'BM25 词法检索；适合精确术语与编号。'}
                </span>
              </div>
              {expansionTerms.length ? (
                <div className="expansion-terms">
                  <span className="eyebrow">AI 扩展</span>
                  {expansionTerms.slice(0, 12).map((term) => <span key={term} className="tag">{term}</span>)}
                </div>
              ) : null}
              <div className="ask-hints">
                {suggestions.map((suggestion) => (
                  <button key={suggestion} type="button" className="ask-suggestion" onClick={() => void ask(suggestion)}>
                    {suggestion}
                  </button>
                ))}
              </div>
              {!hasKey ? (
                <div className="inline-callout" style={{ marginTop: 8 }}>
                  <Warning size={14} />
                  <span>未连接 AI 引擎：仍可检索出项目证据，但不会生成综合回答。</span>
                  <button type="button" className="link-btn" onClick={() => setPage('settings')}>连接</button>
                </div>
              ) : null}
              {askError ? <div className="inline-error" style={{ margin: '8px 0 0' }}>{askError}</div> : null}
            </section>

            {askedQuestion ? (
              <section className="answer-panel">
                <div className="answer-panel__head">
                  <div className="row" style={{ gap: 8 }}>
                    <span className="eyebrow">ANSWER / 回答</span>
                    {answerBusy ? <span className="status-dot status-dot--live" /> : null}
                  </div>
                  <div className="row" style={{ gap: 6 }}>
                    {answerBusy ? (
                      <Button size="sm" variant="ghost" onClick={stopAnswer}>停止</Button>
                    ) : null}
                    {answer ? (
                      <>
                        <Button size="sm" variant="ghost" icon={<Copy size={12} />} onClick={() => void copyToClipboard(answer).then((ok) => ok && toast.success('回答已复制。'))}>复制</Button>
                        <Button size="sm" variant="ghost" icon={<Plus size={12} />} onClick={() => void saveAnswer()}>存入笔记</Button>
                      </>
                    ) : null}
                  </div>
                </div>
                <div className="answer-question">{askedQuestion}</div>
                {answerBusy && !answer ? (
                  <div className="answer-waiting"><span className="spinner" style={{ width: 15, height: 15 }} /> 馆员正在阅读 {hits.length} 条项目片段…</div>
                ) : null}
                {answer ? <div className="answer-body"><Markdown>{answer}</Markdown></div> : null}
                {!answer && !answerBusy && !hasKey ? (
                  <div className="answer-empty">已检索到 {hits.length} 条相关片段。连接 AI 引擎后可生成综合回答；下方仍可查看证据。</div>
                ) : null}
                {!answer && !answerBusy && hasKey && !searchBusy ? (
                  <div className="answer-empty">没有生成回答。可以重试或调整问题。</div>
                ) : null}
                <div className="answer-meta">
                  <span>检索 {searchMs} ms</span>
                  <span>{hits.length} 条证据片段</span>
                  <span>回答只基于项目材料，仍需核对原文。</span>
                </div>
              </section>
            ) : null}

            <section className="evidence-panel">
              <div className="evidence-panel__head">
                <div className="row" style={{ gap: 7 }}><Files size={14} /><span className="eyebrow">EVIDENCE / 检索片段</span></div>
                {hits.length ? <span className="tag tag--signal">{hits.length} 条</span> : null}
              </div>
              {hits.length ? (
                <div className="evidence-hits">
                  {hits.map((hit, index) => (
                    <div key={`${hit.id}-${index}`} className="evidence-hit">
                      <span className="evidence-hit__index mono">K{index + 1}</span>
                      <div>
                        <div className="row" style={{ gap: 6 }}>
                          <span className="tag">{TYPE_LABEL[hit.type]}</span>
                          <b>{hit.title}</b>
                        </div>
                        <p>{hit.excerpt}</p>
                      </div>
                      <span className="evidence-hit__score mono">{Math.round(hit.score)}</span>
                    </div>
                  ))}
                </div>
              ) : (
                <div className="evidence-empty">提问后，命中的文献摘要、笔记、方案和统计结果会出现在这里。</div>
              )}
            </section>
          </div>
          <aside className="ask-aside">
            <div className="ask-aside__card">
              <BookOpenText size={18} />
              <h3>知识从哪里来</h3>
              <p>当前项目里已保存的文献摘要、笔记、方案、分析结果、图表图注与文稿。混合检索在本地完成（BM25 + 哈希向量），不调用向量数据库、不上传全文。</p>
              <div className="knowledge-source-list">
                <span><span className="status-dot" />文献摘要与笔记</span>
                <span><span className="status-dot" />实验方案与分析结果</span>
                <span><span className="status-dot" />图表图注与文稿</span>
              </div>
            </div>
            <div className="ask-aside__card ask-aside__card--muted">
              <h3>提问方式</h3>
              <ul>
                <li>指定对象：“比较两篇核心文献的方法差异”</li>
                <li>指定用途：“把结果整理成 Results 段落”</li>
                <li>允许不确定：“哪些问题目前证据不足？”</li>
              </ul>
            </div>
            <button type="button" className="ask-side-link" onClick={() => void newNote()}>
              <NotePencil size={14} />
              <span>记录一条研究笔记</span>
              <ArrowRight size={13} />
            </button>
          </aside>
        </div>
      ) : (
        <div className="notes-layout">
          <aside className="notes-sidebar">
            <div className="notes-sidebar__head">
              <div className="eyebrow">NOTES / {notes.length}</div>
              <button type="button" className="topbar__icon-btn" onClick={() => void newNote()} title="新建笔记"><Plus size={15} /></button>
            </div>
            <div className="input-wrap notes-search">
              <MagnifyingGlass size={13} className="input-wrap__icon" />
              <input className="input input--search" value={noteQuery} onChange={(e) => setNoteQuery(e.currentTarget.value)} placeholder="搜索笔记…" />
            </div>
            <div className="notes-list">
              {notesFiltered.map((note) => (
                <button
                  type="button"
                  key={note.id}
                  className={cx('note-list-item', activeNoteId === note.id && 'is-active')}
                  onClick={() => void openNote(note)}
                >
                  <span className="note-list-item__title">{note.title}</span>
                  <span className="note-list-item__excerpt">{note.content.replace(/[#>*`]/g, '').slice(0, 90) || '空白笔记'}</span>
                  <span className="note-list-item__meta">
                    {note.tags.slice(0, 2).map((tag) => <span key={tag} className="tag">{tag}</span>)}
                    <span className="mono">{timeAgo(note.updatedAt)}</span>
                  </span>
                </button>
              ))}
              {!notesFiltered.length ? <div className="notes-empty">没有匹配的笔记。</div> : null}
            </div>
          </aside>
          <main className="note-editor">
            {activeNote ? (
              <>
                <div className="note-editor__head">
                  <div className="note-editor__meta">
                    <span className="tag">{activeNote.sourceType === 'note' ? '研究笔记' : activeNote.sourceType}</span>
                    <span>更新于 {formatDate(activeNote.updatedAt, true)}</span>
                    <span className={cx('save-state', noteState === 'dirty' && 'is-error')}>
                      <span className={cx('status-dot', noteState === 'saved' ? 'status-dot--live' : 'status-dot--muted')} />
                      {noteState === 'saved' ? '已落盘' : noteState === 'saving' ? '保存中…' : '未保存'}
                    </span>
                  </div>
                  <div className="row" style={{ gap: 4 }}>
                    <div className="segmented">
                      <button type="button" className="segmented__item" aria-pressed={!notePreview} onClick={() => setNotePreview(false)}>编辑</button>
                      <button type="button" className="segmented__item" aria-pressed={notePreview} onClick={() => setNotePreview(true)}>预览</button>
                    </div>
                    <Button size="sm" variant="primary" onClick={() => activeNote && void saveNote(activeNote)}>保存</Button>
                    <Button size="sm" variant={noteDeleteArmed ? 'danger' : 'ghost'} icon={<Trash size={12} />} onClick={() => void deleteNote()}>
                      {noteDeleteArmed ? '确认' : '删除'}
                    </Button>
                  </div>
                </div>
                <input
                  className="note-title-input"
                  value={noteTitle}
                  onChange={(event) => { setNoteTitle(event.currentTarget.value); setNoteState('dirty') }}
                  onBlur={() => { if (activeNote && noteState === 'dirty') void saveNote(activeNote, true) }}
                  aria-label="笔记标题"
                />
                <div className="note-tags-row">
                  {noteTags.map((tag) => (
                    <span key={tag} className="tag tag--pine">
                      {tag}
                      <button type="button" onClick={() => { setNoteTags((prev) => prev.filter((t) => t !== tag)); setNoteState('dirty') }} aria-label={`移除标签 ${tag}`} className="tag__remove">×</button>
                    </span>
                  ))}
                  <input
                    className="note-tag-input"
                    value={tagInput}
                    onChange={(event) => setTagInput(event.currentTarget.value)}
                    onKeyDown={(event) => { if (event.key === 'Enter') { event.preventDefault(); addTag() } }}
                    placeholder="+ 添加标签"
                  />
                </div>
                {notePreview ? (
                  <div className="note-preview"><Markdown>{noteContent || '*还没有内容。*'}</Markdown></div>
                ) : (
                  <textarea
                    className="note-textarea"
                    value={noteContent}
                    onChange={(event) => { setNoteContent(event.currentTarget.value); setNoteState('dirty') }}
                    onBlur={() => { if (activeNote && noteState === 'dirty') void saveNote(activeNote, true) }}
                    placeholder="写下研究决策、待办、引文片段或阅读判断… 支持 Markdown。"
                  />
                )}
                <div className="note-editor__foot">
                  <span>{wordCount(noteContent).toLocaleString('zh-CN')} 字 · 支持 Markdown</span>
                  <span className="mono">NOTE {activeNote.id.slice(0, 8).toUpperCase()}</span>
                </div>
              </>
            ) : (
              <EmptyState
                index="07"
                title="这一页还没有字。"
                description="记录实验条件、导师反馈、写作决策，或把一次问答保存成笔记。笔记会进入项目知识索引。"
                action={<Button variant="primary" onClick={() => void newNote()}>新建第一条笔记</Button>}
              />
            )}
          </main>
        </div>
      )}

      <div className="data-footnote"><Check size={11} /><span>知识检索在本地完成；AI 回答只读取本次命中的项目片段。</span></div>
    </div>
  )
}
