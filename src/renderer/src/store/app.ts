import { create } from 'zustand'
import type { AppBootstrap, AppSettings, Project, SmartSearchResult } from '@shared/types'
import { getAPI, readableError } from '@/lib/api'
import { toast } from './toast'

export type PageId =
  | 'workbench'
  | 'dashboard'
  | 'literature'
  | 'design'
  | 'data'
  | 'charts'
  | 'writing'
  | 'knowledge'
  | 'agents'
  | 'agent'
  | 'jobs'
  | 'molecule'
  | 'lan'
  | 'settings'

export interface NavIntent {
  target?: string
  nonce: number
}

export interface SmartSearchSession {
  result: SmartSearchResult
  selected: string[]
}

interface AppState {
  ready: boolean
  bootError: string | null
  settings: AppSettings | null
  projects: Project[]
  activeProjectId: string | null
  openProjectIds: string[]
  closedProject: boolean
  page: PageId
  commandOpen: boolean
  helpOpen: boolean
  helpTopic: string
  newProjectOpen: boolean
  globalSearchOpen: boolean
  intent: NavIntent | null
  bootstrap: AppBootstrap | null
  smartSearch: SmartSearchSession | null
  smartSearchOutcome: string | null
  init: () => Promise<void>
  refresh: () => Promise<void>
  refreshProjects: () => Promise<void>
  setSettings: (settings: AppSettings) => void
  selectProject: (id: string) => Promise<void>
  closeProjectTab: (id: string) => Promise<void>
  setPage: (page: PageId, intent?: Omit<NavIntent, 'nonce'>) => void
  clearIntent: () => void
  setSmartSearch: (result: SmartSearchResult) => void
  toggleSmartSearchSelected: (key: string) => void
  selectAllSmartSearch: () => void
  clearSmartSearch: () => void
  completeSmartSearch: (summary: string) => void
  consumeSmartSearchOutcome: () => string | null
  setCommandOpen: (open: boolean) => void
  setHelpOpen: (open: boolean, topic?: string) => void
  setNewProjectOpen: (open: boolean) => void
  setActiveProject: (project: Project) => void
  addProject: (project: Project) => void
  removeProject: (id: string) => void
  closeProject: () => void
  openProject: (project: Project) => void
  resetToOnboarding: () => void
}

const PAGE_IDS: PageId[] = [
  'workbench',
  'dashboard',
  'literature',
  'design',
  'data',
  'charts',
  'writing',
  'knowledge',
  'agents',
  'agent',
  'jobs',
  'molecule',
  'lan',
  'settings'
]

function readStoredPage(): PageId {
  const fromUrl = new URLSearchParams(window.location.search).get('page') as PageId | null
  if (fromUrl && PAGE_IDS.includes(fromUrl)) return fromUrl
  const stored = sessionStorage.getItem('sciark.page') as PageId | null
  return stored && PAGE_IDS.includes(stored) ? stored : 'workbench'
}

function readOpenProjectIds(): string[] {
  try {
    const parsed = JSON.parse(localStorage.getItem('sciark.openProjects') || '[]') as unknown
    return Array.isArray(parsed) ? parsed.filter((id): id is string => typeof id === 'string') : []
  } catch {
    return []
  }
}

function persistOpenProjectIds(ids: string[]): void {
  localStorage.setItem('sciark.openProjects', JSON.stringify(ids))
}

export const useAppStore = create<AppState>((set, get) => ({
  ready: false,
  bootError: null,
  settings: null,
  projects: [],
  activeProjectId: null,
  openProjectIds: readOpenProjectIds(),
  closedProject: false,
  page: readStoredPage(),
  commandOpen: false,
  helpOpen: false,
  helpTopic: 'start',
  newProjectOpen: false,
  globalSearchOpen: false,
  intent: null,
  bootstrap: null,
  smartSearch: null,
  smartSearchOutcome: null,

  init: async () => {
    try {
      const boot = await getAPI().app.bootstrap()
      const stored = localStorage.getItem('sciark.activeProject')
      const closed = get().closedProject
      const firstProject = closed ? null : boot.projects.find((p) => p.id === stored)?.id ?? boot.projects[0]?.id ?? null
      const known = new Set(boot.projects.map((p) => p.id))
      let tabs = get().openProjectIds.filter((id) => known.has(id))
      if (firstProject && !tabs.includes(firstProject)) tabs = [firstProject, ...tabs]
      if (!firstProject) tabs = []
      set({
        ready: true,
        bootError: null,
        bootstrap: boot,
        settings: boot.settings,
        projects: boot.projects,
        activeProjectId: firstProject,
        openProjectIds: tabs
      })
      persistOpenProjectIds(tabs)
      if (firstProject) {
        localStorage.setItem('sciark.activeProject', firstProject)
        await getAPI().projects.open(firstProject)
      }
      applyDocumentPreferences(boot.settings)
    } catch (error) {
      set({ ready: true, bootError: readableError(error) })
    }
  },

  refresh: async () => {
    try {
      const boot = await getAPI().app.bootstrap()
      const current = get().activeProjectId
      const nextActive = get().closedProject
        ? null
        : boot.projects.find((p) => p.id === current)?.id ?? boot.projects[0]?.id ?? null
      const known = new Set(boot.projects.map((p) => p.id))
      let tabs = get().openProjectIds.filter((id) => known.has(id))
      if (nextActive && !tabs.includes(nextActive)) tabs = [nextActive, ...tabs]
      if (!nextActive) tabs = []
      set({
        bootstrap: boot,
        settings: boot.settings,
        projects: boot.projects,
        activeProjectId: nextActive,
        openProjectIds: tabs
      })
      persistOpenProjectIds(tabs)
      if (nextActive) localStorage.setItem('sciark.activeProject', nextActive)
      else localStorage.removeItem('sciark.activeProject')
      applyDocumentPreferences(boot.settings)
    } catch (error) {
      toast.error(readableError(error))
    }
  },

  refreshProjects: async () => {
    try {
      const projects = await getAPI().projects.list()
      const current = get().activeProjectId
      const next = projects.find((p) => p.id === current)?.id ?? projects[0]?.id ?? null
      const known = new Set(projects.map((p) => p.id))
      let tabs = get().openProjectIds.filter((id) => known.has(id))
      if (next && !tabs.includes(next)) tabs = [next, ...tabs]
      if (!next) tabs = []
      set({ projects, activeProjectId: next, openProjectIds: tabs })
      persistOpenProjectIds(tabs)
      if (next) localStorage.setItem('sciark.activeProject', next)
    } catch (error) {
      toast.error(readableError(error))
    }
  },

  setSettings: (settings) => {
    set({ settings })
    applyDocumentPreferences(settings)
  },

  selectProject: async (id) => {
    try {
      await getAPI().projects.open(id)
      const tabs = get().openProjectIds.includes(id)
        ? get().openProjectIds
        : [id, ...get().openProjectIds]
      set({ activeProjectId: id, openProjectIds: tabs, intent: null, closedProject: false })
      persistOpenProjectIds(tabs)
      localStorage.setItem('sciark.activeProject', id)
    } catch (error) {
      toast.error(readableError(error))
    }
  },

  closeProjectTab: async (id) => {
    const tabs = get().openProjectIds.filter((tabId) => tabId !== id)
    persistOpenProjectIds(tabs)
    if (get().activeProjectId !== id) {
      set({ openProjectIds: tabs })
      return
    }
    const projects = get().projects
    const index = projects.findIndex((p) => p.id === id)
    const next = tabs[0] ?? projects[index + 1]?.id ?? projects[index - 1]?.id ?? null
    if (next) {
      set({ openProjectIds: tabs })
      await get().selectProject(next)
    } else {
      set({ openProjectIds: [], activeProjectId: null, closedProject: true, intent: null })
      localStorage.removeItem('sciark.activeProject')
    }
  },

  setPage: (page, intent) => {
    set({
      page,
      ...(intent ? { intent: { ...intent, nonce: Date.now() } } : {})
    })
    sessionStorage.setItem('sciark.page', page)
    requestAnimationFrame(() => {
      document.querySelector('.content-scroll')?.scrollTo({ top: 0 })
    })
  },

  setCommandOpen: (open) => set({ commandOpen: open }),
  clearIntent: () => set({ intent: null }),

  setSmartSearch: (result) =>
    set({
      smartSearch: {
        result,
        selected: result.items.slice(0, 5).map((item) => item.doi || `${item.title}|${item.year ?? ''}`)
      }
    }),

  toggleSmartSearchSelected: (key) => {
    const current = get().smartSearch
    if (!current) return
    const selected = current.selected.includes(key)
      ? current.selected.filter((item) => item !== key)
      : [...current.selected, key]
    set({ smartSearch: { ...current, selected } })
  },

  selectAllSmartSearch: () => {
    const current = get().smartSearch
    if (!current) return
    const all = current.result.items.map((item) => item.doi || `${item.title}|${item.year ?? ''}`)
    set({
      smartSearch: {
        ...current,
        selected: current.selected.length === all.length ? [] : all
      }
    })
  },

  clearSmartSearch: () => set({ smartSearch: null }),

  completeSmartSearch: (summary) => set({ smartSearch: null, smartSearchOutcome: summary }),

  consumeSmartSearchOutcome: () => {
    const value = get().smartSearchOutcome
    if (value) set({ smartSearchOutcome: null })
    return value
  },
  setHelpOpen: (open, topic) => set({ helpOpen: open, ...(topic ? { helpTopic: topic } : {}) }),
  setNewProjectOpen: (open) => set({ newProjectOpen: open }),
  setActiveProject: (project) => {
    const projects = get().projects.some((p) => p.id === project.id)
      ? get().projects.map((p) => (p.id === project.id ? project : p))
      : [project, ...get().projects]
    set({ projects, activeProjectId: project.id, page: 'dashboard' })
    localStorage.setItem('sciark.activeProject', project.id)
  },
  addProject: (project) => {
    const tabs = [project.id, ...get().openProjectIds.filter((id) => id !== project.id)]
    set({
      projects: [project, ...get().projects.filter((p) => p.id !== project.id)],
      activeProjectId: project.id,
      openProjectIds: tabs,
      closedProject: false
    })
    persistOpenProjectIds(tabs)
    localStorage.setItem('sciark.activeProject', project.id)
  },
  closeProject: () => {
    set({ activeProjectId: null, openProjectIds: [], closedProject: true, page: 'workbench', intent: null })
    persistOpenProjectIds([])
    localStorage.removeItem('sciark.activeProject')
  },
  openProject: (project) => {
    const tabs = [project.id, ...get().openProjectIds.filter((id) => id !== project.id)]
    set({
      projects: [project, ...get().projects.filter((p) => p.id !== project.id)],
      activeProjectId: project.id,
      openProjectIds: tabs,
      closedProject: false,
      intent: null
    })
    persistOpenProjectIds(tabs)
    localStorage.setItem('sciark.activeProject', project.id)
  },
  removeProject: (id) => {
    const remaining = get().projects.filter((p) => p.id !== id)
    const next = get().activeProjectId === id ? remaining[0]?.id ?? null : get().activeProjectId
    const tabs = get().openProjectIds.filter((tabId) => tabId !== id && remaining.some((p) => p.id === tabId))
    set({ projects: remaining, activeProjectId: next, openProjectIds: tabs })
    persistOpenProjectIds(tabs)
    if (next) localStorage.setItem('sciark.activeProject', next)
    else localStorage.removeItem('sciark.activeProject')
  },
  resetToOnboarding: () => {
    set({ page: 'workbench' })
    void get().refresh()
  }
}))

export function applyDocumentPreferences(settings: AppSettings): void {
  const root = document.documentElement
  root.classList.toggle('reduce-motion', settings.ui.reduceMotion)
  root.dataset.fontScale = String(settings.ui.fontScale)
  root.dataset.theme = settings.ui.theme || 'voyage'
  void getAPI()
    .app.setZoom(settings.ui.fontScale || 1)
    .catch(() => undefined)
}

export function useActiveProject(): Project | null {
  return useAppStore((state) => state.projects.find((p) => p.id === state.activeProjectId) ?? null)
}
