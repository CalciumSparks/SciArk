import { useEffect, useMemo, useRef, useState } from 'react'
import * as DropdownMenu from '@radix-ui/react-dropdown-menu'
import {
  ArrowClockwise,
  ArrowRight,
  ArrowsLeftRight,
  Check,
  ClipboardText,
  ClockCounterClockwise,
  DownloadSimple,
  FileArrowUp,
  FileText,
  ListBullets,
  Notebook,
  PencilSimple,
  Play,
  Sparkle,
  TextAa,
  TreeStructure,
  Warning,
  X
} from '@phosphor-icons/react'
import type {
  AnalysisRecord,
  ChartArtifact,
  Draft,
  DraftSection,
  DraftVersion,
  EvolutionContext,
  ExperimentPlan,
  HumanizerTrace,
  Note,
  Paper,
  PaperTemplate,
  PaperTemplatePlan,
  WorkflowRun
} from '@shared/types'
import { buildDraftMessages, buildPolishMessages, buildReviewerMessages } from '@shared/prompts'
import { ManuscriptReview } from '@/components/writing/ManuscriptReview'
import { LongformStudio } from '@/components/writing/LongformStudio'
import { LatexPreview } from '@/components/writing/LatexPreview'
import { FlowingAssistant } from '@/components/writing/FlowingAssistant'
import { VcsPanel } from '@/components/writing/VcsPanel'
import { citationsToReferenceNumbers, normalizeSectionCitations, stripAbstractCitations } from '@shared/citations'
import { enforceTemplateSectionOutput as enforceTemplateOutput, figurePlaceholder, templateSectionContext } from '@shared/templatePlan'
import { defaultLatexSource, latexTemplateById, latexToSections } from '@shared/latexTemplates'
import { formatCitationList } from '@/lib/citations'
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { startAI, isAborted, type AIStreamHandle } from '@/lib/ai'
import { startHumanize, type HumanizeResult } from '@/lib/humanizer'
import { copyToClipboard } from '@/lib/clipboard'
import { toast } from '@/store/toast'
import { PageHead } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { Modal } from '@/components/ui/Modal'
import { Tabs } from '@/components/ui/Tabs'
import { AgentBadge } from '@/components/ui/AgentBadge'
import { Markdown } from '@/components/ui/Markdown'
import { EmptyState } from '@/components/ui/Field'
import { cx, formatDate, timeAgo, wordCount } from '@/lib/format'
import { TemplateModal } from './TemplateModal'
import { TemplatePlanModal } from './TemplatePlanModal'

const DEFAULT_SECTION_KEYS = [
  ['abstract', '摘要'],
  ['introduction', '引言'],
  ['literature', '文献综述'],
  ['methods', '方法'],
  ['results', '结果'],
  ['discussion', '讨论'],
  ['conclusion', '结论'],
  ['references', '参考文献']
] as const

const QUICK_ACTIONS = [
  { id: 'polish', label: '学术润色', icon: <TextAa size={13} /> },
  { id: 'concise', label: '压缩', icon: <ArrowRight size={13} /> },
  { id: 'expand', label: '展开论证', icon: <ListBullets size={13} /> },
  { id: 'logic', label: '逻辑检查', icon: <ArrowClockwise size={13} /> },
  { id: 'academic', label: '提升语气', icon: <PencilSimple size={13} /> },
  { id: 'english', label: '英文摘要', icon: <Notebook size={13} /> }
] as const

type AssistantMode = 'compose' | 'polish' | 'custom' | 'review' | 'fill'

interface HumanizerView {
  status: 'idle' | 'running' | 'done' | 'error'
  issues: string[]
  lesson: string
  beforeHits: number | null
  afterHits: number | null
  note?: string
  meta?: HumanizerTrace
}

interface WritingContext {
  review?: string
  experiment?: string
  analysis?: string
  charts?: string
  notes?: string
  papers: Paper[]
}

function normalizeSectionTitle(title: string): string {
  return title
    .toLowerCase()
    .replace(/^\s*\d+(?:\.\d+)*[.、)）]?\s*/u, '')
    .replace(/[\s:：·\-—_/\\（）()【】[\]]+/gu, '')
    .trim()
}

function sectionKeyFromTemplate(title: string, index: number): string {
  const alias: Record<string, string> = {
    摘要: 'abstract',
    abstract: 'abstract',
    关键词: 'keywords',
    keywords: 'keywords',
    引言: 'introduction',
    introduction: 'introduction',
    背景: 'introduction',
    文献综述: 'literature',
    文献回顾: 'literature',
    'literature review': 'literature',
    方法: 'methods',
    方法学: 'methods',
    methods: 'methods',
    methodology: 'methods',
    结果: 'results',
    results: 'results',
    讨论: 'discussion',
    discussion: 'discussion',
    结论: 'conclusion',
    conclusion: 'conclusion',
    参考文献: 'references',
    references: 'references',
    bibliography: 'references'
  }
  const normalized = normalizeSectionTitle(title)
  return alias[normalized] ?? alias[normalized.replace(/\s+/g, '')] ?? `tpl-${index + 1}`
}

function createDraft(projectId: string, title: string, papers: Paper[]): Draft {
  const stamp = new Date().toISOString()
  const references = papers.length ? formatCitationList(papers) : ''
  return {
    id: crypto.randomUUID(),
    projectId,
    title: `${title}（初稿）`,
    sections: DEFAULT_SECTION_KEYS.map(([key, name]) => ({
      key,
      title: name,
      content: key === 'references' ? references : '',
      wordCount: key === 'references' ? wordCount(references) : 0
    })),
    createdAt: stamp,
    updatedAt: stamp
  }
}

function referenceEntryCount(content: string): number {
  return content.split('\n').filter((line) => /^\[\d+\]\s+\S/.test(line.trim())).length
}

/** The references section is derived from the current project library. Keep it
 * in lockstep with `[Pn]` ids before any export; a stale 79-entry list against
 * 91 papers turns `[P13]` into the wrong bibliography item. */
function synchronizeReferences(sections: DraftSection[], papers: Paper[]): DraftSection[] {
  const reference = formatCitationList(papers)
  if (!reference) return sections
  return sections.map((section) =>
    section.key === 'references'
      ? { ...section, content: reference, wordCount: wordCount(reference) }
      : section
  )
}

function draftMarkdown(draft: Draft, projectTitle: string, papers?: Paper[]): string {
  const sections = papers ? synchronizeReferences(draft.sections, papers) : draft.sections
  return `# ${projectTitle}

${sections
    .filter((section) => section.content.trim())
    .map((section) => `## ${section.title}\n\n${section.content.trim()}`)
    .join('\n\n')}
`
}

function stripInlineMarkdown(text: string, paperCount?: number): string {
  return citationsToReferenceNumbers(
    text
      .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
      .replace(/[*_`>#]/g, ''),
    paperCount
  )
}

export function WritingPage(): React.JSX.Element {
  const project = useActiveProject()
  const intent = useAppStore((s) => s.intent)
  const clearIntent = useAppStore((s) => s.clearIntent)
  const setPage = useAppStore((s) => s.setPage)
  const hasKey = useAppStore((s) => Boolean(s.settings?.ai.hasApiKey))
  const [draft, setDraft] = useState<Draft | null>(null)
  const [sectionIndex, setSectionIndex] = useState(0)
  const [loading, setLoading] = useState(true)
  const [saveState, setSaveState] = useState<'saved' | 'saving' | 'dirty' | 'error'>('saved')
  const [view, setView] = useState<'edit' | 'preview' | 'latex' | 'typeset'>('typeset')
  const [papers, setPapers] = useState<Paper[]>([])
  const [runs, setRuns] = useState<WorkflowRun[]>([])
  const [experiments, setExperiments] = useState<ExperimentPlan[]>([])
  const [analyses, setAnalyses] = useState<AnalysisRecord[]>([])
  const [charts, setCharts] = useState<ChartArtifact[]>([])
  const [notes, setNotes] = useState<Note[]>([])
  const [assistantTab, setAssistantTab] = useState<'edit' | 'evidence'>('edit')
  const [style, setStyle] = useState('严谨实证 · 中文核心期刊')
  const [customInstruction, setCustomInstruction] = useState('')
  const [aiBusy, setAiBusy] = useState(false)
  const [aiOutput, setAiOutput] = useState('')
  const [aiMode, setAiMode] = useState<AssistantMode>('compose')
  const [aiLabel, setAiLabel] = useState('')
  const [aiError, setAiError] = useState('')
  const [snapshotOpen, setSnapshotOpen] = useState(false)
  const [versions, setVersions] = useState<DraftVersion[]>([])
  const [versionsLoading, setVersionsLoading] = useState(false)
  const [creating, setCreating] = useState(false)
  const [documentTitle, setDocumentTitle] = useState('')
  const [editorSelection, setEditorSelection] = useState<{ start: number; end: number; text: string }>({ start: 0, end: 0, text: '' })
  const [sourceAtRequest, setSourceAtRequest] = useState('')
  const [evolutionContext, setEvolutionContext] = useState<EvolutionContext | null>(null)
  const [humanizer, setHumanizer] = useState<HumanizerView>({ status: 'idle', issues: [], lesson: '', beforeHits: null, afterHits: null })
  const [templateOpen, setTemplateOpen] = useState(false)
  const [reviewOpen, setReviewOpen] = useState(false)
  const [longformOpen, setLongformOpen] = useState(false)
  const [flowingOpen, setFlowingOpen] = useState(false)
  const [planOpen, setPlanOpen] = useState(false)
  const editorRef = useRef<HTMLTextAreaElement | null>(null)
  const latexEditorRef = useRef<HTMLTextAreaElement | null>(null)
  const cancelRef = useRef<(() => void) | null>(null)
  const variationKeyRef = useRef('')
  const attemptRef = useRef(0)
  const saveTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const draftRef = useRef<Draft | null>(null)
  const dirtyRef = useRef(false)
  const latexSyncRef = useRef(true)
  const learnedRef = useRef(false)

  const activeSection = draft?.sections[sectionIndex] ?? null
  const activeLatexTemplate = useMemo(() => latexTemplateById(draft?.templateId), [draft?.templateId])
  const latexSource = useMemo(
    () => (draft ? draft.latexSource ?? defaultLatexSource(draft, activeLatexTemplate.id, papers.length) : ''),
    [draft, activeLatexTemplate.id, papers.length]
  )
  const writingAssets = useMemo(
    () => notes.filter((note) => note.tags.includes('writing-asset')),
    [notes]
  )

  const insertWritingAsset = (note: Note): void => {
    if (!draft || !activeSection) {
      toast.info('先创建或选择文稿章节。')
      return
    }
    const nextContent = [activeSection.content.trim(), note.content.trim()].filter(Boolean).join('\n\n')
    const nextSections = draft.sections.map((section, index) =>
      index === sectionIndex ? { ...section, content: nextContent, wordCount: wordCount(nextContent) } : section
    )
    markDirty({ ...draft, sections: nextSections })
    toast.success(`已把「${note.title}」插入「${activeSection.title}」。`)
  }

  useEffect(() => {
    draftRef.current = draft
  }, [draft])

  useEffect(() => {
    return () => {
      if (saveTimer.current) clearTimeout(saveTimer.current)
      const pending = draftRef.current
      if (dirtyRef.current && pending && project) {
        void getAPI().drafts.save(project.id, pending)
      }
    }
  }, [project?.id])

  const loadContext = async (): Promise<void> => {
    if (!project) return
    try {
      const [nextPapers, nextRuns, nextExperiments, nextAnalyses, nextCharts, nextNotes] = await Promise.all([
        getAPI().papers.list(project.id),
        getAPI().workflows.list(project.id),
        getAPI().experiments.list(project.id),
        getAPI().analyses.list(project.id),
        getAPI().charts.list(project.id),
        getAPI().notes.list(project.id)
      ])
      setPapers(nextPapers)
      setRuns(nextRuns)
      setExperiments(nextExperiments)
      setAnalyses(nextAnalyses)
      setCharts(nextCharts)
      setNotes(nextNotes)
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const loadDraft = async (): Promise<void> => {
    if (!project) return
    setLoading(true)
    try {
      const drafts = await getAPI().drafts.list(project.id)
      if (drafts[0]) {
        const full = await getAPI().drafts.get(project.id, drafts[0].id)
        setDraft(full)
        draftRef.current = full
        setDocumentTitle(full?.title ?? '')
        setSaveState('saved')
      }
      await loadContext()
      const target = intent?.target
      if (target === 'review') setAssistantTab('evidence')
      clearIntent()
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void loadDraft()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project?.id])

  useEffect(() => {
    const onKey = (event: KeyboardEvent): void => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
        event.preventDefault()
        if (draft) void saveDraft(draft, false)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [draft])

  if (!project) return <div className="page" />

  const context: WritingContext = {
    review: runs.find((run) => run.kind === 'literature-review' && run.status === 'done')?.output,
    experiment: experiments[0]
      ? JSON.stringify({
          title: experiments[0].title,
          designType: experiments[0].designType,
          hypothesis: experiments[0].hypothesis,
          variables: experiments[0].variables,
          groups: experiments[0].groups,
          sampleSize: experiments[0].sampleSize,
          protocol: experiments[0].protocol,
          analysisPlan: experiments[0].analysisPlan
        })
      : undefined,
    analysis: analyses.length ? JSON.stringify(analyses.slice(0, 3).map((a) => ({ title: a.title, results: a.results }))) : undefined,
    charts: charts.length ? charts.map((chart) => `${chart.title}：${chart.caption}`).join('\n') : undefined,
    notes: notes.filter((n) => n.tags.includes('数据解读') || n.sourceType === 'note').slice(0, 5).map((n) => `${n.title}\n${n.content}`).join('\n\n'),
    papers
  }

  const startDraft = async (): Promise<void> => {
    setCreating(true)
    try {
      const base = createDraft(project.id, project.title, papers)
      const next: Draft = { ...base, latexSource: defaultLatexSource(base, undefined, papers.length) }
      const saved = await getAPI().drafts.save(project.id, next)
      setDraft(saved)
      draftRef.current = saved
      setDocumentTitle(saved.title)
      setSectionIndex(1)
      if (!['writing', 'done'].includes(project.stage)) {
        const updated = await getAPI().projects.update(project.id, { stage: 'writing' })
        useAppStore.setState({ projects: useAppStore.getState().projects.map((p) => (p.id === updated.id ? updated : p)) })
      }
      toast.success('文稿与章节结构已建立。')
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setCreating(false)
    }
  }

  const saveDraft = async (value: Draft, silent = false): Promise<void> => {
    if (!project) return
    if (latexSyncRef.current) {
      value = { ...value, latexSource: defaultLatexSource(value, activeLatexTemplate.id, papers.length) }
    }
    if (saveTimer.current) {
      clearTimeout(saveTimer.current)
      saveTimer.current = null
    }
    setSaveState('saving')
    const savedSignature = JSON.stringify({ title: value.title, sections: value.sections, latexSource: value.latexSource ?? '' })
    try {
      const saved = await getAPI().drafts.save(project.id, value)
      const latest = draftRef.current
      if (latest && JSON.stringify({ title: latest.title, sections: latest.sections, latexSource: latest.latexSource ?? '' }) === savedSignature) {
        dirtyRef.current = false
        draftRef.current = saved
        setDraft((current) => (current && current.id === saved.id ? saved : current))
        setSaveState('saved')
      } else {
        setSaveState('dirty')
      }
      if (!silent) toast.success('文稿已保存。')
    } catch (err) {
      setSaveState('error')
      if (!silent) toast.error(readableError(err))
    }
  }

  const scheduleSave = (next: Draft): void => {
    dirtyRef.current = true
    draftRef.current = next
    setDraft(next)
    setSaveState('dirty')
    if (saveTimer.current) clearTimeout(saveTimer.current)
    saveTimer.current = setTimeout(() => {
      const latest = draftRef.current
      if (latest) void saveDraft(latest, true)
    }, 900)
  }

  const markDirty = (next: Draft, syncLatex = true): void => {
    // Do the LaTeX mirror rebuild when the debounced save lands, not on every
    // keystroke. Section edits opt in; LaTeX-tab edits opt out explicitly.
    latexSyncRef.current = syncLatex
    scheduleSave(next)
  }

  const updateSection = (content: string): void => {
    if (!draft || !activeSection) return
    const nextSections = draft.sections.map((section, index) =>
      index === sectionIndex ? { ...section, content, wordCount: wordCount(content) } : section
    )
    markDirty({ ...draft, sections: nextSections })
  }

  const updateSectionTitle = (title: string): void => {
    if (!draft || !activeSection) return
    const nextSections = draft.sections.map((section, index) => (index === sectionIndex ? { ...section, title } : section))
    markDirty({ ...draft, sections: nextSections })
  }

  const updateLatex = (source: string): void => {
    if (!draft) return
    markDirty({ ...draft, latexSource: source }, false)
  }

  const insertFlowingText = (fragment: string): void => {
    const editor = view === 'typeset' || view === 'latex' ? latexEditorRef.current : editorRef.current
    if (editor) {
      const start = editor.selectionStart ?? editor.value.length
      const end = editor.selectionEnd ?? start
      const next = `${editor.value.slice(0, start)}${fragment}${editor.value.slice(end)}`
      if (view === 'typeset' || view === 'latex') updateLatex(next)
      else updateSection(next)
      requestAnimationFrame(() => {
        editor.focus()
        editor.setSelectionRange(start + fragment.length, start + fragment.length)
      })
      return
    }
    if (view === 'typeset' || view === 'latex') updateLatex(`${latexSource}${fragment}`)
    else if (activeSection) updateSection(`${activeSection.content}${fragment}`)
  }

  const regenerateLatex = (): void => {
    if (!draft) return
    markDirty({ ...draft, latexSource: defaultLatexSource(draft, activeLatexTemplate.id, papers.length) })
    toast.success(`已按「${activeLatexTemplate.name}」模板从章节重新生成 LaTeX。`)
  }

  const syncSectionsFromLatex = (): void => {
    if (!draft) return
    const sections = latexToSections(latexSource)
    if (!sections.length) {
      toast.error('没有识别到 \\section{…}；请保留章节命令后再同步。')
      return
    }
    markDirty({ ...draft, sections, latexSource }, false)
    setSectionIndex(0)
    toast.success(`已从 LaTeX 同步 ${sections.length} 个章节；可切回「编辑」逐节检查。`)
  }

  const switchSection = (index: number): void => {
    if (!draft) return
    if (dirtyRef.current) void saveDraft(draft, true)
    setSectionIndex(index)
    setView('edit')
  }

  const insertReferences = (): void => {
    if (!draft) return
    const reference = formatCitationList(papers)
    if (!reference) {
      toast.info('文献库为空，暂时没有可插入的题录。')
      return
    }
    const index = draft.sections.findIndex((section) => section.key === 'references')
    if (index < 0) return
    const nextSections = draft.sections.map((section, i) =>
      i === index ? { ...section, content: reference, wordCount: wordCount(reference) } : section
    )
    markDirty({ ...draft, sections: nextSections })
    setSectionIndex(index)
    toast.success('已将文献库题录按 GB/T 7714 近似格式写入参考文献。')
  }

  const captureSelection = (): { start: number; end: number; text: string } => {
    const el = editorRef.current
    if (!el || !activeSection) return { start: 0, end: 0, text: '' }
    const start = el.selectionStart
    const end = el.selectionEnd
    return { start, end, text: activeSection.content.slice(start, end) }
  }

  const runAssistant = async (mode: AssistantMode, label: string): Promise<void> => {
    if (!draft || !activeSection) return
    if (!hasKey) {
      toast.info('编辑动作需要连接 AI 引擎。')
      return
    }
    if (mode !== 'compose' && !activeSection.content.trim() && mode !== 'review') {
      toast.info('当前章节还没有文字。可以先用“从项目起草本节”。')
      return
    }
    const selection = mode === 'review' || mode === 'compose' ? { start: 0, end: 0, text: '' } : captureSelection()
    const variationKey = `${mode}|${activeSection.key}|${mode === 'custom' ? customInstruction.trim() : ''}`
    if (variationKey !== variationKeyRef.current) {
      variationKeyRef.current = variationKey
      attemptRef.current = 0
    }
    attemptRef.current += 1
    const variation = attemptRef.current
    setEditorSelection(selection)
    setSourceAtRequest(activeSection.content)
    setAiBusy(true)
    setAiError('')
    setAiOutput('')
    setHumanizer({ status: 'idle', issues: [], lesson: '', beforeHits: null, afterHits: null })
    learnedRef.current = false
    setAiMode(mode)
    setAiLabel(label)
    setAssistantTab('edit')

    let experience = evolutionContext?.content ?? ''
    try {
      const nextContext = await getAPI().evolution.context('editor')
      setEvolutionContext(nextContext)
      experience = nextContext.content
    } catch {
      // Experience is an enhancement, never a precondition for writing.
    }

    const evidence = {
      review: context.review,
      experiment: context.experiment,
      analysis: context.analysis,
      notes: context.notes,
      papers
    }
    let handle: AIStreamHandle
    if (mode === 'review') {
      const fullText = draftMarkdown(draft, project.title, papers)
      handle = startAI({
        messages: buildReviewerMessages({ text: fullText, question: project.question }),
        agentId: 'reviewer',
        maxTokens: 8192,
        onDelta: (_chunk, full) => setAiOutput(full)
      })
    } else if (mode === 'compose') {
      handle = startAI({
        messages: buildDraftMessages({
          question: project.question,
          target: activeSection.title,
          style,
          papers,
          reviewText: context.review,
          experimentText: context.experiment,
          analysisText: context.analysis,
          chartCaptions: context.charts,
          notes: context.notes,
          existingDraft: activeSection.content,
          experience,
          templateContext: draft.templatePlan
            ? templateSectionContext(draft.templatePlan, activeSection.key, activeSection.title)
            : undefined
        }),
        agentId: 'editor',
        temperature: 0.4,
        maxTokens: 8192,
        onDelta: (_chunk, full) => setAiOutput(full)
      })
    } else if (mode === 'fill') {
      handle = startAI({
        messages: buildPolishMessages({
          text: activeSection.content,
          mode: 'custom',
          venue: style,
          instruction:
            '先逐篇阅读所附文献摘要，归纳这些研究实际采用的设计、样本、测量与纳入/排除标准；再用归纳结果补全本节所有【待补充：…】项，引用处标注 [Pn]。若是在写作者自己的方案，可由文献支持的部分写成具体内容，无法由文献确定的部分用【建议：…】标注，不要保留【待补充】。不得编造样本量、统计值、伦理批号或具体文献结论。',
          experience,
          variation,
          evidence,
          allowPlaceholderFill: true
        }),
        agentId: 'editor',
        temperature: 0.5,
        maxTokens: 8192,
        onDelta: (_chunk, full) => setAiOutput(full)
      })
    } else if (mode === 'custom') {
      const instruction = customInstruction.trim()
      if (!instruction) {
        setAiBusy(false)
        toast.info('先写下修改要求。')
        return
      }
      handle = startAI({
        messages: buildPolishMessages({
          text: selection.text || activeSection.content,
          mode: 'custom',
          venue: style,
          instruction,
          experience,
          variation,
          evidence,
          allowPlaceholderFill: /待补充|补充|补全|完善/.test(instruction)
        }),
        agentId: 'editor',
        temperature: 0.75,
        maxTokens: 8192,
        onDelta: (_chunk, full) => setAiOutput(full)
      })
    } else {
      handle = startAI({
        messages: buildPolishMessages({
          text: selection.text || activeSection.content,
          mode,
          venue: style,
          experience,
          variation,
          evidence
        }),
        agentId: 'editor',
        temperature: 0.6,
        maxTokens: 8192,
        onDelta: (_chunk, full) => setAiOutput(full)
      })
    }
    cancelRef.current = () => handle.cancel()
    const canonical = (text: string): string => {
      if (mode === 'review') return text
      const normalized = normalizeSectionCitations(text, papers.length)
      return activeSection.key === 'abstract' ? stripAbstractCitations(normalized) : normalized
    }
    try {
      const first = await handle.promise
      const firstEnforced = mode === 'review'
        ? { text: first, addedSlots: 0, droppedForeignSections: false }
        : enforceTemplateOutput(first, activeSection, draft.templatePlan)
      setAiOutput(canonical(firstEnforced.text))
      if (firstEnforced.addedSlots || firstEnforced.droppedForeignSections) {
        toast.info('已按模板收紧初稿：移除模板外的顶级章节，并补齐缺失的图表位。')
      }

      // Every writing modification is checked against the humanizer-zh rules.
      if (mode !== 'review' && first.trim()) {
        const sample = draft.sections
          .filter((section) => section.key !== activeSection.key && section.content.trim())
          .slice(0, 2)
          .map((section) => section.content)
          .join('\n\n')
          .slice(0, 1800)
        setHumanizer({ status: 'running', issues: [], lesson: '', beforeHits: null, afterHits: null })
        const humanizerHandle = startHumanize({
          text: firstEnforced.text,
          style,
          sample,
          experience,
          allowPlaceholderFill:
            mode === 'fill' || (mode === 'custom' && /待补充|补充|补全|完善/.test(customInstruction))
        })
        cancelRef.current = () => humanizerHandle.cancel()
        try {
          const result: HumanizeResult = await humanizerHandle.promise
          const enforced = enforceTemplateOutput(result.text, activeSection, draft.templatePlan)
          setAiOutput(canonical(enforced.text))
          setHumanizer({
            status: 'done',
            issues: result.issues,
            lesson: result.lesson,
            beforeHits: result.before.templateCount,
            afterHits: result.after.templateCount,
            note: result.note,
            meta: result.meta
          })
          if (result.guard === 'fallback' && result.note) toast.info(result.note)
        } catch (err) {
          const aborted = isAborted(err)
          setAiOutput(firstEnforced.text)
          setHumanizer({
            status: 'error',
            issues: [],
            lesson: '',
            beforeHits: null,
            afterHits: null,
            note: aborted ? '文体检查已停止，保留第一版建议。' : `humanizer-zh 文体检查未完成：${readableError(err)}`
          })
        }
      }
    } catch (err) {
      if (!isAborted(err)) setAiError(readableError(err))
      else setAiError('已停止生成。')
    } finally {
      setAiBusy(false)
      cancelRef.current = null
    }
  }

  const learnFromSuggestion = (signal: 'accepted' | 'discarded'): void => {
    if (learnedRef.current || !humanizer.meta || humanizer.meta.guard !== 'passed') return
    learnedRef.current = true
    const lesson = humanizer.lesson || (humanizer.issues[0] ? `避免${humanizer.issues[0]}；保留具体信息与原文语气。` : '')
    if (!lesson) return
    void getAPI()
      .evolution
      .learn({
        agentId: 'editor',
        lesson,
        context: `${aiLabel} · ${activeSection?.title ?? '写作'}`,
        signal,
        beforeHits: humanizer.beforeHits,
        afterHits: humanizer.afterHits
      })
      .then((snapshot) => {
        setEvolutionContext((current) =>
          current
            ? { ...current, lessonCount: snapshot.stats.lessons, content: current.content }
            : current
        )
        if (signal === 'accepted') toast.success('建议已应用；humanizer-zh 经验已沉淀到本地 skill。')
      })
      .catch(() => undefined)
  }

  const snapshot = async (label = '应用 AI 修订前自动快照'): Promise<void> => {
    if (!draft) return
    try {
      if (dirtyRef.current) await saveDraft(draft, true)
      await getAPI().drafts.snapshot(project.id, draft.id, label)
    } catch {
      // snapshots are non-fatal
    }
  }

  const applyAI = async (how: 'replace' | 'append'): Promise<void> => {
    if (!draft || !activeSection || !aiOutput.trim()) return
    if (activeSection.content !== sourceAtRequest) {
      toast.info('生成建议后本节文字有改动。请先复制建议，或重新生成后再写入。')
      return
    }
    await snapshot()
    let output = aiOutput.trim()
    if (aiMode === 'compose' && activeSection.title) {
      const escaped = activeSection.title.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
      output = output
        .replace(new RegExp(`^#{1,4}\\s*${escaped}(?:\\s*[（(][^\\n）)]*[）)])?\\s*\\n+`), '')
        .trim()
    }
    output = enforceTemplateOutput(output, activeSection, draft.templatePlan).text
    let nextContent = activeSection.content
    if (how === 'replace') {
      if (editorSelection.start !== editorSelection.end) {
        nextContent = activeSection.content.slice(0, editorSelection.start) + output + activeSection.content.slice(editorSelection.end)
      } else {
        nextContent = output
      }
    } else {
      nextContent = `${activeSection.content.trim()}\n\n${output}`
    }
    updateSection(nextContent)
    if (humanizer.meta) learnFromSuggestion('accepted')
    setAiOutput('')
    setAiError('')
    setHumanizer({ status: 'idle', issues: [], lesson: '', beforeHits: null, afterHits: null })
    toast.success('已写入当前章节，正在保存。')
  }

  const discardAI = (): void => {
    if (humanizer.meta) learnFromSuggestion('discarded')
    setAiOutput('')
    setAiError('')
    setHumanizer({ status: 'idle', issues: [], lesson: '', beforeHits: null, afterHits: null })
    toast.info('已丢弃本次建议；未改动正文。')
  }

  const reviewDraft = (): void => {
    if (!draft) return
    void runAssistant('review', '同行审读')
  }

  const applyTemplate = async (template: PaperTemplate, includeBody: boolean, plan: PaperTemplatePlan): Promise<void> => {
    if (!template.sections.length) {
      toast.info('模板中没有可用章节。')
      return
    }
    const existing = draft
    let snapshotCreated = false
    if (existing) {
      try {
        if (dirtyRef.current) await saveDraft(existing, true)
        await getAPI().drafts.snapshot(project.id, existing.id, '严格按模板应用前自动快照')
        snapshotCreated = true
      } catch (err) {
        toast.error(`无法建立应用前快照，已取消模板应用：${readableError(err)}`)
        return
      }
    }

    const usedKeys = new Set<string>()
    const existingByKey = new Map(existing?.sections.map((section) => [section.key, section]) ?? [])
    const existingByTitle = new Map(existing?.sections.map((section) => [normalizeSectionTitle(section.title), section]) ?? [])
    const matchedExistingKeys = new Set<string>()
    const sections: DraftSection[] = template.sections.map((section, index) => {
      let key = section.key || sectionKeyFromTemplate(section.title, index)
      if (usedKeys.has(key)) key = `${key}-${index + 1}`
      usedKeys.add(key)
      const match = existingByKey.get(key) ?? existingByTitle.get(normalizeSectionTitle(section.title))
      if (match) matchedExistingKeys.add(match.key)
      const content = match?.content.trim() ? match.content : includeBody ? section.content : ''
      return { key, title: section.title, content, wordCount: wordCount(content) }
    })

    // Strict template mode: never append sections that the template does not
    // contain. Any unmatched old body text is recoverable from the snapshot
    // created immediately above.
    const existingReferences = existing?.sections.find((section) => section.key === 'references')
    const referenceText = existingReferences?.content.trim() || formatCitationList(papers)
    const templateReferences = sections.find((section) => section.key === 'references')
    if (templateReferences && !templateReferences.content.trim() && referenceText) {
      templateReferences.content = referenceText
      templateReferences.wordCount = wordCount(referenceText)
    }
    const unmatchedContent = (existing?.sections ?? []).filter(
      (section) => section.content.trim() && !matchedExistingKeys.has(section.key)
    )
    const lostReferenceContent = Boolean(existingReferences?.content.trim() && !templateReferences)
    const strictLoss = unmatchedContent.length > 0 || lostReferenceContent

    const stamp = new Date().toISOString()
    const titleBase = template.title && template.title !== '未命名模板' ? template.title : project.title
    const next: Draft = existing
      ? { ...existing, sections, templateId: template.id, templateName: template.name, templatePlan: plan }
      : {
          id: crypto.randomUUID(),
          projectId: project.id,
          title: titleBase.endsWith('（初稿）') ? titleBase : `${titleBase}（初稿）`,
          sections,
          templateId: template.id,
          templateName: template.name,
          templatePlan: plan,
          createdAt: stamp,
          updatedAt: stamp
        }

    try {
      const nextWithLatex: Draft = { ...next, latexSource: defaultLatexSource(next, template.id, papers.length) }
      const saved = await getAPI().drafts.save(project.id, nextWithLatex)
      setDraft(saved)
      draftRef.current = saved
      setDocumentTitle(saved.title)
      dirtyRef.current = false
      setSaveState('saved')
      setSectionIndex(0)
      setView('typeset')
      if (!['writing', 'done'].includes(project.stage)) {
        const updated = await getAPI().projects.update(project.id, { stage: 'writing' })
        useAppStore.setState({ projects: useAppStore.getState().projects.map((p) => (p.id === updated.id ? updated : p)) })
      }
      setTemplateOpen(false)
      if (strictLoss) {
        toast.success('已严格按模板替换章节结构；未匹配的旧正文与旧参考文献保存在应用前版本快照中。')
      } else {
        toast.success(existing ? '已严格按模板应用章节结构。' : '已严格按模板建立文稿。')
      }
      void snapshotCreated
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const insertFigureSlots = (): void => {
    if (!draft?.templatePlan?.figureSlots.length) {
      toast.info('这份模板没有识别到显式图表位。')
      return
    }
    let inserted = 0
    const nextSections = draft.sections.map((section) => {
      const slots = draft.templatePlan!.figureSlots.filter(
        (slot) => slot.sectionKey === section.key || slot.sectionTitle === section.title
      )
      if (!slots.length) return section
      let content = section.content
      for (const slot of slots) {
        const marker = slot.marker.replace(/\s+/g, ' ').trim()
        if (marker && content.includes(marker)) continue
        if (slot.caption && content.includes(`**图｜${slot.caption}`)) continue
        content = `${content.trim()}\n\n${figurePlaceholder(slot)}`.trim()
        inserted += 1
      }
      return content === section.content ? section : { ...section, content, wordCount: wordCount(content) }
    })
    if (!inserted) {
      toast.info('图表位已经存在于对应章节。')
      return
    }
    markDirty({ ...draft, sections: nextSections })
    toast.success(`已插入 ${inserted} 个图表位；确认图表后再替换为正式图片与图注。`)
  }

  const openSnapshots = async (): Promise<void> => {
    if (!draft) return
    setSnapshotOpen(true)
    setVersionsLoading(true)
    try {
      if (dirtyRef.current) await saveDraft(draft, true)
      setVersions(await getAPI().drafts.versions(project.id, draft.id))
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setVersionsLoading(false)
    }
  }

  const createSnapshot = async (): Promise<void> => {
    if (!draft) return
    try {
      if (dirtyRef.current) await saveDraft(draft, true)
      const version = await getAPI().drafts.snapshot(project.id, draft.id, `手动快照 · ${new Date().toLocaleString('zh-CN')}`)
      if (version) setVersions((prev) => [version, ...prev])
      toast.success('版本快照已建立。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const restoreVersion = async (versionId: string): Promise<void> => {
    if (!draft) return
    try {
      const restored = await getAPI().drafts.restore(project.id, draft.id, versionId)
      if (restored) {
        setDraft(restored)
        draftRef.current = restored
        dirtyRef.current = false
        setSaveState('saved')
        setSectionIndex(0)
        setSnapshotOpen(false)
        toast.success('已恢复该版本，并在恢复前自动备份当前文稿。')
      }
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const exportMarkdown = async (): Promise<void> => {
    if (!draft) return
    if (dirtyRef.current) await saveDraft(draft, true)
    try {
      const content = citationsToReferenceNumbers(
        draftMarkdown(draft, documentTitle || project.title, papers),
        papers.length
      )
      const result = await getAPI().app.saveAs({
        suggestedName: `${documentTitle || project.title}.md`,
        data: new TextEncoder().encode(content),
        filters: [{ name: 'Markdown', extensions: ['md'] }]
      })
      if (!result.canceled) toast.success('已导出 Markdown。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const exportLatex = async (): Promise<void> => {
    if (!draft) return
    if (dirtyRef.current) await saveDraft(draft, true)
    // Always rebuild from the current sections and reference list. A saved
    // `latexSource` can be an old mirror after AI edits, and exporting it would
    // resurrect stale abstracts or wrong bibliography numbers.
    const prepared = { ...draft, sections: synchronizeReferences(draft.sections, papers) }
    const source = defaultLatexSource(prepared, activeLatexTemplate.id, papers.length)
    const fileName = `${documentTitle || project.title}.tex`.replace(/[\\/:*?"<>|]+/g, '-')
    try {
      if ((window as unknown as { __sciarkWeb?: boolean }).__sciarkWeb) {
        const url = URL.createObjectURL(new Blob([source], { type: 'application/x-tex' }))
        const anchor = document.createElement('a')
        anchor.href = url
        anchor.download = fileName
        anchor.click()
        URL.revokeObjectURL(url)
        toast.success('已下载 LaTeX 源文件。')
        return
      }
      const result = await getAPI().app.saveAs({
        suggestedName: fileName,
        data: new TextEncoder().encode(source),
        filters: [{ name: 'LaTeX', extensions: ['tex'] }]
      })
      if (!result.canceled) toast.success('已导出 LaTeX 源文件。')
    } catch (err) {
      toast.error(`导出 LaTeX 失败：${readableError(err)}`)
    }
  }

  const refreshLongformDraft = async (): Promise<Draft | null> => {
    if (!draft) return null
    const next = await getAPI().drafts.get(project.id, draft.id)
    if (next) {
      draftRef.current = next
      dirtyRef.current = false
      setDraft(next)
      setSaveState('saved')
    }
    return next
  }

  const exportPapilot = async (): Promise<void> => {
    if (!draft) return
    if (dirtyRef.current) await saveDraft(draft, true)
    try {
      const prepared = { ...draft, sections: synchronizeReferences(draft.sections, papers) }
      const result = await getAPI().interop.exportPapilot({
        ...prepared,
        latexSource: defaultLatexSource(prepared, activeLatexTemplate.id, papers.length)
      })
      if (!result) return
      toast.success(`已导出 Papilot 项目：${result.folder}（${result.sectionCount} 节）。在 Papilot 中选择「Open Folder」打开即可。`)
      if (result.warnings.length) toast.info(result.warnings[0]!)
    } catch (err) {
      toast.error(`导出 Papilot 失败：${readableError(err)}`)
    }
  }

  const importPapilot = async (): Promise<void> => {
    if (!draft) return
    if (!window.confirm('从 Papilot 导入会用其 main.tex 覆盖当前文稿的章节与 LaTeX 源；导入前会自动保存一个版本快照。继续？')) return
    try {
      const result = await getAPI().interop.importPapilot()
      if (!result) return
      await getAPI().drafts.snapshot(project.id, draft.id, 'Papilot 导入前 · ' + new Date().toLocaleString('zh-CN'))
      markDirty({
        ...draft,
        title: result.title || draft.title,
        sections: result.sections,
        latexSource: result.latexSource,
        updatedAt: new Date().toISOString()
      })
      setView('typeset')
      toast.success(`已从 Papilot 导入 ${result.sections.length} 节：${result.mainFile}`)
      if (result.warnings.length) toast.info(result.warnings.join('；'))
    } catch (err) {
      toast.error(`从 Papilot 导入失败：${readableError(err)}`)
    }
  }

  const exportDocx = async (): Promise<void> => {
    if (!draft) return
    if (dirtyRef.current) await saveDraft(draft, true)
    try {
      const { Document, Packer, Paragraph, TextRun, HeadingLevel } = await import('docx')
      const children: import('docx').Paragraph[] = []
      children.push(
        new Paragraph({
          children: [new TextRun({ text: documentTitle || project.title, bold: true, size: 36, font: 'Microsoft YaHei' })],
          spacing: { after: 240 }
        }),
        new Paragraph({
          children: [new TextRun({ text: `${project.field || ''} · ${new Date().toLocaleDateString('zh-CN')}`, color: '78847C', size: 18, font: 'Microsoft YaHei' })],
          spacing: { after: 420 }
        })
      )
      for (const section of synchronizeReferences(draft.sections, papers)) {
        if (!section.content.trim()) continue
        children.push(
          new Paragraph({
            heading: HeadingLevel.HEADING_1,
            children: [new TextRun({ text: section.title, font: 'Microsoft YaHei' })],
            spacing: { before: 320, after: 160 }
          })
        )
        const lines = section.content.split(/\n+/).filter(Boolean)
        for (const line of lines) {
          const clean = stripInlineMarkdown(line.trim(), papers.length)
          if (!clean) continue
          const isList = /^[-*]\s+/.test(line)
          children.push(
            new Paragraph({
              children: [new TextRun({ text: clean, font: 'Microsoft YaHei', size: 21 })],
              spacing: { after: 130, line: 360 },
              ...(isList ? { bullet: { level: 0 } } : {})
            })
          )
        }
      }
      const doc = new Document({
        creator: 'SciArk',
        title: documentTitle || project.title,
        description: '由智研方舟辅助整理的论文草稿',
        sections: [{ properties: {}, children }]
      })
      const blob = await Packer.toBlob(doc)
      const bytes = new Uint8Array(await blob.arrayBuffer())
      const result = await getAPI().app.saveAs({
        suggestedName: `${documentTitle || project.title}.docx`,
        data: bytes,
        filters: [{ name: 'Word 文档', extensions: ['docx'] }]
      })
      if (!result.canceled) toast.success('已导出 Word 文档。')
    } catch (err) {
      toast.error(`导出 Word 失败：${readableError(err)}`)
    }
  }

  const copySection = async (): Promise<void> => {
    if (!activeSection) return
    await copyToClipboard(activeSection.content)
    toast.success('当前章节已复制。')
  }

  const totalWords = draft ? draft.sections.reduce((sum, section) => sum + wordCount(section.content), 0) : 0
  const referenceSection = draft?.sections.find((section) => section.key === 'references')
  const referenceWords = referenceSection?.wordCount ?? 0
  const referenceEntries = referenceSection ? referenceEntryCount(referenceSection.content) : 0
  const referencesStale = Boolean(draft && papers.length > 0 && referenceEntries !== papers.length)
  const bodyWords = Math.max(0, totalWords - referenceWords)

  if (loading) {
    return <div className="page"><div className="data-loading"><span className="spinner" /><span>正在展开稿纸…</span></div></div>
  }

  if (!draft) {
    return (
      <div className="page writing-page">
        <PageHead
          index="06"
          kicker="WRITING CABIN · MANUSCRIPT"
          title={<>写作舱<span className="dot">.</span></>}
          lede="把项目中的证据接成一篇有论证链的论文。写作过程自动落盘，AI 改动先以建议稿出现，由你决定是否采用。"
        />
        <div className="writing-empty">
          <div className="writing-empty__paper" aria-hidden>
            <div className="writing-empty__lines">
              {[62, 88, 76, 50, 82, 68].map((width, i) => <span key={i} style={{ width: `${width}%` }} />)}
            </div>
            <div className="writing-empty__stamp mono">DRAFT / 00</div>
          </div>
          <div className="writing-empty__copy">
            <div className="eyebrow">A NEW MANUSCRIPT / 新稿</div>
            <h2 className="writing-empty__title">把证据写成论证，<br />而不是把句子堆起来。</h2>
            <p>
              文稿会预置摘要、引言、文献综述、方法、结果、讨论、结论与参考文献。
              你可以手写，也可以让学术编辑依据项目中的文献、方案和统计结果起草，再由你逐句确认。
            </p>
            <div className="writing-empty__actions">
              <Button variant="primary" size="lg" loading={creating} icon={<FileText size={15} />} onClick={() => void startDraft()}>
                建立文稿
              </Button>
              <Button size="lg" variant="ghost" icon={<FileArrowUp size={15} />} onClick={() => setTemplateOpen(true)}>
                导入论文模板
              </Button>
              {!hasKey ? <span className="hint">没有 AI 引擎也可以手动写作与导出。</span> : null}
            </div>
            <div className="writing-empty__evidence">
              <span><b>{papers.length}</b> 篇文献</span>
              <span><b>{runs.filter((r) => r.kind === 'literature-review' && r.status === 'done').length}</b> 份综述</span>
              <span><b>{experiments.length}</b> 份方案</span>
              <span><b>{analyses.length}</b> 条分析</span>
            </div>
          </div>
        </div>
      </div>
    )
  }

  return (
    <div className="page writing-page">
      <PageHead
        index="06"
        kicker="WRITING CABIN · MANUSCRIPT"
        title={<>写作舱<span className="dot">.</span></>}
        lede={`${draft.sections.length} 个章节 · 正文 ${bodyWords.toLocaleString('zh-CN')} 字 · 参考文献 ${referenceWords.toLocaleString('zh-CN')} 字 · 修改自动保存；AI 建议先预览，再写入。`}
        actions={
          <>
            <Button variant="ghost" icon={<FileArrowUp size={15} />} onClick={() => setTemplateOpen(true)}>模板</Button>
            <Button
              variant={draft.longform ? 'default' : 'ghost'}
              icon={<TreeStructure size={15} />}
              onClick={() => setLongformOpen(true)}
            >
              长文架构{draft.longform ? ` · ${draft.longform.chapters.filter((chapter) => chapter.status !== 'planned').length}/${draft.longform.chapters.length}` : ''}
            </Button>
            <Button variant={flowingOpen ? 'default' : 'ghost'} icon={<Sparkle size={15} />} onClick={() => setFlowingOpen((open) => !open)}>
              Flowing
            </Button>
            <DropdownMenu.Root>
              <DropdownMenu.Trigger asChild>
                <Button variant="ghost" icon={<ArrowsLeftRight size={15} />}>Papilot</Button>
              </DropdownMenu.Trigger>
              <DropdownMenu.Portal>
                <DropdownMenu.Content className="dropdown" sideOffset={6} align="end">
                  <DropdownMenu.Item className="dropdown__item" onSelect={() => void exportPapilot()}>
                    <FileArrowUp size={14} /> 导出为 Papilot 项目…
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className="dropdown__item" onSelect={() => void importPapilot()}>
                    <ArrowRight size={14} /> 从 Papilot 导入 main.tex…
                  </DropdownMenu.Item>
                  <DropdownMenu.Separator className="dropdown__sep" />
                  <DropdownMenu.Item className="dropdown__item" disabled>
                    <span>在 Papilot 中审阅后，可随时导回；导入前自动创建快照。</span>
                  </DropdownMenu.Item>
                </DropdownMenu.Content>
              </DropdownMenu.Portal>
            </DropdownMenu.Root>
            <Button variant="ghost" icon={<ClockCounterClockwise size={15} />} onClick={() => void openSnapshots()}>版本</Button>
            <DropdownMenu.Root>
              <DropdownMenu.Trigger asChild>
                <Button variant="default" icon={<DownloadSimple size={15} />}>导出</Button>
              </DropdownMenu.Trigger>
              <DropdownMenu.Portal>
                <DropdownMenu.Content className="dropdown" sideOffset={6} align="end">
                  <DropdownMenu.Item className="dropdown__item" onSelect={() => void exportDocx()}>
                    <FileText size={14} /> Word 文档（.docx）
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className="dropdown__item" onSelect={() => void exportMarkdown()}>
                    <Notebook size={14} /> Markdown（.md）
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className="dropdown__item" onSelect={() => void exportLatex()}>
                    <FileText size={14} /> LaTeX（.tex）
                  </DropdownMenu.Item>
                  <DropdownMenu.Separator className="dropdown__sep" />
                  <DropdownMenu.Item className="dropdown__item" onSelect={() => void copySection()}>
                    <ClipboardText size={14} /> 复制当前章节
                  </DropdownMenu.Item>
                </DropdownMenu.Content>
              </DropdownMenu.Portal>
            </DropdownMenu.Root>
          </>
        }
      />

      {draft.templatePlan ? (
        <div className="template-plan-bar">
          <div className="template-plan-bar__main">
            <span className="template-plan-bar__mark">T</span>
            <div>
              <b>{draft.templatePlan.templateName} · 模板已识别</b>
              <span>
                {draft.templatePlan.sections.length} 个章节 · {draft.templatePlan.figureSlots.length} 个图表位 ·{' '}
                {draft.templatePlan.source === 'agent' ? 'Agent 规划' : '规则规划'} · 严格结构
              </span>
            </div>
          </div>
          <div className="template-plan-bar__actions">
            <Button size="sm" variant="ghost" onClick={() => setPlanOpen(true)}>查看结构规划</Button>
            {draft.templatePlan.figureSlots.length ? (
              <Button size="sm" variant="default" onClick={insertFigureSlots}>插入图表位</Button>
            ) : null}
          </div>
        </div>
      ) : null}

      <div className={view === 'typeset' ? 'writing-layout is-typeset' : 'writing-layout'}>
        <aside className="draft-outline">
          <div className="draft-outline__head">
            <span className="eyebrow">OUTLINE / 章 节</span>
            <span className="mono text-xs muted">{draft.sections.length}</span>
          </div>
          <div className="draft-outline__sections">
            {draft.sections.map((section, index) => (
              <button
                type="button"
                key={section.key}
                className={cx('outline-item', index === sectionIndex && 'is-active')}
                onClick={() => switchSection(index)}
              >
                <span className="outline-item__index mono">{String(index + 1).padStart(2, '0')}</span>
                <span className="outline-item__title">{section.title}</span>
                <span className="outline-item__count mono">{section.wordCount ? section.wordCount.toLocaleString('zh-CN') : '—'}</span>
              </button>
            ))}
          </div>
          <div className="draft-outline__foot">
            {referencesStale && (
              <button type="button" className="outline-action outline-action--warn" onClick={insertReferences}>
                <Warning size={13} /> 参考文献 {referenceEntries}/{papers.length} · 点击同步
              </button>
            )}
            <button type="button" className="outline-action" onClick={insertReferences}>
              <FileText size={13} /> 插入参考文献
            </button>
            <button type="button" className="outline-action" onClick={() => void openSnapshots()}>
              <ClockCounterClockwise size={13} /> 版本与快照
            </button>
            <button type="button" className="outline-action" onClick={() => void reviewDraft()}>
              <Sparkle size={13} /> 审读全稿
            </button>
          </div>
          <div className="draft-outline__meta">
            <span>DOC ID {draft.id.slice(0, 8).toUpperCase()}</span>
            <span>更新 {timeAgo(draft.updatedAt)}</span>
          </div>
        </aside>

        <section className="paper">
          <div className="paper__toolbar">
            <div className="paper__title-block">
              <input
                className="paper__title-input"
                value={documentTitle}
                onChange={(event) => {
                  setDocumentTitle(event.currentTarget.value)
                }}
                onBlur={() => {
                  if (!draft) return
                  markDirty({ ...draft, title: documentTitle || project.title })
                }}
                aria-label="文稿标题"
              />
              <span className="paper__section-label">
                {String(sectionIndex + 1).padStart(2, '0')} / {activeSection?.title}
              </span>
            </div>
            <div className="paper__toolbar-right">
              <select
                className="select-native paper__section-select"
                value={sectionIndex}
                onChange={(event) => switchSection(Number(event.currentTarget.value))}
                aria-label="选择章节"
              >
                {draft.sections.map((section, index) => (
                  <option key={section.key} value={index}>{String(index + 1).padStart(2, '0')} {section.title}</option>
                ))}
              </select>
              <span className={cx('save-state', saveState === 'error' && 'is-error')}>
                <span className={cx('status-dot', saveState === 'saved' ? 'status-dot--live' : saveState === 'error' ? 'status-dot--red' : 'status-dot--muted')} />
                {saveState === 'saved' ? '已落盘' : saveState === 'saving' ? '保存中…' : saveState === 'dirty' ? '未保存' : '保存失败'}
              </span>
              <div className="segmented">
                <button type="button" className="segmented__item" aria-pressed={view === 'typeset'} onClick={() => setView('typeset')}>排版</button>
                <button type="button" className="segmented__item" aria-pressed={view === 'latex'} onClick={() => setView('latex')}>LaTeX</button>
                <button type="button" className="segmented__item" aria-pressed={view === 'edit'} onClick={() => setView('edit')}>编辑</button>
                <button type="button" className="segmented__item" aria-pressed={view === 'preview'} onClick={() => setView('preview')}>预览</button>
                <button type="button" className="segmented__item" onClick={() => setReviewOpen(true)}>审阅</button>
              </div>
              <Button size="sm" variant="ghost" title="立即保存（Ctrl+S）" onClick={() => void saveDraft(draft, false)}>保存</Button>
            </div>
          </div>
          {view !== 'latex' && view !== 'typeset' ? (
            <div className="paper__section-head">
              <input
                className="paper__section-title"
                value={activeSection?.title ?? ''}
                onChange={(event) => updateSectionTitle(event.currentTarget.value)}
                aria-label="章节标题"
              />
              <span className="paper__wordcount mono">{activeSection?.wordCount.toLocaleString('zh-CN') ?? 0} 字</span>
            </div>
          ) : null}
          {view === 'typeset' ? (
            <div className="paper__typeset">
              <div className="paper__typeset-source">
                <div className="paper__latex-bar">
                  <div>
                    <span className="eyebrow">LATEX SOURCE</span>
                    <b>{activeLatexTemplate.name}</b>
                    <span className="mono">{activeLatexTemplate.documentClass} · {activeLatexTemplate.bibStyle}</span>
                  </div>
                  <div className="paper__latex-actions">
                    <Button size="sm" variant="ghost" onClick={syncSectionsFromLatex}>同步到章节</Button>
                    <Button size="sm" variant="ghost" onClick={regenerateLatex}>从章节重生成</Button>
                    <Button size="sm" variant="ghost" onClick={() => void exportLatex()}>导出 .tex</Button>
                  </div>
                </div>
                <textarea
                  ref={latexEditorRef}
                  className="paper__latex-editor"
                  value={latexSource}
                  readOnly={aiBusy}
                  onChange={(event) => updateLatex(event.currentTarget.value)}
                  onBlur={() => {
                    if (draft && dirtyRef.current) void saveDraft(draft, true)
                  }}
                  spellCheck={false}
                  aria-label="LaTeX 源"
                />
              </div>
              <LatexPreview
                projectId={project?.id}
                documentId={draft?.id}
                source={latexSource}
              />
            </div>
          ) : view === 'latex' ? (
            <div className="paper__latex">
              <div className="paper__latex-bar">
                <div>
                  <span className="eyebrow">BUILT-IN LATEX</span>
                  <b>{activeLatexTemplate.name}</b>
                  <span className="mono">{activeLatexTemplate.documentClass} · {activeLatexTemplate.bibStyle}</span>
                </div>
                <div className="paper__latex-actions">
                  <Button size="sm" variant="ghost" onClick={syncSectionsFromLatex}>同步到章节</Button>
                  <Button size="sm" variant="ghost" onClick={regenerateLatex}>从章节重生成</Button>
                  <Button size="sm" variant="ghost" onClick={() => void exportLatex()}>导出 .tex</Button>
                </div>
              </div>
              <textarea
                className="paper__latex-editor"
                value={latexSource}
                readOnly={aiBusy}
                onChange={(event) => updateLatex(event.currentTarget.value)}
                onBlur={() => {
                  if (draft && dirtyRef.current) void saveDraft(draft, true)
                }}
                spellCheck={false}
                aria-label="LaTeX 源"
              />
              <div className="paper__latex-note">
                默认以 LaTeX 源为主；内置模板为非官方骨架，投稿前请以出版社最新类文件为准。切换「编辑」可继续按章节写作。
              </div>
            </div>
          ) : view === 'edit' ? (
            <textarea
              ref={editorRef}
              className="paper__editor"
              value={activeSection?.content ?? ''}
              readOnly={aiBusy}
              onChange={(event) => updateSection(currentTargetSafe(event))}
              onBlur={() => {
                if (draft && dirtyRef.current) void saveDraft(draft, true)
              }}
              placeholder={
                activeSection?.key === 'references'
                  ? '暂无参考文献。点击左侧“插入参考文献”从项目文献库生成。'
                  : '从这里开始写作，或在右侧让学术编辑依据项目证据起草本节…'
              }
              spellCheck={false}
            />
          ) : (
            <div className="paper__preview">
              {activeSection?.content.trim() ? (
                <Markdown>{activeSection.content}</Markdown>
              ) : (
                <div className="paper__preview-empty">这一节还没有内容。</div>
              )}
            </div>
          )}
          <div className="paper__foot">
            <span className="mono">
              {view === 'typeset'
                ? `TYPESET / ${activeLatexTemplate.id.toUpperCase()}`
                : view === 'latex'
                  ? `LATEX / ${activeLatexTemplate.id.toUpperCase()}`
                  : `SECTION ${String(sectionIndex + 1).padStart(2, '0')} / ${view === 'edit' ? 'EDIT' : 'PREVIEW'}`}
            </span>
            <span className="paper__foot-hint">
              {activeSection?.key === 'references' ? '参考文献仅作格式参考，投稿前请按目标期刊核对。' : '保持句子里有具体信息；不确定的内容标为【待补充】。'}
            </span>
            <span className="mono">{draft.sections.length} SECTIONS</span>
          </div>
        </section>

        <aside className="writing-assistant">
          <div className="writing-assistant__head">
            <div className="row" style={{ gap: 8 }}>
              <Sparkle size={15} style={{ color: 'var(--red)' }} />
              <span className="eyebrow">EDITOR DESK / 编辑台</span>
            </div>
            {aiBusy ? (
              <Button variant="ghost" size="sm" icon={<X size={12} />} onClick={() => cancelRef.current?.()}>停止</Button>
            ) : <AgentBadge agentId="editor" compact />}
          </div>
          <Tabs
            items={[
              { id: 'edit', label: '编辑动作' },
              { id: 'evidence', label: '项目证据', count: papers.length + (context.review ? 1 : 0) + (context.experiment ? 1 : 0) }
            ]}
            value={assistantTab}
            onChange={(next) => setAssistantTab(next as typeof assistantTab)}
            className="assistant-tabs"
          />
          {assistantTab === 'edit' ? (
            <div className="assistant-body">
              <div className="assistant-context">
                <span>正在处理</span>
                <b>{activeSection?.title}</b>
                {editorSelection.text ? <span className="tag tag--signal">已选 {editorSelection.text.length} 字</span> : <span className="tag">整节</span>}
              </div>
              <label className="field assistant-field">
                <span className="label">目标语气</span>
                <select className="select-native" value={style} onChange={(event) => setStyle(event.currentTarget.value)}>
                  <option>严谨实证 · 中文核心期刊</option>
                  <option>综述型 · 强调证据与争议</option>
                  <option>简洁清晰 · 预印本 / 学位论文</option>
                  <option>英文摘要 · 通用学术英语</option>
                </select>
              </label>
              {!hasKey ? (
                <div className="inline-callout">
                  <Warning size={13} />
                  <span>尚未连接 AI 引擎，仍可手动写作与导出。</span>
                  <button type="button" className="link-btn" onClick={() => setPage('settings')}>连接</button>
                </div>
              ) : null}
              <Button
                variant="primary"
                block
                icon={<Sparkle size={14} />}
                loading={aiBusy && aiMode === 'compose'}
                disabled={!hasKey || aiBusy}
                onClick={() => void runAssistant('compose', '从项目起草本节')}
              >
                从项目起草本节
              </Button>
              <div className="quick-action-grid">
                {QUICK_ACTIONS.map((action) => (
                  <button
                    type="button"
                    key={action.id}
                    className="quick-action"
                    disabled={!hasKey || aiBusy || !activeSection?.content.trim()}
                    onClick={() => void runAssistant(action.id as AssistantMode, action.label)}
                  >
                    {action.icon}
                    {action.label}
                  </button>
                ))}
              </div>
              <div className="custom-action">
                <textarea
                  className="textarea"
                  rows={2}
                  value={customInstruction}
                  onChange={(event) => setCustomInstruction(event.currentTarget.value)}
                  placeholder="按你的要求修改，例如：把这段改为先给结论，再解释机制，不超过 180 字。"
                />
                <Button
                  size="sm"
                  variant="default"
                  disabled={!hasKey || aiBusy || !customInstruction.trim()}
                  onClick={() => void runAssistant('custom', '按指令修改')}
                >
                  按指令修改
                </Button>
                {activeSection?.content.includes('待补充') ? (
                  <Button
                    size="sm"
                    variant="ghost"
                    disabled={!hasKey || aiBusy}
                    onClick={() => void runAssistant('fill', '补齐待补充')}
                  >
                    补齐待补充
                  </Button>
                ) : null}
              </div>
              <button
                type="button"
                className="review-whole"
                disabled={!hasKey || aiBusy}
                onClick={() => void runAssistant('review', '同行审读')}
              >
                <span><AgentBadge agentId="reviewer" compact /> 审读全稿</span>
                <ArrowRight size={13} />
              </button>

              {aiBusy || aiOutput || aiError ? (
                <div className="assistant-output">
                  <div className="assistant-output__head">
                    <div className="row" style={{ gap: 6 }}>
                      <AgentBadge agentId={aiMode === 'review' ? 'reviewer' : 'editor'} compact />
                      <span>{aiLabel}</span>
                    </div>
                    {aiBusy ? <span className="status-dot status-dot--live" /> : <span className="mono text-xs muted">{aiOutput.length} 字符</span>}
                  </div>
                  {aiMode !== 'review' && humanizer.status !== 'idle' ? (
                    <div className={cx('humanizer-check', `is-${humanizer.status}`)}>
                      <div className="humanizer-check__head">
                        <span className="humanizer-check__mark">hz</span>
                        <b>humanizer-zh</b>
                        {humanizer.status === 'running' ? (
                          <span className="humanizer-check__state"><span className="spinner" style={{ width: 11, height: 11 }} /> 正在检查模板腔、空泛过渡与作者声音…</span>
                        ) : humanizer.status === 'done' ? (
                          <span className="humanizer-check__state is-ok">
                            已检查 · 模板腔 {humanizer.beforeHits ?? '—'} → {humanizer.afterHits ?? '—'} · {humanizer.issues.length ? `修正 ${humanizer.issues.length} 处` : '无需额外修改'}
                          </span>
                        ) : (
                          <span className="humanizer-check__state is-error">文体检查未完成，保留第一版建议</span>
                        )}
                      </div>
                      {humanizer.status === 'done' && humanizer.issues.length ? (
                        <details className="humanizer-check__details">
                          <summary>查看检查项</summary>
                          <ul>{humanizer.issues.map((issue) => <li key={issue}>{issue}</li>)}</ul>
                        </details>
                      ) : null}
                      {humanizer.note ? <p className="humanizer-check__note">{humanizer.note}</p> : null}
                    </div>
                  ) : null}
                  {aiError ? <div className="inline-error" style={{ margin: 0 }}>{aiError}</div> : null}
                  {aiOutput && !aiError ? (
                    aiMode === 'review' ? (
                      <div className="assistant-review"><Markdown>{aiOutput}</Markdown></div>
                    ) : (
                      <textarea className="assistant-suggestion" readOnly value={aiOutput} />
                    )
                  ) : aiBusy ? (
                    <div className="assistant-waiting">
                      <span className="spinner" style={{ width: 14, height: 14 }} />
                      {humanizer.status === 'running' ? '正在做最后一轮文体检查…' : '正在阅读证据与当前段落…'}
                    </div>
                  ) : null}
                  {aiOutput && !aiBusy && !aiError ? (
                    aiMode === 'review' ? (
                      <Button
                        size="sm"
                        variant="ghost"
                        block
                        icon={<Notebook size={13} />}
                        onClick={async () => {
                          const stamp = new Date().toISOString()
                          await getAPI().notes.save(project.id, {
                            id: crypto.randomUUID(),
                            projectId: project.id,
                            title: `同行审读 · ${draft.title}`,
                            content: aiOutput,
                            tags: ['同行审读', '文稿'],
                            sourceType: 'note',
                            sourceId: draft.id,
                            createdAt: stamp,
                            updatedAt: stamp
                          })
                          toast.success('审读意见已存入知识库。')
                        }}
                      >
                        存入知识库
                      </Button>
                    ) : (
                      <div className="assistant-apply">
                        <Button size="sm" variant="primary" icon={<Check size={12} />} onClick={() => void applyAI('replace')}>
                          {editorSelection.text ? '替换所选' : '替换本节'}
                        </Button>
                        <Button size="sm" variant="ghost" onClick={() => void applyAI('append')}>追加到末尾</Button>
                        <Button size="sm" variant="ghost" icon={<ClipboardText size={12} />} onClick={() => void copyToClipboard(aiOutput)}>复制</Button>
                        <Button size="sm" variant="ghost" onClick={discardAI}>丢弃</Button>
                      </div>
                    )
                  ) : null}
                  {sourceAtRequest && !aiBusy ? <button type="button" className="link-btn assistant-rerun" onClick={() => void runAssistant(aiMode, aiLabel)}>重新生成</button> : null}
                </div>
              ) : null}
            </div>
          ) : (
            <div className="assistant-body assistant-evidence">
              <div className="evidence-group">
                <div className="evidence-group__head"><span>文献综述</span><span className={context.review ? 'tag tag--pine' : 'tag'}>{context.review ? '已有' : '缺失'}</span></div>
                {context.review ? <p>{context.review.slice(0, 220)}…</p> : <p className="muted">先在文献雷达生成证据综述，写作时会自动引用。</p>}
              </div>
              <div className="evidence-group">
                <div className="evidence-group__head"><span>实验方案</span><span className={context.experiment ? 'tag tag--pine' : 'tag'}>{context.experiment ? '已有' : '缺失'}</span></div>
                {context.experiment ? <p>{experiments[0]?.designType} · 样本 {experiments[0]?.sampleSize.total ?? '待定'}</p> : <p className="muted">先在方案设计里完成方案。</p>}
              </div>
              <div className="evidence-group">
                <div className="evidence-group__head"><span>统计与图表</span><span className="tag">{analyses.length} + {charts.length}</span></div>
                <p>{analyses[0]?.title ?? '还没有保存的分析。'}{charts[0] ? ` · ${charts[0].title}` : ''}</p>
              </div>
              <div className="evidence-group">
                <div className="evidence-group__head"><span>项目笔记</span><span className="tag">{notes.length}</span></div>
                {notes.slice(0, 3).map((note) => <p key={note.id}>{note.title}</p>)}
              </div>
              <div className="evidence-group">
                <div className="evidence-group__head"><span>研究产物</span><span className="tag">{writingAssets.length}</span></div>
                {writingAssets.length ? (
                  writingAssets.slice(0, 4).map((asset) => (
                    <div key={asset.id} className="writing-asset">
                      <span>{asset.title}</span>
                      <Button size="sm" variant="ghost" onClick={() => insertWritingAsset(asset)}>插入本节</Button>
                    </div>
                  ))
                ) : (
                  <p className="muted">在计算实验台或分子工作台点「加入写作」，这里会出现可插入的方法与结果。</p>
                )}
              </div>
              <div className="evidence-foot">
                <span>上下文只包含当前项目的物证，不含外部记忆。</span>
              </div>
            </div>
          )}
        </aside>
      </div>

      <FlowingAssistant
        open={flowingOpen}
        papers={papers}
        contextText={activeSection?.content ?? ''}
        onClose={() => setFlowingOpen(false)}
        onInsert={insertFlowingText}
      />

      <TemplateModal
        open={templateOpen}
        onOpenChange={setTemplateOpen}
        project={project}
        hasDraft={Boolean(draft)}
        onApply={applyTemplate}
      />

      {reviewOpen && draft ? (
        <ManuscriptReview
          projectId={project.id}
          draft={draft}
          sectionIndex={sectionIndex}
          onSave={(sections) => {
            const nextSections = sections.map((section) => ({
              ...section,
              wordCount: wordCount(section.content)
            }))
            void getAPI()
              .drafts.snapshot(
                project.id,
                draft.id,
                '审阅前 · ' + new Date().toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })
              )
              .catch(() => undefined)
            markDirty({ ...draft, sections: nextSections })
          }}
          onClose={() => setReviewOpen(false)}
        />
      ) : null}

      {longformOpen && draft ? (
        <LongformStudio
          projectId={project.id}
          draft={draft}
          onClose={() => setLongformOpen(false)}
          onRefresh={refreshLongformDraft}
        />
      ) : null}

      {draft.templatePlan ? (
        <TemplatePlanModal
          open={planOpen}
          onOpenChange={setPlanOpen}
          plan={draft.templatePlan}
          onInsertSlots={insertFigureSlots}
        />
      ) : null}

      <Modal
        open={snapshotOpen}
        onOpenChange={setSnapshotOpen}
        title="版本与快照"
        description="恢复版本前会自动备份当前文稿。长稿建议在重大修改前手动建立快照。"
        size="wide"
        footer={
          <>
            <Button variant="ghost" onClick={() => setSnapshotOpen(false)}>关闭</Button>
            <Button variant="primary" icon={<ClockCounterClockwise size={14} />} onClick={() => void createSnapshot()}>建立当前快照</Button>
          </>
        }
      >
        {versionsLoading ? <div className="data-loading" style={{ minHeight: 140 }}><span className="spinner" /><span>读取版本…</span></div> : versions.length ? (
          <div className="version-list">
            {versions.map((version) => (
              <div key={version.id} className="version-row">
                <div className="version-row__mark"><ClockCounterClockwise size={14} /></div>
                <div className="version-row__main">
                  <b>{version.label}</b>
                  <span>{formatDate(version.createdAt, true)} · {version.sections.reduce((s, sec) => s + wordCount(sec.content), 0).toLocaleString('zh-CN')} 字</span>
                </div>
                <Button size="sm" variant="ghost" onClick={() => void restoreVersion(version.id)}>恢复</Button>
              </div>
            ))}
          </div>
        ) : (
          <EmptyState compact title="还没有快照" description="每次应用 AI 修订前会建立自动快照。也可以现在建立第一个版本。" />
        )}
        <VcsPanel projectId={project.id} />
      </Modal>
    </div>
  )
}

function currentTargetSafe(event: React.ChangeEvent<HTMLTextAreaElement>): string {
  return event.currentTarget.value
}
