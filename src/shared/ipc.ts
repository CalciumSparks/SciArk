import type { AIModelInfo } from './aiProvider'
import type { AnnotationInput, PaperAskRequest, PaperAskResult, PaperText, PdfAnnotation } from './annotations'
import type { CampusArticleImportResult } from './campusArticle'
import type { AgentCreateInput, AgentEvent, AgentSessionDetail, AgentSessionInfo } from './agentKernel'
import type { ComputeJob, JobEvent, JobInput, RuntimeInfo } from './jobs'
import type { RagAskResult, RagSearchResult } from './ragApi'
import type { ResearchCapability, ResearchInvokeResult, ClusterResult, ManuscriptResult } from './research'
import type { EsterImportResult, PapilotExportResult, PapilotImportResult } from './interop'
import type { LongformAuditResult, LongformChapterResult, LongformPlanInput, LongformStatus } from './longform'
import type { LatexCompileRequest, LatexCompileResult } from './latexPreview'
import type { RunFrame } from './runProtocol'
import type {
  VcsCommitResult,
  VcsCommitSummary,
  VcsDiff,
  VcsEventSummary,
  VcsRestoreResult,
  VcsStatus
} from './vcs'
import type { FullTextEnqueueResult, FullTextJob, FullTextSourceCapability } from './fulltext'
import type { RunDetail, RunEvent, RunStartInput, RunSummary } from './runs'
import type {
  ZoteroCollection,
  ZoteroDetectResult,
  ZoteroPullResult,
  ZoteroPushResult,
  ZoteroSyncStatus
} from './zotero'
import type { UsageRecord, UsageSummary } from './usage'
import type {
  AIRequest,
  AIStreamEvent,
  AITestResult,
  Activity,
  AppBootstrap,
  AppSettings,
  CampusPageProbeRequest,
  CampusPageProbeResult,
  CampusPageSchema,
  CampusSchoolSearchResult,
  CampusState,
  CampusSearchRequest,
  CampusSearchResponse,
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
  GeoLocation,
  ImportRecord,
  KnowledgeHit,
  LanDevice,
  LanDiscoveredPeer,
  LanGroup,
  LanMessage,
  LanPeerState,
  LanSessionInfo,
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
  FileReadResult,
  SnapshotImportResult,
  StatsExpected,
  StatsSpec,
  StatsVerification,
  UserProfile,
  WorkflowRun,
  AnalysisRecord
} from './types'

export type SettingsPatch = Partial<Omit<AppSettings, 'profile' | 'ai' | 'literature' | 'campus' | 'ui' | 'usage' | 'compute' | 'desktop' | 'studio' | 'version'>> & {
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
  usage?: Partial<AppSettings['usage']>
  compute?: Partial<AppSettings['compute']>
  desktop?: Partial<AppSettings['desktop']>
  studio?: Partial<AppSettings['studio']>
}

export interface ProjectUpdate {
  title?: string
  field?: string
  question?: string
  summary?: string
  stage?: Project['stage']
  researchType?: Project['researchType']
  skippedStages?: Project['skippedStages']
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
  mode?: string
}

export interface StatsVerifyInput {
  columns: Dataset['columns']
  rows: Dataset['rows']
  spec: StatsSpec
  expected?: StatsExpected
}

export interface LanAPI {
  start(projectId: string, ownerEmail?: string): Promise<LanSessionInfo>
  stop(): Promise<void>
  status(): Promise<LanSessionInfo>
  transferOwner(projectId: string, email: string): Promise<LanSessionInfo>
  discover(projectId?: string): Promise<LanDiscoveredPeer[]>
  peers(): Promise<LanDiscoveredPeer[]>
  stopDiscovery(): Promise<void>
  createGroup(projectId: string, name: string): Promise<LanGroup>
  assignDevice(projectId: string, deviceId: string, groupId: string | null): Promise<void>
  removeDevice(projectId: string, deviceId: string): Promise<void>
  messages(projectId: string, since?: string): Promise<LanMessage[]>
  sendMessage(projectId: string, body: string): Promise<LanMessage>
  joinRemote(host: string, port: number, password: string, label: string, email?: string): Promise<LanPeerState>
  leaveRemote(): Promise<void>
  remoteMessages(host: string, port: number, since?: string): Promise<LanMessage[]>
  remoteSend(host: string, port: number, body: string): Promise<void>
  remoteSync(host: string, port: number): Promise<SnapshotImportResult>
}

export interface CampusAPI {
  open(targetUrl?: string): Promise<void>
  close(): Promise<void>
  navigate(action: 'back' | 'forward' | 'reload' | 'home' | 'cnki' | 'wanfang'): Promise<void>
  openExternal(targetUrl?: string): Promise<void>
  getState(): Promise<CampusState | null>
  search(request: CampusSearchRequest): Promise<CampusSearchResponse>
  importCurrent(): Promise<CampusArticleImportResult>
  /** Search the bundled national WebVPN registry. */
  schools(query: string, limit?: number): Promise<CampusSchoolSearchResult>
  /** Pick a school and derive its WebVPN entry templates. */
  applySchool(name: string): Promise<AppSettings>
  clearSchool(): Promise<AppSettings>
  /** Inspect the campus window's current page (Gate M4). */
  probePage(request?: CampusPageProbeRequest): Promise<CampusPageProbeResult>
  pageSchemas(): Promise<CampusPageSchema[]>
  savePageSchema(schema: CampusPageSchema): Promise<CampusPageSchema[]>
  deletePageSchema(id: string): Promise<CampusPageSchema[]>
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
    closeWindow(): Promise<void>
    chooseDirectory(): Promise<string | null>
    version(): Promise<{ app: string; electron: string; node: string; chrome: string }>
    location(): Promise<GeoLocation | null>
    onMainMenu(callback: (action: string) => void): () => void
  }
  settings: {
    get(): Promise<AppSettings>
    save(patch: SettingsPatch): Promise<AppSettings>
    testAI(): Promise<AITestResult>
    revealAIKey(): Promise<{ key: string; hint: string }>
    listModels(): Promise<AIModelInfo[]>
    completeOnboarding(profile: UserProfile): Promise<AppSettings>
    resetOnboarding(): Promise<AppSettings>
  }
  projects: {
    list(includeArchived?: boolean): Promise<Project[]>
    get(id: string): Promise<Project | null>
    create(input: {
      title: string
      field?: string
      question?: string
      summary?: string
      researchType?: Project['researchType']
      skippedStages?: Project['skippedStages']
      parentDir?: string
      adoptExisting?: boolean
    }): Promise<Project>
    update(id: string, patch: ProjectUpdate): Promise<Project>
    remove(id: string): Promise<void>
    open(id: string): Promise<Project | null>
    onOpened(listener: (project: Project) => void): () => void
    openFile(): Promise<Project | null>
    saveAsFile(id: string): Promise<Project | null>
    revealFile(id: string): Promise<void>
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
    importPdf(projectId: string, filePath?: string): Promise<Paper | null>
    bindPdf(projectId: string, paperId: string, filePath?: string): Promise<Paper>
    pdfData(projectId: string, paperId: string): Promise<Uint8Array>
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
    search(projectId: string, query: string, options?: { expandedTerms?: string[]; limit?: number }): Promise<KnowledgeSearchResult>
  }
  stats: {
    verify(input: StatsVerifyInput): Promise<StatsVerification>
  }
  commits: {
    list(projectId: string): Promise<ProjectCommit[]>
    create(projectId: string, message: string): Promise<ProjectCommit>
    exportFile(projectId: string, commitId: string, filePath?: string): Promise<{ canceled: boolean; path?: string } | null>
    importFile(filePath?: string): Promise<SnapshotImportResult | null>
    latest(projectId: string): Promise<{ commit: ProjectCommit; snapshot: unknown } | null>
  }
  vcs: {
    status(projectId: string): Promise<VcsStatus>
    init(projectId: string): Promise<{ status: VcsStatus; commit: VcsCommitSummary }>
    commit(projectId: string, message: string): Promise<VcsCommitResult>
    log(projectId: string, limit?: number): Promise<VcsCommitSummary[]>
    diff(projectId: string, hash?: string | null): Promise<VcsDiff>
    restore(projectId: string, hash: string): Promise<VcsRestoreResult>
    events(projectId: string, limit?: number): Promise<VcsEventSummary[]>
  }
  lan: LanAPI
  fulltext: {
    matrix(): Promise<FullTextSourceCapability[]>
    list(projectId: string): Promise<FullTextJob[]>
    get(projectId: string, paperId: string): Promise<FullTextJob | null>
    enqueue(projectId: string, paperId: string): Promise<FullTextEnqueueResult>
    run(projectId: string, paperId: string): Promise<FullTextJob>
    retry(projectId: string, paperId: string): Promise<FullTextJob>
    cancel(projectId: string, paperId: string): Promise<FullTextJob>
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
  latex: {
    compile(request: LatexCompileRequest): Promise<LatexCompileResult>
  }
  annotations: {
    list(projectId: string, paperId?: string): Promise<PdfAnnotation[]>
    save(projectId: string, paperId: string, input: AnnotationInput): Promise<PdfAnnotation>
    remove(projectId: string, id: string): Promise<void>
    paperText(projectId: string, paperId: string): Promise<PaperText>
    ask(projectId: string, paperId: string, request: PaperAskRequest): Promise<PaperAskResult>
  }
  jobs: {
    list(projectId: string): Promise<ComputeJob[]>
    create(projectId: string, input: JobInput): Promise<ComputeJob>
    cancel(projectId: string, id: string): Promise<ComputeJob>
    retry(projectId: string, id: string): Promise<ComputeJob>
    reveal(projectId: string, id: string): Promise<void>
    runtimes(force?: boolean): Promise<RuntimeInfo[]>
    onEvent(callback: (event: JobEvent) => void): () => void
  }
  usage: {
    summary(projectId: string, days?: number): Promise<UsageSummary>
    records(projectId: string, limit?: number): Promise<UsageRecord[]>
  }
  agent: {
    create(projectId: string, input?: AgentCreateInput): Promise<AgentSessionInfo>
    list(projectId: string): Promise<AgentSessionInfo[]>
    open(projectId: string, sessionId: string): Promise<AgentSessionDetail>
    prompt(projectId: string, sessionId: string, text: string): Promise<void>
    abort(projectId: string, sessionId: string): Promise<void>
    dispose(projectId: string, sessionId: string): Promise<void>
    onEvent(callback: (event: AgentEvent) => void): () => void
  }
  rag: {
    stats(projectId: string): Promise<RagSearchResult['stats']>
    search(projectId: string, query: string, limit?: number): Promise<RagSearchResult>
    ask(projectId: string, question: string): Promise<RagAskResult>
  }
  zotero: {
    detect(): Promise<ZoteroDetectResult>
    status(): Promise<ZoteroSyncStatus>
    collections(): Promise<ZoteroCollection[]>
    importCollection(projectId: string, collectionId: number): Promise<ImportRecord[]>
    pull(projectId: string): Promise<ZoteroPullResult>
    push(projectId: string): Promise<ZoteroPushResult>
    exportBibtex(projectId: string): Promise<string>
  }
  runs: {
    list(projectId: string): Promise<RunSummary[]>
    get(projectId: string, runId: string): Promise<RunDetail | null>
    frames(projectId: string, runId: string, afterSeq?: number): Promise<RunFrame[]>
    start(projectId: string, input: RunStartInput): Promise<RunSummary>
    cancel(projectId: string, runId: string): Promise<RunSummary | null>
    ack(projectId: string, runId: string, seq: number): Promise<RunSummary | null>
    onEvent(callback: (event: RunEvent) => void): () => void
  }
  research: {
    capabilities(projectId: string): Promise<ResearchCapability[]>
    invoke(projectId: string, capability: string, args?: Record<string, unknown>): Promise<ResearchInvokeResult>
    cluster(projectId: string, question: string): Promise<ClusterResult>
    manuscript(projectId: string, title?: string, focus?: string): Promise<ManuscriptResult>
  }
  longform: {
    status(projectId: string, draftId: string): Promise<LongformStatus>
    plan(projectId: string, draftId: string, input?: LongformPlanInput): Promise<LongformStatus>
    draftChapter(
      projectId: string,
      draftId: string,
      chapterId?: string,
      force?: boolean
    ): Promise<LongformChapterResult>
    audit(projectId: string, draftId: string): Promise<LongformAuditResult>
  }
  campus: CampusAPI
  interop: {
    importEster(): Promise<EsterImportResult | null>
    exportPapilot(draft: Draft): Promise<PapilotExportResult | null>
    importPapilot(folder?: string): Promise<PapilotImportResult | null>
  }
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
  appCloseWindow: 'app:close-window',
  appVersion: 'app:version',
  appLocation: 'app:location',
  appChooseDirectory: 'app:choose-directory',
  appMenuEvent: 'app:menu-event',
  settingsGet: 'settings:get',
  settingsSave: 'settings:save',
  settingsTestAI: 'settings:test-ai',
  settingsRevealAIKey: 'settings:reveal-ai-key',
  settingsListModels: 'settings:list-models',
  settingsCompleteOnboarding: 'settings:complete-onboarding',
  settingsResetOnboarding: 'settings:reset-onboarding',
  projectsList: 'projects:list',
  projectsGet: 'projects:get',
  projectsCreate: 'projects:create',
  projectsUpdate: 'projects:update',
  projectsRemove: 'projects:remove',
  projectsOpen: 'projects:open',
  projectsOpened: 'projects:opened',
  projectsOpenFile: 'projects:open-file',
  projectsSaveAsFile: 'projects:save-as-file',
  projectsRevealFile: 'projects:reveal-file',
  projectsDashboard: 'projects:dashboard',
  projectsCreateDemo: 'projects:create-demo',
  papersSearch: 'papers:search',
  papersList: 'papers:list',
  papersAdd: 'papers:add',
  papersAddRecords: 'papers:add-records',
  papersUpdate: 'papers:update',
  papersRemove: 'papers:remove',
  papersImportFile: 'papers:import-file',
  papersImportPdf: 'papers:import-pdf',
  papersBindPdf: 'papers:bind-pdf',
  papersPdfData: 'papers:pdf-data',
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
  statsVerify: 'stats:verify',
  commitsList: 'commits:list',
  commitsCreate: 'commits:create',
  commitsExport: 'commits:export',
  commitsImport: 'commits:import',
  commitsLatest: 'commits:latest',
  vcsStatus: 'vcs:status',
  vcsInit: 'vcs:init',
  vcsCommit: 'vcs:commit',
  vcsLog: 'vcs:log',
  vcsDiff: 'vcs:diff',
  vcsRestore: 'vcs:restore',
  vcsEvents: 'vcs:events',
  fulltextMatrix: 'fulltext:matrix',
  fulltextList: 'fulltext:list',
  fulltextGet: 'fulltext:get',
  fulltextEnqueue: 'fulltext:enqueue',
  fulltextRun: 'fulltext:run',
  fulltextRetry: 'fulltext:retry',
  fulltextCancel: 'fulltext:cancel',
  lanStart: 'lan:start',
  lanStop: 'lan:stop',
  lanStatus: 'lan:status',
  lanDiscover: 'lan:discover',
  lanPeers: 'lan:peers',
  lanStopDiscovery: 'lan:stop-discovery',
  lanTransferOwner: 'lan:transfer-owner',
  lanGroupCreate: 'lan:group-create',
  lanDeviceAssign: 'lan:device-assign',
  lanDeviceRemove: 'lan:device-remove',
  lanMessages: 'lan:messages',
  lanSend: 'lan:send',
  lanJoinRemote: 'lan:join-remote',
  lanLeaveRemote: 'lan:leave-remote',
  lanRemoteMessages: 'lan:remote-messages',
  lanRemoteSend: 'lan:remote-send',
  lanRemoteSync: 'lan:remote-sync',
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
  latexCompile: 'latex:compile',
  annotationsList: 'annotations:list',
  annotationsSave: 'annotations:save',
  annotationsRemove: 'annotations:remove',
  annotationsPaperText: 'annotations:paper-text',
  annotationsAsk: 'annotations:ask',
  jobsList: 'jobs:list',
  jobsCreate: 'jobs:create',
  jobsCancel: 'jobs:cancel',
  jobsRetry: 'jobs:retry',
  jobsReveal: 'jobs:reveal',
  jobsRuntimes: 'jobs:runtimes',
  jobsEvent: 'jobs:event',
  usageSummary: 'usage:summary',
  usageRecords: 'usage:records',
  agentCreate: 'agent:create',
  agentList: 'agent:list',
  agentOpen: 'agent:open',
  agentPrompt: 'agent:prompt',
  agentAbort: 'agent:abort',
  agentDispose: 'agent:dispose',
  agentEvent: 'agent:event',
  ragStats: 'rag:stats',
  ragSearch: 'rag:search',
  ragAsk: 'rag:ask',
  zoteroDetect: 'zotero:detect',
  zoteroStatus: 'zotero:status',
  zoteroCollections: 'zotero:collections',
  zoteroImport: 'zotero:import',
  zoteroPull: 'zotero:pull',
  zoteroPush: 'zotero:push',
  zoteroBibtex: 'zotero:bibtex',
  runsList: 'runs:list',
  runsGet: 'runs:get',
  runsFrames: 'runs:frames',
  runsStart: 'runs:start',
  runsCancel: 'runs:cancel',
  runsAck: 'runs:ack',
  runsEvent: 'runs:event',
  researchCapabilities: 'research:capabilities',
  researchInvoke: 'research:invoke',
  researchCluster: 'research:cluster',
  researchManuscript: 'research:manuscript',
  campusOpen: 'campus:open',
  campusClose: 'campus:close',
  campusNavigate: 'campus:navigate',
  campusOpenExternal: 'campus:open-external',
  campusGetState: 'campus:get-state',
  campusSearch: 'campus:search',
  campusImportCurrent: 'campus:import-current',
  campusExportRis: 'campus:export-ris',
  campusBackToImport: 'campus:back-to-import',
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



