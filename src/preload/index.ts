import { contextBridge, ipcRenderer } from 'electron'
import type {
  AIRequest,
  AIStreamEvent,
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
  FileReadResult,
  ImportRecord,
  Note,
  Paper,
  PaperTemplate,
  Project,
  ProjectCommit,
  RawSearchResult,
  ReadingStatus,
  SaveAsRequest,
  SaveAsResult,
  SearchHistoryEntry,
  SearchRequest,
  SearchResponse,
  SnapshotImportResult,
  StatsVerification,
  UserProfile,
  WorkflowRun,
  Activity,
  AnalysisRecord,
  LanGroup,
  LanMessage,
  LanPeerState,
  LanSessionInfo
} from '../shared/types'
// Sandboxed preloads cannot require local chunks, so channel names stay inline.
const IPC = {
  appBootstrap: 'app:bootstrap', appOpenExternal: 'app:open-external', appOpenDataFolder: 'app:open-data-folder',
  appSaveAs: 'app:save-as', appOpenFile: 'app:open-file', appClipboardWrite: 'app:clipboard-write',
  appClipboardRead: 'app:clipboard-read', appVersion: 'app:version', appMenuEvent: 'app:menu-event',
  appSetZoom: 'app:set-zoom', appChooseDirectory: 'app:choose-directory',
  settingsGet: 'settings:get', settingsSave: 'settings:save', settingsTestAI: 'settings:test-ai',
  settingsRevealAIKey: 'settings:reveal-ai-key', settingsListModels: 'settings:list-models',
  settingsCompleteOnboarding: 'settings:complete-onboarding', settingsResetOnboarding: 'settings:reset-onboarding',
  projectsList: 'projects:list', projectsGet: 'projects:get', projectsCreate: 'projects:create',
  projectsUpdate: 'projects:update', projectsRemove: 'projects:remove', projectsDashboard: 'projects:dashboard',
  projectsOpenFile: 'projects:open-file', projectsSaveAsFile: 'projects:save-as-file', projectsRevealFile: 'projects:reveal-file',
  projectsCreateDemo: 'projects:create-demo', papersSearch: 'papers:search', papersList: 'papers:list',
  papersAdd: 'papers:add', papersAddRecords: 'papers:add-records', papersUpdate: 'papers:update',
  papersRemove: 'papers:remove', papersImportFile: 'papers:import-file', papersImportPdf: 'papers:import-pdf', papersResolveDoi: 'papers:resolve-doi',
  papersHistory: 'papers:history', papersMarkAllRead: 'papers:mark-all-read', datasetsList: 'datasets:list',
  datasetsGet: 'datasets:get', datasetsSave: 'datasets:save', datasetsRemove: 'datasets:remove',
  analysesList: 'analyses:list', analysesSave: 'analyses:save', analysesRemove: 'analyses:remove',
  chartsList: 'charts:list', chartsSave: 'charts:save', chartsRemove: 'charts:remove',
  experimentsList: 'experiments:list', experimentsSave: 'experiments:save', experimentsRemove: 'experiments:remove',
  draftsList: 'drafts:list', draftsGet: 'drafts:get', draftsSave: 'drafts:save', draftsVersions: 'drafts:versions',
  draftsSnapshot: 'drafts:snapshot', draftsRestore: 'drafts:restore', notesList: 'notes:list',
  notesSave: 'notes:save', notesRemove: 'notes:remove', knowledgeSearch: 'knowledge:search',
  statsVerify: 'stats:verify',
  commitsList: 'commits:list', commitsCreate: 'commits:create', commitsExport: 'commits:export',
  commitsImport: 'commits:import', commitsLatest: 'commits:latest',
  lanStart: 'lan:start', lanStop: 'lan:stop', lanStatus: 'lan:status',
  lanGroupCreate: 'lan:group-create', lanDeviceAssign: 'lan:device-assign', lanDeviceRemove: 'lan:device-remove',
  lanMessages: 'lan:messages', lanSend: 'lan:send', lanJoinRemote: 'lan:join-remote', lanLeaveRemote: 'lan:leave-remote',
  lanRemoteMessages: 'lan:remote-messages', lanRemoteSend: 'lan:remote-send', lanRemoteSync: 'lan:remote-sync',
  activitiesList: 'activities:list', workflowsList: 'workflows:list', workflowsGet: 'workflows:get',
  workflowsSave: 'workflows:save', workflowsRemove: 'workflows:remove', aiStream: 'ai:stream',
  templatesList: 'templates:list', templatesSave: 'templates:save', templatesRemove: 'templates:remove',
  evolutionSnapshot: 'evolution:snapshot', evolutionLearn: 'evolution:learn', evolutionContext: 'evolution:context',
  evolutionClear: 'evolution:clear', evolutionOpenFolder: 'evolution:open-folder',
  aiCancel: 'ai:cancel', aiEvent: 'ai:event', campusOpen: 'campus:open', campusClose: 'campus:close',
  campusNavigate: 'campus:navigate', campusOpenExternal: 'campus:open-external', campusGetState: 'campus:get-state',
  campusState: 'campus:state'
} as const
import type { AddPapersResult, ChartInput, DatasetInput, KnowledgeSearchResult, PaperUpdate, ProjectUpdate, SciArkAPI, SettingsPatch } from '../shared/ipc'

const invoke = <T>(channel: string, ...args: unknown[]): Promise<T> => ipcRenderer.invoke(channel, ...args) as Promise<T>

const api: SciArkAPI = {
  app: {
    bootstrap: () => invoke<AppBootstrap>(IPC.appBootstrap),
    openExternal: (url) => invoke<void>(IPC.appOpenExternal, url),
    openDataFolder: () => invoke<void>(IPC.appOpenDataFolder),
    saveAs: (request: SaveAsRequest) => invoke<SaveAsResult>(IPC.appSaveAs, request),
    openFile: (filters: FileFilter[]) => invoke<FileReadResult | null>(IPC.appOpenFile, filters),
    clipboardWrite: (text) => invoke<void>(IPC.appClipboardWrite, text),
    clipboardRead: () => invoke<string>(IPC.appClipboardRead),
    setZoom: (factor: number) => invoke<void>(IPC.appSetZoom, factor),
    chooseDirectory: () => invoke<string | null>(IPC.appChooseDirectory),
    version: () => invoke<{ app: string; electron: string; node: string; chrome: string }>(IPC.appVersion),
    onMainMenu: (callback) => {
      const listener = (_: unknown, action: string): void => callback(action)
      ipcRenderer.on(IPC.appMenuEvent, listener)
      return () => ipcRenderer.removeListener(IPC.appMenuEvent, listener)
    }
  },
  settings: {
    get: () => invoke<AppSettings>(IPC.settingsGet),
    save: (patch: SettingsPatch) => invoke<AppSettings>(IPC.settingsSave, patch),
    testAI: () => invoke<Awaited<ReturnType<SciArkAPI['settings']['testAI']>>>(IPC.settingsTestAI),
    revealAIKey: () => invoke<{ key: string; hint: string }>(IPC.settingsRevealAIKey),
    listModels: () => invoke<Awaited<ReturnType<SciArkAPI['settings']['listModels']>>>(IPC.settingsListModels),
    completeOnboarding: (profile: UserProfile) => invoke<AppSettings>(IPC.settingsCompleteOnboarding, profile),
    resetOnboarding: () => invoke<AppSettings>(IPC.settingsResetOnboarding)
  },
  projects: {
    list: (includeArchived = false) => invoke<Project[]>(IPC.projectsList, includeArchived),
    get: (id) => invoke<Project | null>(IPC.projectsGet, id),
    create: (input) => invoke<Project>(IPC.projectsCreate, input),
    update: (id, patch: ProjectUpdate) => invoke<Project>(IPC.projectsUpdate, id, patch),
    remove: (id) => invoke<void>(IPC.projectsRemove, id),
    openFile: () => invoke<Project | null>(IPC.projectsOpenFile),
    saveAsFile: (id: string) => invoke<Project | null>(IPC.projectsSaveAsFile, id),
    revealFile: (id: string) => invoke<void>(IPC.projectsRevealFile, id),
    dashboard: (id) => invoke<DashboardSummary>(IPC.projectsDashboard, id),
    createDemo: () => invoke<{ project: Project; summary: DashboardSummary }>(IPC.projectsCreateDemo)
  },
  papers: {
    search: (projectId: string, request: SearchRequest) => invoke<SearchResponse>(IPC.papersSearch, projectId, request),
    list: (projectId) => invoke<Paper[]>(IPC.papersList, projectId),
    add: (projectId: string, results: RawSearchResult[]) => invoke<AddPapersResult>(IPC.papersAdd, projectId, results),
    addRecords: (projectId: string, records: ImportRecord[]) => invoke<AddPapersResult>(IPC.papersAddRecords, projectId, records),
    update: (projectId: string, paperId: string, patch: PaperUpdate) => invoke<Paper>(IPC.papersUpdate, projectId, paperId, patch),
    remove: (projectId: string, paperId: string) => invoke<void>(IPC.papersRemove, projectId, paperId),
    importFile: (projectId: string) => invoke<{ added: number; duplicates: number; skipped: number; fileName?: string } | null>(IPC.papersImportFile, projectId),
    importPdf: (projectId: string, filePath?: string) => invoke<Paper | null>(IPC.papersImportPdf, projectId, filePath),
    resolveDoi: (doi: string) => invoke<RawSearchResult | null>(IPC.papersResolveDoi, doi),
    history: (projectId) => invoke<SearchHistoryEntry[]>(IPC.papersHistory, projectId),
    markAllRead: (projectId) => invoke<void>(IPC.papersMarkAllRead, projectId)
  },
  datasets: {
    list: (projectId) => invoke<Dataset[]>(IPC.datasetsList, projectId),
    get: (projectId, id) => invoke<Dataset | null>(IPC.datasetsGet, projectId, id),
    save: (projectId: string, input: DatasetInput, id?: string) => invoke<Dataset>(IPC.datasetsSave, projectId, input, id),
    remove: (projectId, id) => invoke<void>(IPC.datasetsRemove, projectId, id)
  },
  analyses: {
    list: (projectId) => invoke<AnalysisRecord[]>(IPC.analysesList, projectId),
    save: (projectId, input) => invoke<AnalysisRecord>(IPC.analysesSave, projectId, input),
    remove: (projectId, id) => invoke<void>(IPC.analysesRemove, projectId, id)
  },
  charts: {
    list: (projectId) => invoke<ChartArtifact[]>(IPC.chartsList, projectId),
    save: (input: ChartInput, id?: string) => invoke<ChartArtifact>(IPC.chartsSave, input, id),
    remove: (projectId, id) => invoke<void>(IPC.chartsRemove, projectId, id)
  },
  experiments: {
    list: (projectId) => invoke<ExperimentPlan[]>(IPC.experimentsList, projectId),
    save: (projectId, plan: ExperimentPlan) => invoke<ExperimentPlan>(IPC.experimentsSave, projectId, plan),
    remove: (projectId, id) => invoke<void>(IPC.experimentsRemove, projectId, id)
  },
  drafts: {
    list: (projectId) => invoke<Draft[]>(IPC.draftsList, projectId),
    get: (projectId, id) => invoke<Draft | null>(IPC.draftsGet, projectId, id),
    save: (projectId, draft: Draft) => invoke<Draft>(IPC.draftsSave, projectId, draft),
    versions: (projectId, draftId) => invoke<DraftVersion[]>(IPC.draftsVersions, projectId, draftId),
    snapshot: (projectId, draftId, label) => invoke<DraftVersion | null>(IPC.draftsSnapshot, projectId, draftId, label),
    restore: (projectId, draftId, versionId) => invoke<Draft | null>(IPC.draftsRestore, projectId, draftId, versionId)
  },
  notes: {
    list: (projectId) => invoke<Note[]>(IPC.notesList, projectId),
    save: (projectId, note: Note) => invoke<Note>(IPC.notesSave, projectId, note),
    remove: (projectId, id) => invoke<void>(IPC.notesRemove, projectId, id)
  },
  knowledge: {
    search: (projectId, query, options) => invoke<KnowledgeSearchResult>(IPC.knowledgeSearch, projectId, query, options)
  },
  stats: {
    verify: (input) => invoke<StatsVerification>(IPC.statsVerify, input)
  },
  commits: {
    list: (projectId) => invoke<ProjectCommit[]>(IPC.commitsList, projectId),
    create: (projectId, message) => invoke<ProjectCommit>(IPC.commitsCreate, projectId, message),
    exportFile: (projectId, commitId, filePath) => invoke<{ canceled: boolean; path?: string } | null>(IPC.commitsExport, projectId, commitId, filePath),
    importFile: (filePath) => invoke<SnapshotImportResult | null>(IPC.commitsImport, filePath),
    latest: (projectId) => invoke<{ commit: ProjectCommit; snapshot: unknown } | null>(IPC.commitsLatest, projectId)
  },
  lan: {
    start: (projectId) => invoke<LanSessionInfo>(IPC.lanStart, projectId),
    stop: () => invoke<void>(IPC.lanStop),
    status: () => invoke<LanSessionInfo>(IPC.lanStatus),
    createGroup: (projectId, name) => invoke<LanGroup>(IPC.lanGroupCreate, projectId, name),
    assignDevice: (projectId, deviceId, groupId) => invoke<void>(IPC.lanDeviceAssign, projectId, deviceId, groupId),
    removeDevice: (projectId, deviceId) => invoke<void>(IPC.lanDeviceRemove, projectId, deviceId),
    messages: (projectId, since) => invoke<LanMessage[]>(IPC.lanMessages, projectId, since),
    sendMessage: (projectId, body) => invoke<LanMessage>(IPC.lanSend, projectId, body),
    joinRemote: (host, port, password, label) => invoke<LanPeerState>(IPC.lanJoinRemote, host, port, password, label),
    leaveRemote: () => invoke<void>(IPC.lanLeaveRemote),
    remoteMessages: (host, port, since) => invoke<LanMessage[]>(IPC.lanRemoteMessages, host, port, since),
    remoteSend: (host, port, body) => invoke<void>(IPC.lanRemoteSend, host, port, body),
    remoteSync: (host, port) => invoke<SnapshotImportResult>(IPC.lanRemoteSync, host, port)
  },
  activities: {
    list: (projectId, limit = 20) => invoke<Activity[]>(IPC.activitiesList, projectId, limit)
  },
  workflows: {
    list: (projectId) => invoke<WorkflowRun[]>(IPC.workflowsList, projectId),
    get: (projectId, id) => invoke<WorkflowRun | null>(IPC.workflowsGet, projectId, id),
    save: (projectId, run) => invoke<WorkflowRun>(IPC.workflowsSave, projectId, run),
    remove: (projectId, id) => invoke<void>(IPC.workflowsRemove, projectId, id)
  },
  templates: {
    list: (projectId: string) => invoke<PaperTemplate[]>(IPC.templatesList, projectId),
    save: (projectId: string, template: PaperTemplate) => invoke<PaperTemplate>(IPC.templatesSave, projectId, template),
    remove: (projectId: string, id: string) => invoke<void>(IPC.templatesRemove, projectId, id)
  },
  evolution: {
    snapshot: () => invoke<EvolutionSnapshot>(IPC.evolutionSnapshot),
    learn: (input: EvolutionLearnInput) => invoke<EvolutionSnapshot>(IPC.evolutionLearn, input),
    context: (agentId: string) => invoke<EvolutionContext>(IPC.evolutionContext, agentId),
    clear: (agentId?: string) => invoke<EvolutionSnapshot>(IPC.evolutionClear, agentId),
    openFolder: () => invoke<string>(IPC.evolutionOpenFolder)
  },
  ai: {
    stream: (request: AIRequest) => invoke<{ requestId: string }>(IPC.aiStream, request),
    cancel: (requestId) => invoke<void>(IPC.aiCancel, requestId),
    onEvent: (callback: (event: AIStreamEvent) => void) => {
      const listener = (_: unknown, event: AIStreamEvent): void => callback(event)
      ipcRenderer.on(IPC.aiEvent, listener)
      return () => ipcRenderer.removeListener(IPC.aiEvent, listener)
    }
  },
  campus: {
    open: (targetUrl?: string) => invoke<void>(IPC.campusOpen, targetUrl),
    close: () => invoke<void>(IPC.campusClose),
    navigate: (action) => invoke<void>(IPC.campusNavigate, action),
    openExternal: (targetUrl?: string) => invoke<void>(IPC.campusOpenExternal, targetUrl),
    getState: () => invoke<CampusState | null>(IPC.campusGetState),
    onState: (callback: (state: CampusState) => void) => {
      const listener = (_: unknown, state: CampusState): void => callback(state)
      ipcRenderer.on(IPC.campusState, listener)
      return () => ipcRenderer.removeListener(IPC.campusState, listener)
    }
  }
}

export type {
  AIRequest,
  AIStreamEvent,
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
  FileReadResult,
  ImportRecord,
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
  UserProfile,
  WorkflowRun,
  Activity,
  AnalysisRecord,
  AddPapersResult,
  ChartInput,
  DatasetInput,
  PaperUpdate,
  ProjectUpdate,
  SettingsPatch
}

contextBridge.exposeInMainWorld('sciark', api)


