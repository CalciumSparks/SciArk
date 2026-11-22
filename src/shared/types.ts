import type { UsageSettings } from './usage'
import type { LongformPlan } from './longform'

export type LiteratureSourceId =
  | 'openalex'
  | 'crossref'
  | 'europepmc'
  | 'arxiv'
  | 'pubmed'
  | 'semanticscholar'
  | 'doaj'
  | 'google-scholar'
  | 'google-research'
  | 'campus-cnki'
  | 'campus-wanfang'
  | 'campus-scholar'
  | `campus-db-${number}`

export type ProjectStage = 'question' | 'literature' | 'design' | 'data' | 'writing' | 'done'
export type ReadingStatus = 'unread' | 'reading' | 'read' | 'archived'

export interface UserProfile {
  name: string
  role: string
  field: string
  institution: string
}

export type AIProviderId = 'deepseek' | 'opencode-go' | 'openai-compatible'

export interface AIProviderSettings {
  provider: AIProviderId
  baseUrl: string
  model: string
  temperature: number
  maxTokens: number
  /** Stable conversation identifier; OpenCode Go routes with it. */
  sessionId?: string
  /** Ids the user typed or used before, including ones absent from /models. */
  customModels?: string[]
  /** Never exposed to the renderer. */
  hasApiKey?: boolean
  keyHint?: string
}

export interface LiteratureSettings {
  enabledSources: LiteratureSourceId[]
  contactEmail: string
  semanticScholarKey?: string
  hasSemanticScholarKey?: boolean
  openAlexApiKey?: string
  hasOpenAlexKey?: boolean
  defaultOpenAccessOnly: boolean
  defaultYearFrom: number | null
  maxResultsPerSource: number
}

export interface GeoLocation {
  latitude: number
  longitude: number
  city: string
  region: string
  country: string
  label: string
  source: 'ip' | 'gps'
}

export interface CampusSettings {
  vpnUrl: string
  autoOpenOnLaunch: boolean
  note: string
  /** Per-source search URL templates. `{q}` is replaced with the encoded query. */
  searchUrls: Record<string, string>
  /**
   * School picked from the bundled national registry. Its WebVPN entries are
   * derived locally; overrides in `searchUrls` always win.
   */
  school: CampusSchoolSelection | null
  /** Page structure rules learned by the AI for campus result pages (Gate M4). */
  pageSchemas: CampusPageSchema[]
}

/** A school selection snapshotted from the bundled registry. */
export interface CampusSchoolSelection {
  name: string
  roots: string[]
  vpnHost: string
  vpnType: string
  vpnLogin: string
  carsiIdp: string
  /** database key (`campus-db-N` / `cnki` / `wanfang` / `scholar`) -> URL. */
  templates: Record<string, string>
  /** WakeUp platform id -> verified WebVPN entry. */
  entries: Record<string, string>
  derivedAt: string
}

export type CampusPageField =
  | 'queryInputSelector'
  | 'submitSelector'
  | 'itemSelector'
  | 'titleSelector'
  | 'linkSelector'
  | 'authorsSelector'
  | 'yearSelector'
  | 'venueSelector'
  | 'abstractSelector'
  | 'nextPageSelector'

/**
 * A reusable extraction rule for one campus result page. Produced by the
 * heuristic probe, refined by the AI (Gate M4), or written by the user.
 */
export interface CampusPageSchema {
  id: string
  school: string
  /** `campus-db-N` or `cnki` / `wanfang` / `scholar`. */
  source: string
  platformId: string
  url: string
  title: string
  queryInputSelector: string
  submitSelector: string
  itemSelector: string
  titleSelector: string
  linkSelector: string
  authorsSelector: string
  yearSelector: string
  venueSelector: string
  abstractSelector: string
  nextPageSelector: string
  generatedBy: 'heuristic' | 'ai' | 'user'
  confidence: number
  aiModel: string
  capturedAt: string
  notes: string
}

/** One form found on a campus page while probing its structure. */
export interface CampusPageForm {
  selector: string
  action: string
  method: string
  inputs: CampusPageFormInput[]
}

export interface CampusPageFormInput {
  name: string
  type: string
  placeholder: string
  selector: string
}

/** Result of inspecting the campus window's current page (Gate M4 input). */
export interface CampusPageProbe {
  url: string
  title: string
  /** Detected source key, when the page matches a known database. */
  source: string
  platformId: string
  loginWall: boolean
  captcha: boolean
  forms: CampusPageForm[]
  /** Repeated blocks that look like result items. */
  candidates: CampusPageCandidate[]
  /** Visible text sample, capped for the AI prompt. */
  text: string
  capturedAt: string
}

export interface CampusPageCandidate {
  selector: string
  count: number
  sampleTitles: string[]
}

export interface CampusPageProbeResult {
  probe: CampusPageProbe
  proposed: CampusPageSchema | null
  warning?: string
}

export interface CampusPageProbeRequest {
  /** Explicit source key; when omitted the page is matched against the catalogue. */
  source?: string
  /** Ask the configured AI model to refine the heuristic selectors (Gate M4). */
  useAI?: boolean
}

export interface CampusSchoolSummary {
  name: string
  roots: string[]
  vpnHost: string
  vpnProduct: string
  carsiIdp: string
  entryCount: number
  access: CampusSchoolAccess
}

export type CampusSchoolAccess = 'webvpn' | 'carsi' | 'portal' | 'none'

export interface CampusSchoolSearchResult {
  query: string
  total: number
  schools: CampusSchoolSummary[]
  stats: CampusRegistryStats
}

export interface CampusRegistryStats {
  schools: number
  withWebvpn: number
  withEntries: number
  carsi: number
  entries: number
}

export type ThemeId = 'voyage' | 'observatory' | 'herbarium' | 'celadon'

export interface UISettings {
  reduceMotion: boolean
  density: 'comfortable' | 'compact'
  fontScale: number
  theme: ThemeId
}

export interface ComputeSettings {
  /** Absolute path to a Python executable; empty means auto-detect from PATH. */
  pythonPath: string
  /** Absolute path to Rscript; empty means auto-detect from PATH. */
  rPath: string
}

export type DesktopCloseAction = 'ask' | 'tray' | 'quit'

export interface DesktopSettings {
  closeAction: DesktopCloseAction
  skipClosePrompt: boolean
}

export type StudioNotificationScenario = 'reply' | 'approval' | 'review' | 'complete' | 'error'

export interface StudioNotificationSettings {
  enabled: boolean
  sound: boolean
  scenarios: Record<StudioNotificationScenario, 'push' | 'off'>
}

export interface StudioReviewSettings {
  /** 0 = 关闭；1–3 = 少量/适中/更多。 */
  alternatives: number
  defaultView: 'pdf' | 'changes'
  verifyReferences: boolean
  trackIndirect: boolean
}

export interface StudioAnnotation {
  id: string
  label: string
  prompt: string
}

export interface StudioSkill {
  id: string
  name: string
  description: string
  prompt: string
  builtin: boolean
  enabled: boolean
  scope: 'global' | 'paper'
}

export interface StudioSettings {
  notifications: StudioNotificationSettings
  review: StudioReviewSettings
  annotations: StudioAnnotation[]
  skills: StudioSkill[]
}

export interface AppSettings {
  version: number
  onboarded: boolean
  profile: UserProfile
  ai: AIProviderSettings
  literature: LiteratureSettings
  campus: CampusSettings
  ui: UISettings
  usage: UsageSettings
  compute: ComputeSettings
  desktop: DesktopSettings
  studio: StudioSettings
  lastBackupAt: string | null
}

export type ResearchType = 'review' | 'empirical' | 'theoretical' | 'secondary' | 'case'

export interface Project {
  id: string
  title: string
  field: string
  question: string
  summary: string
  stage: ProjectStage
  /** Kind of study; decides which route stages make sense. */
  researchType: ResearchType
  /** Optional stages switched off for this project (currently design/data). */
  skippedStages: ProjectStage[]
  /** Absolute path of the .sciarkproj file backing this project, when opened from disk. */
  filePath?: string | null
  createdAt: string
  updatedAt: string
  archived: boolean
  color: string
}

export interface Paper {
  id: string
  projectId: string
  title: string
  authors: string[]
  year: number | null
  venue: string
  doi: string | null
  abstract: string
  url: string | null
  pdfUrl: string | null
  source: LiteratureSourceId | 'manual' | 'campus' | 'file'
  citationCount: number | null
  openAccess: boolean
  tags: string[]
  notes: string
  readingStatus: ReadingStatus
  starred: boolean
  metadata: Record<string, unknown>
  fullText: string
  addedAt: string
  updatedAt: string
}

export interface SearchRequest {
  query: string
  sources: LiteratureSourceId[]
  yearFrom?: number | null
  yearTo?: number | null
  openAccessOnly?: boolean
  limit?: number
  language?: 'any' | 'zh' | 'en'
}

export interface RawSearchResult {
  externalId?: string
  title: string
  authors: string[]
  year: number | null
  venue: string
  doi: string | null
  abstract: string
  url: string | null
  pdfUrl: string | null
  source: LiteratureSourceId
  citationCount: number | null
  openAccess: boolean
  type?: string
  tags?: string[]
  metadata?: Record<string, unknown>
  rank: number
}

export interface SearchSourceReport {
  source: LiteratureSourceId
  status: 'ok' | 'error' | 'empty' | 'skipped'
  count: number
  ms: number
  message?: string
}

export interface SearchResponse {
  results: RawSearchResult[]
  reports: SearchSourceReport[]
  query: string
  tookMs: number
  totalBeforeDedupe: number
  duplicatesRemoved: number
}

export type CampusSearchSource =
  | 'cnki'
  | 'wanfang'
  | 'scholar'
  | `campus-db-${number}`

export interface CampusSearchRequest {
  query: string
  source: CampusSearchSource
  limit?: number
}

export interface CampusSearchResponse {
  source: CampusSearchSource
  url: string
  title: string
  records: RawSearchResult[]
  extractedBy: 'dom' | 'ai' | 'none'
  warning?: string
  tookMs: number
}

export interface SmartSearchQueries {
  english: string
  chinese: string
  concepts: string[]
}

export interface SmartSearchItem {
  title: string
  authors: string[]
  year: number | null
  venue: string
  doi: string | null
  url: string | null
  abstract: string
  source: LiteratureSourceId
  score: number
  reason: string
}

export interface SmartSearchResult {
  rawQuery: string
  queries: SmartSearchQueries
  sources: LiteratureSourceId[]
  items: SmartSearchItem[]
  warnings: string[]
  tookMs: number
}


export interface ImportRecord {
  title: string
  authors: string[]
  year: number | null
  venue: string
  doi: string | null
  abstract: string
  url: string | null
  pdfUrl: string | null
  source: LiteratureSourceId | 'manual' | 'campus' | 'file'
  openAccess: boolean
  citationCount?: number | null
  tags?: string[]
  metadata?: Record<string, unknown>
}

export interface SearchHistoryEntry {
  id: string
  projectId: string
  query: string
  sources: LiteratureSourceId[]
  resultCount: number
  createdAt: string
}

export interface DatasetColumn {
  key: string
  name: string
  type: 'number' | 'date' | 'boolean' | 'string'
  missing: number
  unique: number
  /** Populated for numeric columns. */
  min?: number
  max?: number
  mean?: number
  median?: number
  sd?: number
  description?: string
}

export type CellValue = string | number | boolean | null
export type DataRow = Record<string, CellValue>

export interface Dataset {
  id: string
  projectId: string
  name: string
  fileName: string
  columns: DatasetColumn[]
  rows: DataRow[]
  rowCount: number
  createdAt: string
  updatedAt: string
}

export interface AnalysisRecord {
  id: string
  projectId: string
  datasetId: string
  title: string
  kind: AnalysisKind
  config: Record<string, unknown>
  results: AnalysisResults
  createdAt: string
}

export type AnalysisKind =
  | 'descriptive'
  | 'group-compare'
  | 'correlation'
  | 'regression'
  | 'outliers'

export interface StatsAssumption {
  name: string
  status: 'met' | 'violated' | 'unknown'
  evidence: string
}

export interface StatsSpec {
  kind: AnalysisKind
  groupField?: string
  valueField?: string
  fields?: string[]
  method?: 'pearson' | 'spearman'
  y?: string
  xs?: string[]
  paired?: boolean
}

export interface StatsAdvice {
  summary: string
  testKind: AnalysisKind
  recommendedTest: string
  reason: string
  assumptions: StatsAssumption[]
  fallback: string
  reporting: string
  warnings: string[]
}

export interface StatsExpected {
  statistic?: number | null
  p?: number | null
  df?: number | string | null
}

export interface StatsRunResult {
  engine: 'python' | 'r'
  available: boolean
  interpreter: string | null
  ran: boolean
  statistic: number | null
  p: number | null
  df: number | null
  extra: Record<string, unknown>
  stdout?: string
  stderr?: string
  error?: string
}

export interface StatsVerification {
  spec: StatsSpec
  expected: StatsExpected
  python: StatsRunResult
  r: StatsRunResult
  spssSyntax: string
  csvName: string
  columns: string[]
  comparedAt: string
  agreement: 'match' | 'mismatch' | 'no-reference' | 'unavailable'
  notes: string[]
}

export interface ProjectCommit {
  id: string
  projectId: string
  parentId: string | null
  message: string
  author: string
  hash: string
  snapshotBytes: number
  createdAt: string
}

export interface SnapshotMergeReport {
  commitId: string
  message: string
  hash: string
  createdAt: string
  added: Record<string, number>
  updated: Record<string, number>
  skipped: Record<string, number>
  conflicts: string[]
}

export interface ProjectSnapshotData {
  schema: 1
  project: Project
  papers: Paper[]
  datasets: Dataset[]
  analyses: AnalysisRecord[]
  charts: ChartArtifact[]
  experiments: ExperimentPlan[]
  drafts: Draft[]
  notes: Note[]
  templates: PaperTemplate[]
  workflows: WorkflowRun[]
}

export interface SnapshotImportResult {
  added: Record<string, number>
  updated: Record<string, number>
  skipped: Record<string, number>
  conflicts: string[]
  projectId: string
  createdProject: boolean
}

export type LanRole = 'owner' | 'participant'

export interface LanDevice {
  id: string
  projectId: string
  mac: string
  hostname: string
  label: string
  /** 账号邮箱；旧版协作记录可能为空。 */
  email: string
  role: LanRole
  groupId: string | null
  firstSeen: string
  lastSeen: string
  revokedAt: string | null
  isHost: boolean
  online: boolean
}

/** 同一邮箱可有多台设备，成员列表按邮箱聚合。 */
export interface LanMember {
  email: string
  role: LanRole
  devices: number
  online: boolean
  isHost: boolean
}

export interface LanGroup {
  id: string
  projectId: string
  name: string
  createdAt: string
}

export interface LanMessage {
  id: string
  projectId: string
  groupId: string | null
  deviceId: string
  author: string
  body: string
  createdAt: string
}

export interface LanPeerState {
  host: string
  port: number
  token: string
  deviceId: string
  deviceLabel: string
  projectTitle: string
  groupId: string | null
  groupName: string | null
  savedAt: string
}

export interface LanSessionInfo {
  running: boolean
  projectId: string | null
  port: number | null
  addresses: string[]
  dynamicPassword: string | null
  expiresInMs: number | null
  deviceId: string | null
  ownerEmail: string | null
  members: LanMember[]
  devices: LanDevice[]
  groups: LanGroup[]
  joined: LanPeerState | null
  error?: string
}

/** UDP 自动发现到的附近主机。 */
export interface LanDiscoveredPeer {
  id: string
  name: string
  host: string
  port: number
  projectTitle: string
  address: string
  lastSeen: number
}

export interface LanJoinResult {
  token: string
  hostDevice: LanDevice
  member: LanMember
  devices: LanDevice[]
  groups: LanGroup[]
  projectTitle: string
}

export interface Descriptor {
  key: string
  name: string
  n: number
  missing: number
  mean: number | null
  median: number | null
  sd: number | null
  sem: number | null
  min: number | null
  max: number | null
  q1: number | null
  q3: number | null
  skewness: number | null
  kurtosis: number | null
}

export interface TestResult {
  label: string
  statistic: number | null
  df: number | string | null
  p: number | null
  effectSize: number | null
  effectLabel: string
  method: string
  significant: boolean | null
  note: string
}

export interface GroupSummary {
  name: string
  n: number
  mean: number
  sd: number
}

export interface CorrelationPair {
  x: string
  y: string
  r: number
  p: number
  n: number
  method: 'pearson' | 'spearman'
}

export interface RegressionCoefficient {
  term: string
  estimate: number
  se: number
  t: number
  p: number
}

export interface AnalysisResults {
  descriptors?: Descriptor[]
  groups?: GroupSummary[]
  tests?: TestResult[]
  correlations?: CorrelationPair[]
  regression?: {
    r2: number
    adjustedR2: number
    f: number
    p: number
    n: number
    coefficients: RegressionCoefficient[]
  }
  outliers?: { column: string; row: number; value: number; z: number; direction: 'high' | 'low' }[]
  warnings?: string[]
  summary?: string
}

export type ChartType =
  | 'bar'
  | 'line'
  | 'scatter'
  | 'box'
  | 'histogram'
  | 'heatmap'
  | 'pie'
  | 'errorbar'

export interface ChartSpec {
  chartType: ChartType
  title: string
  subtitle: string
  xField: string
  yField: string
  groupField?: string
  aggregate: 'none' | 'mean' | 'median' | 'sum' | 'count'
  palette: 'field' | 'ink' | 'signal' | 'mono' | 'publication'
  showGrid: boolean
  showLegend: boolean
  xLabel?: string
  yLabel?: string
  sort?: 'none' | 'asc' | 'desc'
  bins?: number
}

export interface ChartArtifact {
  id: string
  projectId: string
  datasetId: string
  title: string
  chartType: ChartType
  spec: ChartSpec
  caption: string
  createdAt: string
  updatedAt: string
}

export interface ExperimentSection {
  key: string
  title: string
  content: string
}

export interface ExperimentPlan {
  id: string
  projectId: string
  title: string
  status: 'draft' | 'reviewed' | 'final'
  summary: string
  designType: string
  hypothesis: string
  variables: { name: string; role: string; levels: string }[]
  groups: { name: string; description: string; n: number | null }[]
  sampleSize: { total: number | null; perGroup: number | null; rationale: string; power: number; alpha: number; effectSize: string }
  materials: string[]
  protocol: { step: number; title: string; detail: string; duration: string }[]
  outcomes: { name: string; measure: string; timepoint: string }[]
  analysisPlan: string[]
  risks: { risk: string; mitigation: string }[]
  checklist: string[]
  sections: ExperimentSection[]
  createdAt: string
  updatedAt: string
}

export interface DraftSection {
  key: string
  title: string
  content: string
  wordCount: number
}

export interface Draft {
  id: string
  projectId: string
  title: string
  sections: DraftSection[]
  /** Full LaTeX source when the writing cabin is in LaTeX mode. */
  latexSource?: string
  templateId?: string
  templateName?: string
  templatePlan?: PaperTemplatePlan
  /** Hierarchical plan for long-form writing (theses, books, long reports). */
  longform?: LongformPlan
  createdAt: string
  updatedAt: string
}

export interface DraftVersion {
  id: string
  draftId: string
  label: string
  sections: DraftSection[]
  latexSource?: string
  templateId?: string
  templateName?: string
  templatePlan?: PaperTemplatePlan
  longform?: LongformPlan
  createdAt: string
}

export interface Note {
  id: string
  projectId: string
  title: string
  content: string
  tags: string[]
  sourceType: 'note' | 'paper' | 'file' | 'analysis' | 'chart'
  sourceId: string | null
  createdAt: string
  updatedAt: string
}

export interface HumanizerTrace {
  checkedAt: string
  issues: string[]
  lesson: string
  beforeHits: number
  afterHits: number
  beforeAvgSentence: number
  afterAvgSentence: number
  guard: 'passed' | 'fallback'
  note?: string
}

export interface TemplateSlot {
  id: string
  sectionKey: string
  sectionTitle: string
  kind: 'figure' | 'table'
  marker: string
  caption: string
}

export interface TemplateFigureSlot extends TemplateSlot {
  chartId?: string | null
  chartTitle?: string
  datasetId?: string | null
  chartType?: string
  note?: string
}

export interface TemplatePlanSection {
  key: string
  title: string
  purpose: string
  evidenceHint: string
  lengthTarget: number | null
  figureSlotIds: string[]
}

export interface PaperTemplatePlan {
  templateId: string
  templateName: string
  generatedAt: string
  source: 'agent' | 'rules'
  summary: string
  sections: TemplatePlanSection[]
  figureSlots: TemplateFigureSlot[]
  writingRules: string[]
}

export type PaperTemplateFormat = 'docx' | 'tex' | 'typ' | 'md'

export interface PaperTemplateSection {
  key: string
  title: string
  level: number
  content: string
}

export interface PaperTemplate {
  id: string
  projectId: string
  name: string
  fileName: string
  format: PaperTemplateFormat
  title: string
  sections: PaperTemplateSection[]
  createdAt: string
  updatedAt: string
}

export type ExperienceSignal = 'accepted' | 'discarded'

export interface LearnedExperience {
  id: string
  agentId: AgentId
  lesson: string
  context: string
  signal: ExperienceSignal
  acceptedCount: number
  rejectedCount: number
  beforeHits: number | null
  afterHits: number | null
  createdAt: string
  updatedAt: string
}

export interface EvolvedSkillDocument {
  agentId: AgentId
  name: string
  path: string
  content: string
  updatedAt: string
  acceptedCount: number
}

export interface EvolutionContext {
  agentId: AgentId
  path: string
  content: string
  lessonCount: number
  updatedAt: string | null
}

export interface EvolutionSnapshot {
  experiences: LearnedExperience[]
  documents: EvolvedSkillDocument[]
  stats: {
    accepted: number
    rejected: number
    lessons: number
    agents: number
  }
  skillsDir: string
}

export interface EvolutionLearnInput {
  agentId: AgentId
  lesson: string
  context: string
  signal: ExperienceSignal
  beforeHits?: number | null
  afterHits?: number | null
}

export interface Activity {
  id: string
  projectId: string
  kind: 'search' | 'paper' | 'analysis' | 'chart' | 'writing' | 'workflow' | 'dataset' | 'experiment' | 'note' | 'project'
  title: string
  detail: string
  createdAt: string
}

export interface WorkflowStep {
  id: string
  agentId: AgentId
  title: string
  status: 'pending' | 'running' | 'done' | 'error'
  startedAt?: string
  finishedAt?: string
  output?: string
  error?: string
  humanizer?: HumanizerTrace
}

export interface WorkflowRun {
  id: string
  projectId: string
  kind: WorkflowKind
  title: string
  status: 'running' | 'done' | 'error' | 'cancelled'
  input: Record<string, unknown>
  steps: WorkflowStep[]
  output: string
  createdAt: string
  updatedAt: string
}

export type WorkflowKind = 'literature-review' | 'experiment-design' | 'data-story' | 'manuscript-review'

export type AgentId =
  | 'orchestrator'
  | 'scout'
  | 'synthesizer'
  | 'methodologist'
  | 'analyst'
  | 'statistician'
  | 'chart-director'
  | 'editor'
  | 'reviewer'
  | 'librarian'

export interface AgentDefinition {
  id: AgentId
  name: string
  englishName: string
  role: string
  description: string
  systemPrompt: string
  temperature: number
  accent: string
  capabilities: string[]
}

export interface AIMessage {
  role: 'system' | 'user' | 'assistant'
  content: string
}

export interface AIRequest {
  requestId?: string
  messages: AIMessage[]
  agentId?: AgentId
  temperature?: number
  maxTokens?: number
  json?: boolean
  metadata?: Record<string, unknown>
}

export interface AIStreamEvent {
  requestId: string
  type: 'start' | 'delta' | 'reasoning' | 'done' | 'error'
  content?: string
  usage?: {
    promptTokens?: number
    completionTokens?: number
    totalTokens?: number
    cachedTokens?: number
    reasoningTokens?: number
  }
  error?: string
  code?: string
  model?: string
  agentId?: AgentId
}

export interface AITestResult {
  ok: boolean
  message: string
  model?: string
  latencyMs?: number
  sample?: string
}

export interface AppBootstrap {
  settings: AppSettings
  projects: Project[]
  appVersion: string
  electronVersion: string
  platform: string
  dataPath: string
  dataUrl?: string
  firstRun: boolean
  demoSeedAvailable: boolean
}

export interface CampusState {
  url: string
  title: string
  canGoBack: boolean
  canGoForward: boolean
  loading: boolean
  error?: string
}

export interface ProjectStats {
  papers: number
  reviewedPapers: number
  datasets: number
  charts: number
  notes: number
  words: number
  experiments: number
  artifacts: number
}

export interface SearchResultPaper extends RawSearchResult {
  alreadyAdded?: boolean
}

export interface FileFilter {
  name: string
  extensions: string[]
}

export interface SaveAsRequest {
  suggestedName: string
  data: Uint8Array
  filters: FileFilter[]
}

export interface SaveAsResult {
  canceled: boolean
  path?: string
}

export interface FileReadResult {
  name: string
  path: string
  size: number
  data: Uint8Array
  extension: string
}

export interface WorkflowDraftState {
  run: WorkflowRun | null
  running: boolean
}

export interface KnowledgeHit {
  id: string
  type: 'paper' | 'note' | 'dataset' | 'chart' | 'experiment' | 'draft' | 'workflow'
  title: string
  excerpt: string
  score: number
  sourceId: string
  lexical?: number
  vector?: number
  matchedTerms?: string[]
}

export interface DashboardSummary extends ProjectStats {
  recentActivity: Activity[]
  paperGrowth: { label: string; value: number }[]
  stageCounts: Record<ProjectStage, number>
}




