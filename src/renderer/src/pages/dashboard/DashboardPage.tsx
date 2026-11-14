import { useEffect, useMemo, useState } from 'react'
import {
  ArrowRight,
  BookOpenText,
  ChartBar,
  Check,
  Database,
  FileText,
  Flask,
  NotePencil,
  PencilSimple,
  Sparkle,
  Plus
} from '@phosphor-icons/react'
import type { DashboardSummary, Project, ProjectStage } from '@shared/types'
import { effectiveStage, enabledRoute, stageEnabled, stageEnglish, stageTitle } from '@shared/researchRoute'
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { formatCoordinates, useGeoLocation } from '@/lib/geo'
import { toast } from '@/store/toast'
import { PageHead } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { Compass, StageGlyph } from '@/components/brand/Logo'
import { AgentBadge } from '@/components/ui/AgentBadge'
import { cx, daysSince, formatDate, timeAgo, todayLabel } from '@/lib/format'
import { ProjectEditModal } from './ProjectEditModal'

const STAGES: {
  key: ProjectStage
  index: string
  title: string
  en: string
  page: 'dashboard' | 'literature' | 'design' | 'data' | 'writing'
  countLabel: (summary: DashboardSummary) => string
}[] = [
  {
    key: 'question',
    index: '01',
    title: '选题',
    en: 'QUESTION',
    page: 'design',
    countLabel: (s) => (s.stageCounts.question ? '已定题' : '待收束')
  },
  {
    key: 'literature',
    index: '02',
    title: '文献',
    en: 'EVIDENCE',
    page: 'literature',
    countLabel: (s) => `${s.papers} 篇`
  },
  {
    key: 'design',
    index: '03',
    title: '方案',
    en: 'DESIGN',
    page: 'design',
    countLabel: (s) => `${s.experiments} 份`
  },
  {
    key: 'data',
    index: '04',
    title: '数据',
    en: 'ANALYSIS',
    page: 'data',
    countLabel: (s) => `${s.datasets} 组`
  },
  {
    key: 'writing',
    index: '05',
    title: '成稿',
    en: 'MANUSCRIPT',
    page: 'writing',
    countLabel: (s) => (s.words ? `${s.words.toLocaleString('zh-CN')} 字` : '未起笔')
  }
]

const STAGE_ORDER: ProjectStage[] = ['question', 'literature', 'design', 'data', 'writing', 'done']

interface NextAction {
  title: string
  desc: string
  cta: string
  page: 'literature' | 'design' | 'data' | 'writing' | 'dashboard'
  target?: string
  icon: React.ReactNode
  agent: 'scout' | 'synthesizer' | 'methodologist' | 'analyst' | 'editor'
  requiresAI?: boolean
}

function nextAction(project: Project, summary: DashboardSummary): NextAction | null {
  if (!project.question.trim()) {
    return {
      title: '先把研究问题写下来',
      desc: '研究问题会成为检索、证据综合与写作的边界。写一句可以被证据回答的话，之后随时可以修改。',
      cta: '编辑研究问题',
      page: 'dashboard',
      icon: <PencilSimple size={16} />,
      agent: 'methodologist',
      requiresAI: false
    }
  }
  const stage = effectiveStage(project)
  if (stage === 'question') {
    if (!stageEnabled(project, 'design')) {
      return {
        title: summary.papers ? '把已有文献收束成证据结构' : '先让文献雷达扫一遍你的问题',
        desc: summary.papers
          ? `当前已收入 ${summary.papers} 篇文献。这类研究不需要实验方案，下一步是从文献中提炼主题、方法差异与空白。`
          : '这类研究不需要设计实验；先用免费开放来源把相关文献找齐。',
        cta: summary.papers ? '生成证据矩阵' : '开始检索文献',
        page: 'literature',
        target: summary.papers ? 'review' : 'search',
        icon: summary.papers ? <Sparkle size={16} /> : <BookOpenText size={16} />,
        agent: summary.papers ? 'synthesizer' : 'scout',
        requiresAI: Boolean(summary.papers)
      }
    }
    return {
      title: '把问题收束成一个可检验的研究假设',
      desc: '用方法学家拆清变量、对照与边界条件；之后所有检索和统计都围绕它展开。',
      cta: '进入方案设计',
      page: 'design',
      icon: <Flask size={16} />,
      agent: 'methodologist',
      requiresAI: true
    }
  }
  if (stage === 'literature') {
    if (!summary.papers) {
      return {
        title: '先让文献雷达扫一遍你的问题',
        desc: '默认接入 6 个免费开放来源。检索式可以先用中文；AI 拆解检索式是可选的。',
        cta: '开始检索文献',
        page: 'literature',
        target: 'search',
        icon: <BookOpenText size={16} />,
        agent: 'scout',
        requiresAI: false
      }
    }
    return {
      title: '把零散题录，收束成一张可引用的证据矩阵',
      desc: `当前已收入 ${summary.papers} 篇文献，已读 ${summary.reviewedPapers} 篇。让综述编纂员跨研究比较主题、方法、冲突与空白。`,
      cta: '生成证据矩阵',
      page: 'literature',
      target: 'review',
      icon: <Sparkle size={16} />,
      agent: 'synthesizer',
      requiresAI: true
    }
  }
  if (stage === 'design') {
    return {
      title: summary.experiments ? '复核方案里的样本量与执行清单' : '把研究问题落成一份可执行方案',
      desc: summary.experiments
        ? '已有方案。检查变量操作化、样本量依据、偏倚控制与伦理边界，再进入数据采集。'
        : '让方法学家生成变量、分组、流程、样本量依据与风险清单。',
      cta: summary.experiments ? '打开方案设计' : '设计实验方案',
      page: 'design',
      icon: <Flask size={16} />,
      agent: 'methodologist',
      requiresAI: !summary.experiments
    }
  }
  if (stage === 'data') {
    if (!summary.datasets) {
      return {
        title: '把原始数据放上船',
        desc: 'CSV、TSV、Excel 都可以。先看数据剖面，再决定清洗规则；原始文件不会被覆盖。',
        cta: '导入实验数据',
        page: 'data',
        target: 'import',
        icon: <Database size={16} />,
        agent: 'analyst',
        requiresAI: false
      }
    }
    return {
      title: '先看数据剖面，再让数字说话',
      desc: `已有 ${summary.datasets} 个数据集与 ${summary.charts} 张图表。检查缺失、类型与异常值，然后运行预设的统计检验。`,
      cta: '检查数据与统计',
      page: 'data',
      target: 'profile',
      icon: <ChartBar size={16} />,
      agent: 'analyst',
      requiresAI: false
    }
  }
  if (stage === 'writing') {
    return {
      title: summary.words ? '继续打磨论证，而不是堆更多句子' : '把项目证据接成一份论文初稿',
      desc: summary.words
        ? `当前正文约 ${summary.words.toLocaleString('zh-CN')} 字（不含参考文献）。选择章节，让学术编辑在保留事实和引文的前提下改写，或手动继续。`
        : '从摘要、引言或方法开始。你可以手动写作，也可以让 AI 只使用项目内证据起草；缺失处会标记待补。',
      cta: summary.words ? '继续写作' : '起草论文初稿',
      page: 'writing',
      icon: <NotePencil size={16} />,
      agent: 'editor',
      requiresAI: !summary.words
    }
  }
  return null
}

interface TaskItem {
  id: string
  label: string
  meta: string
  page: 'literature' | 'design' | 'data' | 'charts' | 'writing' | 'knowledge'
  target?: string
  requiresAI?: boolean
}

function buildTasks(summary: DashboardSummary, project: Project): TaskItem[] {
  const items: TaskItem[] = []
  const stage = effectiveStage(project)
  if (!project.question.trim()) {
    items.push({ id: 'question', label: '写出可检验的研究问题', meta: '项目上下文', page: 'design' })
  }
  if (stage === 'question' || stage === 'literature') {
    if (summary.papers === 0) {
      items.push({ id: 'search', label: '检索并收入至少 5 篇文献', meta: '文献雷达 · 免费开放来源', page: 'literature', target: 'search' })
    } else {
      if (summary.reviewedPapers < Math.min(3, summary.papers)) {
        items.push({
          id: 'read',
          label: `标记 ${Math.min(3, summary.papers) - summary.reviewedPapers} 篇文献为已读`,
          meta: '先完成筛选，再进入综合',
          page: 'literature',
          target: 'library'
        })
      }
      items.push({
        id: 'review',
        label: '生成证据矩阵与综述草稿',
        meta: '综述编纂员 → 学术编辑 → 审稿人 · 需 AI',
        page: 'literature',
        target: 'review',
        requiresAI: true
      })
    }
    items.push({ id: 'note', label: '把关键判断整理成研究笔记', meta: '知识库 · 本地保存', page: 'knowledge' })
    if (items.length < 3) {
      if (stageEnabled(project, 'design')) {
        items.push({ id: 'plan', label: '为下一阶段准备实验方案', meta: '方法学家 · 变量与样本量', page: 'design', requiresAI: true })
      } else {
        items.push({ id: 'outline', label: '把综述结构写成写作提纲', meta: '写作舱 · 本地保存', page: 'writing' })
      }
    }
  } else if (stage === 'design') {
    items.push({ id: 'check-plan', label: summary.experiments ? '复核样本量依据与执行清单' : '生成一份可执行实验方案', meta: '方案设计 · 样本量 / 风险 / 伦理', page: 'design', requiresAI: !summary.experiments })
    items.push({ id: 'note', label: '把关键判断整理成研究笔记', meta: '知识库 · 本地保存', page: 'knowledge' })
    items.push({ id: 'data-next', label: summary.datasets ? '检查数据剖面' : '导入第一组实验数据', meta: '数据工作台 · CSV / XLSX', page: 'data', target: summary.datasets ? 'profile' : 'import' })
  } else if (stage === 'data') {
    if (!summary.datasets) {
      items.push({ id: 'data', label: '导入一组实验数据并检查缺失', meta: 'CSV / TSV / XLSX', page: 'data', target: 'import' })
    } else {
      items.push({ id: 'profile', label: '检查数据剖面与缺失规则', meta: '数据工作台 · 本地统计', page: 'data', target: 'profile' })
      items.push({ id: 'analysis', label: '运行一次预设的统计分析', meta: 'Welch t / ANOVA / 相关 / 回归', page: 'data' })
      if (summary.charts === 0) {
        items.push({ id: 'chart', label: '为数据做第一张学术图表', meta: '图表编辑 · 字段映射', page: 'charts' })
      }
    }
    items.push({ id: 'ask', label: '向项目知识库提一个具体问题', meta: '知识馆员 · 本地检索 · 需 AI 才生成回答', page: 'knowledge', requiresAI: true })
  } else if (stage === 'writing') {
    items.push({ id: 'write', label: summary.words ? '继续完善当前章节' : '建立文稿并写下第一段', meta: '写作舱 · 自动保存', page: 'writing' })
    items.push({ id: 'citations', label: '核对正文引用与参考文献', meta: '写作舱 · 引文编号', page: 'writing' })
    items.push({ id: 'review', label: '让审稿人通读全稿', meta: '同行审读 · 需 AI', page: 'writing', requiresAI: true })
    items.push({ id: 'note', label: '记录一条写作决策笔记', meta: '知识库 · 本地保存', page: 'knowledge' })
  } else {
    items.push({ id: 'final-check', label: '回顾引文、统计与限制陈述', meta: '研究航图 · 交付前核对', page: 'literature', target: 'library' })
    items.push({ id: 'versions', label: '建立文稿版本快照', meta: '写作舱 · 可恢复', page: 'writing' })
  }
  return items.slice(0, 4)
}

export function DashboardPage(): React.JSX.Element {
  const geo = useGeoLocation()
  const project = useActiveProject()
  const setPage = useAppStore((s) => s.setPage)
  const hasKey = useAppStore((s) => Boolean(s.settings?.ai.hasApiKey))
  const [summary, setSummary] = useState<DashboardSummary | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')
  const [editOpen, setEditOpen] = useState(false)
  const [checked, setChecked] = useState<string[]>([])

  const load = async (): Promise<void> => {
    if (!project) return
    setLoading(true)
    try {
      const data = await getAPI().projects.dashboard(project.id)
      setSummary(data)
      setError('')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void load()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project?.id])

  useEffect(() => {
    if (!project) return
    try {
      const raw = localStorage.getItem(`sciark.todos.${project.id}.${new Date().toDateString()}`)
      setChecked(raw ? (JSON.parse(raw) as string[]) : [])
    } catch {
      setChecked([])
    }
  }, [project?.id])

  const tasks = useMemo(() => (summary && project ? buildTasks(summary, project) : []), [summary, project])
  const action = useMemo(() => (summary && project ? nextAction(project, summary) : null), [summary, project])

  if (!project) return <div className="page" />

  const routeKeys = enabledRoute(project)
  const routeStages = routeKeys.map((key, index) => {
    const base = STAGES.find((stage) => stage.key === key) ?? STAGES[0]
    return {
      ...base,
      index: String(index + 1).padStart(2, '0'),
      title: stageTitle(project, key),
      en: stageEnglish(project, key)
    }
  })
  const effective = effectiveStage(project)
  const currentIndex = Math.max(0, routeKeys.indexOf(effective))
  const currentStage = routeStages[Math.min(routeStages.length - 1, currentIndex)] ?? routeStages[0]
  const toggleTask = (id: string): void => {
    const next = checked.includes(id) ? checked.filter((t) => t !== id) : [...checked, id]
    setChecked(next)
    localStorage.setItem(`sciark.todos.${project.id}.${new Date().toDateString()}`, JSON.stringify(next))
  }

  const navigate = (page: TaskItem['page'] | NextAction['page'], target?: string): void => {
    setPage(page, target ? { target } : undefined)
  }

  const stageAction = (stage: ProjectStage): void => {
    if (stage === 'question') {
      setEditOpen(true)
      return
    }
    if (stage === 'done') return
    const page = stage === 'literature' ? 'literature' : stage === 'design' ? 'design' : stage === 'data' ? 'data' : 'writing'
    setPage(page)
  }

  const completeTasks = tasks.filter((t) => checked.includes(t.id)).length
  const completion = tasks.length ? Math.round((completeTasks / tasks.length) * 100) : 100
  const date = todayLabel()

  return (
    <div className="page dash-page">
      <PageHead
        index="01"
        kicker={<>RESEARCH CHART · {date}</>}
        title={
          <>
            研究航图<span className="dot">.</span>
          </>
        }
        lede={
          <>
            这里是「{project.title}」的当前方位。每项证据与产物都会留在航线上；不连接 AI 时，检索、阅读、统计与手动写作仍然可用。
          </>
        }
        actions={
          <>
            <Button variant="ghost" icon={<PencilSimple size={15} />} onClick={() => setEditOpen(true)}>
              编辑课题
            </Button>
            <Button
              variant="default"
              icon={<Plus size={15} />}
              onClick={() => navigate('literature', 'import')}
            >
              导入文献
            </Button>
          </>
        }
      />

      {error ? (
        <div className="inline-error">
          <span>{error}</span>
          <Button size="sm" variant="ghost" onClick={() => void load()}>重试</Button>
        </div>
      ) : null}

      <section className="voyage-board" aria-label="研究航线">
        <div className="voyage-board__grid" aria-hidden />
        <div className="voyage-board__head">
          <div className="row" style={{ gap: 12 }}>
            <span className="eyebrow" style={{ color: 'var(--ink-faint)' }}>RESEARCH ROUTE / 研究航线</span>
            <span className="voyage-board__stamp mono">NO. {project.createdAt.slice(0, 10).replace(/-/g, '')}</span>
          </div>
          <div className="row" style={{ gap: 18 }}>
            <span className="voyage-board__day mono">DAY {String(daysSince(project.createdAt)).padStart(3, '0')}</span>
            <span className="voyage-board__coords mono">{formatCoordinates(geo)}</span>
            <Compass size={42} />
          </div>
        </div>

        <div className="voyage-route">
          <div className="voyage-route__line" aria-hidden>
            <span className="voyage-route__line-done" style={{ width: `${Math.max(0, (currentIndex / Math.max(1, routeStages.length - 1)) * 100)}%` }} />
            <span className="voyage-route__line-dot" style={{ left: `${Math.max(0, (currentIndex / Math.max(1, routeStages.length - 1)) * 100)}%` }} />
          </div>
          <div className="voyage-stages">
            {routeStages.map((stage, index) => {
              const isCurrent = effective === stage.key || (effective === 'done' && stage.key === 'writing')
              const isDone = effective === 'done' ? stage.key !== 'writing' : index < currentIndex
              return (
                <button
                  type="button"
                  key={stage.key}
                  className={cx('voyage-stage', isCurrent && 'is-current', isDone && 'is-done')}
                  onClick={() => stageAction(stage.key)}
                  aria-current={isCurrent ? 'step' : undefined}
                >
                  <div className="voyage-stage__top">
                    {isCurrent ? <span className="voyage-stage__current">当前坐标</span> : <span className="voyage-stage__en mono">{stage.en}</span>}
                    <StageGlyph stage={index + 1} active={isCurrent} />
                  </div>
                  <div className="voyage-stage__name">
                    <span className="voyage-stage__index mono">{stage.index}</span>
                    <span className="display">{stage.title}</span>
                  </div>
                  <div className="voyage-stage__meta">
                    <span>{summary ? stage.countLabel(summary) : '—'}</span>
                    {isDone ? <span className="voyage-stage__tick">已过</span> : null}
                  </div>
                  {index < routeStages.length - 1 ? <span className="voyage-stage__connector" aria-hidden /> : null}
                </button>
              )
            })}
          </div>
        </div>

        <div className="voyage-current">
          <div className="voyage-current__number display">{currentStage?.index ?? '01'}</div>
          <div className="voyage-current__body">
            <div className="row" style={{ gap: 10, marginBottom: 8 }}>
              <span className="eyebrow" style={{ color: 'var(--red)' }}>CURRENT COORDINATE / 当前航段</span>
              {action ? <AgentBadge agentId={action.agent} compact /> : null}
              {action?.requiresAI && !hasKey ? <span className="tag tag--red">需 AI</span> : null}
            </div>
            {action ? (
              <>
                <h2 className="voyage-current__title">{action.title}</h2>
                <p className="voyage-current__desc">{action.desc}</p>
              </>
            ) : (
              <>
                <h2 className="voyage-current__title">这条航线已经抵达一处停泊点。</h2>
                <p className="voyage-current__desc">回顾证据与产物，检查引文与统计，再开始下一轮研究。航图会保留每一次推进。</p>
              </>
            )}
          </div>
          <div className="voyage-current__actions">
            {action ? (
              <Button
                variant="primary"
                size="lg"
                icon={action.icon}
                iconRight={<ArrowRight size={16} />}
                onClick={() => {
                  if (action.page === 'dashboard') setEditOpen(true)
                  else navigate(action.page, action.target)
                }}
                disabled={loading}
              >
                {action.cta}
              </Button>
            ) : (
              <Button
                variant="primary"
                size="lg"
                icon={<NotePencil size={16} />}
                onClick={() => navigate('writing')}
              >
                回到文稿
              </Button>
            )}
            <span className="voyage-current__hint">
              {loading
                ? '正在读取项目状态…'
                : !hasKey
                  ? 'AI 未连接：文献检索、数据处理、统计和手动写作仍可用'
                  : `上次更新 ${timeAgo(project.updatedAt)} · 进度自动保存`}
            </span>
          </div>
        </div>
      </section>

      <div className="dash-lower">
        <section className="panel dash-inventory">
          <div className="panel__head">
            <div className="panel__title">
              <ChartBar size={15} />
              项目产物
            </div>
            <span className="mono text-xs muted">{summary?.artifacts ?? 0} 项</span>
          </div>
          <div className="inventory-grid">
            <button type="button" className="inventory-cell" onClick={() => navigate('literature')}>
              <BookOpenText size={16} />
              <span className="inventory-cell__value display">{summary?.papers ?? '—'}</span>
              <span className="inventory-cell__label">文献</span>
              <span className="inventory-cell__meta">{summary?.reviewedPapers ?? 0} 已读</span>
            </button>
            <button type="button" className="inventory-cell" onClick={() => navigate('data')}>
              <Database size={16} />
              <span className="inventory-cell__value display">{summary?.datasets ?? '—'}</span>
              <span className="inventory-cell__label">数据集</span>
              <span className="inventory-cell__meta">{summary?.charts ?? 0} 张图表</span>
            </button>
            <button type="button" className="inventory-cell" onClick={() => navigate('design')}>
              <Flask size={16} />
              <span className="inventory-cell__value display">{summary?.experiments ?? '—'}</span>
              <span className="inventory-cell__label">实验方案</span>
              <span className="inventory-cell__meta">方法与流程</span>
            </button>
            <button type="button" className="inventory-cell" onClick={() => navigate('writing')}>
              <FileText size={16} />
              <span className="inventory-cell__value display">{summary ? (summary.words || 0).toLocaleString('zh-CN') : '—'}</span>
              <span className="inventory-cell__label">正文已写</span>
              <span className="inventory-cell__meta">{summary?.notes ?? 0} 条笔记</span>
            </button>
          </div>
          <div className="inventory-growth">
            <div className="row row--between" style={{ marginBottom: 10 }}>
              <span className="text-xs muted">近 6 个月入库</span>
              <span className="mono text-xs muted">{summary?.paperGrowth.reduce((s, p) => s + p.value, 0) ?? 0} 篇</span>
            </div>
            <div className="growth-bars">
              {(summary?.paperGrowth ?? []).map((point) => {
                const max = Math.max(1, ...(summary?.paperGrowth.map((p) => p.value) ?? [1]))
                return (
                  <div key={point.label} className="growth-bar">
                    <span className="growth-bar__value mono">{point.value || ''}</span>
                    <span className="growth-bar__track">
                      <span className="growth-bar__fill" style={{ height: `${Math.max(4, (point.value / max) * 100)}%` }} />
                    </span>
                    <span className="growth-bar__label mono">{point.label.slice(5)}月</span>
                  </div>
                )
              })}
            </div>
          </div>
        </section>

        <section className="panel dash-tasks">
          <div className="panel__head">
            <div className="panel__title">
              <Sparkle size={15} />
              今日航务
            </div>
            <div className="task-progress" title={`${completion}% 完成`}>
              <span className="task-progress__bar"><span style={{ width: `${completion}%` }} /></span>
              <span className="mono text-xs">{completeTasks}/{tasks.length}</span>
            </div>
          </div>
          <div className="task-list">
            {tasks.map((task, index) => {
              const done = checked.includes(task.id)
              return (
                <div key={task.id} className={cx('task-row', done && 'is-done')}>
                  <span className="task-index mono">{String(index + 1).padStart(2, '0')}</span>
                  <button
                    type="button"
                    className="task-checkbox"
                    aria-pressed={done}
                    title={done ? '标记为未完成' : '点击标记完成'}
                    onClick={() => toggleTask(task.id)}
                  >
                    {done ? <Check size={11} weight="bold" /> : null}
                  </button>
                  <button type="button" className="task-main" onClick={() => navigate(task.page, task.target)}>
                    <span className="task-label">{task.label}</span>
                    <span className="task-meta">{task.meta}</span>
                  </button>
                  <button type="button" className="task-arrow" onClick={() => navigate(task.page, task.target)} aria-label="前往">
                    <ArrowRight size={13} />
                  </button>
                </div>
              )
            })}
          </div>
          <div className="task-foot">
            <span>点击方框标记完成；只在本机保存，不会影响研究数据。</span>
          </div>
        </section>

        <section className="panel dash-log">
          <div className="panel__head">
            <div className="panel__title">
              <FileText size={15} />
              最近产物
            </div>
            <button type="button" className="btn btn--ghost btn--sm" onClick={() => navigate('knowledge')}>
              知识库
            </button>
          </div>
          <div className="log-list">
            {loading ? (
              <div className="log-loading">
                {[0, 1, 2, 3].map((i) => (
                  <div key={i} className="skeleton" style={{ height: 14, width: `${80 - i * 12}%` }} />
                ))}
              </div>
            ) : summary?.recentActivity.length ? (
              summary.recentActivity.slice(0, 5).map((item) => (
                <div key={item.id} className="log-row">
                  <span className={cx('log-kind', `log-kind--${item.kind}`)}>
                    {item.kind === 'search' ? '检' : item.kind === 'paper' ? '文' : item.kind === 'dataset' ? '数' : item.kind === 'chart' ? '图' : item.kind === 'experiment' ? '案' : item.kind === 'writing' ? '稿' : item.kind === 'note' ? '记' : '航'}
                  </span>
                  <div className="log-main">
                    <span className="log-title">{item.title}</span>
                    <span className="log-detail">{item.detail || '—'}</span>
                  </div>
                  <span className="log-time mono">{timeAgo(item.createdAt)}</span>
                </div>
              ))
            ) : (
              <div className="log-empty">还没有产物。先完成一条今日航务。</div>
            )}
          </div>
        </section>
      </div>

      <div className="dash-footnote">
        <span>SCIARK / RESEARCH CHART</span>
        <span>项目创建于 {formatDate(project.createdAt)} · 数据保存在本机</span>
        <span>{formatCoordinates(geo)}</span>
      </div>

      <ProjectEditModal
        open={editOpen}
        onOpenChange={setEditOpen}
        project={project}
        onSaved={(updated) => {
          const projects = useAppStore.getState().projects.map((p) => (p.id === updated.id ? updated : p))
          useAppStore.setState({ projects })
          void load()
          toast.success('课题信息已更新。')
        }}
      />
    </div>
  )
}

