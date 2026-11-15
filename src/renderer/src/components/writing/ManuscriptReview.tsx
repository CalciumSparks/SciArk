import { ArrowCounterClockwise, ArrowRight, Check, ChatCircleText, CircleNotch, FileText, MagicWand, PaperPlaneTilt, PencilSimple, Quotes, Sparkle, Trash, X } from '@phosphor-icons/react'
import type React from 'react'
import { useEffect, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'

import type { Draft, DraftSection } from '@shared/types'
import { afterSegments, beforeSegments, countChangedWords, type DiffSegment } from '@shared/textDiff'
import { runAI, isAborted } from '@/lib/ai'
import { wordCount } from '@/lib/format'
import { useAppStore } from '@/store/app'
import { toast } from '@/store/toast'
import './manuscript-review.css'

type ReviewDecision = 'pending' | 'accepted' | 'rejected' | 'commented'

interface ReviewRound {
  id: string
  sectionKey: string
  paragraphIndex: number
  seq: number
  before: string
  after: string
  variants?: string[]
  instruction: string
  status: ReviewDecision
  comment: string
  createdAt: string
  decidedAt?: string
}

interface ReviewNote {
  id: string
  sectionKey: string
  paragraphIndex: number
  quote: string
  comment: string
  createdAt: string
}

interface StudioMessage {
  id: string
  role: 'user' | 'assistant'
  text: string
  at: string
}

type SideTab = 'chat' | 'notes' | 'history'

interface SelectionPopup {
  x: number
  y: number
  sectionKey: string
  paragraphIndex: number
  quote: string
}

interface ManuscriptReviewProps {
  projectId: string
  draft: Draft
  sectionIndex: number
  onSave: (sections: DraftSection[]) => void
  onClose: () => void
}

function paragraphsOf(content: string): string[] {
  return content
    .split(/\n{2,}/)
    .map((item) => item.trim())
    .filter(Boolean)
}

function short(text: string, max = 150): string {
  const value = text.replace(/\s+/g, ' ').trim()
  return value.length > max ? `${value.slice(0, max)}…` : value
}

function parseRevisionOptions(raw: string): string[] {
  const cleaned = raw.trim().replace(/^```(?:json|markdown|text)?\s*/i, '').replace(/```\s*$/i, '').trim()
  const start = cleaned.indexOf('{')
  const end = cleaned.lastIndexOf('}')
  if (start < 0 || end <= start) return []
  try {
    const data = JSON.parse(cleaned.slice(start, end + 1)) as unknown
    const list = Array.isArray(data)
      ? data
      : data && typeof data === 'object' && Array.isArray((data as { options?: unknown }).options)
        ? (data as { options: unknown[] }).options
        : data && typeof data === 'object' && Array.isArray((data as { revisions?: unknown }).revisions)
          ? (data as { revisions: unknown[] }).revisions
          : []
    return list.filter((item): item is string => typeof item === 'string' && item.trim().length > 0).map((item) => item.trim())
  } catch {
    return []
  }
}

function replaceParagraph(sections: DraftSection[], sectionKey: string, before: string, after: string): DraftSection[] {
  return sections.map((section) => {
    if (section.key !== sectionKey) return section
    const current = section.content
    const next = current.includes(before)
      ? current.replace(before, after)
      : paragraphsOf(current)
          .map((paragraph) => (paragraph === before ? after : paragraph))
          .join('\n\n')
    return { ...section, content: next, wordCount: wordCount(next) }
  })
}

function StatusMark({ status }: { status: ReviewDecision }): React.JSX.Element {
  return (
    <span className={`mr-status is-${status}`}>
      <span className="mr-status__dot" />
      {status === 'pending' ? '待决定' : status === 'accepted' ? '已接受' : status === 'rejected' ? '已拒绝' : '已评论'}
    </span>
  )
}

function DiffText({ segments, kind }: { segments: DiffSegment[]; kind: 'before' | 'after' }): React.JSX.Element {
  return (
    <p className={`mr-difftext is-${kind}`}>
      {segments.map((segment, index) => (
        <span
          key={`${index}-${segment.kind}`}
          className={segment.kind === 'same' ? 'mr-difftext__same' : `mr-difftext__${segment.kind}`}
        >
          {segment.text}
        </span>
      ))}
    </p>
  )
}

function affectedCount(round: ReviewRound, sections: DraftSection[]): number {
  const words = afterSegments(round.before, round.after)
    .filter((segment) => segment.kind === 'added')
    .map((segment) => segment.text.trim())
    .filter((text) => text.length >= 2)
  if (!words.length) return 0
  const otherParagraphs = sections
    .flatMap((section) => paragraphsOf(section.content))
    .filter((paragraph) => paragraph !== round.before && paragraph !== round.after)
  return otherParagraphs.filter((paragraph) => words.some((word) => paragraph.includes(word))).length
}

export function ManuscriptReview({ projectId, draft, sectionIndex, onSave, onClose }: ManuscriptReviewProps): React.JSX.Element {
  const model = useAppStore((state) => state.settings?.ai.model ?? 'deepseek')
  const studio = useAppStore((state) => state.settings?.studio)
  const studioAnnotations = studio?.annotations ?? []
  const studioSkills = useMemo(
    () => (studio?.skills ?? []).filter((skill) => skill.enabled && (skill.scope === 'global' || skill.scope === 'paper')),
    [studio?.skills]
  )
  const initialSection = draft.sections[sectionIndex] ?? draft.sections[0]
  const [working, setWorking] = useState<DraftSection[]>(() => draft.sections.map((section) => ({ ...section })))
  const [selected, setSelected] = useState({ sectionKey: initialSection?.key ?? '', paragraphIndex: 0 })
  const [rounds, setRounds] = useState<ReviewRound[]>([])
  const [notes, setNotes] = useState<ReviewNote[]>([])
  const [tab, setTab] = useState<SideTab>('chat')
  // 打开时先看全文；生成第一处修订后再自动切到改动视图。否则“改动”偏好会让空工作室看起来像没有内容。
  const [mode, setMode] = useState<'pdf' | 'changes'>('pdf')
  const [skillOpen, setSkillOpen] = useState(false)
  const [skillQuery, setSkillQuery] = useState('')
  const [composer, setComposer] = useState('')
  const [busy, setBusy] = useState(false)
  const [noteQuote, setNoteQuote] = useState('')
  const [noteDraft, setNoteDraft] = useState('')
  const [selectionPopup, setSelectionPopup] = useState<SelectionPopup | null>(null)
  const [sourceRound, setSourceRound] = useState<ReviewRound | null>(null)
  const [messages, setMessages] = useState<StudioMessage[]>([
    {
      id: 'welcome',
      role: 'assistant',
      text: '在左侧纸面选中一段正文，写下修改要求。AI 只会修改这一段；每一处修订都需要你逐条接受、拒绝或评论。',
      at: new Date().toISOString()
    }
  ])
  const pageRef = useRef<HTMLDivElement | null>(null)
  const composerRef = useRef<HTMLTextAreaElement | null>(null)

  useEffect(() => {
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') {
        if (sourceRound) setSourceRound(null)
        else if (selectionPopup) setSelectionPopup(null)
        else onClose()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose, sourceRound, selectionPopup])

  useEffect(() => {
    setWorking(draft.sections.map((section) => ({ ...section })))
    setRounds([])
    setNotes([])
    setMessages([
      {
        id: 'welcome',
        role: 'assistant',
        text: '在左侧纸面选中一段正文，写下修改要求。AI 只会修改这一段；每一处修订都需要你逐条接受、拒绝或评论。',
        at: new Date().toISOString()
      }
    ])
  }, [draft.id])

  const paragraphsBySection = useMemo(() => {
    const map = new Map<string, string[]>()
    for (const section of working) map.set(section.key, paragraphsOf(section.content))
    return map
  }, [working])

  const activeSection = working.find((section) => section.key === selected.sectionKey) ?? working[0]
  const activeParagraphs = paragraphsBySection.get(activeSection?.key ?? '') ?? []
  const activeParagraph = activeParagraphs[selected.paragraphIndex] ?? ''
  const pending = rounds.filter((round) => round.status === 'pending')
  const decided = rounds.length - pending.length
  const accepted = rounds.filter((round) => round.status === 'accepted').length
  const commented = rounds.filter((round) => round.status === 'commented').length

  const roundFor = (sectionKey: string, paragraphIndex: number): ReviewRound | undefined =>
    [...rounds]
      .reverse()
      .find((round) => round.sectionKey === sectionKey && round.paragraphIndex === paragraphIndex)

  const selectParagraph = (sectionKey: string, paragraphIndex: number): void => {
    setSelected({ sectionKey, paragraphIndex })
    const round = roundFor(sectionKey, paragraphIndex)
    if (round) setTab('chat')
  }

  const scrollTo = (sectionKey: string, paragraphIndex: number): void => {
    setSelected({ sectionKey, paragraphIndex })
    requestAnimationFrame(() => {
      const node = pageRef.current?.querySelector<HTMLElement>(
        `[data-section-key="${sectionKey}"][data-paragraph-index="${paragraphIndex}"]`
      )
      node?.scrollIntoView({ behavior: 'smooth', block: 'center' })
    })
  }

  const appendMessage = (role: StudioMessage['role'], text: string): void => {
    setMessages((current) => [
      ...current,
      { id: crypto.randomUUID(), role, text, at: new Date().toISOString() }
    ])
  }

  const notify = (scenario: 'review' | 'error' | 'complete', title: string, body: string): void => {
    const preferences = studio?.notifications
    if (!preferences?.enabled || preferences.scenarios[scenario] !== 'push') return
    if (typeof Notification === 'undefined' || Notification.permission !== 'granted') return
    try {
      new Notification(title, { body })
    } catch {
      // 通知失败不影响审阅。
    }
  }

  const revise = async (instruction: string, target = selected): Promise<void> => {
    const section = working.find((item) => item.key === target.sectionKey)
    const paragraphs = paragraphsBySection.get(target.sectionKey) ?? []
    const before = paragraphs[target.paragraphIndex]
    if (!section || !before?.trim()) {
      toast.info('先在纸面上选择一段有内容的正文。')
      return
    }
    if (!instruction.trim()) {
      toast.info('写下这一处要改什么，再让编辑生成修订。')
      return
    }
    setBusy(true)
    appendMessage('user', instruction.trim())
    const alternativeCount = Math.min(3, Math.max(0, studio?.review.alternatives ?? 0))
    const askAlternatives = alternativeCount > 0
    const preferenceLines = [
      studio?.review.verifyReferences
        ? '如改动涉及引文，只能使用原文已出现的题录信息，不要编造 DOI、作者或年份；无法确认时保留原引文并在正文中不要新增引用。'
        : '',
      studio?.review.trackIndirect
        ? '同时检查这次修改是否会影响编号、交叉引用或前后文指代；不要擅自改其他段落，但要在修订中保持这些指代自洽。'
        : ''
    ].filter(Boolean)
    try {
      const after = await runAI({
        messages: [
          {
            role: 'system',
            content: askAlternatives
              ? `你是论文审阅代理，工作方式类似 Papilot 的编辑代理。只重写用户圈定的一段，不要重写整节，不要添加原文没有的数据、引文或结论。保持原文语言与学术语气。请给出 ${alternativeCount + 1} 个真正不同、但都忠实的改法，只返回 JSON 对象 {"options":["方案一正文","方案二正文"]}，不要解释，不要 Markdown 代码块。`
              : '你是论文审阅代理，工作方式类似 Papilot 的编辑代理。只重写用户圈定的一段，不要重写整节，不要添加原文没有的数据、引文或结论。保持原文语言与学术语气；只输出修订后的段落正文，不要解释，不要 Markdown 代码块。'
          },
          {
            role: 'user',
            content: [
              `论文：${draft.title}`,
              `章节：${section.title}`,
              `圈定段落（第 ${target.paragraphIndex + 1} 段）：\n${before}`,
              `修改要求：${instruction.trim()}`,
              preferenceLines.length ? `审阅偏好：\n${preferenceLines.map((line) => `- ${line}`).join('\n')}` : '',
              `同节其他段落（仅作语气与论证衔接参考，不要改写）：\n${paragraphs
                .filter((_, index) => index !== target.paragraphIndex)
                .map((item) => `- ${short(item, 220)}`)
                .join('\n')}`
            ].join('\n\n')
          }
        ],
        temperature: askAlternatives ? 0.55 : 0.3,
        maxTokens: 4096,
        json: askAlternatives || undefined,
        metadata: { feature: 'polish', projectId, surface: 'manuscript-review' }
      })
      const raw = after.replace(/^```(?:json|markdown|text)?\s*/i, '').replace(/```\s*$/i, '').trim()
      const variants = askAlternatives ? parseRevisionOptions(after) : []
      const cleaned = variants[0] ?? raw
      if (!cleaned) {
        toast.error('模型没有返回修订文本。可以调整意见后再试。')
        return
      }
      if (askAlternatives && variants.length < 2) {
        toast.info('本次备选方案未完整返回，已使用单条修订。可以再试一次，或把备选方案设为关闭。')
      }
      const round: ReviewRound = {
        id: crypto.randomUUID(),
        sectionKey: target.sectionKey,
        paragraphIndex: target.paragraphIndex,
        seq: Math.max(0, ...rounds.map((item) => item.seq)) + 1,
        before,
        after: cleaned,
        variants: variants.length > 1 ? variants : undefined,
        instruction: instruction.trim(),
        status: 'pending',
        comment: '',
        createdAt: new Date().toISOString()
      }
      setRounds((current) => [
        ...current.filter(
          (item) =>
            !(item.sectionKey === target.sectionKey && item.paragraphIndex === target.paragraphIndex && item.status === 'pending')
        ),
        round
      ])
      appendMessage('assistant', `第 ${round.seq} 处修订已生成，等待你接受、拒绝或评论。`)
      setMode('changes')
      setComposer('')
      setTab('chat')
      notify('review', 'SciArk · 审阅就绪', `第 ${round.seq} 处修订已生成，等待你逐条接受、拒绝或评论。`)
    } catch (error) {
      if (isAborted(error)) toast.info('已停止本轮修订。')
      else {
        toast.error(error instanceof Error ? error.message : '修订失败。')
        notify('error', 'SciArk · 审阅任务出错', error instanceof Error ? error.message : '修订失败。')
      }
    } finally {
      setBusy(false)
    }
  }

  const chooseVariant = (round: ReviewRound, variant: string): void => {
    if (round.status !== 'pending') return
    setRounds((current) => current.map((item) => (item.id === round.id ? { ...item, after: variant } : item)))
  }

  const acceptRound = (round: ReviewRound): void => {
    setWorking((current) => replaceParagraph(current, round.sectionKey, round.before, round.after))
    setRounds((current) =>
      current.map((item) =>
        item.id === round.id ? { ...item, status: 'accepted', decidedAt: new Date().toISOString() } : item
      )
    )
    toast.success(`已接受第 ${round.seq} 处修订。`)
  }

  const rejectRound = (round: ReviewRound): void => {
    setRounds((current) =>
      current.map((item) =>
        item.id === round.id ? { ...item, status: 'rejected', decidedAt: new Date().toISOString() } : item
      )
    )
    toast.info(`已拒绝第 ${round.seq} 处修订，原文保持不变。`)
  }

  const commentRound = (round: ReviewRound): void => {
    setRounds((current) =>
      current.map((item) =>
        item.id === round.id ? { ...item, status: 'commented', decidedAt: new Date().toISOString() } : item
      )
    )
    setTab('chat')
    setComposer((current) => current || `关于第 ${round.seq} 处修订：`)
    composerRef.current?.focus()
  }

  const undoLast = (): void => {
    const last = [...rounds].reverse().find((round) => round.status !== 'pending' && round.decidedAt)
    if (!last) {
      toast.info('没有可以撤销的决定。')
      return
    }
    if (last.status === 'accepted') {
      setWorking((current) => replaceParagraph(current, last.sectionKey, last.after, last.before))
    }
    setRounds((current) =>
      current.map((item) =>
        item.id === last.id ? { ...item, status: 'pending', comment: '', decidedAt: undefined } : item
      )
    )
    toast.info(`已撤销第 ${last.seq} 处决定。`)
  }

  const acceptAll = (): void => {
    if (!pending.length) return
    setWorking((current) => {
      let next = current
      for (const round of pending) next = replaceParagraph(next, round.sectionKey, round.before, round.after)
      return next
    })
    setRounds((current) =>
      current.map((round) =>
        round.status === 'pending'
          ? { ...round, status: 'accepted', decidedAt: new Date().toISOString() }
          : round
      )
    )
    toast.success(`已接受 ${pending.length} 处待决定修订。`)
  }

  const rejectAll = (): void => {
    if (!pending.length) return
    setRounds((current) =>
      current.map((round) =>
        round.status === 'pending'
          ? { ...round, status: 'rejected', decidedAt: new Date().toISOString() }
          : round
      )
    )
    toast.info(`已拒绝 ${pending.length} 处待决定修订。`)
  }

  const sendFeedback = async (): Promise<void> => {
    const last = [...rounds]
      .reverse()
      .find((round) => round.status === 'commented' || round.status === 'rejected')
    if (!last) {
      toast.info('先对一处修订写评论或拒绝，再发送反馈。')
      return
    }
    const instruction = [
      `第 ${last.seq} 处修订的反馈：`,
      last.status === 'commented' ? `评论：${last.comment || '请根据当前上下文继续修改。'}` : '拒绝：请换一种改法。',
      `原始要求：${last.instruction}`
    ].join('\n')
    await revise(instruction, { sectionKey: last.sectionKey, paragraphIndex: last.paragraphIndex })
  }

  const saveComment = (round: ReviewRound, comment: string): void => {
    setRounds((current) => current.map((item) => (item.id === round.id ? { ...item, comment } : item)))
  }

  const applyAnnotation = (annotation: NonNullable<typeof studioAnnotations>[number]): void => {
    if (!selectionPopup) return
    const target = { sectionKey: selectionPopup.sectionKey, paragraphIndex: selectionPopup.paragraphIndex }
    setSelected(target)
    setSelectionPopup(null)
    window.getSelection()?.removeAllRanges()
    void revise(`${annotation.prompt}\n\n圈选原文：「${short(selectionPopup.quote, 420)}」`, target)
  }

  useEffect(() => {
    if (!selectionPopup) return
    const onNumber = (event: KeyboardEvent): void => {
      const element = event.target as HTMLElement | null
      if (element && ['INPUT', 'TEXTAREA', 'SELECT'].includes(element.tagName)) return
      if (event.key === '0') {
        event.preventDefault()
        setSelectionPopup(null)
        window.getSelection()?.removeAllRanges()
        return
      }
      if (!/^[1-5]$/.test(event.key)) return
      const annotation = studioAnnotations[Number(event.key) - 1]
      if (!annotation) return
      event.preventDefault()
      applyAnnotation(annotation)
    }
    window.addEventListener('keydown', onNumber)
    return () => window.removeEventListener('keydown', onNumber)
  }, [selectionPopup, studioAnnotations])

  const runSkill = (skill: (typeof studioSkills)[number]): void => {
    setSkillOpen(false)
    setSkillQuery('')
    if (!activeParagraph.trim()) {
      setComposer(skill.prompt)
      toast.info('已把技能要求写入输入框，请先在纸面选择一段正文。')
      requestAnimationFrame(() => composerRef.current?.focus())
      return
    }
    void revise(skill.prompt, selected)
  }

  const onPaperMouseUp = (): void => {
    const selection = window.getSelection()
    const quote = selection?.toString().trim() ?? ''
    if (!selection || !quote) {
      setSelectionPopup(null)
      return
    }
    let element: HTMLElement | null = selection.anchorNode
      ? (selection.anchorNode.nodeType === Node.TEXT_NODE
          ? selection.anchorNode.parentElement
          : (selection.anchorNode as HTMLElement))
      : null
    const paragraph = element?.closest<HTMLElement>('[data-section-key][data-paragraph-index]')
    if (!paragraph) return
    const rect = selection.getRangeAt(0).getBoundingClientRect()
    setSelectionPopup({
      x: Math.min(window.innerWidth - 340, Math.max(12, rect.left + rect.width / 2 - 150)),
      y: Math.min(window.innerHeight - 110, rect.bottom + 8),
      sectionKey: paragraph.dataset.sectionKey ?? '',
      paragraphIndex: Number(paragraph.dataset.paragraphIndex ?? 0),
      quote: quote.slice(0, 1200)
    })
  }

  const startNote = (popup: SelectionPopup): void => {
    setSelected({ sectionKey: popup.sectionKey, paragraphIndex: popup.paragraphIndex })
    setNoteQuote(popup.quote)
    setNoteDraft('')
    setTab('notes')
    setSelectionPopup(null)
    window.getSelection()?.removeAllRanges()
  }

  const saveNote = (): void => {
    if (!noteDraft.trim()) {
      toast.info('写下这条批注的内容。')
      return
    }
    setNotes((current) => [
      ...current,
      {
        id: crypto.randomUUID(),
        sectionKey: selected.sectionKey,
        paragraphIndex: selected.paragraphIndex,
        quote: noteQuote,
        comment: noteDraft.trim(),
        createdAt: new Date().toISOString()
      }
    ])
    setNoteQuote('')
    setNoteDraft('')
    toast.success('批注已保存，只有引用到输入框时才会发给编辑。')
  }

  const quoteNote = (note: ReviewNote): void => {
    setComposer((current) =>
      [current, `【论文批注】${note.quote ? `「${note.quote}」\n` : ''}${note.comment}`].filter(Boolean).join('\n\n')
    )
    setTab('chat')
    requestAnimationFrame(() => composerRef.current?.focus())
  }

  const removeNote = (note: ReviewNote): void => {
    setNotes((current) => current.filter((item) => item.id !== note.id))
  }

  const saveToDraft = (): void => {
    if (!accepted) {
      toast.info('接受至少一处修订后，再保存到文稿。')
      return
    }
    onSave(working)
    toast.success(`已把 ${accepted} 处接受的修订保存到文稿。`)
    notify('complete', 'SciArk · 审阅已保存', `已把 ${accepted} 处接受的修订保存到文稿。`)
  }

  const visibleSections = mode === 'changes'
    ? working.filter((section) =>
        rounds.some((round) => round.sectionKey === section.key) ||
        notes.some((note) => note.sectionKey === section.key)
      )
    : working

  return createPortal(
    <div className="mr-studio">
      <header className="mr-studio__bar">
        <button type="button" className="mr-iconbtn" onClick={onClose} aria-label="关闭审阅"><X size={16} /></button>
        <div className="mr-studio__title">
          <strong>Review</strong>
          <span>{draft.title}</span>
        </div>
        <div className="mr-studio__progress">
          <span className={pending.length ? 'is-pending' : 'is-done'}>{decided}/{rounds.length || 0}</span>
          <span>{pending.length ? `${pending.length} 处待决定` : rounds.length ? '全部已决定' : '等待第一处修订'}</span>
        </div>
        <div className="mr-modes" role="group" aria-label="审阅显示方式">
          <button type="button" className={mode === 'pdf' ? 'is-active' : ''} onClick={() => setMode('pdf')}>文稿</button>
          <button type="button" className={mode === 'changes' ? 'is-active' : ''} onClick={() => setMode('changes')}>改动</button>
        </div>
        <div className="mr-studio__actions">
          <button type="button" className={`mr-skillbtn ${skillOpen ? 'is-open' : ''}`} onClick={() => setSkillOpen((open) => !open)}>
            <MagicWand size={14} /> 技能
          </button>
          <button type="button" className="mr-batch" disabled={!pending.length} onClick={rejectAll}>拒绝全部</button>
          <button type="button" className="mr-batch is-accept" disabled={!pending.length} onClick={acceptAll}>接受全部</button>
          <button type="button" className="mr-iconbtn" disabled={!rounds.some((round) => round.decidedAt)} onClick={undoLast} title="撤销最近决定"><ArrowCounterClockwise size={15} /></button>
          <button type="button" className="mr-save" disabled={!accepted} onClick={saveToDraft}>保存到文稿{accepted ? ` · ${accepted}` : ''}</button>
        </div>
      </header>

      {skillOpen ? (
        <div className="mr-skill-menu">
          <div className="mr-skill-menu__head">
            <div><span className="eyebrow">STUDIO SKILLS</span><strong>本论文与全局技能</strong></div>
            <button type="button" onClick={() => setSkillOpen(false)} aria-label="关闭技能"><X size={14} /></button>
          </div>
          <input
            value={skillQuery}
            onChange={(event) => setSkillQuery(event.target.value)}
            placeholder="搜索技能"
            autoFocus
          />
          <div className="mr-skill-menu__list">
            {studioSkills.filter((skill) => {
              const query = skillQuery.trim().toLowerCase()
              return !query || `${skill.name} ${skill.description}`.toLowerCase().includes(query)
            }).map((skill) => (
              <button key={skill.id} type="button" className="mr-skill-menu__item" onClick={() => runSkill(skill)}>
                <Sparkle size={13} />
                <span><strong>{skill.name}</strong><small>{skill.description}</small></span>
                <em>{skill.scope === 'global' ? '全局' : '本论文'}</em>
              </button>
            ))}
            {studioSkills.length === 0 ? <p>还没有启用的技能。可在「设置 → 写作舱」中添加。</p> : null}
          </div>
          <p className="mr-skill-menu__hint">技能会以当前选段为目标生成一处修订；先在纸面选择段落效果最好。</p>
        </div>
      ) : null}

      <div className="mr-studio__body">
        <aside className="mr-queue">
          <div className="mr-queue__head">
            <span className="eyebrow">REVIEW NOTE CHOICES</span>
            <span className="mono">{rounds.length}</span>
          </div>
          <div className="mr-queue__list">
            {rounds.length ? (
              [...rounds].reverse().map((round) => (
                <button
                  key={round.id}
                  type="button"
                  className={`mr-queue__item is-${round.status}`}
                  onClick={() => scrollTo(round.sectionKey, round.paragraphIndex)}
                >
                  <span className={`mr-queue__dot is-${round.status}`} />
                  <span className="mr-queue__num">Change {round.seq}</span>
                  <span className="mr-queue__snippet">{short(round.instruction, 72)}</span>
                  <span className="mr-queue__where">
                    {working.find((section) => section.key === round.sectionKey)?.title ?? round.sectionKey}
                  </span>
                </button>
              ))
            ) : (
              <p className="mr-queue__empty">还没有修订。选中一段正文，在右侧写下要求。</p>
            )}
          </div>
          <div className="mr-queue__head mr-queue__head--notes">
            <span className="eyebrow">MY NOTES</span>
            <span className="mono">{notes.length}</span>
          </div>
          <div className="mr-queue__list">
            {notes.length ? notes.map((note, index) => (
              <button
                key={note.id}
                type="button"
                className="mr-queue__note"
                onClick={() => scrollTo(note.sectionKey, note.paragraphIndex)}
              >
                <span className="mr-queue__note-index">{index + 1}</span>
                <span>{short(note.comment, 64)}</span>
              </button>
            )) : <p className="mr-queue__empty">在纸面上选中文字，添加一条批注。</p>}
          </div>
          <div className="mr-queue__sections">
            <span className="eyebrow">MANUSCRIPT</span>
            {working.map((section, index) => (
              <button
                key={section.key}
                type="button"
                className={section.key === activeSection?.key ? 'is-active' : ''}
                onClick={() => {
                  setSelected({ sectionKey: section.key, paragraphIndex: 0 })
                  scrollTo(section.key, 0)
                }}
              >
                <span>{String(index + 1).padStart(2, '0')}</span>
                {section.title}
              </button>
            ))}
          </div>
        </aside>

        <main className="mr-canvas" ref={pageRef}>
          <div className="mr-page" onMouseUp={onPaperMouseUp}>
            <div className="mr-page__kicker">MANUSCRIPT · {draft.title}</div>
            {visibleSections.length ? visibleSections.map((section, sectionOrder) => {
              const paragraphs = paragraphsBySection.get(section.key) ?? []
              const sectionRounds = rounds.filter((round) => round.sectionKey === section.key)
              return (
                <section key={section.key} className="mr-page__section">
                  <div className="mr-page__section-head">
                    <span className="mono">{String(sectionOrder + 1).padStart(2, '0')}</span>
                    <h2>{section.title}</h2>
                    <span className="mono">{section.wordCount.toLocaleString('zh-CN')} 字</span>
                  </div>
                  {paragraphs.length ? paragraphs.map((paragraph, paragraphIndex) => {
                    const round = roundFor(section.key, paragraphIndex)
                    const sectionNotes = notes.filter(
                      (note) => note.sectionKey === section.key && note.paragraphIndex === paragraphIndex
                    )
                    const displayText =
                      round?.status === 'accepted' ? round.after : round?.status === 'rejected' || round?.status === 'commented' ? round.before : paragraph
                    const isSelected = selected.sectionKey === section.key && selected.paragraphIndex === paragraphIndex
                    const changeVisible = round && (round.status !== 'accepted' || mode === 'pdf')
                    return (
                      <div
                        key={`${section.key}-${paragraphIndex}-${displayText.slice(0, 20)}`}
                        className={`mr-block ${isSelected ? 'is-selected' : ''} ${round ? `has-change is-${round.status}` : ''}`}
                        data-section-key={section.key}
                        data-paragraph-index={paragraphIndex}
                        onClick={() => selectParagraph(section.key, paragraphIndex)}
                      >
                        {round && changeVisible ? (
                          <div className={`mr-changebar is-${round.status}`}>
                            <span className="mr-changebar__num">Change {round.seq}</span>
                            <span className="mr-changebar__where">{section.title} · 第 {sectionOrder + 1} 页</span>
                            {round.status === 'pending' ? (
                              <div className="mr-changebar__actions">
                                <button type="button" className="mr-accept" onClick={(event) => { event.stopPropagation(); acceptRound(round) }}><Check size={12} /> 接受</button>
                                <button type="button" className="mr-reject" onClick={(event) => { event.stopPropagation(); rejectRound(round) }}><X size={12} /> 拒绝</button>
                                <button type="button" className="mr-comment" onClick={(event) => { event.stopPropagation(); commentRound(round) }}><ChatCircleText size={12} /> 评论</button>
                                <button type="button" className="mr-source" onClick={(event) => { event.stopPropagation(); setSourceRound(round) }}><FileText size={12} /> 源</button>
                              </div>
                            ) : (
                              <StatusMark status={round.status} />
                            )}
                          </div>
                        ) : null}
                        {round?.status === 'pending' ? (
                          <div className="mr-diff">
                            <div className="mr-diff__band is-before">
                              <span>BEFORE</span>
                              <DiffText segments={beforeSegments(round.before, round.after)} kind="before" />
                            </div>
                            <div className="mr-diff__band is-after">
                              <span>AFTER</span>
                              <DiffText segments={afterSegments(round.before, round.after)} kind="after" />
                            </div>
                            {(round.variants?.length ?? 0) > 1 ? (
                              <div className="mr-variants">
                                <span>备选</span>
                                {round.variants!.map((variant, index) => (
                                  <button
                                    key={index}
                                    type="button"
                                    className={variant === round.after ? 'is-active' : ''}
                                    onClick={(event) => { event.stopPropagation(); chooseVariant(round, variant) }}
                                  >
                                    方案 {index + 1}
                                  </button>
                                ))}
                              </div>
                            ) : null}
                            {affectedCount(round, working) > 0 ? (
                              <div className="mr-diff__affects">影响 {affectedCount(round, working)} 处 · 仅当前修订会被接受</div>
                            ) : null}
                          </div>
                        ) : (
                          <p className="mr-paragraph-text">{displayText}</p>
                        )}
                        <div className="mr-block__foot">
                          {sectionNotes.length ? (
                            <span className="mr-note-tags">
                              {sectionNotes.map((note) => (
                                <button
                                  key={note.id}
                                  type="button"
                                  className="mr-note-tag"
                                  title={note.comment}
                                  onClick={(event) => { event.stopPropagation(); setTab('notes'); setSelected({ sectionKey: note.sectionKey, paragraphIndex: note.paragraphIndex }) }}
                                >
                                  {notes.indexOf(note) + 1}
                                </button>
                              ))}
                            </span>
                          ) : null}
                          {isSelected ? <span className="mr-block__selected">已选这一段 · 右侧写修改要求</span> : null}
                          {round ? <span className="mr-block__changed">{countChangedWords(round.before, round.after)} 个词有变化</span> : null}
                        </div>
                      </div>
                    )
                  }) : <p className="mr-page__empty">这一节还没有正文。</p>}
                  {sectionRounds.length ? (
                    <div className="mr-page__section-foot">
                      {sectionRounds.filter((round) => round.status !== 'pending').length} 处已决定 · 历史可在右侧查看
                    </div>
                  ) : null}
                </section>
              )
            }) : <p className="mr-page__empty">改动视图里还没有修订或批注。</p>}
          </div>
        </main>

        <aside className="mr-side">
          <div className="mr-side__tabs">
            <button type="button" className={tab === 'chat' ? 'is-active' : ''} onClick={() => setTab('chat')}>对话</button>
            <button type="button" className={tab === 'notes' ? 'is-active' : ''} onClick={() => setTab('notes')}>批注 {notes.length ? `· ${notes.length}` : ''}</button>
            <button type="button" className={tab === 'history' ? 'is-active' : ''} onClick={() => setTab('history')}>历史</button>
          </div>

          {sourceRound ? (
            <div className="mr-source-panel">
              <div className="mr-source-panel__head">
                <span>第 {sourceRound.seq} 处 · 段落源文本</span>
                <button type="button" onClick={() => setSourceRound(null)}><X size={13} /></button>
              </div>
              <pre>{sourceRound.before}</pre>
            </div>
          ) : null}

          {tab === 'chat' ? (
            <>
              <div className="mr-chat">
                {messages.map((message) => (
                  <div key={message.id} className={`mr-chat__msg is-${message.role}`}>
                    <span className="mr-chat__who">{message.role === 'user' ? '你' : '编辑代理'}</span>
                    <p>{message.text}</p>
                  </div>
                ))}
                {busy ? (
                  <div className="mr-chat__msg is-assistant is-busy">
                    <span className="mr-chat__who">编辑代理</span>
                    <p><CircleNotch className="spin" size={13} /> 正在阅读证据与选段…</p>
                  </div>
                ) : null}
              </div>
              <div className="mr-side__decision">
                <div className="mr-side__decision-head">
                  <span>当前选段</span>
                  <b>{activeSection?.title} · 第 {selected.paragraphIndex + 1} 段</b>
                </div>
                <p>{activeParagraph ? short(activeParagraph, 130) : '先在纸面上选择一段正文。'}</p>
                {commented ? (
                  <button type="button" className="mr-feedback" onClick={() => void sendFeedback()}>
                    <ChatCircleText size={13} /> 发送评论/拒绝反馈 · {commented}
                  </button>
                ) : null}
              </div>
              <div className="mr-composer">
                <textarea
                  ref={composerRef}
                  value={composer}
                  onChange={(event) => setComposer(event.currentTarget.value)}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter' && !event.shiftKey) {
                      event.preventDefault()
                      if (!busy && composer.trim()) void revise(composer)
                    }
                  }}
                  placeholder="输入修改要求，或引用一条批注…（Enter 发送，Shift+Enter 换行）"
                  rows={3}
                />
                <div className="mr-composer__bar">
                  <span className="mr-model">{model}</span>
                  <button type="button" className="mr-send" disabled={busy || !composer.trim()} onClick={() => void revise(composer)}>
                    {busy ? <CircleNotch className="spin" size={14} /> : <PaperPlaneTilt size={14} />}
                  </button>
                </div>
              </div>
            </>
          ) : null}

          {tab === 'notes' ? (
            <div className="mr-notes">
              <div className="mr-notes__editor">
                <div className="mr-notes__head">
                  <span><PencilSimple size={13} /> 新批注</span>
                  {noteQuote ? <button type="button" onClick={() => setNoteQuote('')}>清除引用</button> : null}
                </div>
                {noteQuote ? <blockquote>{short(noteQuote, 180)}</blockquote> : <p className="mr-notes__hint">在纸面上选中文字后，这里会出现引用。批注只保存在本轮，引用到输入框才会发给编辑。</p>}
                <textarea value={noteDraft} onChange={(event) => setNoteDraft(event.currentTarget.value)} rows={3} placeholder="这条批注要提醒什么？" />
                <button type="button" className="mr-primary" disabled={!noteDraft.trim()} onClick={saveNote}>保存批注</button>
              </div>
              <div className="mr-notes__list">
                {notes.length ? notes.map((note, index) => (
                  <article key={note.id} className="mr-note-card">
                    <div className="mr-note-card__head">
                      <span className="mr-note-tag">{index + 1}</span>
                      <span>{new Date(note.createdAt).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })}</span>
                      <button type="button" onClick={() => removeNote(note)} title="删除批注"><Trash size={12} /></button>
                    </div>
                    {note.quote ? <blockquote>{short(note.quote, 160)}</blockquote> : null}
                    <p>{note.comment}</p>
                    <button type="button" className="mr-quote" onClick={() => quoteNote(note)}><Quotes size={12} /> 引用到输入框</button>
                  </article>
                )) : <p className="mr-queue__empty">还没有批注。</p>}
              </div>
            </div>
          ) : null}

          {tab === 'history' ? (
            <div className="mr-history">
              <p className="mr-history__hint">只有被接受的修订会写入文稿；历史轮次只读。撤销最近决定可让修订回到待决定。</p>
              {rounds.length ? [...rounds].reverse().map((round) => (
                <article key={round.id} className={`mr-history__item is-${round.status}`}>
                  <div className="mr-history__head">
                    <span>Change {round.seq}</span>
                    <StatusMark status={round.status} />
                  </div>
                  <p className="mr-history__instruction">{round.instruction}</p>
                  <div className="mr-history__diff">
                    <span>BEFORE</span>
                    <p>{short(round.before, 220)}</p>
                  </div>
                  <div className="mr-history__diff is-after">
                    <span>AFTER</span>
                    <p>{short(round.after, 220)}</p>
                  </div>
                  {round.comment ? <p className="mr-history__comment">评论：{round.comment}</p> : null}
                </article>
              )) : <p className="mr-queue__empty">还没有审阅历史。</p>}
            </div>
          ) : null}
        </aside>
      </div>

      {selectionPopup ? (
        <div className="mr-selection-pop" style={{ left: selectionPopup.x, top: selectionPopup.y }}>
          <div className="mr-selection-pop__head">
            <span>对选中文字执行</span>
            <span>{selectionPopup.quote.length} 字</span>
          </div>
          <div className="mr-selection-wheel">
            {studioAnnotations.slice(0, 5).map((annotation, index) => (
              <button key={annotation.id} type="button" title={annotation.prompt} onClick={() => applyAnnotation(annotation)}>
                <em>{index + 1}</em>
                <span>{annotation.label}</span>
              </button>
            ))}
            <button type="button" className="is-note" onClick={() => startNote(selectionPopup)}>
              <em>0</em>
              <span><PencilSimple size={11} /> 批注</span>
            </button>
          </div>
          <p>数字键 1–5 直接执行；0/Esc 取消。</p>
        </div>
      ) : null}
    </div>,
    document.body
  )
}
