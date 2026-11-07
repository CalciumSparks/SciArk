import type {
  AIRequest,
  AIStreamEvent,
  AITestResult,
  Activity,
  AppBootstrap,
  AppSettings,
  CampusState,
  ChartArtifact,
  DashboardSummary,
  Dataset,
  Draft,
  DraftVersion,
  EvolutionContext,
  EvolutionLearnInput,
  EvolutionSnapshot,
  ExperimentPlan,
  FileFilter,
  ImportRecord,
  KnowledgeHit,
  Note,
  Paper,
  PaperTemplate,
  Project,
  RawSearchResult,
  ReadingStatus,
  SaveAsRequest,
  SaveAsResult,
  SearchHistoryEntry,
  SearchRequest,
  SearchResponse,
  FileReadResult,
  UserProfile,
  WorkflowRun,
  AnalysisRecord
} from './types'

export type SettingsPatch = Partial<Omit<AppSettings, 'profile' | 'ai' | 'literature' | 'campus' | 'ui' | 'version'>> & {
  profile?: Partial<UserProfile>
  ai?: Partial<Omit<AppSettings['ai'], 'hasApiKey' | 'keyHint'>> & {
    apiKey?: string
    clearApiKey?: boolean
  }
  literature?: Partial<Omit<AppSettings['literature'], 'hasSemanticScholarKey' | 'hasOpenAlexKey'>> & {
    semanticScholarApiKey?: string
    clearSemanticScholarKey?: boolean
    openAlexApiKey?: string
    clearOpenAlexKey?: boolean
  }
  campus?: Partial<AppSettings['campus']>
  ui?: Partial<AppSettings['ui']>
}

export interface ProjectUpdate {
  title?: string
  field?: string
  question?: string
  summary?: string
  stage?: Project['stage']
  archived?: boolean
}

export interface PaperUpdate {
  tags?: string[]
  notes?: string
  readingStatus?: ReadingStatus
  starred?: boolean
}

export interface AddPapersResult {
  added: Paper[]
  duplicates: number
}

export interface DatasetInput {
  name: string
  fileName: string
  columns: Dataset['columns']
  rows: Dataset['rows']
}

export interface ChartInput {
  projectId: string
  datasetId: string
  title: string
  chartType: ChartArtifact['chartType']
  spec: ChartArtifact['spec']
  caption: string
}

export interface KnowledgeSearchResult {
  hits: KnowledgeHit[]
  tookMs: number
  indexSize: number
}

export interface CampusAPI {
  open(targetUrl?: string): Promise<void>
  close(): Promise<void>
  navigate(action: 'back' | 'forward' | 'reload' | 'home' | 'cnki' | 'wanfang'): Promise<void>
  openExternal(targetUrl?: string): Promise<void>
  getState(): Promise<CampusState | null>
  onState(callback: (state: CampusState) => void): () => void
}

export interface SciArkAPI {
  app: {
    bootstrap(): Promise<AppBootstrap>
    openExternal(url: string): Promise<void>
    openDataFolder(): Promise<void>
    saveAs(request: SaveAsRequest): Promise<SaveAsResult>
    openFile(filters: FileFilter[]): Promise<FileReadResult | null>
    clipboardWrite(text: string): Promise<void>
    clipboardRead(): Promise<string>
    setZoom(factor: number): Promise<void>
    version(): Promise<{ app: string; electron: string; node: string; chrome: string }>
    onMainMenu(callback: (action: string) => void): () => void
  }
  settings: {
    get(): Promise<AppSettings>
    save(patch: SettingsPatch): Promise<AppSettings>
    testAI(): Promise<AITestResult>
    completeOnboarding(profile: UserProfile): Promise<AppSettings>
    resetOnboarding(): Promise<AppSettings>
  }
  projects: {
    list(includeArchived?: boolean): Promise<Project[]>
    get(id: string): Promise<Project | null>
    create(input: { title: string; field?: string; question?: string; summary?: string }): Promise<Project>
    update(id: string, patch: ProjectUpdate): Promise<Project>
    remove(id: string): Promise<void>
    dashboard(id: string): Promise<DashboardSummary>
    createDemo(): Promise<{ project: Project; summary: DashboardSummary }>
  }
  papers: {
    search(projectId: string, request: SearchRequest): Promise<SearchResponse>
    list(projectId: string): Promise<Paper[]>
    add(projectId: string, results: RawSearchResult[]): Promise<AddPapersResult>
    addRecords(projectId: string, records: ImportRecord[]): Promise<AddPapersResult>
    update(projectId: string, paperId: string, patch: PaperUpdate): Promise<Paper>
    remove(projectId: string, paperId: string): Promise<void>
    importFile(projectId: string): Promise<{ added: number; duplicates: number; skipped: number; fileName?: string } | null>
    resolveDoi(doi: string): Promise<RawSearchResult | null>
    history(projectId: string): Promise<SearchHistoryEntry[]>
    markAllRead(projectId: string): Promise<void>
  }
  datasets: {
    list(projectId: string): Promise<Dataset[]>
    get(projectId: string, id: string): Promise<Dataset | null>
    save(projectId: string, input: DatasetInput, id?: string): Promise<Dataset>
    remove(projectId: string, id: string): Promise<void>
  }
  analyses: {
    list(projectId: string): Promise<AnalysisRecord[]>
    save(projectId: string, input: Omit<AnalysisRecord, 'id' | 'createdAt'>): Promise<AnalysisRecord>
    remove(projectId: string, id: string): Promise<void>
  }
  charts: {
    list(projectId: string): Promise<ChartArtifact[]>
    save(input: ChartInput, id?: string): Promise<ChartArtifact>
    remove(projectId: string, id: string): Promise<void>
  }
  experiments: {
    list(projectId: string): Promise<ExperimentPlan[]>
    save(projectId: string, plan: ExperimentPlan): Promise<ExperimentPlan>
    remove(projectId: string, id: string): Promise<void>
  }
  drafts: {
    list(projectId: string): Promise<Draft[]>
    get(projectId: string, id: string): Promise<Draft | null>
    save(projectId: string, draft: Draft): Promise<Draft>
    versions(projectId: string, draftId: string): Promise<DraftVersion[]>
    snapshot(projectId: string, draftId: string, label: string): Promise<DraftVersion | null>
    restore(projectId: string, draftId: string, versionId: string): Promise<Draft | null>
  }
  notes: {
    list(projectId: string): Promise<Note[]>
    save(projectId: string, note: Note): Promise<Note>
    remove(projectId: string, id: string): Promise<void>
  }
  knowledge: {
    search(projectId: string, query: string): Promise<KnowledgeSearchResult>
  }
  activities: {
    list(projectId: string, limit?: number): Promise<Activity[]>
  }
  workflows: {
    list(projectId: string): Promise<WorkflowRun[]>
    get(projectId: string, id: string): Promise<WorkflowRun | null>
    save(projectId: string, run: WorkflowRun): Promise<WorkflowRun>
    remove(projectId: string, id: string): Promise<void>
  }
  templates: {
    list(projectId: string): Promise<PaperTemplate[]>
    save(projectId: string, template: PaperTemplate): Promise<PaperTemplate>
    remove(projectId: string, id: string): Promise<void>
  }
  evolution: {
    snapshot(): Promise<EvolutionSnapshot>
    learn(input: EvolutionLearnInput): Promise<EvolutionSnapshot>
    context(agentId: string): Promise<EvolutionContext>
    clear(agentId?: string): Promise<EvolutionSnapshot>
    openFolder(): Promise<string>
  }
  ai: {
    stream(request: AIRequest): Promise<{ requestId: string }>
    cancel(requestId: string): Promise<void>
    onEvent(callback: (event: AIStreamEvent) => void): () => void
  }
  campus: CampusAPI
}

export const IPC = {
  appBootstrap: 'app:bootstrap',
  appOpenExternal: 'app:open-external',
  appOpenDataFolder: 'app:open-data-folder',
  appSaveAs: 'app:save-as',
  appOpenFile: 'app:open-file',
  appClipboardWrite: 'app:clipboard-write',
  appClipboardRead: 'app:clipboard-read',
  appSetZoom: 'app:set-zoom',
  appVersion: 'app:version',
  appMenuEvent: 'app:menu-event',
  settingsGet: 'settings:get',
  settingsSave: 'settings:save',
  settingsTestAI: 'settings:test-ai',
  settingsCompleteOnboarding: 'settings:complete-onboarding',
  settingsResetOnboarding: 'settings:reset-onboarding',
  projectsList: 'projects:list',
  projectsGet: 'projects:get',
  projectsCreate: 'projects:create',
  projectsUpdate: 'projects:update',
  projectsRemove: 'projects:remove',
  projectsDashboard: 'projects:dashboard',
  projectsCreateDemo: 'projects:create-demo',
  papersSearch: 'papers:search',
  papersList: 'papers:list',
  papersAdd: 'papers:add',
  papersAddRecords: 'papers:add-records',
  papersUpdate: 'papers:update',
  papersRemove: 'papers:remove',
  papersImportFile: 'papers:import-file',
  papersResolveDoi: 'papers:resolve-doi',
  papersHistory: 'papers:history',
  papersMarkAllRead: 'papers:mark-all-read',
  datasetsList: 'datasets:list',
  datasetsGet: 'datasets:get',
  datasetsSave: 'datasets:save',
  datasetsRemove: 'datasets:remove',
  analysesList: 'analyses:list',
  analysesSave: 'analyses:save',
  analysesRemove: 'analyses:remove',
  chartsList: 'charts:list',
  chartsSave: 'charts:save',
  chartsRemove: 'charts:remove',
  experimentsList: 'experiments:list',
  experimentsSave: 'experiments:save',
  experimentsRemove: 'experiments:remove',
  draftsList: 'drafts:list',
  draftsGet: 'drafts:get',
  draftsSave: 'drafts:save',
  draftsVersions: 'drafts:versions',
  draftsSnapshot: 'drafts:snapshot',
  draftsRestore: 'drafts:restore',
  notesList: 'notes:list',
  notesSave: 'notes:save',
  notesRemove: 'notes:remove',
  knowledgeSearch: 'knowledge:search',
  activitiesList: 'activities:list',
  workflowsList: 'workflows:list',
  workflowsGet: 'workflows:get',
  workflowsSave: 'workflows:save',
  workflowsRemove: 'workflows:remove',
  templatesList: 'templates:list',
  templatesSave: 'templates:save',
  templatesRemove: 'templates:remove',
  evolutionSnapshot: 'evolution:snapshot',
  evolutionLearn: 'evolution:learn',
  evolutionContext: 'evolution:context',
  evolutionClear: 'evolution:clear',
  evolutionOpenFolder: 'evolution:open-folder',
  aiStream: 'ai:stream',
  aiCancel: 'ai:cancel',
  aiEvent: 'ai:event',
  campusOpen: 'campus:open',
  campusClose: 'campus:close',
  campusNavigate: 'campus:navigate',
  campusOpenExternal: 'campus:open-external',
  campusGetState: 'campus:get-state',
  campusState: 'campus:state'
} as const
