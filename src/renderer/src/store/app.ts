import { create } from 'zustand'
import type { AppBootstrap, AppSettings, Project } from '@shared/types'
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
  | 'settings'

export interface NavIntent {
  target?: string
  nonce: number
}

interface AppState {
  ready: boolean
  bootError: string | null
  settings: AppSettings | null
  projects: Project[]
  activeProjectId: string | null
  closedProject: boolean
  page: PageId
  commandOpen: boolean
  helpOpen: boolean
  helpTopic: string
  newProjectOpen: boolean
  globalSearchOpen: boolean
  intent: NavIntent | null
  bootstrap: AppBootstrap | null
  init: () => Promise<void>
  refresh: () => Promise<void>
  refreshProjects: () => Promise<void>
  setSettings: (settings: AppSettings) => void
  selectProject: (id: string) => void
  setPage: (page: PageId, intent?: Omit<NavIntent, 'nonce'>) => void
  clearIntent: () => void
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
  'settings'
]

function readStoredPage(): PageId {
  const stored = sessionStorage.getItem('sciark.page') as PageId | null
  return stored && PAGE_IDS.includes(stored) ? stored : 'workbench'
}

export const useAppStore = create<AppState>((set, get) => ({
  ready: false,
  bootError: null,
  settings: null,
  projects: [],
  activeProjectId: null,
  closedProject: false,
  page: readStoredPage(),
  commandOpen: false,
  helpOpen: false,
  helpTopic: 'start',
  newProjectOpen: false,
  globalSearchOpen: false,
  intent: null,
  bootstrap: null,

  init: async () => {
    try {
      const boot = await getAPI().app.bootstrap()
      const stored = localStorage.getItem('sciark.activeProject')
      const closed = get().closedProject
      const firstProject = closed ? null : boot.projects.find((p) => p.id === stored)?.id ?? boot.projects[0]?.id ?? null
      set({
        ready: true,
        bootError: null,
        bootstrap: boot,
        settings: boot.settings,
        projects: boot.projects,
        activeProjectId: firstProject
      })
      if (firstProject) localStorage.setItem('sciark.activeProject', firstProject)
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
      set({
        bootstrap: boot,
        settings: boot.settings,
        projects: boot.projects,
        activeProjectId: nextActive
      })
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
      set({ projects, activeProjectId: next })
      if (next) localStorage.setItem('sciark.activeProject', next)
    } catch (error) {
      toast.error(readableError(error))
    }
  },

  setSettings: (settings) => {
    set({ settings })
    applyDocumentPreferences(settings)
  },

  selectProject: (id) => {
    set({ activeProjectId: id, page: 'dashboard', intent: null })
    localStorage.setItem('sciark.activeProject', id)
    sessionStorage.setItem('sciark.page', 'dashboard')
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
    set({ projects: [project, ...get().projects.filter((p) => p.id !== project.id)], activeProjectId: project.id, closedProject: false })
    localStorage.setItem('sciark.activeProject', project.id)
  },
  closeProject: () => {
    set({ activeProjectId: null, closedProject: true, page: 'dashboard', intent: null })
    localStorage.removeItem('sciark.activeProject')
  },
  openProject: (project) => {
    set({
      projects: [project, ...get().projects.filter((p) => p.id !== project.id)],
      activeProjectId: project.id,
      closedProject: false,
      page: 'dashboard',
      intent: null
    })
    localStorage.setItem('sciark.activeProject', project.id)
  },
  removeProject: (id) => {
    const remaining = get().projects.filter((p) => p.id !== id)
    const next = get().activeProjectId === id ? remaining[0]?.id ?? null : get().activeProjectId
    set({ projects: remaining, activeProjectId: next, page: next ? 'dashboard' : get().page })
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
