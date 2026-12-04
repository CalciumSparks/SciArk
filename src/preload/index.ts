import { contextBridge, ipcRenderer } from 'electron'
import type { LatexCompileRequest, LatexCompileResult } from '../shared/latexPreview'
import type {
  AIRequest,
  AIStreamEvent,
  AppBootstrap,
  AppSettings,
  CampusPageProbeRequest,
  CampusPageProbeResult,
  CampusPageSchema,
  CampusSchoolSearchResult,
  CampusSearchRequest,
  CampusSearchResponse,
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
  LanDiscoveredPeer,
  LanMessage,
  LanPeerState,
  LanSessionInfo
} from '../shared/types'
import type { AgentCreateInput, AgentEvent, AgentSessionDetail, AgentSessionInfo } from '../shared/agentKernel'
import type { AnnotationInput, PaperAskRequest, PaperAskResult, PaperText, PdfAnnotation } from '../shared/annotations'
import type { ComputeJob, JobEvent, JobInput, RuntimeInfo } from '../shared/jobs'
import type { RagAskResult, RagSearchResult, RagStatus } from '../shared/ragApi'
import type { RunFrame } from '../shared/runProtocol'
import type { RunDetail, RunEvent, RunStartInput, RunSummary } from '../shared/runs'
import type {
  VcsCommitResult,
  VcsCommitSummary,
  VcsDiff,
  VcsEventSummary,
  VcsRestoreResult,
  VcsStatus
} from '../shared/vcs'
import type { FullTextEnqueueResult, FullTextJob, FullTextSourceCapability } from '../shared/fulltext'
import type { ClusterResult, ManuscriptResult, ResearchCapability, ResearchInvokeResult } from '../shared/research'
import type {
  ZoteroCollection,
  ZoteroDetectResult,
  ZoteroPullResult,
  ZoteroPushResult,
  ZoteroSyncStatus
} from '../shared/zotero'
import type { UsageRecord, UsageSummary } from '../shared/usage'
import type { EsterImportResult, PapilotExportResult, PapilotImportResult } from '../shared/interop'
// Sandboxed preloads cannot require local chunks, so channel names stay inline.
const IPC = {
  appBootstrap: 'app:bootstrap', appOpenExternal: 'app:open-external', appOpenDataFolder: 'app:open-data-folder',
  appSaveAs: 'app:save-as', appOpenFile: 'app:open-file', appClipboardWrite: 'app:clipboard-write',
  appClipboardRead: 'app:clipboard-read', appVersion: 'app:version',
  appLocation: 'app:location', appMenuEvent: 'app:menu-event',
  appSetZoom: 'app:set-zoom', appCloseWindow: 'app:close-window', appChooseDirectory: 'app:choose-directory',
  settingsGet: 'settings:get', settingsSave: 'settings:save', settingsTestAI: 'settings:test-ai',
  settingsRevealAIKey: 'settings:reveal-ai-key', settingsListModels: 'settings:list-models',
  settingsCompleteOnboarding: 'settings:complete-onboarding', settingsResetOnboarding: 'settings:reset-onboarding',
  projectsList: 'projects:list', projectsGet: 'projects:get', projectsCreate: 'projects:create',
  projectsUpdate: 'projects:update', projectsRemove: 'projects:remove', projectsDashboard: 'projects:dashboard',
  projectsOpen: 'projects:open', projectsOpened: 'projects:opened', projectsOpenFile: 'projects:open-file', projectsSaveAsFile: 'projects:save-as-file', projectsRevealFile: 'projects:reveal-file',
  projectsCreateDemo: 'projects:create-demo', papersSearch: 'papers:search', papersList: 'papers:list',
  papersAdd: 'papers:add', papersAddRecords: 'papers:add-records', papersUpdate: 'papers:update',
  papersRemove: 'papers:remove', papersImportFile: 'papers:import-file', papersImportPdf: 'papers:import-pdf', papersBindPdf: 'papers:bind-pdf', papersResolveDoi: 'papers:resolve-doi',
  papersHistory: 'papers:history', papersMarkAllRead: 'papers:mark-all-read', papersPdfData: 'papers:pdf-data', datasetsList: 'datasets:list',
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
  vcsStatus: 'vcs:status', vcsInit: 'vcs:init', vcsCommit: 'vcs:commit', vcsLog: 'vcs:log',
  vcsDiff: 'vcs:diff', vcsRestore: 'vcs:restore', vcsEvents: 'vcs:events',
  fulltextMatrix: 'fulltext:matrix', fulltextList: 'fulltext:list', fulltextGet: 'fulltext:get',
  fulltextEnqueue: 'fulltext:enqueue', fulltextRun: 'fulltext:run', fulltextRetry: 'fulltext:retry',
  fulltextCancel: 'fulltext:cancel',
  lanStart: 'lan:start', lanStop: 'lan:stop', lanStatus: 'lan:status',
  lanDiscover: 'lan:discover', lanPeers: 'lan:peers', lanStopDiscovery: 'lan:stop-discovery', lanTransferOwner: 'lan:transfer-owner',
  lanGroupCreate: 'lan:group-create', lanDeviceAssign: 'lan:device-assign', lanDeviceRemove: 'lan:device-remove',
  lanMessages: 'lan:messages', lanSend: 'lan:send', lanJoinRemote: 'lan:join-remote', lanLeaveRemote: 'lan:leave-remote',
  lanRemoteMessages: 'lan:remote-messages', lanRemoteSend: 'lan:remote-send', lanRemoteSync: 'lan:remote-sync',
  activitiesList: 'activities:list', workflowsList: 'workflows:list', workflowsGet: 'workflows:get',
  workflowsSave: 'workflows:save', workflowsRemove: 'workflows:remove', aiStream: 'ai:stream',
  templatesList: 'templates:list', templatesSave: 'templates:save', templatesRemove: 'templates:remove',
  evolutionSnapshot: 'evolution:snapshot', evolutionLearn: 'evolution:learn', evolutionContext: 'evolution:context',
  evolutionClear: 'evolution:clear', evolutionOpenFolder: 'evolution:open-folder',
  aiCancel: 'ai:cancel', aiEvent: 'ai:event', latexCompile: 'latex:compile', campusOpen: 'campus:open', campusClose: 'campus:close',
  annotationsList: 'annotations:list', annotationsSave: 'annotations:save', annotationsRemove: 'annotations:remove',
  annotationsPaperText: 'annotations:paper-text', annotationsAsk: 'annotations:ask',
  jobsList: 'jobs:list', jobsCreate: 'jobs:create', jobsCancel: 'jobs:cancel', jobsRetry: 'jobs:retry',
  jobsReveal: 'jobs:reveal', jobsRuntimes: 'jobs:runtimes', jobsEvent: 'jobs:event',
  usageSummary: 'usage:summary', usageRecords: 'usage:records',
  agentCreate: 'agent:create', agentList: 'agent:list', agentOpen: 'agent:open', agentPrompt: 'agent:prompt',
  agentAbort: 'agent:abort', agentDispose: 'agent:dispose', agentEvent: 'agent:event',
  ragStats: 'rag:stats', ragSearch: 'rag:search', ragAsk: 'rag:ask',
  zoteroDetect: 'zotero:detect', zoteroStatus: 'zotero:status', zoteroCollections: 'zotero:collections',
  zoteroImport: 'zotero:import', zoteroPull: 'zotero:pull', zoteroPush: 'zotero:push',
  zoteroBibtex: 'zotero:bibtex',
  runsList: 'runs:list', runsGet: 'runs:get', runsFrames: 'runs:frames', runsStart: 'runs:start',
  runsCancel: 'runs:cancel', runsAck: 'runs:ack', runsEvent: 'runs:event',
  researchCapabilities: 'research:capabilities', researchInvoke: 'research:invoke',
  researchCluster: 'research:cluster', researchManuscript: 'research:manuscript',
  campusNavigate: 'campus:navigate', campusOpenExternal: 'campus:open-external', campusGetState: 'campus:get-state',
  campusSearch: 'campus:search',
  campusImportCurrent: 'campus:import-current',
  campusState: 'campus:state',
  campusSchools: 'campus:schools',
  campusSchoolApply: 'campus:school-apply',
  campusSchoolClear: 'campus:school-clear',
  campusPageProbe: 'campus:page-probe',
  campusPageSchemas: 'campus:page-schemas',
  campusPageSchemaSave: 'campus:page-schema-save',
  campusPageSchemaDelete: 'campus:page-schema-delete',
  interopImportEster: 'interop:import-ester',
  interopExportPapilot: 'interop:export-papilot',
  interopImportPapilot: 'interop:import-papilot',
  longformStatus: 'longform:status',
  longformPlan: 'longform:plan',
  longformDraftChapter: 'longform:draft-chapter',
  longformAudit: 'longform:audit'
} as const
import type { AddPapersResult, ChartInput, DatasetInput, KnowledgeSearchResult, PaperUpdate, ProjectUpdate, SciArkAPI, SettingsPatch } from '../shared/ipc'
import type { LongformAuditResult, LongformChapterResult, LongformPlanInput, LongformStatus } from '../shared/longform'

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
    closeWindow: () => invoke<void>(IPC.appCloseWindow),
    chooseDirectory: () => invoke<string | null>(IPC.appChooseDirectory),
    version: () => invoke<{ app: string; electron: string; node: string; chrome: string }>(IPC.appVersion),
    location: () => invoke<import('../shared/types').GeoLocation | null>(IPC.appLocation),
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
    open: (id: string) => invoke<Project | null>(IPC.projectsOpen, id),
    onOpened: (callback) => {
      const listener = (_: unknown, project: Project): void => callback(project)
      ipcRenderer.on(IPC.projectsOpened, listener)
      return () => ipcRenderer.removeListener(IPC.projectsOpened, listener)
    },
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
    bindPdf: (projectId: string, paperId: string, filePath?: string) => invoke<Paper>(IPC.papersBindPdf, projectId, paperId, filePath),
    resolveDoi: (doi: string) => invoke<RawSearchResult | null>(IPC.papersResolveDoi, doi),
    history: (projectId) => invoke<SearchHistoryEntry[]>(IPC.papersHistory, projectId),
    markAllRead: (projectId) => invoke<void>(IPC.papersMarkAllRead, projectId),
    pdfData: (projectId: string, paperId: string) => invoke<Uint8Array>(IPC.papersPdfData, projectId, paperId)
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
  vcs: {
    status: (projectId) => invoke<VcsStatus>(IPC.vcsStatus, projectId),
    init: (projectId) => invoke<{ status: VcsStatus; commit: VcsCommitSummary }>(IPC.vcsInit, projectId),
    commit: (projectId, message) => invoke<VcsCommitResult>(IPC.vcsCommit, projectId, message),
    log: (projectId, limit) => invoke<VcsCommitSummary[]>(IPC.vcsLog, projectId, limit),
    diff: (projectId, hash) => invoke<VcsDiff>(IPC.vcsDiff, projectId, hash),
    restore: (projectId, hash) => invoke<VcsRestoreResult>(IPC.vcsRestore, projectId, hash),
    events: (projectId, limit) => invoke<VcsEventSummary[]>(IPC.vcsEvents, projectId, limit)
  },
  fulltext: {
    matrix: () => invoke<FullTextSourceCapability[]>(IPC.fulltextMatrix),
    list: (projectId) => invoke<FullTextJob[]>(IPC.fulltextList, projectId),
    get: (projectId, paperId) => invoke<FullTextJob | null>(IPC.fulltextGet, projectId, paperId),
    enqueue: (projectId, paperId) => invoke<FullTextEnqueueResult>(IPC.fulltextEnqueue, projectId, paperId),
    run: (projectId, paperId) => invoke<FullTextJob>(IPC.fulltextRun, projectId, paperId),
    retry: (projectId, paperId) => invoke<FullTextJob>(IPC.fulltextRetry, projectId, paperId),
    cancel: (projectId, paperId) => invoke<FullTextJob>(IPC.fulltextCancel, projectId, paperId)
  },
  lan: {
    start: (projectId, email) => invoke<LanSessionInfo>(IPC.lanStart, projectId, email),
    stop: () => invoke<void>(IPC.lanStop),
    status: () => invoke<LanSessionInfo>(IPC.lanStatus),
    transferOwner: (projectId, email) => invoke<LanSessionInfo>(IPC.lanTransferOwner, projectId, email),
    discover: (projectId) => invoke<LanDiscoveredPeer[]>(IPC.lanDiscover, projectId),
    peers: () => invoke<LanDiscoveredPeer[]>(IPC.lanPeers),
    stopDiscovery: () => invoke<void>(IPC.lanStopDiscovery),
    createGroup: (projectId, name) => invoke<LanGroup>(IPC.lanGroupCreate, projectId, name),
    assignDevice: (projectId, deviceId, groupId) => invoke<void>(IPC.lanDeviceAssign, projectId, deviceId, groupId),
    removeDevice: (projectId, deviceId) => invoke<void>(IPC.lanDeviceRemove, projectId, deviceId),
    messages: (projectId, since) => invoke<LanMessage[]>(IPC.lanMessages, projectId, since),
    sendMessage: (projectId, body) => invoke<LanMessage>(IPC.lanSend, projectId, body),
    joinRemote: (host, port, password, label, email) =>
      invoke<LanPeerState>(IPC.lanJoinRemote, host, port, password, label, email),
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
  latex: {
    compile: (request: LatexCompileRequest) => invoke<LatexCompileResult>(IPC.latexCompile, request)
  },
  annotations: {
    list: (projectId: string, paperId?: string) => invoke<PdfAnnotation[]>(IPC.annotationsList, projectId, paperId),
    save: (projectId: string, paperId: string, input: AnnotationInput) => invoke<PdfAnnotation>(IPC.annotationsSave, projectId, paperId, input),
    remove: (projectId: string, id: string) => invoke<void>(IPC.annotationsRemove, projectId, id),
    paperText: (projectId: string, paperId: string) => invoke<PaperText>(IPC.annotationsPaperText, projectId, paperId),
    ask: (projectId: string, paperId: string, request: PaperAskRequest) => invoke<PaperAskResult>(IPC.annotationsAsk, projectId, paperId, request)
  },
  jobs: {
    list: (projectId: string) => invoke<ComputeJob[]>(IPC.jobsList, projectId),
    create: (projectId: string, input: JobInput) => invoke<ComputeJob>(IPC.jobsCreate, projectId, input),
    cancel: (projectId: string, id: string) => invoke<ComputeJob>(IPC.jobsCancel, projectId, id),
    retry: (projectId: string, id: string) => invoke<ComputeJob>(IPC.jobsRetry, projectId, id),
    reveal: (projectId: string, id: string) => invoke<void>(IPC.jobsReveal, projectId, id),
    runtimes: (force?: boolean) => invoke<RuntimeInfo[]>(IPC.jobsRuntimes, force),
    onEvent: (callback: (event: JobEvent) => void) => {
      const listener = (_: unknown, event: JobEvent): void => callback(event)
      ipcRenderer.on(IPC.jobsEvent, listener)
      return () => ipcRenderer.removeListener(IPC.jobsEvent, listener)
    }
  },
  usage: {
    summary: (projectId: string, days?: number) => invoke<UsageSummary>(IPC.usageSummary, projectId, days),
    records: (projectId: string, limit?: number) => invoke<UsageRecord[]>(IPC.usageRecords, projectId, limit)
  },
  agent: {
    create: (projectId: string, input?: AgentCreateInput) => invoke<AgentSessionInfo>(IPC.agentCreate, projectId, input),
    list: (projectId: string) => invoke<AgentSessionInfo[]>(IPC.agentList, projectId),
    open: (projectId: string, sessionId: string) => invoke<AgentSessionDetail>(IPC.agentOpen, projectId, sessionId),
    prompt: (projectId: string, sessionId: string, text: string) => invoke<void>(IPC.agentPrompt, projectId, sessionId, text),
    abort: (projectId: string, sessionId: string) => invoke<void>(IPC.agentAbort, projectId, sessionId),
    dispose: (projectId: string, sessionId: string) => invoke<void>(IPC.agentDispose, projectId, sessionId),
    onEvent: (callback: (event: AgentEvent) => void) => {
      const listener = (_: unknown, event: AgentEvent): void => callback(event)
      ipcRenderer.on(IPC.agentEvent, listener)
      return () => ipcRenderer.removeListener(IPC.agentEvent, listener)
    }
  },
  rag: {
    stats: (projectId: string) => invoke<RagStatus>(IPC.ragStats, projectId),
    search: (projectId: string, query: string, limit?: number) =>
      invoke<RagSearchResult>(IPC.ragSearch, projectId, query, limit),
    ask: (projectId: string, question: string) => invoke<RagAskResult>(IPC.ragAsk, projectId, question)
  },
  zotero: {
    detect: () => invoke<ZoteroDetectResult>(IPC.zoteroDetect),
    status: () => invoke<ZoteroSyncStatus>(IPC.zoteroStatus),
    collections: () => invoke<ZoteroCollection[]>(IPC.zoteroCollections),
    importCollection: (projectId: string, collectionId: number) =>
      invoke<ImportRecord[]>(IPC.zoteroImport, projectId, collectionId),
    pull: (projectId: string) => invoke<ZoteroPullResult>(IPC.zoteroPull, projectId),
    push: (projectId: string) => invoke<ZoteroPushResult>(IPC.zoteroPush, projectId),
    exportBibtex: (projectId: string) => invoke<string>(IPC.zoteroBibtex, projectId)
  },
  runs: {
    list: (projectId: string) => invoke<RunSummary[]>(IPC.runsList, projectId),
    get: (projectId: string, runId: string) => invoke<RunDetail | null>(IPC.runsGet, projectId, runId),
    frames: (projectId: string, runId: string, afterSeq = 0) =>
      invoke<RunFrame[]>(IPC.runsFrames, projectId, runId, afterSeq),
    start: (projectId: string, input: RunStartInput) =>
      invoke<RunSummary>(IPC.runsStart, projectId, input),
    cancel: (projectId: string, runId: string) =>
      invoke<RunSummary | null>(IPC.runsCancel, projectId, runId),
    ack: (projectId: string, runId: string, seq: number) =>
      invoke<RunSummary | null>(IPC.runsAck, projectId, runId, seq),
    onEvent: (callback: (event: RunEvent) => void) => {
      const listener = (_: unknown, event: RunEvent): void => callback(event)
      ipcRenderer.on(IPC.runsEvent, listener)
      return () => ipcRenderer.removeListener(IPC.runsEvent, listener)
    }
  },
  research: {
    capabilities: (projectId: string) =>
      invoke<ResearchCapability[]>(IPC.researchCapabilities, projectId),
    invoke: (projectId: string, capability: string, args: Record<string, unknown> = {}) =>
      invoke<ResearchInvokeResult>(IPC.researchInvoke, projectId, capability, args),
    cluster: (projectId: string, question: string) =>
      invoke<ClusterResult>(IPC.researchCluster, projectId, question),
    manuscript: (projectId: string, title?: string, focus?: string) =>
      invoke<ManuscriptResult>(IPC.researchManuscript, projectId, title, focus)
  },
  longform: {
    status: (projectId, draftId) => invoke<LongformStatus>(IPC.longformStatus, projectId, draftId),
    plan: (projectId, draftId, input: LongformPlanInput = {}) =>
      invoke<LongformStatus>(IPC.longformPlan, projectId, draftId, input),
    draftChapter: (projectId, draftId, chapterId?: string, force = false) =>
      invoke<LongformChapterResult>(IPC.longformDraftChapter, projectId, draftId, chapterId, force),
    audit: (projectId, draftId) => invoke<LongformAuditResult>(IPC.longformAudit, projectId, draftId)
  },
  campus: {
    open: (targetUrl?: string) => invoke<void>(IPC.campusOpen, targetUrl),
    close: () => invoke<void>(IPC.campusClose),
    navigate: (action) => invoke<void>(IPC.campusNavigate, action),
    openExternal: (targetUrl?: string) => invoke<void>(IPC.campusOpenExternal, targetUrl),
    getState: () => invoke<CampusState | null>(IPC.campusGetState),
    search: (request: CampusSearchRequest) =>
      invoke<CampusSearchResponse>(IPC.campusSearch, request),
    importCurrent: () =>
      invoke<import('../shared/campusArticle').CampusArticleImportResult>(IPC.campusImportCurrent),
    schools: (query: string, limit?: number) =>
      invoke<CampusSchoolSearchResult>(IPC.campusSchools, query, limit),
    applySchool: (name: string) => invoke<AppSettings>(IPC.campusSchoolApply, name),
    clearSchool: () => invoke<AppSettings>(IPC.campusSchoolClear),
    probePage: (request?: CampusPageProbeRequest) =>
      invoke<CampusPageProbeResult>(IPC.campusPageProbe, request),
    pageSchemas: () => invoke<CampusPageSchema[]>(IPC.campusPageSchemas),
    savePageSchema: (schema: CampusPageSchema) =>
      invoke<CampusPageSchema[]>(IPC.campusPageSchemaSave, schema),
    deletePageSchema: (id: string) => invoke<CampusPageSchema[]>(IPC.campusPageSchemaDelete, id),
    onState: (callback: (state: CampusState) => void) => {
      const listener = (_: unknown, state: CampusState): void => callback(state)
      ipcRenderer.on(IPC.campusState, listener)
      return () => ipcRenderer.removeListener(IPC.campusState, listener)
    }
  },
  interop: {
    importEster: () => invoke<EsterImportResult | null>(IPC.interopImportEster),
    exportPapilot: (draft: Draft) => invoke<PapilotExportResult | null>(IPC.interopExportPapilot, draft),
    importPapilot: (folder?: string) => invoke<PapilotImportResult | null>(IPC.interopImportPapilot, folder)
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




