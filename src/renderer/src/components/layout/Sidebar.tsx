import { useEffect, useState } from 'react'
import * as DropdownMenu from '@radix-ui/react-dropdown-menu'
import {
  ArrowSquareOut,
  Atom,
  Calculator,
  CaretUpDown,
  GearSix,
  GraduationCap,
  Lifebuoy,
  List,
  FileArrowDown,
  FolderOpen,
  FolderSimple,
  Plus,
  Robot,
  Sparkle,
  TerminalWindow,
  Trash,
  UsersThree,
  XCircle
} from '@phosphor-icons/react'
import { AGENT_BY_ID } from '@shared/agents'
import { stageEnabled } from '@shared/researchRoute'
import { useAppStore, type PageId } from '@/store/app'
import { LogoMark } from '@/components/brand/Logo'
import { Button } from '@/components/ui/Button'
import { Modal } from '@/components/ui/Modal'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { cx } from '@/lib/format'

const NAV: { group: string; items: { id: PageId; label: string; index: string }[] }[] = [
  {
    group: '研究航程 / Voyage',
    items: [
      { id: 'workbench', label: '研究工作台', index: '00' },
      { id: 'dashboard', label: '研究航图', index: '01' },
      { id: 'literature', label: '文献雷达', index: '02' },
      { id: 'design', label: '方案设计', index: '03' },
      { id: 'data', label: '数据工作台', index: '04' },
      { id: 'charts', label: '图表工坊', index: '05' },
      { id: 'writing', label: '写作舱', index: '06' }
    ]
  },
  {
    group: '知识协作 / Intelligence',
    items: [
      { id: 'knowledge', label: '知识库', index: '07' },
      { id: 'agents', label: '协作台', index: '08' },
      { id: 'agent', label: '研究代理', index: '09' }
    ]
  }
]

const STAGE_LABEL: Record<string, string> = {
  question: '选题',
  literature: '文献',
  design: '方案',
  data: '数据',
  writing: '成稿',
  done: '完成'
}

import { formatCoordinates, formatPlace, useGeoLocation } from '@/lib/geo'

export function Sidebar(): React.JSX.Element {
  const geo = useGeoLocation()
  const page = useAppStore((s) => s.page)
  const projects = useAppStore((s) => s.projects)
  const activeId = useAppStore((s) => s.activeProjectId)
  const settings = useAppStore((s) => s.settings)
  const bootstrap = useAppStore((s) => s.bootstrap)
  const setPage = useAppStore((s) => s.setPage)
  const selectProject = useAppStore((s) => s.selectProject)
  const setNewProjectOpen = useAppStore((s) => s.setNewProjectOpen)
  const setHelpOpen = useAppStore((s) => s.setHelpOpen)
  const removeProject = useAppStore((s) => s.removeProject)
  const closeProject = useAppStore((s) => s.closeProject)
  const openProject = useAppStore((s) => s.openProject)
  const [menuOpen, setMenuOpen] = useState(false)
  const [deleteTarget, setDeleteTarget] = useState<{ id: string; title: string } | null>(null)
  const [deleteBusy, setDeleteBusy] = useState(false)
  const project = projects.find((p) => p.id === activeId) ?? null
  const profile = settings?.profile

  const openProjectFile = async (): Promise<void> => {
    try {
      const opened = await getAPI().projects.openFile()
      if (opened) {
        openProject(opened)
        toast.success(`已打开课题「${opened.title}」。`)
      }
    } catch (error) {
      toast.error(readableError(error))
    }
  }

  const saveProjectAs = async (): Promise<void> => {
    if (!project) return
    try {
      const saved = await getAPI().projects.saveAsFile(project.id)
      if (saved) {
        openProject(saved)
        toast.success('已复制课题文件；当前课题仍保存在原文件夹。')
      }
    } catch (error) {
      toast.error(readableError(error))
    }
  }

  const revealProjectFile = async (): Promise<void> => {
    if (!project) return
    try {
      await getAPI().projects.revealFile(project.id)
    } catch (error) {
      toast.error(readableError(error))
    }
  }

  const deleteProject = async (): Promise<void> => {
    if (!deleteTarget) return
    setDeleteBusy(true)
    try {
      await getAPI().projects.remove(deleteTarget.id)
      removeProject(deleteTarget.id)
      setDeleteTarget(null)
      toast.success('课题已删除，相关文献、数据与文稿已一并移除。')
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setDeleteBusy(false)
    }
  }

  const navigate = (id: PageId): void => {
    setPage(id)
    setMenuOpen(false)
  }

  return (
    <aside className="sidebar" aria-label="主导航">
      <div className="sidebar__project">
        <DropdownMenu.Root open={menuOpen} onOpenChange={setMenuOpen}>
          <DropdownMenu.Trigger asChild>
            <button type="button" className="project-switch" aria-label="切换研究课题">
              <div className="project-switch__top">
                <span>当前课题 / PROJECT</span>
                <CaretUpDown size={12} />
              </div>
              <div className="project-switch__title">
                {project?.title ?? '尚未建立课题'}
              </div>
              <div className="project-switch__meta">
                <span className="status-dot" />
                <span>{project ? `${project.field || '跨学科'} · ${STAGE_LABEL[project.stage] ?? '选题'}` : '创建后开始航行'}</span>
              </div>
            </button>
          </DropdownMenu.Trigger>
          {project ? (
            <button
              type="button"
              className="project-storage"
              title={project.filePath ? `保存位置：${project.filePath}` : `数据库：${bootstrap?.dataPath ?? '本机数据库'}；点击可为课题设置独立文件位置`}
              onClick={() => {
                if (project.filePath) void revealProjectFile()
                else void saveProjectAs()
              }}
            >
              <FolderSimple size={11} />
              <span>
                {project.filePath
                  ? project.filePath.split(/[\\/]/).pop()
                  : '仅数据库 · 设置保存位置'}
              </span>
            </button>
          ) : null}
          <DropdownMenu.Portal>
            <DropdownMenu.Content className="dropdown project-menu" side="right" align="start" sideOffset={8}>
              <DropdownMenu.Label className="dropdown__label">我的研究课题</DropdownMenu.Label>
              {projects.map((item) => (
                <div key={item.id} className="project-menu__row">
                  <DropdownMenu.Item
                    className="project-menu__item"
                    onSelect={() => {
                      if (item.id !== activeId) void selectProject(item.id)
                    }}
                  >
                    <span className="project-menu__title">{item.title}</span>
                    <span className="project-menu__meta">
                      {item.field || '未填写领域'} · {STAGE_LABEL[item.stage] ?? '选题'}
                      {item.filePath ? ' · 课题文件' : ' · 仅数据库'}
                    </span>
                  </DropdownMenu.Item>
                  <button
                    type="button"
                    className="project-menu__delete"
                    title="删除这个课题"
                    aria-label={`删除课题「${item.title}」`}
                    onPointerDown={(event) => {
                      event.preventDefault()
                      event.stopPropagation()
                      setDeleteTarget({ id: item.id, title: item.title })
                      setMenuOpen(false)
                    }}
                  >
                    <Trash size={12} />
                  </button>
                </div>
              ))}
              {projects.length === 0 ? (
                <div className="dropdown__label" style={{ padding: '12px 10px' }}>
                  还没有课题
                </div>
              ) : null}
              <DropdownMenu.Separator className="dropdown__sep" />
              <DropdownMenu.Item
                className="project-menu__action"
                onSelect={() => {
                  setMenuOpen(false)
                  setNewProjectOpen(true)
                }}
              >
                <Plus size={14} /> 新建研究课题
              </DropdownMenu.Item>
              <DropdownMenu.Item
                className="project-menu__action"
                onSelect={() => {
                  setMenuOpen(false)
                  void openProjectFile()
                }}
              >
                <FolderOpen size={14} /> 打开课题文件…
              </DropdownMenu.Item>
              <DropdownMenu.Item
                className="project-menu__action"
                disabled={!project}
                onSelect={() => {
                  setMenuOpen(false)
                  void saveProjectAs()
                }}
              >
                <FileArrowDown size={14} /> 课题另存为文件…
              </DropdownMenu.Item>
              {project?.filePath ? (
                <DropdownMenu.Item
                  className="project-menu__action"
                  onSelect={() => {
                    setMenuOpen(false)
                    void revealProjectFile()
                  }}
                >
                  <FolderSimple size={14} /> 打开课题文件夹
                </DropdownMenu.Item>
              ) : null}
              <DropdownMenu.Item
                className="project-menu__action"
                disabled={!project}
                onSelect={() => {
                  setMenuOpen(false)
                  closeProject()
                  toast.info('课题已关闭，数据仍保存在本机。')
                }}
              >
                <XCircle size={14} /> 关闭当前课题
              </DropdownMenu.Item>
              <DropdownMenu.Item
                className="project-menu__action project-menu__action--danger"
                disabled={!project}
                onSelect={() => {
                  setMenuOpen(false)
                  if (project) setDeleteTarget({ id: project.id, title: project.title })
                }}
              >
                <Trash size={14} /> 删除当前课题…
              </DropdownMenu.Item>
            </DropdownMenu.Content>
          </DropdownMenu.Portal>
        </DropdownMenu.Root>
      </div>

      <Modal
        open={Boolean(deleteTarget)}
        onOpenChange={(open) => {
          if (!deleteBusy && !open) setDeleteTarget(null)
        }}
        title="删除这个课题？"
        description={
          deleteTarget
            ? `「${deleteTarget.title}」的文献、数据集、图表、实验方案、文稿、笔记与活动记录都会被级联删除，且不可撤销。`
            : '课题已被删除。'
        }
        footer={
          <>
            <Button variant="ghost" onClick={() => setDeleteTarget(null)} disabled={deleteBusy}>取消</Button>
            <Button variant="danger" loading={deleteBusy} icon={<Trash size={14} />} onClick={() => void deleteProject()}>
              确认删除
            </Button>
          </>
        }
      >
        <div className="panel panel--flat" style={{ padding: 12 }}>
          <div className="hint">
            删除会把该课题的整个文件夹（.sciarkproj 与项目内 sciark.db）移入系统回收站，可从回收站恢复；请确认其中没有未备份的导出物。
          </div>
        </div>
      </Modal>

      <nav className="sidebar__nav">
        {NAV.map((group) => (
          <div key={group.group} className="nav-group">
            <div className="nav-group__label">{group.group}</div>
            {group.items.map((item) => (
              <button
                key={item.id}
                type="button"
                className={cx('nav-item', page === item.id && 'is-active')}
                aria-current={page === item.id ? 'page' : undefined}
                onClick={() => navigate(item.id)}
              >
                <span className="nav-item__index">{item.index}</span>
                <span className="nav-item__label">{item.label}</span>
                {(item.id === 'design' || item.id === 'data') && project && !stageEnabled(project, item.id) ? (
                  <span className="nav-item__skip mono" title="当前研究类型不需要这一步">跳过</span>
                ) : null}
                {item.id === 'agents' ? <span className="nav-item__tick" title="多智能体协作" /> : null}
              </button>
            ))}
          </div>
        ))}
        <div className="nav-group">
          <div className="nav-group__label">工具 / Tools</div>
          <button
            type="button"
            className="nav-item"
            onClick={() => {
              setPage('design')
              window.setTimeout(() => {
                document.getElementById('sample-size-tool')?.scrollIntoView({ behavior: 'smooth', block: 'center' })
              }, 300)
            }}
          >
            <span className="nav-item__index"><Calculator size={12} /></span>
            <span className="nav-item__label">样本量估算</span>
          </button>
          <button
            type="button"
            className={cx('nav-item', page === 'jobs' && 'is-active')}
            onClick={() => setPage('jobs')}
          >
            <span className="nav-item__index"><TerminalWindow size={12} /></span>
            <span className="nav-item__label">计算任务</span>
          </button>
          <button
            type="button"
            className={cx('nav-item', page === 'molecule' && 'is-active')}
            onClick={() => setPage('molecule')}
          >
            <span className="nav-item__index"><Atom size={12} /></span>
            <span className="nav-item__label">分子工作台</span>
          </button>
          <button
            type="button"
            className={cx('nav-item', page === 'lan' && 'is-active')}
            onClick={() => setPage('lan')}
          >
            <span className="nav-item__index"><UsersThree size={12} /></span>
            <span className="nav-item__label">协作网络</span>
          </button>
          <button
            type="button"
            className="nav-item"
            onClick={() => setPage('literature')}
          >
            <span className="nav-item__index"><GraduationCap size={12} /></span>
            <span className="nav-item__label">校园通道与导入</span>
          </button>
        </div>
      </nav>

      <div className="sidebar__foot">
        <div className={cx('ai-status', !settings?.ai.hasApiKey && 'is-off')}>
          <span className={cx('status-dot', settings?.ai.hasApiKey ? 'status-dot--live' : 'status-dot--warn')} />
          <span>{settings?.ai.hasApiKey ? `AI 引擎 · ${settings.ai.model}` : 'AI 未连接'}</span>
          <button type="button" onClick={() => setPage('settings')}>
            {settings?.ai.hasApiKey ? '配置' : '连接'}
          </button>
        </div>
        <div className="sidebar__foot-row">
          <button type="button" className="sidebar-link" onClick={() => setPage('settings')}>
            <GearSix size={14} /> 设置
          </button>
          <button type="button" className="sidebar-link" onClick={() => setHelpOpen(true, 'start')}>
            <Lifebuoy size={14} /> 指南
          </button>
        </div>
        <div className="sidebar__foot-row" style={{ marginTop: 2 }}>
          <span className="sidebar-link" style={{ cursor: 'default', color: 'rgba(242,239,230,.28)' }}>
            <Sparkle size={12} /> 本地优先 · 数据不出机
          </span>
        </div>
      </div>
      <div className="sidebar__coordinate" title={formatPlace(geo)}>{formatCoordinates(geo)}</div>
    </aside>
  )
}

const PAGE_META: Record<PageId, { index: string; label: string }> = {
  workbench: { index: '00', label: '研究工作台' },
  dashboard: { index: '01', label: '研究航图' },
  literature: { index: '02', label: '文献雷达' },
  design: { index: '03', label: '方案设计' },
  data: { index: '04', label: '数据工作台' },
  charts: { index: '05', label: '图表工坊' },
  writing: { index: '06', label: '写作舱' },
  knowledge: { index: '07', label: '知识库' },
  agents: { index: '08', label: '协作台' },
  agent: { index: '09', label: '研究代理' },
  jobs: { index: '10', label: '计算任务' },
  molecule: { index: '11', label: '分子工作台' },
  lan: { index: '12', label: '协作网络' },
  settings: { index: '13', label: '设置' }
}

export function TopBar({ onMenu }: { onMenu?: () => void }): React.JSX.Element {
  const page = useAppStore((s) => s.page)
  const setPage = useAppStore((s) => s.setPage)
  const setCommandOpen = useAppStore((s) => s.setCommandOpen)
  const setHelpOpen = useAppStore((s) => s.setHelpOpen)
  const active = useAppStore((s) => s.projects.find((p) => p.id === s.activeProjectId) ?? null)
  const profile = useAppStore((s) => s.settings?.profile)
  const meta = PAGE_META[page]

  return (
    <header className="topbar">
      {onMenu ? (
        <button type="button" className="mobile-nav-toggle" aria-label="打开导航" onClick={onMenu}>
          <List size={18} />
        </button>
      ) : null}
      <div className="topbar__crumb">
        <span className="topbar__crumb-index">{meta.index}</span>
        <span className="topbar__crumb-title">{meta.label}</span>
        <span className="topbar__crumb-divider" />
        <span className="topbar__crumb-project">{active?.title ?? '尚无课题'}</span>
      </div>
      <div className="topbar__right">
        <button type="button" className="command-trigger" onClick={() => setCommandOpen(true)}>
          <span>命令与跳转</span>
          <span className="kbd">Ctrl K</span>
        </button>
        <button type="button" className="topbar__icon-btn" title="帮助与指南" onClick={() => setHelpOpen(true, 'start')}>
          <Lifebuoy size={17} />
        </button>
        <button
          type="button"
          className="avatar"
          title={profile?.name ? `${profile.name} · 账号与设置` : '账号与设置'}
          onClick={() => setPage('settings')}
        >
          {profile?.name ? profile.name.slice(-1) : '研'}
        </button>
      </div>
    </header>
  )
}

export function PageHead({
  index,
  title,
  lede,
  actions,
  kicker,
  className
}: {
  index?: string
  title: React.ReactNode
  lede?: React.ReactNode
  actions?: React.ReactNode
  kicker?: React.ReactNode
  className?: string
}): React.JSX.Element {
  return (
    <div className={cx('page-head', className)}>
      <div>
        <div className="eyebrow">
          {index ? <span>{index}</span> : null}
          {index && kicker ? <span> / </span> : null}
          {kicker}
        </div>
        <h1 className="page-head__title display">{title}</h1>
        {lede ? <p className="page-head__lede">{lede}</p> : null}
      </div>
      {actions ? <div className="page-head__actions">{actions}</div> : null}
    </div>
  )
}

export function AgentToken({ agentId }: { agentId: keyof typeof AGENT_BY_ID }): React.JSX.Element {
  const agent = AGENT_BY_ID[agentId]
  return (
    <span className="agent-token" title={agent.description}>
      <span style={{ background: agent.accent }} />
      {agent.name}
    </span>
  )
}

export function openCampus(): void {
  void window.sciark.campus.open().catch((error) => toast.error(readableError(error)))
}

