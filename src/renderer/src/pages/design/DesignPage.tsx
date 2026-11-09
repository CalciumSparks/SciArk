import { useEffect, useMemo, useState } from 'react'
import {
  ArrowRight,
  BookOpenText,
  CaretDown,
  Check,
  Copy,
  DownloadSimple,
  Flask,
  PencilSimple,
  Question,
  Sparkle,
  Trash,
  Warning
} from '@phosphor-icons/react'
import type { ExperimentPlan, Note, ProjectStage } from '@shared/types'
import { researchTypePreset, stageEnabled, stageSkippedReason } from '@shared/researchRoute'
import { buildExperimentPlanMessages, buildPlanCritiqueMessages } from '@shared/prompts'
import { parseExperimentAI, aiPlanToExperimentPlan } from '@shared/validation'
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { runAI } from '@/lib/ai'
import { copyToClipboard } from '@/lib/clipboard'
import { toast } from '@/store/toast'
import { PageHead } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { Field } from '@/components/ui/Field'
import { Markdown } from '@/components/ui/Markdown'
import { AgentBadge } from '@/components/ui/AgentBadge'
import { cx, formatDate, timeAgo } from '@/lib/format'
import { SampleSizeTool } from './SampleSizeTool'
import { EditPlanModal } from './EditPlanModal'

const DESIGN_TYPES = [
  ['由问题决定', '由方法学家根据问题判断'],
  ['随机对照实验', '组间随机分配，强调因果推断'],
  ['被试内实验', '同一被试多条件，控制个体差异'],
  ['混合设计', '组间 × 组内因素'],
  ['准实验', '无法随机分配的真实场景'],
  ['队列 / 观察研究', '纵向追踪暴露与结局'],
  ['问卷 / 量表研究', '横断面或追踪调查'],
  ['混合方法', '定量与定性证据互补']
] as const

const STATUS_LABEL: Record<ExperimentPlan['status'], string> = {
  draft: '草稿',
  reviewed: '已审读',
  final: '定稿'
}

function planMarkdown(plan: ExperimentPlan): string {
  return `# ${plan.title}

> ${plan.summary}

## 设计类型
${plan.designType}

## 可检验假设
${plan.hypothesis}

## 变量
${plan.variables.map((v) => `- **${v.name}**（${v.role}）：${v.levels}`).join('\n')}

## 组别
${plan.groups.map((g) => `- **${g.name}**：${g.description}${g.n ? `（n = ${g.n}）` : ''}`).join('\n')}

## 样本量
- 总样本：${plan.sampleSize.total ?? '待定'}
- 每组：${plan.sampleSize.perGroup ?? '待定'}
- 依据：${plan.sampleSize.rationale}（power = ${plan.sampleSize.power}, α = ${plan.sampleSize.alpha}, 效应量 ${plan.sampleSize.effectSize}）

## 材料
${plan.materials.map((m) => `- ${m}`).join('\n')}

## 执行流程
${plan.protocol.map((s) => `${s.step}. **${s.title}**（${s.duration}）\n   ${s.detail}`).join('\n')}

## 结局
${plan.outcomes.map((o) => `- **${o.name}**：${o.measure} · ${o.timepoint}`).join('\n')}

## 分析计划
${plan.analysisPlan.map((a) => `- ${a}`).join('\n')}

## 风险与缓解
${plan.risks.map((r) => `- **${r.risk}** → ${r.mitigation}`).join('\n')}

## 执行前核对
${plan.checklist.map((c) => `- [ ] ${c}`).join('\n')}

## 方案正文
${plan.sections.map((s) => `### ${s.title}\n${s.content}`).join('\n\n')}

---
*由智研方舟 · 方法学家生成，生成时间 ${formatDate(plan.createdAt, true)}。此方案为研究辅助草稿，需经研究者、导师与伦理审查确认。*
`
}

export function DesignPage(): React.JSX.Element {
  const project = useActiveProject()
  const setPage = useAppStore((s) => s.setPage)
  const hasKey = useAppStore((s) => Boolean(s.settings?.ai.hasApiKey))
  const [plans, setPlans] = useState<ExperimentPlan[]>([])
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const [question, setQuestion] = useState(project?.question ?? '')
  const [hypothesis, setHypothesis] = useState('')
  const [design, setDesign] = useState('由问题决定')
  const [constraints, setConstraints] = useState('')
  const [resources, setResources] = useState('')
  const [outcomes, setOutcomes] = useState('')
  const [showAdvanced, setShowAdvanced] = useState(false)
  const [generating, setGenerating] = useState(false)
  const [forceDesign, setForceDesign] = useState(false)
  const [generatedChars, setGeneratedChars] = useState(0)
  const [error, setError] = useState('')
  const [editOpen, setEditOpen] = useState(false)
  const [critique, setCritique] = useState('')
  const [reviewing, setReviewing] = useState(false)
  const [deleteArmed, setDeleteArmed] = useState(false)
  const [notes, setNotes] = useState<Note[]>([])

  const selected = useMemo(() => plans.find((p) => p.id === selectedId) ?? plans[0] ?? null, [plans, selectedId])

  const load = async (): Promise<void> => {
    if (!project) return
    setLoading(true)
    try {
      const [nextPlans, nextNotes] = await Promise.all([
        getAPI().experiments.list(project.id),
        getAPI().notes.list(project.id)
      ])
      setPlans(nextPlans)
      setNotes(nextNotes)
      setSelectedId((current) => current ?? nextPlans[0]?.id ?? null)
      setQuestion((current) => current || project.question)
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void load()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project?.id])

  useEffect(() => {
    if (!selected) {
      setCritique('')
      return
    }
    const reviewNote = notes
      .filter((note) => note.tags.includes('方案审读') && note.sourceId === selected.id)
      .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt))[0]
    setCritique(reviewNote?.content ?? '')
    setDeleteArmed(false)
  }, [selected?.id, notes])

  if (!project) return <div className="page" />

  const designEnabled = stageEnabled(project, 'design')
  const typePreset = researchTypePreset(project.researchType)
  const notApplicable = !designEnabled && !forceDesign

  const markDesignStage = async (): Promise<void> => {
    const currentStage = project.stage
    if (['question', 'literature'].includes(currentStage)) {
      try {
        const updated = await getAPI().projects.update(project.id, { stage: 'design' })
        useAppStore.setState({
          projects: useAppStore.getState().projects.map((p) => (p.id === updated.id ? updated : p))
        })
      } catch {
        // stage update is a convenience, not a blocker
      }
    }
  }

  const generate = async (): Promise<void> => {
    if (!question.trim()) {
      setError('先写清研究问题。方案需要围绕一个可检验的问题展开。')
      return
    }
    if (!hasKey) {
      setError('生成实验方案需要连接 AI 引擎。文献检索与数据工具仍可离线使用。')
      return
    }
    setGenerating(true)
    setError('')
    setGeneratedChars(0)
    try {
      const raw = await runAI({
        messages: buildExperimentPlanMessages({
          question,
          hypothesis,
          designType: design === '由问题决定' ? '' : design,
          field: project.field,
          constraints,
          resources,
          outcomes
        }),
        agentId: 'methodologist',
        json: true,
        onDelta: (_chunk, full) => setGeneratedChars(full.length)
      })
      const parsed = parseExperimentAI(raw)
      if (!parsed) throw new Error('方案结构无法解析。请重试，或在设置中换用更稳定的模型。')
      const plan = aiPlanToExperimentPlan(parsed, project.id, crypto.randomUUID(), question.slice(0, 60))
      const saved = await getAPI().experiments.save(project.id, plan)
      setPlans((prev) => [saved, ...prev])
      setSelectedId(saved.id)
      await markDesignStage()
      toast.success('方案已生成并保存。下一步是逐条核对变量、样本量与伦理边界。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setGenerating(false)
    }
  }

  const reviewPlan = async (): Promise<void> => {
    if (!selected) return
    if (!hasKey) {
      setError('方案审读需要连接 AI 引擎。')
      return
    }
    setReviewing(true)
    setError('')
    setCritique('')
    try {
      const text = await runAI({
        messages: buildPlanCritiqueMessages(selected),
        agentId: 'reviewer',
        onDelta: (_chunk, full) => setCritique(full)
      })
      const stamp = new Date().toISOString()
      const note: Note = {
        id: crypto.randomUUID(),
        projectId: project.id,
        title: `方案审读 · ${selected.title}`,
        content: text,
        tags: ['方案审读', '实验方案'],
        sourceType: 'note',
        sourceId: selected.id,
        createdAt: stamp,
        updatedAt: stamp
      }
      const savedNote = await getAPI().notes.save(project.id, note)
      setNotes((prev) => [savedNote, ...prev])
      if (selected.status === 'draft') {
        const updated = await getAPI().experiments.save(project.id, { ...selected, status: 'reviewed', updatedAt: stamp })
        setPlans((prev) => prev.map((p) => (p.id === updated.id ? updated : p)))
      }
      toast.success('审读意见已保存到知识库，方案状态已标记为已审读。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setReviewing(false)
    }
  }

  const exportPlan = async (): Promise<void> => {
    if (!selected) return
    try {
      const result = await getAPI().app.saveAs({
        suggestedName: `实验方案-${selected.title.slice(0, 30)}.md`,
        data: new TextEncoder().encode(planMarkdown(selected)),
        filters: [{ name: 'Markdown', extensions: ['md'] }]
      })
      if (!result.canceled) toast.success('方案已导出为 Markdown。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const removePlan = async (): Promise<void> => {
    if (!selected) return
    if (!deleteArmed) {
      setDeleteArmed(true)
      return
    }
    try {
      await getAPI().experiments.remove(project.id, selected.id)
      setPlans((prev) => prev.filter((p) => p.id !== selected.id))
      setSelectedId(null)
      toast.success('方案已删除。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  return (
    <div className="page design-page">
      <PageHead
        index="03"
        kicker={notApplicable ? 'NOT APPLICABLE ON THIS ROUTE' : 'RESEARCH DESIGN · PROTOCOL'}
        title={
          notApplicable ? (
            <>{typePreset.id === 'review' ? '综述设计' : '研究设计'}<span className="dot">.</span></>
          ) : (
            <>方案设计<span className="dot">.</span></>
          )
        }
        lede={
          notApplicable
            ? `当前课题是「${typePreset.label}」：${stageSkippedReason(project, 'design')} 这一步已从航线中跳过，不会阻挡你继续检索与写作。`
            : '把研究问题落成可执行、可预注册的变量、样本量、流程与风险清单。生成后逐条核对，再开始采集数据。'
        }
        actions={
          selected ? (
            <>
              <Button variant="ghost" icon={<DownloadSimple size={15} />} onClick={() => void exportPlan()}>导出方案</Button>
              <Button icon={<PencilSimple size={15} />} onClick={() => setEditOpen(true)}>编辑方案</Button>
            </>
          ) : null
        }
      />

      {notApplicable ? (
        <section className="panel design-na">
          <div className="design-na__glyph">
            <span className="mono">03</span>
            <Flask size={40} weight="thin" />
          </div>
          <div className="eyebrow">THIS STAGE IS NOT ON YOUR ROUTE</div>
          <h2 className="design-na__title">这一步不在当前航线上。</h2>
          <p className="design-na__text">
            「{typePreset.label}」通常不需要实验方案：{stageSkippedReason(project, 'design')}
            如果你想改航线，到「编辑课题 → 航线步骤」重新打开；如果确实需要实验方案，也可以临时生成一份。
          </p>
          {typePreset.id === 'review' ? (
            <div className="design-na__checklist">
              <div className="eyebrow">综述方案可以在文献雷达里完成</div>
              <ul>
                <li>检索数据库、时间范围与检索式（可先写中文，再用 AI 扩展同义词）。</li>
                <li>纳入 / 排除标准，以及标题摘要与全文两轮筛选记录。</li>
                <li>质量评价工具（RoB 2、MINORS、NOS 等）与双人核对策略。</li>
                <li>综合方法：主题综合、效应量合并或叙述性综合，并说明异质性来源。</li>
                <li>PRISMA 流程图与证据矩阵，最终进入写作舱成稿。</li>
              </ul>
            </div>
          ) : null}
          <div className="design-na__actions">
            <Button variant="primary" icon={<BookOpenText size={15} />} onClick={() => setPage('literature', { target: 'review' })}>
              去文献雷达做证据综合
            </Button>
            <Button variant="ghost" icon={<ArrowRight size={15} />} onClick={() => setPage('writing')}>
              直接去写作舱
            </Button>
            <Button variant="ghost" icon={<Flask size={15} />} onClick={() => setForceDesign(true)}>
              仍然生成实验方案
            </Button>
          </div>
          <div className="hint">
            提示：实验方案模板面向实证研究；综述与理论研究的“设计”通常是检索、筛选与论证结构，不在这里生成。
          </div>
        </section>
      ) : (
      <div className="design-layout">
        <div className="design-side">
          <section className="design-brief panel">
            <div className="panel__head">
              <div className="panel__title"><Flask size={14} /> 方案简报</div>
              <span className="mono text-xs muted">METHODOLOGIST</span>
            </div>
            <div className="panel__body design-form">
              <Field label="研究问题">
                <textarea
                  className="textarea"
                  rows={3}
                  value={question}
                  onChange={(event) => setQuestion(event.currentTarget.value)}
                  placeholder="谁 / 在什么条件下 / 哪些变量之间 / 有什么关系？"
                />
              </Field>
              <Field label="初步假设" hint="可以留空，由方法学家提出可检验版本。">
                <textarea
                  className="textarea"
                  rows={2}
                  value={hypothesis}
                  onChange={(event) => setHypothesis(event.currentTarget.value)}
                  placeholder="例如：睡眠限制组的后测抑制控制表现显著低于对照组。"
                />
              </Field>
              <Field label="设计类型">
                <select className="select-native" value={design} onChange={(event) => setDesign(event.currentTarget.value)}>
                  {DESIGN_TYPES.map(([value, label]) => (
                    <option key={value} value={value}>{value === '由问题决定' ? value : `${value} · ${label}`}</option>
                  ))}
                </select>
              </Field>
              <button type="button" className="design-more-toggle" aria-expanded={showAdvanced} onClick={() => setShowAdvanced((value) => !value)}>
                <CaretDown size={12} style={{ transform: showAdvanced ? 'rotate(180deg)' : undefined }} />
                {showAdvanced ? '收起条件与结局' : '补充限制、资源与期望结局'}
              </button>
              {showAdvanced ? (
                <>
                  <div className="field-row">
                    <Field label="现实限制">
                      <textarea
                        className="textarea"
                        rows={2}
                        value={constraints}
                        onChange={(event) => setConstraints(event.currentTarget.value)}
                        placeholder="时间、样本、伦理、设备…"
                      />
                    </Field>
                    <Field label="可用资源">
                      <textarea
                        className="textarea"
                        rows={2}
                        value={resources}
                        onChange={(event) => setResources(event.currentTarget.value)}
                        placeholder="实验室、量表、设备、已有数据…"
                      />
                    </Field>
                  </div>
                  <Field label="希望测量的结局">
                    <input
                      className="input"
                      value={outcomes}
                      onChange={(event) => setOutcomes(event.currentTarget.value)}
                      placeholder="例如：Stroop 反应时、正确率、疲劳 VAS"
                    />
                  </Field>
                </>
              ) : null}
              <div className="design-form__agent">
                <AgentBadge agentId="methodologist" />
                <span>变量操作化 · 样本量依据 · 偏倚控制</span>
              </div>
              {!hasKey ? (
                <div className="inline-callout" style={{ marginTop: 0 }}>
                  <Warning size={14} />
                  <span>生成方案需要连接 AI 引擎。</span>
                  <button type="button" className="link-btn" onClick={() => setPage('settings')}>去连接</button>
                </div>
              ) : null}
              {error ? <div className="inline-error" style={{ marginBottom: 0 }}>{error}</div> : null}
              {generating ? (
                <div className="plan-generating">
                  <div className="plan-generating__pulse"><span /></div>
                  <div>
                    <b>方法学家正在设计方案…</b>
                    <span>拆解变量、配置对照与流程 · 已生成 {generatedChars.toLocaleString('zh-CN')} 字符</span>
                  </div>
                </div>
              ) : null}
              <Button
                variant="primary"
                size="lg"
                block
                icon={<Sparkle size={15} />}
                loading={generating}
                disabled={!hasKey || generating}
                onClick={() => void generate()}
              >
                {plans.length ? '生成一份新方案' : '生成实验方案'}
              </Button>
              <p className="design-form__fine">
                方案中的样本量依据与伦理说明是起草，不是审批。涉及人类/动物研究必须经过伦理审查。
              </p>
            </div>
          </section>
          <SampleSizeTool />
        </div>

        <div className="design-main">
          {selected ? (
            <article className="protocol">
              <div className="protocol__head">
                <div>
                  <div className="row" style={{ gap: 8, flexWrap: 'wrap' }}>
                    <span className="eyebrow" style={{ color: 'var(--red)' }}>PROTOCOL / 方案 {String(plans.length).padStart(2, '0')}</span>
                    <span className={cx('tag', selected.status === 'final' ? 'tag--signal' : selected.status === 'reviewed' ? 'tag--pine' : 'tag--red')}>
                      {STATUS_LABEL[selected.status]}
                    </span>
                    {plans.length > 1 ? (
                      <select
                        className="select-native protocol__select"
                        value={selected.id}
                        onChange={(event) => setSelectedId(event.currentTarget.value)}
                        aria-label="选择历史方案"
                      >
                        {plans.map((plan) => (
                          <option key={plan.id} value={plan.id}>{plan.title}</option>
                        ))}
                      </select>
                    ) : null}
                  </div>
                  <h2 className="protocol__title">{selected.title}</h2>
                  <p className="protocol__summary">{selected.summary}</p>
                </div>
                <div className="protocol__actions">
                  <Button
                    size="sm"
                    variant="ghost"
                    loading={reviewing}
                    icon={<BookOpenText size={14} />}
                    onClick={() => void reviewPlan()}
                  >
                    方法审读
                  </Button>
                  <Button size="sm" variant="ghost" icon={<Copy size={14} />} onClick={() => void copyToClipboard(planMarkdown(selected)).then((ok) => ok && toast.success('方案已复制。'))}>
                    复制
                  </Button>
                  <Button size="sm" variant="ghost" className="protocol__delete" icon={<Trash size={13} />} onClick={() => void removePlan()}>
                    {deleteArmed ? '确认删除' : '删除'}
                  </Button>
                </div>
              </div>

              <div className="protocol__meta">
                <div><span className="eyebrow">设计类型</span><b>{selected.designType || '待明确'}</b></div>
                <div><span className="eyebrow">总样本</span><b className="display">{selected.sampleSize.total ?? '待定'}</b></div>
                <div><span className="eyebrow">检验力</span><b>{selected.sampleSize.power ? `${Math.round(Number(selected.sampleSize.power) * 100)}%` : '—'} / α {selected.sampleSize.alpha ?? '—'}</b></div>
                <div><span className="eyebrow">更新</span><b>{timeAgo(selected.updatedAt)}</b></div>
              </div>

              <section className="protocol__hypothesis">
                <div className="eyebrow">TESTABLE HYPOTHESIS / 可检验假设</div>
                <p>{selected.hypothesis || '尚未形成明确假设。建议回到研究问题，明确自变量、因变量与预期方向。'}</p>
              </section>

              <div className="protocol__grid">
                <section className="protocol__block">
                  <div className="protocol__block-head"><h3>变量与操作化</h3><span className="mono">{selected.variables.length} 项</span></div>
                  <div className="table-wrap protocol-table">
                    <table className="data-table">
                      <thead><tr><th>变量</th><th>角色</th><th>水平 / 测量</th></tr></thead>
                      <tbody>
                        {selected.variables.map((variable, index) => (
                          <tr key={`${variable.name}-${index}`}>
                            <td><b>{variable.name}</b></td>
                            <td><span className="tag">{variable.role}</span></td>
                            <td>{variable.levels}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </section>
                <section className="protocol__block">
                  <div className="protocol__block-head"><h3>样本与组别</h3><span className="mono">n = {selected.sampleSize.total ?? '—'}</span></div>
                  <div className="protocol-groups">
                    {selected.groups.map((group) => (
                      <div key={group.name} className="protocol-group">
                        <div className="protocol-group__mark">{group.n ?? '—'}</div>
                        <div><b>{group.name}</b><p>{group.description}</p></div>
                      </div>
                    ))}
                  </div>
                  <div className="sample-rationale">
                    <span className="eyebrow">样本量依据</span>
                    <p>{selected.sampleSize.rationale}</p>
                    <span className="tag">Effect size · {selected.sampleSize.effectSize}</span>
                  </div>
                </section>
              </div>

              <section className="protocol__block">
                <div className="protocol__block-head"><h3>执行流程</h3><span className="mono">{selected.protocol.length} STEPS</span></div>
                <div className="protocol-timeline">
                  {selected.protocol.map((step, index) => (
                    <div key={`${step.step}-${step.title}`} className="protocol-step">
                      <div className="protocol-step__marker">
                        <span className="mono">{String(index + 1).padStart(2, '0')}</span>
                        {index < selected.protocol.length - 1 ? <i /> : null}
                      </div>
                      <div className="protocol-step__body">
                        <div className="row row--between" style={{ gap: 12 }}>
                          <b>{step.title}</b>
                          <span className="mono text-xs muted">{step.duration}</span>
                        </div>
                        <p>{step.detail}</p>
                      </div>
                    </div>
                  ))}
                </div>
              </section>

              <div className="protocol__grid">
                <section className="protocol__block">
                  <div className="protocol__block-head"><h3>结局与测量</h3></div>
                  <div className="protocol-outcomes">
                    {selected.outcomes.map((outcome) => (
                      <div key={outcome.name} className="protocol-outcome">
                        <b>{outcome.name}</b>
                        <span>{outcome.measure}</span>
                        <span className="tag">{outcome.timepoint}</span>
                      </div>
                    ))}
                  </div>
                  <div className="protocol__block-head" style={{ marginTop: 18 }}><h3>材料与工具</h3></div>
                  <ul className="protocol-list">{selected.materials.map((item) => <li key={item}>{item}</li>)}</ul>
                </section>
                <section className="protocol__block">
                  <div className="protocol__block-head"><h3>分析计划</h3></div>
                  <ul className="protocol-list protocol-list--numbered">
                    {selected.analysisPlan.map((item) => <li key={item}>{item}</li>)}
                  </ul>
                </section>
              </div>

              <section className="protocol__block">
                <div className="protocol__block-head"><h3>风险与伦理边界</h3><span className="tag tag--red">必须复核</span></div>
                <div className="protocol-risks">
                  {selected.risks.map((risk) => (
                    <div key={risk.risk} className="protocol-risk">
                      <span className="protocol-risk__icon">!</span>
                      <div><b>{risk.risk}</b><p>{risk.mitigation}</p></div>
                    </div>
                  ))}
                </div>
              </section>

              <div className="protocol__grid">
                <section className="protocol__block">
                  <div className="protocol__block-head"><h3>执行前核对</h3></div>
                  <ul className="protocol-checklist">
                    {selected.checklist.map((item) => (
                      <li key={item}><span className="check-box"><Check size={10} /></span>{item}</li>
                    ))}
                  </ul>
                </section>
                <section className="protocol__block">
                  <div className="protocol__block-head"><h3>方案正文</h3></div>
                  <div className="protocol-sections">
                    {selected.sections.map((section) => (
                      <details key={section.key}>
                        <summary>{section.title}</summary>
                        <p>{section.content}</p>
                      </details>
                    ))}
                  </div>
                </section>
              </div>

              {critique || reviewing ? (
                <section className="protocol-critique">
                  <div className="protocol-critique__head">
                    <div className="row" style={{ gap: 8 }}><AgentBadge agentId="reviewer" /><b>方法审读意见</b></div>
                    {reviewing ? <span className="status-dot status-dot--live" /> : <span className="mono text-xs muted">已存入知识库</span>}
                  </div>
                  {critique ? <Markdown>{critique}</Markdown> : <p className="hint">审稿人正在检查方案能否真正执行…</p>}
                </section>
              ) : null}

              <div className="protocol__foot">
                <span>生成于 {formatDate(selected.createdAt, true)} · 方案 ID {selected.id.slice(0, 8)}</span>
                <span>AI 方案为辅助草稿，不是伦理审批或预注册。</span>
              </div>
            </article>
          ) : (
            <div className="design-empty">
              <div className="design-empty__glyph">
                <span className="mono">03</span>
                <Flask size={42} weight="thin" />
              </div>
              <div className="eyebrow">PROTOCOL NOT YET DRAWN</div>
              <h2 className="design-empty__title">先把假设放上工作台。</h2>
              <p>
                填写左侧的方案简报，方法学家会生成变量操作化、分组、样本量依据、流程、风险和核对清单。
                生成后你仍然需要逐条核对，尤其是样本量、伦理与测量效度。
              </p>
              <div className="design-empty__list">
                <span><Question size={13} /> 问题是否可被证据回答？</span>
                <span><ArrowRight size={13} /> 变量是否有可操作的定义？</span>
                <span><Warning size={13} /> 风险与伦理边界是否交代？</span>
              </div>
            </div>
          )}
          {loading ? <div className="design-loading"><div className="loading-line" /></div> : null}
        </div>
      </div>
      )}

      {selected ? (
        <EditPlanModal
          open={editOpen}
          onOpenChange={setEditOpen}
          plan={selected}
          onSaved={(saved) => {
            setPlans((prev) => prev.map((p) => (p.id === saved.id ? saved : p)))
            setSelectedId(saved.id)
          }}
        />
      ) : null}
    </div>
  )
}


