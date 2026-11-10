import { useEffect, useMemo, useRef, useState } from 'react'
import {
  ArrowRight,
  CheckCircle,
  CircleNotch,
  ClipboardText,
  DownloadSimple,
  FileText,
  Pause,
  Play,
  Sparkle,
  Warning
} from '@phosphor-icons/react'
import type { HumanizerTrace, Paper, Project, WorkflowRun } from '@shared/types'
import { AGENT_BY_ID } from '@shared/agents'
import {
  buildLiteratureMatrixMessages,
  buildReviewNarrativeMessages,
  buildReviewerMessages
} from '@shared/prompts'
import { parseLiteratureMatrix } from '@shared/validation'
import { useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { startAI, isAborted, AIRequestError, type AIStreamHandle } from '@/lib/ai'
import { startHumanize } from '@/lib/humanizer'
import { buildReviewExport, matrixToMarkdown } from '@/lib/review'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'
import { Field } from '@/components/ui/Field'
import { Markdown } from '@/components/ui/Markdown'
import { AgentBadge } from '@/components/ui/AgentBadge'
import { Tabs } from '@/components/ui/Tabs'
import { EmptyState } from '@/components/ui/Field'
import { cx, formatDate, truncate } from '@/lib/format'

const STEP_META = [
  { agent: 'synthesizer' as const, title: '构建证据矩阵', detail: '跨研究比较主题、方法、冲突与空白' },
  { agent: 'editor' as const, title: '撰写综述正文', detail: '写成叙述后自动过 humanizer-zh 文体检查' },
  { agent: 'reviewer' as const, title: '同行审读', detail: '检查引文使用、比较公平性与过度结论' }
]

interface ReviewViewProps {
  project: Project
  papers: Paper[]
  selectedPaperIds: string[]
  runs: WorkflowRun[]
  onRefreshRuns: () => Promise<void>
  onGoLibrary: () => void
  onGoSearch: () => void
}

export function ReviewView({
  project,
  papers,
  selectedPaperIds,
  runs,
  onRefreshRuns,
  onGoLibrary,
  onGoSearch
}: ReviewViewProps): React.JSX.Element {
  const setPage = useAppStore((s) => s.setPage)
  const hasKey = useAppStore((s) => Boolean(s.settings?.ai.hasApiKey))
  const [question, setQuestion] = useState(project.question)
  const [instructions, setInstructions] = useState('')
  const [style, setStyle] = useState('严谨综述 · 适合论文文献综述章节')
  const [running, setRunning] = useState(false)
  const [run, setRun] = useState<WorkflowRun | null>(null)
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null)
  const [streamText, setStreamText] = useState('')
  const [activeStep, setActiveStep] = useState(-1)
  const [resultTab, setResultTab] = useState('review')
  const [formOpen, setFormOpen] = useState(false)
  const [error, setError] = useState('')
  const cancelRef = useRef<(() => void) | null>(null)

  const reviewRuns = useMemo(() => runs.filter((r) => r.kind === 'literature-review'), [runs])
  const contextPapers = useMemo(() => {
    const selected = new Set(selectedPaperIds)
    return (selected.size ? papers.filter((p) => selected.has(p.id)) : papers).slice(0, 30)
  }, [papers, selectedPaperIds])
  const evidencePapers = useMemo(() => {
    if (!run || running) return contextPapers
    const ids = Array.isArray(run.input.paperIds) ? (run.input.paperIds as string[]) : []
    if (!ids.length) return contextPapers
    const map = new Map(papers.map((paper) => [paper.id, paper]))
    return ids.map((id) => map.get(id)).filter((paper): paper is Paper => Boolean(paper)).slice(0, 30)
  }, [run, running, contextPapers, papers])

  useEffect(() => {
    setQuestion(project.question)
  }, [project.id, project.question])

  useEffect(() => {
    if (running) return
    const target = reviewRuns.find((r) => r.id === selectedRunId) ?? reviewRuns[0] ?? null
    setRun(target)
    if (target?.id && !selectedRunId) setSelectedRunId(target.id)
  }, [reviewRuns, selectedRunId, running])

  const matrix = useMemo(() => {
    const raw = run?.steps[0]?.output
    return raw ? parseLiteratureMatrix(raw) : null
  }, [run])
  const matrixMd = useMemo(() => {
    if (!run?.steps[0]?.output) return ''
    if (matrix) return matrixToMarkdown(matrix, evidencePapers)
    return run.steps[0].output
  }, [matrix, run, evidencePapers])
  const reviewText = run?.steps[1]?.output ?? ''
  const humanizerTrace: HumanizerTrace | undefined = run?.steps[1]?.humanizer
  const critique = run?.steps[2]?.output ?? ''

  const persist = async (next: WorkflowRun): Promise<void> => {
    await getAPI().workflows.save(project.id, next)
  }

  const beginRun = async (): Promise<void> => {
    if (!hasKey) {
      toast.info('还没有连接 AI 引擎。请先在设置中填写 API Key。')
      return
    }
    if (!contextPapers.length) {
      toast.info('文献库为空。先检索或导入题录。')
      return
    }
    const id = crypto.randomUUID()
    const stamp = new Date().toISOString()
    let current: WorkflowRun = {
      id,
      projectId: project.id,
      kind: 'literature-review',
      title: `文献综述 · ${truncate(project.title, 60)}`,
      status: 'running',
      input: {
        question,
        instructions,
        style,
        paperIds: contextPapers.map((p) => p.id),
        paperCount: contextPapers.length
      },
      steps: STEP_META.map((meta) => ({
        id: crypto.randomUUID(),
        agentId: meta.agent,
        title: meta.title,
        status: 'pending'
      })),
      output: '',
      createdAt: stamp,
      updatedAt: stamp
    }
    setRunning(true)
    setError('')
    setStreamText('')
    setActiveStep(0)
    setFormOpen(false)
    setResultTab('review')
    setSelectedRunId(id)
    setRun(current)
    let currentStepIndex = 0
    try {
      await persist(current)

      let experience = ''
      try {
        experience = (await getAPI().evolution.context('editor')).content
      } catch {
        // Experience improves voice matching but must never block a workflow.
      }

      current = updateStep(current, 0, { status: 'running', startedAt: new Date().toISOString() })
      setRun(current)
      const matrixHandle = startAI({
        messages: buildLiteratureMatrixMessages(question || project.question, contextPapers, instructions),
        agentId: 'synthesizer',
        json: true,
        maxTokens: 8192,
        onDelta: (_chunk, full) => setStreamText(full)
      })
      cancelRef.current = () => matrixHandle.cancel()
      const matrixRaw = await matrixHandle.promise
      const parsed = parseLiteratureMatrix(matrixRaw)
      current = updateStep(current, 0, {
        status: 'done',
        finishedAt: new Date().toISOString(),
        output: matrixRaw
      })
      setRun(current)
      await persist(current)

      setActiveStep(1)
      currentStepIndex = 1
      setStreamText('')
      const reviewHandle = startAI({
        messages: buildReviewNarrativeMessages(
          question || project.question,
          contextPapers,
          parsed ? JSON.stringify(parsed, null, 2) : matrixRaw,
          style,
          experience
        ),
        agentId: 'editor',
        maxTokens: 8192,
        onDelta: (_chunk, full) => setStreamText(full)
      })
      cancelRef.current = () => reviewHandle.cancel()
      const narrative = await reviewHandle.promise
      current = updateStep(current, 1, {
        status: 'done',
        finishedAt: new Date().toISOString(),
        output: narrative
      })
      current.output = narrative
      setRun(current)
      await persist(current)

      // The humanizer-zh pass is applied to the actual prose, not to a prompt
      // suggestion. A guard failure keeps the first draft rather than dropping
      // a citation or number.
      let finalNarrative = narrative
      let trace: HumanizerTrace | undefined
      if (narrative.trim()) {
        setStreamText('初稿已生成，正在检查模板腔、空泛过渡与作者声音…')
        const humanizerHandle = startHumanize({
          text: narrative,
          style,
          experience,
          sample: contextPapers
            .slice(0, 2)
            .map((paper) => paper.abstract)
            .filter(Boolean)
            .join('\n\n')
            .slice(0, 1800)
        })
        cancelRef.current = () => humanizerHandle.cancel()
        try {
          const editorial = await humanizerHandle.promise
          finalNarrative = editorial.text
          trace = editorial.meta
          if (editorial.guard === 'fallback' && editorial.note) toast.info(editorial.note)
        } catch (err) {
          if (isAborted(err)) throw err
          toast.info('humanizer-zh 文体检查未完成，保留初稿正文并继续审读。')
        }
      }
      current = updateStep(current, 1, {
        output: finalNarrative,
        humanizer: trace
      })
      current.output = finalNarrative
      setRun(current)
      await persist(current)

      setActiveStep(2)
      currentStepIndex = 2
      setStreamText('')
      const critiqueMessages = buildReviewerMessages({
        text: finalNarrative,
        question: question || project.question,
        focus: '文献综述的证据覆盖、比较是否公平、是否有过度结论或伪引用'
      })
      let critiqueText = ''
      try {
        const critiqueHandle = startAI({
          messages: critiqueMessages,
          agentId: 'reviewer',
          maxTokens: 8192,
          onDelta: (_chunk, full) => setStreamText(full)
        })
        cancelRef.current = () => critiqueHandle.cancel()
        critiqueText = await critiqueHandle.promise
      } catch (err) {
        if (isAborted(err)) throw err
        // Reasoning models can spend the whole budget before writing the answer.
        // Retry once with a larger budget instead of failing the whole workflow.
        setStreamText('')
        const retryHandle = startAI({
          messages: critiqueMessages,
          agentId: 'reviewer',
          maxTokens: 16384,
          onDelta: (_chunk, full) => setStreamText(full)
        })
        cancelRef.current = () => retryHandle.cancel()
        try {
          critiqueText = await retryHandle.promise
        } catch (second) {
          if (isAborted(second)) throw second
          const note = second instanceof AIRequestError ? second.message : readableError(second)
          current = updateStep(current, 2, {
            status: 'error',
            error: note,
            finishedAt: new Date().toISOString()
          })
          current.status = 'done'
          setRun(current)
          await persist(current)
          await onRefreshRuns()
          setStreamText('')
          setActiveStep(-1)
          setResultTab('review')
          toast.info('综述正文已保存；审读意见这次没有生成，可稍后重新运行本流程。')
          return
        }
      }
      current = updateStep(current, 2, {
        status: 'done',
        finishedAt: new Date().toISOString(),
        output: critiqueText
      })
      current.status = 'done'
      setRun(current)
      await persist(current)
      await onRefreshRuns()
      setStreamText('')
      setActiveStep(-1)
      setResultTab('review')
      toast.success('证据矩阵、综述正文与审读意见已保存。请逐条核对引文。')
    } catch (err) {
      const aborted = isAborted(err)
      const message = aborted ? '已停止生成，已完成的部分会保留。' : readableError(err)
      setError(message)
      current.status = aborted ? 'cancelled' : 'error'
      current = updateStep(current, currentStepIndex, {
        status: aborted ? 'pending' : 'error',
        error: message,
        finishedAt: new Date().toISOString()
      })
      setRun(current)
      try {
        await persist(current)
      } catch {
        // ignore secondary persistence error
      }
      if (!aborted) toast.error(message)
      await onRefreshRuns().catch(() => undefined)
    } finally {
      setRunning(false)
      cancelRef.current = null
    }
  }

  const copyReview = async (): Promise<void> => {
    if (!reviewText) return
    await getAPI().app.clipboardWrite(reviewText)
    toast.success('综述正文已复制。')
  }

  const exportMarkdown = async (): Promise<void> => {
    if (!run) return
    const content = buildReviewExport({
      title: run.title,
      question: String(run.input.question ?? question),
      review: reviewText,
      matrixMarkdown: matrixMd,
      critique,
      papers: evidencePapers
    })
    try {
      const result = await getAPI().app.saveAs({
        suggestedName: `文献综述-${project.title.slice(0, 24)}.md`,
        data: new TextEncoder().encode(content),
        filters: [{ name: 'Markdown', extensions: ['md'] }]
      })
      if (!result.canceled) toast.success('综述已导出。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  if (papers.length === 0) {
    return (
      <div className="review-empty">
        <EmptyState
          index="02"
          title="先让证据上船。"
          description="综述需要至少一篇文献。先检索开放来源，或者从知网导入题录。"
          action={
            <>
              <Button variant="primary" onClick={onGoSearch}>去检索文献</Button>
              <Button onClick={onGoLibrary}>打开文献库</Button>
            </>
          }
        />
      </div>
    )
  }

  const showForm = !run || formOpen
  return (
    <div className="review-view">
      <div className="review-headline">
        <div>
          <div className="eyebrow" style={{ color: 'var(--red)' }}>REVIEW WORKFLOW / 综述工作流</div>
          <h2 className="review-title">让证据先对齐，再让叙述发生。</h2>
          <p>
            三位研究角色按顺序工作：综述编纂员建立证据矩阵，学术编辑写成正文，审稿人检查过度结论。所有引用只来自下方
            <b> {contextPapers.length} 篇</b>项目文献。
          </p>
        </div>
        <div className="review-headline__actions">
          {run && !formOpen ? (
            <Button variant="ghost" size="sm" icon={<Play size={13} />} onClick={() => setFormOpen(true)}>
              再运行一次
            </Button>
          ) : null}
          {run && !running ? (
            <Button variant="ghost" size="sm" onClick={onGoLibrary}>调整文献选择</Button>
          ) : null}
          {reviewRuns.length > 1 ? (
            <select
              className="select-native review-history"
              value={selectedRunId ?? run?.id ?? ''}
              onChange={(event) => {
                setSelectedRunId(event.currentTarget.value)
                setFormOpen(false)
                setError('')
              }}
              aria-label="历史综述运行"
            >
              {reviewRuns.map((item) => (
                <option key={item.id} value={item.id}>
                  {formatDate(item.createdAt, true)} · {item.status === 'done' ? '已完成' : item.status === 'error' ? '出错' : item.status === 'cancelled' ? '已停止' : '进行中'}
                </option>
              ))}
            </select>
          ) : null}
        </div>
      </div>

      {showForm ? (
        <section className="review-brief">
          <div className="review-brief__main">
            <div className="review-brief__top">
              <div className="row" style={{ gap: 9 }}>
                <span className="eyebrow">RUN BRIEF / 本次任务</span>
                <span className="tag tag--signal">{contextPapers.length} 篇证据</span>
                {selectedPaperIds.length ? <span className="tag">来自已选</span> : <span className="tag">使用全部文献</span>}
              </div>
              <button type="button" className="link-btn" onClick={onGoLibrary}>选择文献 →</button>
            </div>
            <div className="field-row" style={{ marginTop: 16 }}>
              <Field label="本次要回答的问题">
                <textarea
                  className="textarea"
                  rows={3}
                  value={question}
                  onChange={(event) => setQuestion(event.currentTarget.value)}
                  placeholder={project.question || '本批文献能回答什么？'}
                />
              </Field>
              <div className="stack" style={{ gap: 12 }}>
                <Field label="写作风格">
                  <select className="select-native" value={style} onChange={(event) => setStyle(event.currentTarget.value)}>
                    <option>严谨综述 · 适合论文文献综述章节</option>
                    <option>简洁摘要 · 适合研究计划或开题</option>
                    <option>批判性综述 · 强调方法冲突与边界</option>
                    <option>基金背景 · 强调空白与机会</option>
                  </select>
                </Field>
                <Field label="额外约束" hint="例如：只讨论 2018 年后的人类研究；不要使用因果表述。">
                  <input
                    className="input"
                    value={instructions}
                    onChange={(event) => setInstructions(event.currentTarget.value)}
                    placeholder="可选"
                  />
                </Field>
              </div>
            </div>
            {!hasKey ? (
              <div className="inline-callout">
                <Warning size={15} />
                <span>尚未连接 AI 引擎。文献检索与整理仍可用；综述生成需要 API Key。</span>
                <button type="button" className="link-btn" onClick={() => setPage('settings')}>前往设置</button>
              </div>
            ) : null}
            {error ? <div className="inline-error" style={{ margin: '12px 0 0' }}>{error}</div> : null}
          </div>
          <div className="review-brief__side">
            <div className="review-agents">
              {STEP_META.map((step, index) => (
                <div key={step.agent} className="review-agent-row">
                  <span className="review-agent-row__index mono">0{index + 1}</span>
                  <AgentBadge agentId={step.agent} />
                  <span className="review-agent-row__detail">{step.detail}</span>
                </div>
              ))}
            </div>
            <Button
              variant="primary"
              size="lg"
              block
              loading={running}
              icon={<Sparkle size={15} />}
              disabled={running || !hasKey}
              onClick={() => void beginRun()}
            >
              生成证据矩阵与综述
            </Button>
            <p className="review-brief__note">约需 1–3 分钟 · 输出为草稿，必须核对</p>
          </div>
        </section>
      ) : null}

      {running ? (
        <section className="review-run">
          <div className="review-run__head">
            <div className="row" style={{ gap: 9 }}>
              <span className="status-dot status-dot--live" />
              <b>综述工作流运行中</b>
              <span className="muted text-xs">阶段 {Math.max(1, activeStep + 1)} / 3</span>
            </div>
            <Button
              variant="ghost"
              size="sm"
              icon={<Pause size={13} />}
              onClick={() => {
                cancelRef.current?.()
                toast.info('正在停止。已完成的内容会保留。')
              }}
            >
              停止生成
            </Button>
          </div>
          <div className="review-steps">
            {STEP_META.map((step, index) => {
              const status = run?.steps[index]?.status ?? 'pending'
              return (
                <div key={step.agent} className={cx('review-step', status === 'running' && 'is-running', status === 'done' && 'is-done', status === 'error' && 'is-error')}>
                  <span className="review-step__icon">
                    {status === 'running' ? <CircleNotch size={16} className="spin" /> : status === 'done' ? <CheckCircle size={17} weight="fill" /> : <span className="mono">0{index + 1}</span>}
                  </span>
                  <AgentBadge agentId={step.agent} />
                  <span className="review-step__title">{step.title}</span>
                </div>
              )
            })}
          </div>
          <div className="review-stream">
            <div className="review-stream__head">
              <span>{activeStep >= 0 ? `${AGENT_BY_ID[STEP_META[activeStep]?.agent ?? 'synthesizer'].name}正在输出` : '准备下一步…'}</span>
              <span className="mono">{streamText.length.toLocaleString('zh-CN')} 字符</span>
            </div>
            <pre>{streamText || '正在读取证据…'}</pre>
          </div>
        </section>
      ) : null}

      {run && !showForm ? (
        <>
          {run.status === 'error' || run.status === 'cancelled' ? (
            <div className="inline-error">
              <span>{run.steps.find((s) => s.error)?.error || (run.status === 'cancelled' ? '本次运行已停止。' : '本次运行没有完成。')}</span>
              <Button size="sm" variant="ghost" onClick={() => setFormOpen(true)}>重新运行</Button>
            </div>
          ) : null}
          <section className="review-result">
            <div className="review-result__bar">
              <Tabs
                items={[
                  { id: 'review', label: '综述正文' },
                  { id: 'matrix', label: '证据矩阵' },
                  { id: 'critique', label: '审读意见' },
                  { id: 'sources', label: '本次文献', count: contextPapers.length }
                ]}
                value={resultTab}
                onChange={setResultTab}
              />
              <div className="review-result__actions">
                <Button variant="ghost" size="sm" icon={<ClipboardText size={13} />} onClick={() => void copyReview()}>复制正文</Button>
                <Button variant="ghost" size="sm" icon={<DownloadSimple size={13} />} onClick={() => void exportMarkdown()}>导出</Button>
                <Button
                  variant="primary"
                  size="sm"
                  icon={<FileText size={13} />}
                  onClick={() => setPage('writing', { target: 'review' })}
                >
                  送往写作舱
                </Button>
              </div>
            </div>
            {resultTab === 'review' ? (
              <div className="review-result__body">
                <div className="review-manuscript">
                  <div className="review-manuscript__meta mono">
                    {run.title} · {formatDate(run.createdAt, true)} · AI ASSISTED DRAFT
                  </div>
                  {humanizerTrace ? (
                    <div className={cx('review-humanizer', humanizerTrace.guard === 'fallback' && 'is-fallback')}>
                      <div className="review-humanizer__head">
                        <span className="review-humanizer__mark">hz</span>
                        <b>humanizer-zh 已检查</b>
                        <span>模板腔 {humanizerTrace.beforeHits} → {humanizerTrace.afterHits}</span>
                        {humanizerTrace.issues.length ? <span>{humanizerTrace.issues.length} 处表达修正</span> : <span>未发现需改动项</span>}
                      </div>
                      {humanizerTrace.issues.length ? (
                        <details>
                          <summary>查看检查项</summary>
                          <ul>{humanizerTrace.issues.map((issue) => <li key={issue}>{issue}</li>)}</ul>
                        </details>
                      ) : null}
                      {humanizerTrace.note ? <p>{humanizerTrace.note}</p> : null}
                    </div>
                  ) : null}
                  {reviewText ? <Markdown>{reviewText}</Markdown> : <EmptyState compact title="尚未生成正文" description="运行工作流后，这里会出现可编辑的综述草稿。" />}
                </div>
                <aside className="review-aside">
                  <div className="review-aside__block">
                    <div className="eyebrow">EVIDENCE / 本次证据</div>
                    <div className="review-evidence-list">
                      {evidencePapers.slice(0, 12).map((paper, i) => (
                        <div key={paper.id} className="review-evidence">
                          <span className="mono">P{i + 1}</span>
                          <div>
                            <b>{paper.title}</b>
                            <span>{paper.year ?? 'n.d.'} · {paper.venue || paper.source}</span>
                          </div>
                        </div>
                      ))}
                    </div>
                    {evidencePapers.length > 12 ? <div className="hint">另有 {evidencePapers.length - 12} 篇</div> : null}
                  </div>
                  <div className="review-aside__block">
                    <div className="eyebrow">EVIDENCE HYGIENE / 核对清单</div>
                    <ul className="review-checks">
                      <li>每题录的作者、年份与期刊</li>
                      <li>正文引用编号是否对应真实文献</li>
                      <li>“显著”“首次”“证明”等措辞</li>
                      <li>研究空白是否有证据支持</li>
                    </ul>
                  </div>
                </aside>
              </div>
            ) : null}
            {resultTab === 'matrix' ? (
              <div className="review-panel-pad">
                {matrixMd ? <Markdown>{matrixMd}</Markdown> : <EmptyState compact title="还没有证据矩阵" description="重新运行综述工作流以生成。" />}
              </div>
            ) : null}
            {resultTab === 'critique' ? (
              <div className="review-panel-pad review-critique">
                {critique ? <Markdown>{critique}</Markdown> : <EmptyState compact title="未运行审读" description="工作流的第三步会生成审稿意见。" />}
              </div>
            ) : null}
            {resultTab === 'sources' ? (
              <div className="review-panel-pad">
                <div className="source-citations">
                  {evidencePapers.map((paper, i) => (
                    <div key={paper.id} className="source-citation">
                      <span className="mono">[P{i + 1}]</span>
                      <div>
                        <b>{paper.title}</b>
                        <span>{paper.authors.join(', ') || '作者未知'} · {paper.year ?? 'n.d.'} · {paper.venue || '来源未知'} {paper.doi ? `· DOI ${paper.doi}` : ''}</span>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            ) : null}
          </section>
          <div className="review-foot">
            <span className="mono">WORKFLOW ID {run.id.slice(0, 8).toUpperCase()}</span>
            <span>正文、矩阵与审读均为 AI 辅助草稿；正式使用前请逐条核验原文。</span>
            <button type="button" className="link-btn" onClick={() => setPage('settings')}>模型设置</button>
          </div>
        </>
      ) : null}

      {!run && !running ? (
        <div className="review-placeholder">
          <ArrowRight size={16} />
          <span>填写上方的任务简报，然后运行综述工作流。</span>
        </div>
      ) : null}
    </div>
  )
}

function updateStep(run: WorkflowRun, index: number, patch: Partial<WorkflowRun['steps'][number]>): WorkflowRun {
  return {
    ...run,
    steps: run.steps.map((step, i) => (i === index ? { ...step, ...patch } : step)),
    updatedAt: new Date().toISOString()
  }
}
