import React, { Suspense, lazy, useEffect, useState } from 'react'
import { useAppStore } from '@/store/app'
import { formatCoordinates, formatPlace, useGeoLocation } from '@/lib/geo'
import { ToastHost } from '@/components/ui/ToastHost'
import { TooltipProvider } from '@/components/ui/Tooltip'
import { TitleBar } from '@/components/layout/TitleBar'
import { Sidebar, TopBar, openCampus } from '@/components/layout/Sidebar'
import { ProjectTabs } from '@/components/layout/ProjectTabs'
import { CommandPalette } from '@/components/layout/CommandPalette'
import { HelpDrawer } from '@/components/layout/HelpDrawer'
import { NewProjectModal } from '@/components/layout/NewProjectModal'
import { Onboarding } from '@/pages/onboarding/Onboarding'
import { NoProjectScreen } from '@/pages/dashboard/NoProjectScreen'
import { BootScreen } from '@/components/layout/BootScreen'
import { getAPI, readableError } from '@/lib/api'
import { Button } from '@/components/ui/Button'
import { toast } from '@/store/toast'
import { LogoMark } from '@/components/brand/Logo'
import { FolderOpen, GraduationCap, Plus } from '@phosphor-icons/react'

const DashboardPage = lazy(() => import('@/pages/dashboard/DashboardPage').then((m) => ({ default: m.DashboardPage })))
const WorkbenchPage = lazy(() => import('@/pages/workbench/WorkbenchPage').then((m) => ({ default: m.WorkbenchPage })))
const LiteraturePage = lazy(() => import('@/pages/literature/LiteraturePage').then((m) => ({ default: m.LiteraturePage })))
const DesignPage = lazy(() => import('@/pages/design/DesignPage').then((m) => ({ default: m.DesignPage })))
const DataPage = lazy(() => import('@/pages/data/DataPage').then((m) => ({ default: m.DataPage })))
const ChartsPage = lazy(() => import('@/pages/charts/ChartsPage').then((m) => ({ default: m.ChartsPage })))
const WritingPage = lazy(() => import('@/pages/writing/WritingPage').then((m) => ({ default: m.WritingPage })))
const KnowledgePage = lazy(() => import('@/pages/knowledge/KnowledgePage').then((m) => ({ default: m.KnowledgePage })))
const AgentsPage = lazy(() => import('@/pages/agents/AgentsPage').then((m) => ({ default: m.AgentsPage })))
const AgentPage = lazy(() => import('@/pages/agent/AgentPage').then((m) => ({ default: m.AgentPage })))
const JobsPage = lazy(() => import('@/pages/jobs/JobsPage'))
const MoleculePage = lazy(() => import('@/pages/molecule/MoleculePage').then((m) => ({ default: m.MoleculePage })))
const LanPage = lazy(() => import('@/pages/lan/LanPage').then((m) => ({ default: m.LanPage })))
const SettingsPage = lazy(() => import('@/pages/settings/SettingsPage').then((m) => ({ default: m.SettingsPage })))

const PAGE_COMPONENTS = {
  workbench: WorkbenchPage,
  dashboard: DashboardPage,
  literature: LiteraturePage,
  design: DesignPage,
  data: DataPage,
  charts: ChartsPage,
  writing: WritingPage,
  knowledge: KnowledgePage,
  agents: AgentsPage,
  agent: AgentPage,
  jobs: JobsPage,
  molecule: MoleculePage,
  lan: LanPage,
  settings: SettingsPage
} as const

function PageLoading(): React.JSX.Element {
  return (
    <div className="page">
      <div className="data-loading"><span className="spinner" /><span>正在展开工作区…</span></div>
    </div>
  )
}

function Shell(): React.JSX.Element {
  const page = useAppStore((s) => s.page)
  const Page = PAGE_COMPONENTS[page]
  const [mobileNavOpen, setMobileNavOpen] = useState(false)
  useEffect(() => setMobileNavOpen(false), [page])
  return (
    <div className={`app-shell${mobileNavOpen ? ' is-mobile-open' : ''}`}>
      <TitleBar />
      <div className="app-body">
        <Sidebar />
        <main className="main">
          <TopBar onMenu={() => setMobileNavOpen(true)} />
          <ProjectTabs />
          <div className="content-scroll">
            <Suspense fallback={<PageLoading />}>
              <Page />
            </Suspense>
          </div>
        </main>
        {mobileNavOpen ? (
          <button type="button" className="mobile-scrim" aria-label="关闭导航" onClick={() => setMobileNavOpen(false)} />
        ) : null}
      </div>
    </div>
  )
}

function ErrorScreen({ message }: { message: string }): React.JSX.Element {
  return (
    <div className="boot-screen">
      <div className="boot-screen__inner">
        <LogoMark size={44} tone="signal" />
        <div className="eyebrow" style={{ color: 'rgba(242,239,230,.45)' }}>SYSTEM / INTERRUPTED</div>
        <h1 className="boot-title">航图没有展开</h1>
        <p className="boot-desc">
          {message}
          <br />
          可以重新载入界面；你的本地数据不会被删除。
        </p>
        <Button variant="signal" onClick={() => window.location.reload()}>重新载入</Button>
      </div>
    </div>
  )
}

export default function App(): React.JSX.Element {
  const ready = useAppStore((s) => s.ready)
  const bootError = useAppStore((s) => s.bootError)
  const settings = useAppStore((s) => s.settings)
  const activeProjectId = useAppStore((s) => s.activeProjectId)
  const projects = useAppStore((s) => s.projects)
  const selectProject = useAppStore((s) => s.selectProject)
  const init = useAppStore((s) => s.init)
  const refresh = useAppStore((s) => s.refresh)
  const setCommandOpen = useAppStore((s) => s.setCommandOpen)
  const setHelpOpen = useAppStore((s) => s.setHelpOpen)
  const setNewProjectOpen = useAppStore((s) => s.setNewProjectOpen)
  const setPage = useAppStore((s) => s.setPage)
  const addProject = useAppStore((s) => s.addProject)
  const openProject = useAppStore((s) => s.openProject)

  useEffect(() => {
    void init()
  }, [init])

  useEffect(() => {
    const onKey = (event: KeyboardEvent): void => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault()
        setCommandOpen(true)
      }
      if (event.key === 'F1') {
        event.preventDefault()
        setHelpOpen(true, 'start')
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [setCommandOpen, setHelpOpen])

  useEffect(() => {
    const unsubscribe = getAPI().app.onMainMenu((action) => {
      if (action === 'new-project') setNewProjectOpen(true)
      else if (action === 'command-palette') setCommandOpen(true)
      else if (action === 'help') setHelpOpen(true, 'start')
      else if (action === 'campus') openCampus()
      else if (action === 'sources') setHelpOpen(true, 'sources')
      else if (action === 'import-papers' || action === 'campus-import') setPage('literature', { target: 'import' })
      else if (action === 'campus-article-imported') {
        setPage('literature', { target: 'library' })
        // LiteraturePage mounts after the page switch; refresh once it is listening.
        window.setTimeout(() => window.dispatchEvent(new Event('sciark:papers-changed')), 120)
      }
    })
    return unsubscribe
  }, [setCommandOpen, setHelpOpen, setNewProjectOpen, setPage])

  useEffect(() => {
    return getAPI().projects.onOpened((project) => openProject(project))
  }, [openProject])

  if (!ready) return <BootScreen />
  if (bootError) return <ErrorScreen message={bootError} />
  if (!settings) return <BootScreen />

  if (!settings.onboarded) {
    return (
      <>
        <Onboarding />
        <ToastHost />
      </>
    )
  }

  return (
    <TooltipProvider>
      {activeProjectId ? (
        <Shell />
      ) : (
        <NoProjectGate
          projects={projects}
          onSelect={selectProject}
          onOpenFile={async () => {
            try {
              const opened = await getAPI().projects.openFile()
              if (opened) {
                addProject(opened)
                toast.success(`已打开课题「${opened.title}」。`)
              }
            } catch (error) {
              toast.error(readableError(error))
            }
          }}
          onCreate={() => setNewProjectOpen(true)}
          onDemo={async () => {
            try {
              const { project } = await getAPI().projects.createDemo()
              addProject(project)
              toast.success('演示课题已载入。')
            } catch (error) {
              toast.error(readableError(error))
            }
          }}
        />
      )}
      <CommandPalette />
      <HelpDrawer />
      <NewProjectModal />
      <ToastHost />
    </TooltipProvider>
  )
}

function NoProjectGate({
  projects,
  onSelect,
  onOpenFile,
  onCreate,
  onDemo
}: {
  projects: { id: string; title: string; field: string; filePath?: string | null }[]
  onSelect: (id: string) => void
  onOpenFile: () => void
  onCreate: () => void
  onDemo: () => void
}): React.JSX.Element {
  const geo = useGeoLocation()
  return (
    <div className="app-shell">
      <TitleBar />
      <div className="no-project">
        <div className="no-project__grid" aria-hidden />
        <div className="no-project__mark"><LogoMark size={64} /></div>
        <div className="eyebrow">NO ACTIVE VOYAGE / 没有打开的课题</div>
        <h1 className="no-project__title display">先定一条航线，<br />再把证据放上船。</h1>
        <p className="no-project__desc">
          研究问题、文献和物证都归属于一个课题。建立第一个课题，或者载入演示课题先看看完整工作区。
        </p>
        <div className="no-project__actions">
          <Button variant="primary" size="lg" icon={<Plus size={16} />} onClick={onCreate}>新建研究课题</Button>
          <Button size="lg" icon={<FolderOpen size={16} />} onClick={onOpenFile}>打开课题文件…</Button>
          <Button size="lg" icon={<GraduationCap size={16} />} onClick={onDemo}>载入演示课题</Button>
        </div>
        {projects.length ? (
          <div className="no-project__recent">
            <div className="eyebrow">RECENT PROJECTS / 最近课题</div>
            <div className="no-project__list">
              {projects.slice(0, 6).map((item) => (
                <button key={item.id} type="button" className="no-project__item" onClick={() => onSelect(item.id)}>
                  <span className="no-project__item-title">{item.title}</span>
                  <span className="no-project__item-meta">
                    {item.field || '未填写领域'}
                    {item.filePath ? ' · 课题文件' : ' · 仅数据库'}
                  </span>
                </button>
              ))}
            </div>
          </div>
        ) : null}
        <div className="no-project__coords mono" title={formatPlace(geo)}>{formatCoordinates(geo)}</div>
      </div>
      <NewProjectModal />
      <ToastHost />
    </div>
  )
}

