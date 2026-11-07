import { useEffect, useMemo, useState } from 'react'
import {
  ArrowRight,
  BookOpenText,
  Brain,
  ChartLineUp,
  CheckCircle,
  CircleNotch,
  Code,
  FlowArrow,
  Flask,
  NotePencil,
  Sparkle,
  TerminalWindow,
  XCircle
} from '@phosphor-icons/react'
import type { AgentDefinition, Project, WorkflowKind, WorkflowRun } from '@shared/types'
import { AGENT_BY_ID } from '@shared/agents'
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { PageHead } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { Modal } from '@/components/ui/Modal'
import { Markdown } from '@/components/ui/Markdown'
import { AgentBadge } from '@/components/ui/AgentBadge'
import { EmptyState } from '@/components/ui/Field'
import { cx, formatDate, timeAgo } from '@/lib/format'
import { EvolutionModal } from './EvolutionModal'
import { SyncPanel } from './SyncPanel'
import { LanPanel } from './LanPanel'

const WORKFLOW_RECIPES: { kind: WorkflowKind; title: string; description: string; steps: string[]; page: 'literature' | 'design' | 'data' | 'writing'; target?: string; icon: React.ReactNode }[] = [
  {
    kind: 'literature-review',
    title: '文献证据综述',
    description: '从项目文献中综合主题、方法与空白，再由学术编辑成文并由审稿人复核。',
    steps: ['scout', 'synthesizer', 'editor', 'reviewer'],
    page: 'literature',
    target: 'review',
    icon: <BookOpenText size={17} />
  },
  {
    kind: 'experiment-design',
    title: '实验方案设计',
    description: '方法学家生成变量、分组、流程与样本量依据；审稿人检查可执行性。',
    steps: ['methodologist', 'reviewer'],
    page: 'design',
    icon: <Flask size={17} />
  },
  {
    kind: 'data-story',
    title: '数据结果解读',
    description: '在本地完成统计后，由数据分析师解释效应、假设与限制。',
    steps: ['analyst'],
    page: 'data',
    icon: <ChartLineUp size={17} />
  },
  {
    kind: 'manuscript-review',
    title: '成稿审读',
    description: '审稿人逐节检查论证、引文与过度结论，并把修改清单送回写作舱。',
    steps: ['editor', 'reviewer'],
    page: 'writing',
    icon: <NotePencil size={17} />
  }
]

const STATUS_META: Record<WorkflowRun['status'], { label: string; icon: React.ReactNode; className: string }> = {
  running: { label: '运行中', icon: <CircleNotch size={13} className="spin" />, className: 'is-running' },
  done: { label: '已完成', icon: <CheckCircle size={13} weight="fill" />, className: 'is-done' },
  error: { label: '出错', icon: <XCircle size={13} />, className: 'is-error' },
  cancelled: { label: '已停止', icon: <XCircle size={13} />, className: 'is-error' }
}

const ROSTER_GROUPS: { label: string; ids: (keyof typeof AGENT_BY_ID)[] }[] = [
  { label: '检索与设计', ids: ['scout', 'synthesizer', 'methodologist', 'librarian'] },
  { label: '数据与表达', ids: ['analyst', 'chart-director', 'editor', 'reviewer'] }
]

export function AgentsPage(): React.JSX.Element {
  const project = useActiveProject()
  const setPage = useAppStore((s) => s.setPage)
  const settings = useAppStore((s) => s.settings)
  const [runs, setRuns] = useState<WorkflowRun[]>([])
  const [loading, setLoading] = useState(true)
  const [selectedAgent, setSelectedAgent] = useState<AgentDefinition | null>(null)
  const [selectedRun, setSelectedRun] = useState<WorkflowRun | null>(null)
  const [evolutionOpen, setEvolutionOpen] = useState(false)

  useEffect(() => {
    if (!project) return
    setLoading(true)
    getAPI()
      .workflows.list(project.id)
      .then(setRuns)
      .catch((error) => toast.error(readableError(error)))
      .finally(() => setLoading(false))
  }, [project?.id])

  const completed = useMemo(() => runs.filter((run) => run.status === 'done').length, [runs])

  if (!project) return <div className="page" />

  return (
    <div className="page agents-page">
      <PageHead
        index="08"
        kicker="AGENT ROSTER · ORCHESTRATION"
        title={<>协作台<span className="dot">.</span></>}
        lede="不同研究角色拥有不同的系统指令与输出边界。工作流按顺序调用角色、保存每一步，并让证据和修订可回溯。"
        actions={
          <>
            <Button variant="ghost" icon={<Brain size={15} />} onClick={() => setEvolutionOpen(true)}>
              经验与进化
            </Button>
            <Button variant="ghost" icon={<TerminalWindow size={15} />} onClick={() => setPage('settings')}>
              模型设置
            </Button>
          </>
        }
      />

      <section className="agent-console">
        <div className="agent-console__head">
          <div>
            <div className="eyebrow" style={{ color: 'var(--signal-dark)' }}>ORCHESTRATOR / 领航员</div>
            <h2>一条任务，按证据顺序交给不同角色。</h2>
            <p>领航员不直接下结论；它负责判断下一步、调用对应角色，并把每一步产物写入项目。</p>
          </div>
          <div className="agent-console__meta">
            <span>
              <span className={settings?.ai.hasApiKey ? 'status-dot status-dot--live' : 'status-dot status-dot--warn'} />
              {settings?.ai.hasApiKey ? settings.ai.model : 'AI 未连接'}
            </span>
            <span className="mono">{completed} WORKFLOWS COMPLETED</span>
            <button type="button" className="console-agent-link" onClick={() => setSelectedAgent(AGENT_BY_ID.orchestrator)}>
              查看领航员指令 <ArrowRight size={11} />
            </button>
          </div>
        </div>
        <div className="orchestration-flow">
          <div className="orchestration-node orchestration-node--source">
            <span className="mono">00</span>
            <b>项目问题</b>
            <small>约束与目标</small>
          </div>
          <FlowArrow size={18} className="orchestration-arrow" />
          <div className="orchestration-node orchestration-node--orchestrator">
            <span className="mono">ORCH</span>
            <b>领航员</b>
            <small>路由与质量门槛</small>
          </div>
          <FlowArrow size={18} className="orchestration-arrow" />
          <div className="orchestration-agents">
            <AgentBadge agentId="scout" />
            <AgentBadge agentId="synthesizer" />
            <AgentBadge agentId="methodologist" />
            <AgentBadge agentId="analyst" />
            <AgentBadge agentId="editor" />
            <AgentBadge agentId="reviewer" />
          </div>
          <FlowArrow size={18} className="orchestration-arrow" />
          <div className="orchestration-node orchestration-node--target">
            <span className="mono">OUT</span>
            <b>可核验产物</b>
            <small>存回项目</small>
          </div>
        </div>
      </section>

      <div className="agents-section-head">
        <div>
          <span className="eyebrow">ROSTER / 角色名册</span>
          <h2 className="section-title">各司其职，而不是一个万能聊天框。</h2>
        </div>
        <span className="hint">点击任意角色查看系统指令与能力边界</span>
      </div>
      <div className="agent-groups">
        {ROSTER_GROUPS.map((group) => (
          <div key={group.label} className="agent-group">
            <div className="agent-group__label">
              <span>{group.label}</span>
              <span className="mono">{group.ids.length}</span>
            </div>
            <div className="agent-grid">
              {group.ids.map((id) => {
                const agent = AGENT_BY_ID[id]
                return (
                  <button type="button" key={id} className="agent-card" onClick={() => setSelectedAgent(agent)}>
                    <div className="agent-card__top">
                      <span className="agent-card__accent" style={{ background: agent.accent }} />
                      <span className="agent-card__en mono">{agent.englishName}</span>
                      <span className="agent-card__status"><span className="status-dot status-dot--muted" />待命</span>
                    </div>
                    <h3>{agent.name}</h3>
                    <span className="agent-card__role">{agent.role}</span>
                    <p>{agent.description}</p>
                    <div className="agent-card__caps">
                      {agent.capabilities.slice(0, 2).map((cap) => <span key={cap} className="tag">{cap}</span>)}
                    </div>
                    <span className="agent-card__link">查看指令 <ArrowRight size={11} /></span>
                  </button>
                )
              })}
            </div>
          </div>
        ))}
      </div>

      <div className="agents-section-head" style={{ marginTop: 30 }}>
        <div>
          <span className="eyebrow">WORKFLOW RECIPES / 工作流</span>
          <h2 className="section-title">可执行的研究流程。</h2>
        </div>
        <span className="hint">每个工作流都有明确输入与产物</span>
      </div>
      <div className="recipe-grid">
        {WORKFLOW_RECIPES.map((recipe) => (
          <div key={recipe.kind} className="recipe-card">
            <div className="recipe-card__head">
              <span className="recipe-card__icon">{recipe.icon}</span>
              <span className="recipe-card__steps">
                {recipe.steps.map((agent) => (
                  <span key={agent} className="recipe-step-dot" style={{ background: AGENT_BY_ID[agent as keyof typeof AGENT_BY_ID].accent }} title={AGENT_BY_ID[agent as keyof typeof AGENT_BY_ID].name} />
                ))}
              </span>
            </div>
            <h3>{recipe.title}</h3>
            <p>{recipe.description}</p>
            <div className="recipe-card__agents">
              {recipe.steps.map((agent) => <AgentBadge key={agent} agentId={agent as keyof typeof AGENT_BY_ID} compact />)}
            </div>
            <Button
              size="sm"
              variant="ghost"
              icon={<FlowArrow size={13} />}
              onClick={() => setPage(recipe.page, recipe.target ? { target: recipe.target } : undefined)}
            >
              前往执行
            </Button>
          </div>
        ))}
      </div>

      <section className="workflow-history">
        <div className="workflow-history__head">
          <div>
            <span className="eyebrow">RUN LOG / 运行记录</span>
            <h2 className="section-title">每一步都留下产物。</h2>
          </div>
          <span className="mono text-xs muted">{runs.length} RUNS</span>
        </div>
        {loading ? (
          <div className="data-loading" style={{ minHeight: 150 }}><span className="spinner" /><span>读取运行记录…</span></div>
        ) : runs.length ? (
          <div className="run-table">
            <div className="run-table__head">
              <span>工作流</span><span>角色链</span><span>状态</span><span>时间</span><span />
            </div>
            {runs.map((run) => (
              <button type="button" key={run.id} className="run-row" onClick={() => setSelectedRun(run)}>
                <div className="run-row__title">
                  <b>{run.title}</b>
                  <span>{run.kind.replace(/-/g, ' ')}</span>
                </div>
                <div className="run-row__agents">
                  {run.steps.map((step) => (
                    <span
                      key={step.id}
                      className={cx('run-agent-dot', `is-${step.status}`)}
                      style={{ borderColor: AGENT_BY_ID[step.agentId]?.accent }}
                      title={`${AGENT_BY_ID[step.agentId]?.name} · ${step.status}`}
                    />
                  ))}
                </div>
                <span className={cx('run-status', STATUS_META[run.status].className)}>{STATUS_META[run.status].icon}{STATUS_META[run.status].label}</span>
                <span className="run-row__time mono">{formatDate(run.createdAt, true)}</span>
                <ArrowRight size={13} className="run-row__arrow" />
              </button>
            ))}
          </div>
        ) : (
          <div className="workflow-empty">
            <EmptyState
              index="08"
              title="还没有运行记录。"
              description="从综述工作流或数据解读开始。每一步都会保存角色、时间和产物，方便回看。"
              action={
                <Button variant="primary" onClick={() => setPage('literature', { target: 'review' })}>
                  运行文献综述
                </Button>
              }
            />
          </div>
        )}
      </section>

      <SyncPanel projectId={project.id} />

      <LanPanel project={project} />

      <div className="data-footnote"><Sparkle size={11} /><span>角色共享同一个项目上下文，但各自只获得完成当前任务所需的证据。</span></div>

      <Modal
        open={Boolean(selectedAgent)}
        onOpenChange={(open) => !open && setSelectedAgent(null)}
        title={selectedAgent ? `${selectedAgent.name} · ${selectedAgent.englishName}` : ''}
        description={selectedAgent?.role}
        size="wide"
        footer={<Button variant="ghost" onClick={() => setSelectedAgent(null)}>关闭</Button>}
      >
        {selectedAgent ? (
          <div className="agent-detail">
            <div className="agent-detail__meta">
              <span className="tag">温度 {selectedAgent.temperature}</span>
              {selectedAgent.capabilities.map((cap) => <span key={cap} className="tag tag--pine">{cap}</span>)}
            </div>
            <p className="agent-detail__desc">{selectedAgent.description}</p>
            <div className="rule-label">SYSTEM INSTRUCTION / 系统指令</div>
            <pre className="agent-prompt">{selectedAgent.systemPrompt}</pre>
            <div className="hint" style={{ marginTop: 10 }}>
              系统指令与贡献代码一起版本化；界面暂不支持用户改写，避免绕过证据与引用约束。模型、温度与输出仍可在设置中调整。
            </div>
          </div>
        ) : null}
      </Modal>

      <Modal
        open={Boolean(selectedRun)}
        onOpenChange={(open) => !open && setSelectedRun(null)}
        title={selectedRun?.title ?? '工作流运行'}
        description={selectedRun ? `${formatDate(selectedRun.createdAt, true)} · ${selectedRun.kind}` : ''}
        size="full"
        footer={
          <>
            <Button variant="ghost" onClick={() => setSelectedRun(null)}>关闭</Button>
            {selectedRun?.kind === 'literature-review' ? (
              <Button variant="primary" onClick={() => { setSelectedRun(null); setPage('literature', { target: 'review' }) }}>打开综述</Button>
            ) : null}
          </>
        }
      >
        {selectedRun ? (
          <div className="run-detail">
            <div className="run-detail__steps">
              {selectedRun.steps.map((step, index) => (
                <div key={step.id} className={cx('run-detail__step', `is-${step.status}`)}>
                  <span className="mono">{String(index + 1).padStart(2, '0')}</span>
                  <AgentBadge agentId={step.agentId} compact />
                  <b>{step.title}</b>
                  {step.humanizer ? <span className="tag tag--pine" title={step.humanizer.note}>humanizer-zh {step.humanizer.beforeHits}→{step.humanizer.afterHits}</span> : null}
                  {step.status === 'done' ? <CheckCircle size={13} weight="fill" /> : step.status === 'error' ? <XCircle size={13} /> : step.status === 'running' ? <CircleNotch size={13} className="spin" /> : null}
                </div>
              ))}
            </div>
            {selectedRun.output ? (
              <div className="run-detail__output">
                <div className="eyebrow" style={{ marginBottom: 8 }}>PRIMARY OUTPUT</div>
                <Markdown>{selectedRun.output}</Markdown>
              </div>
            ) : (
              <div className="run-detail__empty">
                <Code size={20} />
                <p>这个运行没有主产物；展开的角色步骤可能仍保存了中间结果。</p>
              </div>
            )}
            <details className="run-detail__raw">
              <summary>查看完整步骤与输入</summary>
              <pre>{JSON.stringify({ input: selectedRun.input, steps: selectedRun.steps }, null, 2)}</pre>
            </details>
          </div>
        ) : null}
      </Modal>

      <EvolutionModal open={evolutionOpen} onOpenChange={setEvolutionOpen} />
    </div>
  )
}
