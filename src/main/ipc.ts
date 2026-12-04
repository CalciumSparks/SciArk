import type * as Electron from 'electron'
import { electronApi } from './electronFacade'
import { approximateLocation } from './location'
import { resolveDocumentsDir } from './paths'
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { basename, dirname, extname, join } from 'node:path'
import { randomUUID } from 'node:crypto'
import { IPC, type ChartInput, type DatasetInput, type SettingsPatch, type StatsVerifyInput } from '../shared/ipc'
import type {
  AIRequest,
  AnalysisRecord,
  AppBootstrap,
  CampusPageProbeRequest,
  CampusPageSchema,
  ChartArtifact,
  ExperimentPlan,
  FileFilter,
  ImportRecord,
  Note,
  Paper,
  PaperTemplate,
  Project,
  ProjectCommit,
  ProjectSnapshotData,
  RawSearchResult,
  SaveAsRequest,
  SearchRequest,
  StatsSpec,
  UserProfile,
  WorkflowRun
} from '../shared/types'
import { SOURCE_BY_ID } from '../shared/sources'
import { normalizeCampusSearchSource } from '../shared/campusSearch'
import { normalizeCampusPageSchema } from '../shared/campusRegistry'
import { parseImportText } from '../shared/importers'
import { decodeTextBytes } from '../shared/encoding'
import { normalizeResearchType, normalizeSkippedStages } from '../shared/researchRoute'
import { exportPapilotProject, readEsterProject, readPapilotProject } from './interop'
import { AGENT_BY_ID } from '../shared/agents'
import type { SciArkDB } from './db'
import type { ProjectStore } from './projectStore'
import type { SettingsStore } from './settings'
import type { AnnotationInput, PaperAskRequest } from '../shared/annotations'
import type { JobInput } from '../shared/jobs'
import type { AgentCreateInput } from '../shared/agentKernel'
import type { RunStartInput } from '../shared/runs'
import type { AIService } from './ai'
import type { EvolutionService } from './evolution'
import type { LiteratureService } from './literature'
import type { CampusBrowser } from './campus'
import type { CampusSearchService } from './campusSearch'
import type { CampusRegistryService } from './campusRegistry'
import type { CampusPageProbeService } from './campusPageProbe'
import type { LongformService } from './longform'
import type { LatexPreviewService } from './latexPreview'
import type { UsageLedger } from './usage'
import type { AnnotationsService } from './annotations'
import type { JobService } from './jobs'
import type { PiKernel } from './piAgent'
import type { RagService } from './rag'
import type { RunService } from './runs'
import type { CapabilityRegistry } from './capabilities'
import type { ClusterService } from './cluster'
import type { ManuscriptService } from './manuscript'
import { ZoteroService } from './zotero'
import { paperToZoteroItem, papersToBibtex } from '../shared/zotero'
import { searchKnowledge } from './knowledge'
import { createDemoProject } from './seed'
import { SnapshotStore, type SnapshotEnvelope } from './snapshots'
import { LanService } from './lan'
import { VcsError, VcsService } from './vcs'
import { FullTextService } from './fulltext'
import { extractPdf, guessPdfMetadata } from './pdf'
import { PROJECT_FILE_EXTENSION, readProjectFile, slugifyProjectTitle, writeProjectFile } from './projectFiles'
import { verifyAnalysis } from './statsVerify'

let lanService: LanService | null = null

export function shutdownLan(): void {
  if (lanService) {
    void lanService.stop()
    lanService = null
  }
}

export function currentLan(): LanService | null {
  return lanService
}

export interface IpcContext {
  db: SciArkDB
  projects: ProjectStore
  settings: SettingsStore
  ai: AIService
  literature: LiteratureService
  evolution: EvolutionService
  campus: CampusBrowser
  campusSearch?: CampusSearchService | null
  campusRegistry?: CampusRegistryService | null
  campusPageProbe?: CampusPageProbeService | null
  longform?: LongformService | null
  latexPreview?: LatexPreviewService | null
  usage: UsageLedger
  annotations: AnnotationsService
  jobs: JobService
  agent: PiKernel
  rag: RagService
  zotero: ZoteroService
  runs: RunService
  capabilities: CapabilityRegistry
  cluster: ClusterService
  manuscript: ManuscriptService
  getMainWindow: () => Electron.BrowserWindow | null
  preloadPath: string
  dataDir: string
  appVersion: string
}

export interface IpcTransport {
  handle(channel: string, handler: (event: unknown, ...args: any[]) => unknown): void
  removeHandler(channel: string): void
}

function electronTransport(): IpcTransport {
  const api = electronApi()
  const ipcMain = api?.ipcMain
  if (!ipcMain) throw new Error('Electron IPC 不可用。')
  return {
    handle(channel, handler) {
      ipcMain.handle(channel, (event, ...args) => handler(event, ...args))
    },
    removeHandler(channel) {
      ipcMain.removeHandler(channel)
    }
  }
}

let activeTransport: IpcTransport | null = null

const MAX_IMPORT_BYTES = 80 * 1024 * 1024
const MAX_ROWS = 200_000
const MAX_TEXT = 8 * 1024 * 1024

function asString(value: unknown, max = 1000): string {
  return typeof value === 'string' ? value.slice(0, max) : ''
}

function asProject(projectId: unknown): string {
  const id = asString(projectId, 80)
  if (!id) throw new Error('缺少项目标识。')
  return id
}

function assertExists<T>(value: T | null | undefined, message: string): T {
  if (value === null || value === undefined) throw new Error(message)
  return value
}

function sanitizeFilters(value: unknown): FileFilter[] {
  if (!Array.isArray(value)) return []
  return value
    .slice(0, 8)
    .map((f) => ({
      name: asString((f as FileFilter)?.name, 80) || '文件',
      extensions: Array.isArray((f as FileFilter)?.extensions)
        ? (f as FileFilter).extensions.map((ext) => asString(ext, 20).replace(/^\./, '')).filter(Boolean).slice(0, 12)
        : []
    }))
    .filter((f) => f.extensions.length)
}

function sanitizePaperRecords(results: unknown): RawSearchResult[] {
  if (!Array.isArray(results)) return []
  return results.slice(0, 300).map((item) => {
    const rec = item as Partial<RawSearchResult>
    return {
      title: asString(rec.title, 500),
      authors: Array.isArray(rec.authors) ? rec.authors.map((a) => asString(a, 200)).filter(Boolean).slice(0, 40) : [],
      year: typeof rec.year === 'number' && rec.year > 1000 && rec.year < 2200 ? rec.year : null,
      venue: asString(rec.venue, 300),
      doi: rec.doi ? asString(rec.doi, 300) : null,
      abstract: asString(rec.abstract, 30_000),
      url: rec.url ? asString(rec.url, 2000) : null,
      pdfUrl: rec.pdfUrl ? asString(rec.pdfUrl, 2000) : null,
      source: (rec.source ?? 'manual') as RawSearchResult['source'],
      citationCount: typeof rec.citationCount === 'number' ? rec.citationCount : null,
      openAccess: Boolean(rec.openAccess),
      type: asString(rec.type, 80),
      tags: Array.isArray(rec.tags) ? rec.tags.map((tag) => asString(tag, 40)).filter(Boolean).slice(0, 20) : [],
      metadata: typeof rec.metadata === 'object' && rec.metadata !== null ? (rec.metadata as Record<string, unknown>) : {},
      rank: typeof rec.rank === 'number' ? rec.rank : 0
    }
  }).filter((rec) => rec.title)
}

function sanitizeImportRecords(records: unknown): ImportRecord[] {
  if (!Array.isArray(records)) return []
  return resultsToImportRecords(records)
}

function resultsToImportRecords(records: unknown): ImportRecord[] {
  return sanitizePaperRecords(records).map((r) => ({
    title: r.title,
    authors: r.authors,
    year: r.year,
    venue: r.venue,
    doi: r.doi,
    abstract: r.abstract,
    url: r.url,
    pdfUrl: r.pdfUrl,
    source: r.source,
    openAccess: r.openAccess,
    citationCount: r.citationCount,
    tags: r.tags ?? [],
    metadata: { ...(r.metadata ?? {}), citationCount: r.citationCount }
  }))
}

function handle(channel: string, fn: (...args: unknown[]) => unknown): void {
  const transport = activeTransport
  if (!transport) throw new Error('IPC 传输层尚未初始化。')
  transport.removeHandler(channel)
  transport.handle(channel, async (_event, ...args: unknown[]) => {
    try {
      return await fn(...args)
    } catch (error) {
      const message = (error as Error).message || '操作失败'
      throw new Error(message)
    }
  })
}

export function registerIpc(ctx: IpcContext, transport: IpcTransport = electronTransport()): void {
  const { db, projects, settings, ai, literature, evolution, campus, campusSearch, campusRegistry, campusPageProbe, longform, latexPreview, usage, annotations, jobs, agent, rag, zotero, runs, capabilities, cluster, manuscript, getMainWindow } =
    ctx
  const electron = electronApi()
  const dialog = electron?.dialog ?? ({
    showSaveDialog: async () => {
      throw new Error('网页控制台暂不支持系统保存对话框，请使用浏览器下载。')
    },
    showOpenDialog: async () => {
      throw new Error('网页控制台暂不支持系统文件对话框，请使用浏览器上传。')
    }
  } as unknown as Electron.Dialog)
  const shell = electron?.shell ?? {
    openExternal: async () => {
      throw new Error('网页控制台请在浏览器中打开链接。')
    },
    openPath: async () => '网页控制台不支持打开本地文件夹。',
    showItemInFolder: () => undefined
  }
  const clipboard = electron?.clipboard ?? {
    writeText: async () => undefined,
    readText: async () => ''
  }
  const BrowserWindow = electron?.BrowserWindow ?? {
    getFocusedWindow: () => ctx.getMainWindow()
  }
  activeTransport = transport
  const snapshots = new SnapshotStore(ctx.dataDir)
  const vcs = new VcsService({
    repoRoot: (projectId) => {
      const project = db.getProject(projectId)
      if (!project?.filePath) throw new VcsError('not_found', '课题还没有本地文件夹，无法使用版本库。')
      return dirname(project.filePath)
    },
    exportState: async (projectId) => db.snapshotData(projectId),
    restoreState: async (projectId, state) => {
      const data = state as ProjectSnapshotData
      if (!data || data.schema !== 1 || data.project?.id !== projectId) {
        throw new VcsError('restore_failed', '该提交的课题快照与当前课题不一致。')
      }
      for (const draft of data.drafts ?? []) db.saveDraft(projectId, draft)
    }
  })
  const fulltext = new FullTextService(db, {
    folderOf: (projectId) => {
      const project = db.getProject(projectId)
      return project?.filePath ? dirname(project.filePath) : null
    }
  })
  if (!lanService) lanService = new LanService({ db, snapshots, dataDir: ctx.dataDir })

  handle(IPC.appBootstrap, (): AppBootstrap => {
    const all = settings.getAll()
    const projectList = projects.list()
    return {
      settings: all,
      projects: projectList,
      appVersion: ctx.appVersion,
      electronVersion: process.versions.electron,
      platform: process.platform,
      dataPath: ctx.dataDir,
      firstRun: !all.onboarded,
      demoSeedAvailable: !projectList.some((p) => p.title.includes('演示课题'))
    }
  })

  handle(IPC.appOpenExternal, async (url) => {
    const target = asString(url, 4000)
    if (!/^https?:\/\//i.test(target) && !/^mailto:/i.test(target)) throw new Error('仅允许打开 http/https 链接。')
    await shell.openExternal(target)
  })

  handle(IPC.appOpenDataFolder, async () => {
    await shell.openPath(ctx.dataDir)
  })

  handle(IPC.appSaveAs, async (request) => {
    const req = request as SaveAsRequest
    if (!req || !req.data) throw new Error('没有可保存的数据。')
    const data = Buffer.from(req.data)
    if (data.byteLength > 200 * 1024 * 1024) throw new Error('导出文件超过 200 MB 限制。')
    const safeName = asString(req.suggestedName, 120).replace(/[<>:"/\\|?*\u0000-\u001f]/g, '_') || 'sciark-export.bin'
    const win = getMainWindow()
    const options = {
      defaultPath: safeName,
      filters: sanitizeFilters(req.filters)
    }
    const result = win ? await dialog.showSaveDialog(win, options) : await dialog.showSaveDialog(options)
    if (result.canceled || !result.filePath) return { canceled: true }
    writeFileSync(result.filePath, data)
    return { canceled: false, path: result.filePath }
  })

  handle(IPC.appOpenFile, async (filters) => {
    const win = getMainWindow()
    const options: Electron.OpenDialogOptions = {
      properties: ['openFile'],
      filters: sanitizeFilters(filters)
    }
    const result = win ? await dialog.showOpenDialog(win, options) : await dialog.showOpenDialog(options)
    if (result.canceled || !result.filePaths[0]) return null
    const filePath = result.filePaths[0]
    const stat = readFileSync(filePath)
    if (stat.byteLength > MAX_IMPORT_BYTES) throw new Error('文件超过 80 MB 限制。')
    return {
      name: basename(filePath),
      path: filePath,
      size: stat.byteLength,
      data: new Uint8Array(stat),
      extension: extname(filePath).replace(/^\./, '').toLowerCase()
    }
  })

  handle(IPC.appClipboardWrite, async (text) => {
    await clipboard.writeText(asString(text, 2_000_000) || '')
  })

  handle(IPC.appClipboardRead, async () => (await clipboard.readText()).slice(0, 2_000_000))

  handle(IPC.appChooseDirectory, async () => {
    const win = BrowserWindow.getFocusedWindow()
    const options: Electron.OpenDialogOptions = {
      title: '选择课题文件夹的创建位置',
      buttonLabel: '在这里创建',
      properties: ['openDirectory', 'createDirectory']
    }
    const result = win ? await dialog.showOpenDialog(win, options) : await dialog.showOpenDialog(options)
    if (result.canceled || !result.filePaths[0]) return null
    return result.filePaths[0]
  })

  handle(IPC.appLocation, () => approximateLocation())

  handle(IPC.appVersion, () => ({
    app: ctx.appVersion,
    electron: process.versions.electron,
    node: process.versions.node,
    chrome: process.versions.chrome
  }))

  handle(IPC.appCloseWindow, () => {
    ctx.getMainWindow()?.close()
  })

  transport.removeHandler(IPC.appSetZoom)
  transport.handle(IPC.appSetZoom, (event, factor) => {
    const numeric = Number(factor)
    if (!Number.isFinite(numeric)) return
    const sender = event as { sender?: { setZoomFactor?: (value: number) => void } }
    sender.sender?.setZoomFactor?.(Math.max(0.9, Math.min(1.2, numeric)))
  })

  handle(IPC.settingsGet, () => settings.getAll())

  handle(IPC.settingsSave, (patch) => {
    if (!patch || typeof patch !== 'object') throw new Error('设置内容无效。')
    const p = patch as SettingsPatch
    if (p.profile?.name !== undefined) p.profile.name = asString(p.profile.name, 100)
    if (p.profile?.institution !== undefined) p.profile.institution = asString(p.profile.institution, 200)
    if (p.profile?.role !== undefined) p.profile.role = asString(p.profile.role, 100)
    if (p.profile?.field !== undefined) p.profile.field = asString(p.profile.field, 200)
    if (p.ai?.baseUrl !== undefined) p.ai.baseUrl = asString(p.ai.baseUrl, 300).trim()
    if (p.ai?.model !== undefined) p.ai.model = asString(p.ai.model, 120).trim()
    if (p.ai?.apiKey !== undefined) p.ai.apiKey = asString(p.ai.apiKey, 500).trim()
    if (p.literature?.contactEmail !== undefined) p.literature.contactEmail = asString(p.literature.contactEmail, 200).trim()
    if (p.campus?.vpnUrl !== undefined) {
      const url = asString(p.campus.vpnUrl, 2000).trim()
      if (url && !/^https?:\/\//i.test(url)) throw new Error('校园 VPN 地址必须以 http:// 或 https:// 开头。')
      p.campus.vpnUrl = url
    }
    return settings.update(p)
  })

  handle(IPC.settingsTestAI, () => ai.test())

  handle(IPC.settingsRevealAIKey, () => {
    const key = settings.getApiKey()
    if (!key) throw new Error('本机还没有保存 API Key。')
    return { key, hint: key.slice(-4) }
  })

  handle(IPC.settingsListModels, () => ai.listModels())

  handle(IPC.settingsCompleteOnboarding, (profile) => {
    const p = profile as UserProfile
    return settings.completeOnboarding({
      name: asString(p?.name, 100),
      role: asString(p?.role, 100) || '研究者',
      field: asString(p?.field, 200),
      institution: asString(p?.institution, 200)
    })
  })

  handle(IPC.settingsResetOnboarding, () => settings.resetOnboarding())

  handle(IPC.projectsList, (includeArchived) =>
    projects.list().filter((project) => (includeArchived ? true : !project.archived))
  )

  handle(IPC.projectsGet, (id) => projects.get(asProject(id)))

  handle(IPC.projectsCreate, (input) => {
    const data = input as {
      title?: string
      field?: string
      question?: string
      summary?: string
      researchType?: string
      skippedStages?: unknown
      parentDir?: string
    }
    const title = asString(data?.title, 120).trim()
    if (!title) throw new Error('请填写课题名称。')
    return projects.create({
      title,
      field: asString(data?.field, 200),
      question: asString(data?.question, 5000),
      summary: asString(data?.summary, 5000),
      researchType: normalizeResearchType(data?.researchType),
      skippedStages:
        data?.skippedStages !== undefined ? normalizeSkippedStages(data.skippedStages) : undefined,
      parentDir: asString(data?.parentDir, 500).trim() || undefined
    })
  })

  handle(IPC.projectsOpen, (id) => {
    const project = projects.openById(asProject(id))
    if (project) ctx.getMainWindow()?.webContents.send(IPC.projectsOpened, project)
    return project
  })

  handle(IPC.projectsOpenFile, async () => {
    const win = BrowserWindow.getFocusedWindow()
    const options: Electron.OpenDialogOptions = {
      title: '打开 SciArk 课题文件',
      properties: ['openFile'],
      filters: [{ name: 'SciArk 课题', extensions: [PROJECT_FILE_EXTENSION.replace('.', '')] }]
    }
    const result = win ? await dialog.showOpenDialog(win, options) : await dialog.showOpenDialog(options)
    const filePath = result.filePaths[0]
    if (result.canceled || !filePath) return null
    return projects.openFile(filePath)
  })

  handle(IPC.projectsSaveAsFile, async (id) => {
    const projectId = asProject(id)
    const project = projects.get(projectId)
    if (!project) throw new Error('课题不存在。')
    const source = projects.exportDescriptor(projectId)
    if (!source) throw new Error('这个课题还没有关联课题文件。')
    const win = BrowserWindow.getFocusedWindow()
    const options: Electron.SaveDialogOptions = {
      title: '复制课题文件到…',
      defaultPath: join(resolveDocumentsDir(), `${slugifyProjectTitle(project.title)}${PROJECT_FILE_EXTENSION}`),
      filters: [{ name: 'SciArk 课题', extensions: [PROJECT_FILE_EXTENSION.replace('.', '')] }]
    }
    const result = win ? await dialog.showSaveDialog(win, options) : await dialog.showSaveDialog(options)
    if (result.canceled || !result.filePath) return null
    const target = result.filePath.toLowerCase().endsWith(PROJECT_FILE_EXTENSION)
      ? result.filePath
      : `${result.filePath}${PROJECT_FILE_EXTENSION}`
    writeProjectFile(target, readProjectFile(source))
    return project
  })

  handle(IPC.projectsRevealFile, (id) => {
    projects.reveal(asProject(id))
  })

  handle(IPC.projectsUpdate, (id, patch) => {
    const projectId = asProject(id)
    const data = patch as Record<string, unknown>
    const partial: Partial<Project> = {}
    if (data.title !== undefined) {
      const title = asString(data.title, 120).trim()
      if (!title) throw new Error('课题名称不能为空。')
      partial.title = title
    }
    if (data.field !== undefined) partial.field = asString(data.field, 200)
    if (data.question !== undefined) partial.question = asString(data.question, 5000)
    if (data.summary !== undefined) partial.summary = asString(data.summary, 5000)
    if (data.stage !== undefined) {
      const stage = asString(data.stage, 20)
      if (!['question', 'literature', 'design', 'data', 'writing', 'done'].includes(stage)) throw new Error('未知项目阶段。')
      partial.stage = stage as Project['stage']
    }
    if (data.archived !== undefined) partial.archived = Boolean(data.archived)
    if (data.researchType !== undefined) {
      const type = asString(data.researchType, 30)
      if (!['review', 'empirical', 'theoretical', 'secondary', 'case'].includes(type)) throw new Error('未知研究类型。')
      partial.researchType = type as Project['researchType']
    }
    if (data.skippedStages !== undefined) partial.skippedStages = normalizeSkippedStages(data.skippedStages)
    return projects.update(projectId, partial)
  })

  handle(IPC.projectsRemove, async (id) => {
    await projects.remove(asProject(id))
  })

  handle(IPC.projectsDashboard, (id) => {
    const projectId = asProject(id)
    if (!projects.isActive(projectId)) {
      const target = projects.get(projectId)
      if (target?.filePath) projects.openFile(target.filePath)
    }
    return db.dashboard(projectId)
  })

  handle(IPC.projectsCreateDemo, () => {
    const project = projects.createDemo((projectDb, preset) => {
      createDemoProject(projectDb, preset)
    })
    return { project, summary: db.dashboard(project.id) }
  })

  handle(IPC.papersSearch, async (projectId, request) => {
    const pid = asProject(projectId)
    const req = request as SearchRequest
    if (!req || typeof req.query !== 'string') throw new Error('检索式为空。')
    const query = req.query.trim().slice(0, 600)
    if (query.length < 2) throw new Error('检索式至少需要 2 个字符。')
    // Every catalogued source is a first-class source, including the 30 school
    // subscriptions and the three campus session channels.
    const allowedSources = new Set(Object.keys(SOURCE_BY_ID))
    const sanitized: SearchRequest = {
      query,
      sources: Array.isArray(req.sources) ? req.sources.filter((s) => allowedSources.has(s)) : [],
      yearFrom: typeof req.yearFrom === 'number' ? Math.max(1800, Math.min(2100, req.yearFrom)) : null,
      yearTo: typeof req.yearTo === 'number' ? Math.max(1800, Math.min(2100, req.yearTo)) : null,
      openAccessOnly: Boolean(req.openAccessOnly),
      limit: typeof req.limit === 'number' ? Math.max(5, Math.min(50, req.limit)) : undefined,
      language: req.language === 'zh' || req.language === 'en' ? req.language : 'any'
    }
    if (sanitized.yearFrom && sanitized.yearTo && sanitized.yearFrom > sanitized.yearTo) {
      throw new Error('年份起点不能晚于终点。')
    }
    const response = await literature.search(sanitized)
    const existing = db.listPapers(pid)
    const doiSet = new Set(existing.map((p) => (p.doi ?? '').toLowerCase()).filter(Boolean))
    const titleSet = new Set(existing.map((p) => p.title.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '')))
    const results = response.results.map((r) => ({
      ...r,
      alreadyAdded:
        Boolean(r.doi && doiSet.has(r.doi.toLowerCase())) ||
        titleSet.has(r.title.toLowerCase().replace(/[^\p{L}\p{N}]/gu, ''))
    }))
    db.addSearchHistory(pid, query, sanitized.sources ?? [], results.length)
    return { ...response, results }
  })

  handle(IPC.papersList, (projectId) => db.listPapers(asProject(projectId)))

  handle(IPC.papersAdd, (projectId, results) => {
    const pid = asProject(projectId)
    return db.addPaperRecords(pid, sanitizePaperRecords(results))
  })

  handle(IPC.papersAddRecords, (projectId, records) => {
    const pid = asProject(projectId)
    return db.addPaperRecords(pid, sanitizeImportRecords(records))
  })

  handle(IPC.papersUpdate, (projectId, paperId, patch) => {
    const pid = asProject(projectId)
    const data = patch as Record<string, unknown>
    const partial: Partial<Paper> = {}
    if (data.tags !== undefined) {
      partial.tags = Array.isArray(data.tags) ? data.tags.map((t) => asString(t, 40)).filter(Boolean).slice(0, 20) : []
    }
    if (data.notes !== undefined) partial.notes = asString(data.notes, 100_000)
    if (data.readingStatus !== undefined) {
      const status = asString(data.readingStatus, 20)
      if (!['unread', 'reading', 'read', 'archived'].includes(status)) throw new Error('未知阅读状态。')
      partial.readingStatus = status as Paper['readingStatus']
    }
    if (data.starred !== undefined) partial.starred = Boolean(data.starred)
    if (data.abstract !== undefined) partial.abstract = asString(data.abstract, 100_000)
    if (data.fullText !== undefined) partial.fullText = asString(data.fullText, 2_000_000)
    return db.updatePaper(pid, asString(paperId, 80), partial)
  })

  handle(IPC.papersRemove, (projectId, paperId) => {
    db.deletePaper(asProject(projectId), asString(paperId, 80))
  })

  handle(IPC.papersImportFile, async (projectId) => {
    const pid = asProject(projectId)
    const win = getMainWindow()
    const options: Electron.OpenDialogOptions = {
      properties: ['openFile'],
      filters: [
        { name: '题录文件', extensions: ['ris', 'bib', 'bibtex', 'enw', 'nbib', 'txt'] },
        { name: '全部文件', extensions: ['*'] }
      ]
    }
    const result = win ? await dialog.showOpenDialog(win, options) : await dialog.showOpenDialog(options)
    if (result.canceled || !result.filePaths[0]) return null
    const filePath = result.filePaths[0]
    const raw = readFileSync(filePath)
    if (raw.byteLength > 25 * 1024 * 1024) throw new Error('题录文件超过 25 MB 限制。')
    const parsed = parseImportText(decodeTextBytes(raw))
    if (parsed.format === 'unknown') throw new Error(parsed.warnings[0] || '无法识别题录格式。')
    const records = [...parsed.records]
    let skipped = 0
    for (const doi of parsed.dois) {
      try {
        const found = await literature.lookupDoi(doi)
        if (found) records.push(found)
        else skipped++
      } catch {
        skipped++
      }
    }
    if (!records.length) throw new Error('没有解析到可导入的题录。')
    const added = db.addPaperRecords(pid, records)
    return {
      added: added.added.length,
      duplicates: added.duplicates,
      skipped,
      fileName: basename(filePath)
    }
  })

  handle(IPC.papersImportPdf, async (projectId, directPath) => {
    const pid = asProject(projectId)
    const win = getMainWindow()
    const options: Electron.OpenDialogOptions = {
      title: '导入 PDF 全文',
      properties: ['openFile', 'multiSelections'],
      filters: [{ name: 'PDF 论文', extensions: ['pdf'] }]
    }
    let filePath = asString(directPath, 4000)
    if (!filePath) {
      const result = win ? await dialog.showOpenDialog(win, options) : await dialog.showOpenDialog(options)
      if (result.canceled || !result.filePaths.length) return null
      filePath = result.filePaths[0]
    }
    if (!/\.pdf$/i.test(filePath)) throw new Error('请选择 PDF 文件。')
    if (!existsSync(filePath)) throw new Error('PDF 文件不存在。')
    const bytes = readFileSync(filePath)
    const extraction = await extractPdf(new Uint8Array(bytes))
    if (!extraction.text.trim()) throw new Error('这个 PDF 没有可提取的文本层（可能是扫描件，需要 OCR）。')
    const inferred = guessPdfMetadata(extraction, basename(filePath))
    const paper = db.createPdfPaper(pid, {
      title: inferred.title,
      authors: inferred.authors,
      fullText: extraction.text,
      fileName: basename(filePath),
      pages: extraction.pages,
      chars: extraction.chars
    })
    const folder = projects.folderOf(pid)
    if (folder && paper?.id) {
      const attachmentDir = join(folder, 'attachments')
      mkdirSync(attachmentDir, { recursive: true })
      const relativePath = join('attachments', `${paper.id}.pdf`).replace(/\\/g, '/')
      copyFileSync(filePath, join(folder, relativePath))
      const metadata = { ...(paper.metadata ?? {}), pdfFile: relativePath }
      db.updatePaper(pid, paper.id, { metadata })
    }
    return paper
  })

  handle(IPC.papersBindPdf, async (projectId, paperId, directPath) => {
    const pid = asProject(projectId)
    const id = asString(paperId, 120)
    const paper = db.getPaper(pid, id)
    if (!paper) throw new Error('文献不存在。')
    const win = getMainWindow()
    const options: Electron.OpenDialogOptions = {
      title: `为「${paper.title.slice(0, 40)}」绑定 PDF 全文`,
      properties: ['openFile'],
      filters: [{ name: 'PDF 论文', extensions: ['pdf'] }]
    }
    let filePath = asString(directPath, 4000)
    if (!filePath) {
      const result = win ? await dialog.showOpenDialog(win, options) : await dialog.showOpenDialog(options)
      if (result.canceled || !result.filePaths.length) throw new Error('已取消绑定 PDF。')
      filePath = result.filePaths[0]
    }
    if (!/\.pdf$/i.test(filePath)) throw new Error('请选择 PDF 文件。')
    if (!existsSync(filePath)) throw new Error('PDF 文件不存在。')
    const folder = projects.folderOf(pid)
    if (!folder) throw new Error('课题文件夹不存在，无法保存 PDF。')
    const attachmentDir = join(folder, 'attachments')
    mkdirSync(attachmentDir, { recursive: true })
    const relativePath = join('attachments', `${paper.id}.pdf`).replace(/\\/g, '/')
    copyFileSync(filePath, join(folder, relativePath))
    let extraction: Awaited<ReturnType<typeof extractPdf>> | null = null
    try {
      extraction = await extractPdf(new Uint8Array(readFileSync(filePath)))
    } catch {
      extraction = null
    }
    const metadata = {
      ...(paper.metadata ?? {}),
      pdfFile: relativePath,
      ...(extraction ? { pdfPages: extraction.pages, pdfChars: extraction.chars } : {})
    }
    return db.updatePaper(pid, paper.id, {
      fullText: extraction?.text?.trim() ? extraction.text : paper.fullText,
      metadata
    })
  })

  handle(IPC.papersResolveDoi, async (doi) => {
    const value = asString(doi, 300).trim()
    if (!/^10\.\d{4,9}\//i.test(value)) throw new Error('请输入有效 DOI，例如 10.1000/xyz123。')
    return literature.lookupDoi(value)
  })

  handle(IPC.papersHistory, (projectId) => db.listSearchHistory(asProject(projectId)))

  handle(IPC.papersMarkAllRead, (projectId) => {
    db.markAllPapersRead(asProject(projectId))
  })

  handle(IPC.datasetsList, (projectId) => db.listDatasets(asProject(projectId)))

  handle(IPC.datasetsGet, (projectId, id) => db.getDataset(asProject(projectId), asString(id, 80)))

  handle(IPC.datasetsSave, (projectId, input, id) => {
    const pid = asProject(projectId)
    const data = input as DatasetInput
    if (!data || !Array.isArray(data.rows) || !Array.isArray(data.columns)) throw new Error('数据集格式无效。')
    if (data.rows.length > MAX_ROWS) throw new Error(`数据行数超过 ${MAX_ROWS.toLocaleString()} 行上限，请先抽样。`)
    if (JSON.stringify(data).length > 120 * 1024 * 1024) throw new Error('数据集超过 120 MB 存储上限。')
    return db.saveDataset(
      pid,
      {
        name: asString(data.name, 200) || '未命名数据集',
        fileName: asString(data.fileName, 300),
        columns: data.columns,
        rows: data.rows
      },
      id ? asString(id, 80) : undefined
    )
  })

  handle(IPC.datasetsRemove, (projectId, id) => {
    db.deleteDataset(asProject(projectId), asString(id, 80))
  })

  handle(IPC.analysesList, (projectId) => db.listAnalyses(asProject(projectId)))

  handle(IPC.analysesSave, (projectId, input) => {
    const pid = asProject(projectId)
    const data = input as Record<string, unknown>
    const datasetId = asString(data?.datasetId, 80)
    if (!db.getDataset(pid, datasetId)) throw new Error('分析关联的数据集不存在。')
    return db.saveAnalysis(pid, {
      projectId: pid,
      datasetId,
      title: asString(data.title, 300) || '分析结果',
      kind: asString(data.kind, 40) as AnalysisRecord['kind'],
      config: typeof data.config === 'object' && data.config !== null ? (data.config as Record<string, unknown>) : {},
      results: typeof data.results === 'object' && data.results !== null ? (data.results as AnalysisRecord['results']) : {}
    })
  })

  handle(IPC.analysesRemove, (projectId, id) => {
    db.deleteAnalysis(asProject(projectId), asString(id, 80))
  })

  handle(IPC.chartsList, (projectId) => db.listCharts(asProject(projectId)))

  handle(IPC.chartsSave, (input, id) => {
    const data = input as ChartInput
    const pid = asProject(data?.projectId)
    if (!db.getDataset(pid, data.datasetId)) throw new Error('图表关联的数据集不存在。')
    return db.saveChart(
      pid,
      {
        datasetId: data.datasetId,
        title: asString(data.title, 300) || '未命名图表',
        chartType: data.chartType,
        spec: data.spec,
        caption: asString(data.caption, 5000)
      },
      id ? asString(id, 80) : undefined
    )
  })

  handle(IPC.chartsRemove, (projectId, id) => {
    db.deleteChart(asProject(projectId), asString(id, 80))
  })

  handle(IPC.experimentsList, (projectId) => db.listExperiments(asProject(projectId)))

  handle(IPC.experimentsSave, (projectId, plan) => {
    const pid = asProject(projectId)
    const p = plan as ExperimentPlan
    if (!p || !p.id) throw new Error('方案数据无效。')
    if (!p.title?.trim()) throw new Error('方案标题不能为空。')
    return db.saveExperiment(pid, { ...p, title: asString(p.title, 300), projectId: pid })
  })

  handle(IPC.experimentsRemove, (projectId, id) => {
    db.deleteExperiment(asProject(projectId), asString(id, 80))
  })

  handle(IPC.draftsList, (projectId) => db.listDrafts(asProject(projectId)))
  handle(IPC.draftsGet, (projectId, id) => db.getDraft(asProject(projectId), asString(id, 80)))

  handle(IPC.draftsSave, (projectId, draft) => {
    const pid = asProject(projectId)
    const d = draft as import('../shared/types').Draft
    if (!d || !d.id || !Array.isArray(d.sections)) throw new Error('文稿数据无效。')
    if (d.sections.some((s) => (s.content?.length ?? 0) > 1_500_000)) throw new Error('单个章节超过 1.5 MB 限制。')
    return db.saveDraft(pid, { ...d, projectId: pid, title: asString(d.title, 300) || '未命名文稿' })
  })

  handle(IPC.draftsVersions, (projectId, draftId) =>
    db.listDraftVersions(asProject(projectId), asString(draftId, 80))
  )
  handle(IPC.draftsSnapshot, (projectId, draftId, label) =>
    db.createDraftVersion(asProject(projectId), asString(draftId, 80), asString(label, 100) || '手动快照')
  )
  handle(IPC.draftsRestore, (projectId, draftId, versionId) =>
    db.restoreDraftVersion(asProject(projectId), asString(draftId, 80), asString(versionId, 80))
  )

  const requireLongform = (): LongformService => {
    if (!longform) throw new Error('长文架构服务尚未接入当前运行方式。')
    return longform
  }
  handle(IPC.longformStatus, (projectId, draftId) =>
    requireLongform().status(asProject(projectId), asString(draftId, 80))
  )
  handle(IPC.longformPlan, (projectId, draftId, input) => {
    const raw = input && typeof input === 'object' ? (input as Record<string, unknown>) : {}
    return requireLongform().plan(asProject(projectId), asString(draftId, 80), {
      kind:
        raw.kind === 'book' || raw.kind === 'report' || raw.kind === 'review' || raw.kind === 'thesis'
          ? raw.kind
          : 'thesis',
      targetChars: typeof raw.targetChars === 'number' ? raw.targetChars : undefined,
      centersHint: typeof raw.centersHint === 'string' ? raw.centersHint.slice(0, 4000) : undefined,
      audience: typeof raw.audience === 'string' ? raw.audience.slice(0, 500) : undefined,
      language: raw.language === 'en' ? 'en' : 'zh',
      extra: typeof raw.extra === 'string' ? raw.extra.slice(0, 4000) : undefined
    })
  })
  handle(IPC.longformDraftChapter, (projectId, draftId, chapterId, force) =>
    requireLongform().draftChapter(
      asProject(projectId),
      asString(draftId, 80),
      typeof chapterId === 'string' && chapterId.trim() ? chapterId.trim() : undefined,
      force === true
    )
  )
  handle(IPC.longformAudit, (projectId, draftId) =>
    requireLongform().audit(asProject(projectId), asString(draftId, 80))
  )

  handle(IPC.notesList, (projectId) => db.listNotes(asProject(projectId)))
  handle(IPC.notesSave, (projectId, note) => {
    const pid = asProject(projectId)
    const n = note as Note
    if (!n || !n.id) throw new Error('笔记数据无效。')
    return db.saveNote(pid, {
      ...n,
      projectId: pid,
      title: asString(n.title, 300) || '未命名笔记',
      content: asString(n.content, MAX_TEXT),
      tags: Array.isArray(n.tags) ? n.tags.map((t) => asString(t, 40)).filter(Boolean).slice(0, 20) : []
    })
  })
  handle(IPC.notesRemove, (projectId, id) => db.deleteNote(asProject(projectId), asString(id, 80)))

  handle(IPC.knowledgeSearch, (projectId, query, options) => {
    const opts = (options ?? {}) as { expandedTerms?: unknown; limit?: unknown }
    return searchKnowledge(db, asProject(projectId), asString(query, 2000), {
      expandedTerms: Array.isArray(opts.expandedTerms)
        ? opts.expandedTerms.map((term) => asString(term, 80)).filter(Boolean).slice(0, 30)
        : [],
      limit: Math.max(1, Math.min(20, Number(opts.limit) || 8))
    })
  })

  handle(IPC.statsVerify, async (input) => {
    const payload = (input ?? {}) as StatsVerifyInput
    if (!payload.spec || !Array.isArray(payload.rows) || !Array.isArray(payload.columns)) {
      throw new Error('复核参数不完整。')
    }
    return verifyAnalysis({
      columns: payload.columns,
      rows: payload.rows.slice(0, 50_000),
      spec: payload.spec as StatsSpec,
      expected: payload.expected
    })
  })

  handle(IPC.commitsList, (projectId) => snapshots.list(asProject(projectId)))
  handle(IPC.commitsCreate, (projectId, message) =>
    snapshots.commit(db, asProject(projectId), asString(message, 300), settings.getAll().profile.name || '研究者')
  )
  handle(IPC.commitsLatest, async (projectId) => {
    const envelope = await snapshots.latest(asProject(projectId))
    return envelope ? { commit: envelope.commit, snapshot: envelope.snapshot } : null
  })
  handle(IPC.commitsExport, async (projectId, commitId, directPath) => {
    const pid = asProject(projectId)
    const envelope = await snapshots.envelope(pid, asString(commitId, 80))
    if (!envelope) throw new Error('提交记录不存在。')
    const project = db.getProject(pid)
    const target = asString(directPath, 4000)
    if (target) {
      writeFileSync(target, JSON.stringify(envelope, null, 2), 'utf8')
      return { canceled: false, path: target }
    }
    const win = getMainWindow()
    const defaultName = `sciark-${(project?.title ?? 'project').replace(/[\\/:*?"<>|]/g, '_')}-${envelope.commit.hash.slice(0, 8)}.json`
    const result = win
      ? await dialog.showSaveDialog(win, { title: '导出项目快照', defaultPath: defaultName, filters: [{ name: 'SciArk 快照', extensions: ['json'] }] })
      : await dialog.showSaveDialog({ title: '导出项目快照', defaultPath: defaultName, filters: [{ name: 'SciArk 快照', extensions: ['json'] }] })
    if (result.canceled || !result.filePath) return { canceled: true }
    writeFileSync(result.filePath, JSON.stringify(envelope, null, 2), 'utf8')
    return { canceled: false, path: result.filePath }
  })
  handle(IPC.commitsImport, async (directPath) => {
    const win = getMainWindow()
    let path = asString(directPath, 4000)
    if (!path) {
      const options: Electron.OpenDialogOptions = {
        title: '导入 SciArk 快照',
        properties: ['openFile'],
        filters: [{ name: 'SciArk 快照', extensions: ['json'] }]
      }
      const result = win ? await dialog.showOpenDialog(win, options) : await dialog.showOpenDialog(options)
      if (result.canceled || !result.filePaths[0]) return null
      path = result.filePaths[0]
    }
    if (!existsSync(path)) throw new Error('快照文件不存在。')
    const stat = readFileSync(path)
    if (stat.byteLength > 200 * 1024 * 1024) throw new Error('快照超过 200 MB 限制。')
    let parsed: SnapshotEnvelope
    try {
      parsed = JSON.parse(stat.toString('utf8')) as SnapshotEnvelope
    } catch {
      throw new Error('快照文件不是有效 JSON。')
    }
    return snapshots.importEnvelope(db, parsed)
  })

  handle(IPC.vcsStatus, (projectId) => vcs.status(asProject(projectId)))
  handle(IPC.vcsInit, async (projectId) => {
    const pid = asProject(projectId)
    const result = await vcs.init(pid)
    db.recordVcsEvent(pid, 'init', result.commit.hash, result.commit.subject)
    return result
  })
  handle(IPC.vcsCommit, async (projectId, message) => {
    const pid = asProject(projectId)
    const text = asString(message, 300) || '版本快照'
    const result = await vcs.commit(pid, { message: text, author: settings.getAll().profile.name || '研究者' })
    if (result.created && result.commit) {
      db.recordVcsEvent(pid, 'commit', result.commit.hash, result.commit.subject)
    }
    return result
  })
  handle(IPC.vcsLog, (projectId, limit) => {
    const n = Number(limit)
    return vcs.log(asProject(projectId), Number.isFinite(n) && n > 0 ? n : undefined)
  })
  handle(IPC.vcsDiff, (projectId, hash) => vcs.diff(asProject(projectId), asString(hash, 80) || null))
  handle(IPC.vcsRestore, async (projectId, hash) => {
    const pid = asProject(projectId)
    const target = asString(hash, 80)
    if (!target) throw new VcsError('not_found', '没有指定要恢复的提交。')
    const result = await vcs.restore(pid, target, { confirm: true })
    db.recordVcsEvent(pid, 'restore', result.restoredFrom.hash, `恢复到 ${result.restoredFrom.shortHash}`)
    return result
  })
  handle(IPC.vcsEvents, (projectId, limit) => {
    const n = Number(limit)
    return db
      .listVcsEvents(asProject(projectId), Number.isFinite(n) && n > 0 ? n : 30)
      .map((event) => ({
        id: event.id,
        kind: event.kind,
        hash: event.hash,
        message: event.message,
        createdAt: event.createdAt
      }))
  })

  handle(IPC.fulltextMatrix, () => fulltext.matrix())
  handle(IPC.fulltextList, (projectId) => fulltext.list(asProject(projectId)))
  handle(IPC.fulltextGet, (projectId, paperId) =>
    fulltext.get(asProject(projectId), asString(paperId, 120))
  )
  handle(IPC.fulltextEnqueue, (projectId, paperId) =>
    fulltext.enqueue(asProject(projectId), asString(paperId, 120))
  )
  handle(IPC.fulltextRun, (projectId, paperId) =>
    fulltext.run(asProject(projectId), asString(paperId, 120))
  )
  handle(IPC.fulltextRetry, (projectId, paperId) =>
    fulltext.retry(asProject(projectId), asString(paperId, 120))
  )
  handle(IPC.fulltextCancel, (projectId, paperId) =>
    fulltext.cancel(asProject(projectId), asString(paperId, 120))
  )

  handle(IPC.lanStart, (projectId, email) =>
    lanService!.start(asProject(projectId), email ? asString(email, 120) : '')
  )
  handle(IPC.lanTransferOwner, (projectId, email) =>
    lanService!.transferOwner(asProject(projectId), asString(email, 120))
  )
  handle(IPC.lanStop, () => lanService!.stop())
  handle(IPC.lanStatus, () => lanService!.status())
  handle(IPC.lanDiscover, (projectId) =>
    lanService!.startDiscovery(projectId ? asProject(projectId) : undefined)
  )
  handle(IPC.lanPeers, () => lanService!.discovered())
  handle(IPC.lanStopDiscovery, () => lanService!.stopDiscovery())
  handle(IPC.lanGroupCreate, (projectId, name) => lanService!.createGroup(asProject(projectId), asString(name, 40)))
  handle(IPC.lanDeviceAssign, (projectId, deviceId, groupId) =>
    lanService!.assignDevice(asProject(projectId), asString(deviceId, 80), groupId ? asString(groupId, 80) : null)
  )
  handle(IPC.lanDeviceRemove, (projectId, deviceId) =>
    lanService!.removeDevice(asProject(projectId), asString(deviceId, 80))
  )
  handle(IPC.lanMessages, (projectId, since) => lanService!.messages(asProject(projectId), since ? asString(since, 40) : undefined))
  handle(IPC.lanSend, (projectId, body) => lanService!.addLocalMessage(asProject(projectId), asString(body, 4000)))
  handle(IPC.lanJoinRemote, (host, port, password, label, email) =>
    lanService!.joinRemote(
      asString(host, 200),
      Math.max(1, Math.min(65535, Number(port) || 0)),
      asString(password, 20),
      asString(label, 60),
      email ? asString(email, 120) : ''
    )
  )
  handle(IPC.lanLeaveRemote, () => lanService!.clearPeer())
  handle(IPC.lanRemoteMessages, (host, port, since) =>
    lanService!.remoteMessages(asString(host, 200), Number(port) || 0, since ? asString(since, 40) : undefined)
  )
  handle(IPC.lanRemoteSend, (host, port, body) =>
    lanService!.sendRemote(asString(host, 200), Number(port) || 0, asString(body, 4000))
  )
  handle(IPC.lanRemoteSync, async (host, port) => {
    const envelope = (await lanService!.remoteSnapshot(asString(host, 200), Number(port) || 0)) as SnapshotEnvelope
    return snapshots.importEnvelope(db, envelope)
  })

  handle(IPC.activitiesList, (projectId, limit) =>
    db.listActivities(asProject(projectId), Math.max(1, Math.min(100, Number(limit) || 20)))
  )

  handle(IPC.workflowsList, (projectId) => db.listWorkflows(asProject(projectId)))
  handle(IPC.workflowsGet, (projectId, id) => db.getWorkflow(asProject(projectId), asString(id, 80)))
  handle(IPC.workflowsSave, (projectId, run) => {
    const pid = asProject(projectId)
    const r = run as WorkflowRun
    if (!r || !r.id) throw new Error('工作流数据无效。')
    return db.saveWorkflow(pid, { ...r, projectId: pid, title: asString(r.title, 200) || '工作流' })
  })
  handle(IPC.workflowsRemove, (projectId, id) => db.deleteWorkflow(asProject(projectId), asString(id, 80)))

  handle(IPC.templatesList, (projectId) => db.listTemplates(asProject(projectId)))
  handle(IPC.templatesSave, (projectId, raw) => {
    const pid = asProject(projectId)
    const input = raw as Partial<PaperTemplate>
    const format = ['docx', 'tex', 'typ', 'md'].includes(String(input.format))
      ? (input.format as PaperTemplate['format'])
      : 'md'
    const sections = Array.isArray(input.sections)
      ? input.sections.slice(0, 48).map((section, index) => ({
          key: asString(section?.key, 80) || `section-${index + 1}`,
          title: asString(section?.title, 120) || `章节 ${index + 1}`,
          level: typeof section?.level === 'number' ? Math.max(1, Math.min(6, section.level)) : 1,
          content: asString(section?.content, 120_000)
        }))
      : []
    if (!sections.length) throw new Error('模板没有可保存的章节。')
    return db.saveTemplate(pid, {
      id: asString(input.id, 80) || randomUUID(),
      projectId: pid,
      name: asString(input.name, 120) || '导入模板',
      fileName: asString(input.fileName, 240) || 'template',
      format,
      title: asString(input.title, 300) || '未命名模板',
      sections,
      createdAt: asString(input.createdAt, 40),
      updatedAt: asString(input.updatedAt, 40)
    })
  })
  handle(IPC.templatesRemove, (projectId, id) => db.deleteTemplate(asProject(projectId), asString(id, 80)))

  handle(IPC.evolutionSnapshot, () => evolution.snapshot())
  handle(IPC.evolutionLearn, (rawInput) => {
    const input = (rawInput ?? {}) as Record<string, unknown>
    const agentId = asString(input.agentId, 40)
    if (!(agentId in AGENT_BY_ID)) throw new Error('未知的智能体角色。')
    return evolution.learn({
      agentId: agentId as keyof typeof AGENT_BY_ID,
      lesson: asString(input.lesson, 220),
      context: asString(input.context, 300),
      signal: input.signal === 'discarded' ? 'discarded' : 'accepted',
      beforeHits: typeof input.beforeHits === 'number' ? input.beforeHits : null,
      afterHits: typeof input.afterHits === 'number' ? input.afterHits : null
    })
  })
  handle(IPC.evolutionContext, (agentId) => evolution.contextFor(asString(agentId, 40)))
  handle(IPC.evolutionClear, (agentId) => evolution.clear(agentId ? asString(agentId, 40) : undefined))
  handle(IPC.evolutionOpenFolder, () => evolution.openFolder())

  transport.removeHandler(IPC.aiStream)
  transport.handle(IPC.aiStream, async (event, request: AIRequest) => {
    if (!request || !Array.isArray(request.messages)) throw new Error('AI 请求格式无效。')
    if (!request.requestId) request.requestId = randomUUID()
    const req = {
      ...request,
      requestId: asString(request.requestId, 80),
      messages: request.messages
        .slice(0, 40)
        .map((m) => ({
          role: m.role,
          content: asString(m.content, 120_000)
        })),
      temperature: typeof request.temperature === 'number' ? request.temperature : undefined,
      maxTokens: typeof request.maxTokens === 'number' ? request.maxTokens : undefined,
      json: Boolean(request.json)
    }
    ai.start(req, (event as { sender: Parameters<AIService['start']>[1] }).sender)
    return { requestId: req.requestId }
  })

  handle(IPC.aiCancel, (requestId) => ai.cancel(asString(requestId, 80)))
  handle(IPC.latexCompile, (request) => {
    if (!latexPreview) throw new Error('LaTeX 预览服务尚未接入当前运行方式。')
    const input = request && typeof request === 'object' ? (request as Record<string, unknown>) : {}
    return latexPreview.compile({
      source: asString(input.source, 1_500_000),
      projectId: typeof input.projectId === 'string' ? asString(input.projectId, 80) : undefined,
      documentId: typeof input.documentId === 'string' ? asString(input.documentId, 80) : undefined,
      bibtex: typeof input.bibtex === 'string' ? asString(input.bibtex, 2_000_000) : undefined
    })
  })

  // ── V2: PDF annotations, compute jobs, usage ledger, research agent ────────
  handle(IPC.papersPdfData, (projectId, paperId) =>
    annotations.readPdf(asProject(projectId), asString(paperId, 80))
  )

  handle(IPC.annotationsList, (projectId, paperId) =>
    annotations.list(asProject(projectId), paperId ? asString(paperId, 80) : undefined)
  )
  handle(IPC.annotationsSave, (projectId, paperId, input) =>
    annotations.save(asProject(projectId), asString(paperId, 80), input as AnnotationInput)
  )
  handle(IPC.annotationsRemove, (projectId, id) =>
    annotations.remove(asProject(projectId), asString(id, 80))
  )
  handle(IPC.annotationsPaperText, (projectId, paperId) =>
    annotations.paperText(asProject(projectId), asString(paperId, 80))
  )
  handle(IPC.annotationsAsk, (projectId, paperId, request) =>
    annotations.ask(asProject(projectId), asString(paperId, 80), request as PaperAskRequest)
  )

  handle(IPC.jobsList, (projectId) => jobs.list(asProject(projectId)))
  handle(IPC.jobsCreate, (projectId, input) => jobs.create(asProject(projectId), input as JobInput))
  handle(IPC.jobsCancel, (projectId, id) => jobs.cancel(asProject(projectId), asString(id, 80)))
  handle(IPC.jobsRetry, (projectId, id) => jobs.retry(asProject(projectId), asString(id, 80)))
  handle(IPC.jobsReveal, (projectId, id) => jobs.reveal(asProject(projectId), asString(id, 80)))
  handle(IPC.jobsRuntimes, (force) => jobs.runtimes(force === true))

  handle(IPC.usageSummary, (projectId, days) => usage.summary(asProject(projectId), typeof days === 'number' ? days : 30))
  handle(IPC.usageRecords, (projectId, limit) =>
    usage.records(asProject(projectId), typeof limit === 'number' ? limit : 100)
  )

  handle(IPC.agentCreate, (projectId, input) => agent.create(asProject(projectId), input as AgentCreateInput | undefined))
  handle(IPC.agentList, (projectId) => agent.list(asProject(projectId)))
  handle(IPC.agentOpen, (projectId, sessionId) => agent.open(asProject(projectId), asString(sessionId, 80)))
  handle(IPC.agentPrompt, (projectId, sessionId, text) =>
    agent.prompt(asProject(projectId), asString(sessionId, 80), asString(text, 100_000))
  )
  handle(IPC.agentAbort, (projectId, sessionId) => agent.abort(asProject(projectId), asString(sessionId, 80)))
  handle(IPC.agentDispose, (projectId, sessionId) => agent.dispose(asProject(projectId), asString(sessionId, 80)))

  handle(IPC.ragStats, (projectId) => rag.stats(asProject(projectId)))
  handle(IPC.ragSearch, (projectId, query, limit) =>
    rag.search(asProject(projectId), asString(query, 4000), Number(limit) || 8)
  )
  handle(IPC.ragAsk, (projectId, question) => rag.ask(asProject(projectId), asString(question, 4000)))

  handle(IPC.runsList, (projectId) => runs.list(asProject(projectId)))
  handle(IPC.runsGet, (projectId, runId) => runs.get(asProject(projectId), asString(runId)))
  handle(IPC.runsFrames, (projectId, runId, afterSeq) =>
    runs.frames(asProject(projectId), asString(runId), Number(afterSeq) || 0)
  )
  handle(IPC.runsStart, (projectId, input) =>
    runs.start(asProject(projectId), input as RunStartInput)
  )
  handle(IPC.runsCancel, (projectId, runId) =>
    runs.cancel(asProject(projectId), asString(runId))
  )
  handle(IPC.runsAck, (projectId, runId, seq) =>
    runs.ack(asProject(projectId), asString(runId), Number(seq) || 0)
  )

  handle(IPC.researchCapabilities, (projectId) =>
    capabilities.list().filter(() => Boolean(asProject(projectId)))
  )
  handle(IPC.researchInvoke, (projectId, capability, args) =>
    capabilities.invoke(asProject(projectId), asString(capability), (args ?? {}) as Record<string, unknown>)
  )
  handle(IPC.researchCluster, (projectId, question) =>
    cluster.run(asProject(projectId), asString(question))
  )
  handle(IPC.researchManuscript, (projectId, title, focus) =>
    manuscript.run(asProject(projectId), asString(title), asString(focus))
  )

  handle(IPC.zoteroDetect, () => zotero.detect())
  handle(IPC.zoteroStatus, () => zotero.status())
  handle(IPC.zoteroCollections, () => zotero.collections())
  handle(IPC.zoteroImport, (projectId, collectionId) => {
    const pid = asProject(projectId)
    const id = Number(collectionId)
    if (!Number.isFinite(id)) throw new Error('Zotero 分类 id 无效。')
    const records = zotero.importCollection(id)
    if (records.length > 0) db.addPaperRecords(pid, records)
    return records
  })
  handle(IPC.zoteroPull, (projectId) => {
    const pid = asProject(projectId)
    const collections = zotero.collections()
    let added = 0
    let updated = 0
    let duplicates = 0
    const incoming = new Map<string, ImportRecord>()
    for (const record of zotero.importAll()) {
      const key = (record.doi || record.title).trim().toLowerCase()
      if (key) incoming.set(key, record)
    }
    for (const record of incoming.values()) {
      const existing = db
        .listPapers(pid)
        .find((paper) => (paper.doi || paper.title).trim().toLowerCase() === (record.doi || record.title).trim().toLowerCase())
      if (existing) {
        const incomingMeta = Object.fromEntries(
          Object.entries(record.metadata ?? {}).filter(([key, value]) => {
            if (key === 'importFormat') return false
            if (value === null || value === undefined || value === '') return false
            if (Array.isArray(value) && value.length === 0) return false
            return true
          })
        )
        db.updatePaper(pid, existing.id, {
          abstract: record.abstract || existing.abstract,
          metadata: { ...existing.metadata, ...incomingMeta, zoteroSyncedAt: new Date().toISOString() },
          tags: Array.from(
            new Set([
              ...existing.tags,
              ...(Array.isArray(record.metadata?.tags) ? record.metadata.tags.filter((tag): tag is string => typeof tag === 'string') : []),
              'Zotero'
            ])
          )
        })
        updated += 1
      } else {
        const result = db.addPaperRecords(pid, [record])
        added += result.added.length
        duplicates += result.duplicates
      }
    }
    return { collections: collections.length, added, updated, duplicates }
  })
  handle(IPC.zoteroPush, async (projectId) => {
    const pid = asProject(projectId)
    const items = db.listPapers(pid).map(paperToZoteroItem)
    return zotero.push(items)
  })
  handle(IPC.zoteroBibtex, (projectId) => papersToBibtex(db.listPapers(asProject(projectId))))

  handle(IPC.campusOpen, (targetUrl) => {
    campus.open(typeof targetUrl === 'string' ? targetUrl : undefined)
  })
  handle(IPC.campusImportCurrent, () => campus.importCurrentArticle())
  handle(IPC.campusClose, () => campus.close())
  handle(IPC.campusNavigate, (action) => {
    const allowed = ['back', 'forward', 'reload', 'home', 'cnki', 'wanfang'] as const
    if (!allowed.includes(action as never)) throw new Error('未知浏览操作。')
    campus.navigate(action as (typeof allowed)[number])
  })
  handle(IPC.campusOpenExternal, (targetUrl) => campus.openExternal(typeof targetUrl === 'string' ? targetUrl : undefined))
  handle(IPC.campusGetState, () => campus.getState())
  handle(IPC.campusExportRis, () => campus.exportRis())
  handle(IPC.campusBackToImport, () => campus.focusForImport())
  handle(IPC.campusSearch, (request) => {
    if (!campusSearch) {
      throw new Error('校园隐藏检索仅在桌面版可用；Web 控制台暂不支持。')
    }
    if (!request || typeof request !== 'object') throw new Error('校园检索参数无效。')
    const input = request as { query?: unknown; source?: unknown; limit?: unknown }
    const query = typeof input.query === 'string' ? input.query.trim() : ''
    if (!query) throw new Error('请输入检索词。')
    const sourceValue = typeof input.source === 'string' && input.source.trim() ? input.source.trim() : 'cnki'
    const source = normalizeCampusSearchSource(sourceValue)
    if (!source) throw new Error('不支持的校园数据库。')
    const limit = typeof input.limit === 'number' ? Math.min(20, Math.max(1, Math.floor(input.limit))) : 10
    return campusSearch.search({ query, source, limit })
  })

  handle(IPC.campusSchools, (query, limit) => {
    if (!campusRegistry) {
      throw new Error('校园入口库仅在桌面版可用；Web 控制台暂不支持。')
    }
    const keyword = typeof query === 'string' ? query.trim() : ''
    const size = typeof limit === 'number' && Number.isFinite(limit) ? Math.floor(limit) : 30
    return campusRegistry.searchSchools(keyword, size)
  })

  handle(IPC.campusSchoolApply, (name) => {
    if (!campusRegistry) {
      throw new Error('校园入口库仅在桌面版可用；Web 控制台暂不支持。')
    }
    const school = typeof name === 'string' ? name.trim() : ''
    if (!school) throw new Error('请选择要应用的学校。')
    return campusRegistry.applySchool(school)
  })

  handle(IPC.campusSchoolClear, () => {
    if (!campusRegistry) {
      throw new Error('校园入口库仅在桌面版可用；Web 控制台暂不支持。')
    }
    return campusRegistry.clearSchool()
  })

  handle(IPC.campusPageProbe, (request) => {
    if (!campusPageProbe) {
      throw new Error('页面结构捕获仅在桌面版可用；Web 控制台暂不支持。')
    }
    const input =
      request && typeof request === 'object' ? (request as { source?: unknown; useAI?: unknown }) : {}
    const next: CampusPageProbeRequest = {}
    if (typeof input.source === 'string' && input.source.trim()) next.source = input.source.trim()
    if (input.useAI === true) next.useAI = true
    return campusPageProbe.probe(next)
  })

  handle(IPC.campusPageSchemas, () => settings.getAll().campus.pageSchemas)

  handle(IPC.campusPageSchemaSave, (value) => {
    const schema = normalizeCampusPageSchema(value)
    if (!schema) throw new Error('页面结构无效：至少需要页面地址或来源，且字段必须是文本。')
    const current = settings.getAll().campus.pageSchemas
    const index = current.findIndex((item) => item.id === schema.id)
    const next =
      index >= 0 ? current.map((item, i) => (i === index ? schema : item)) : [...current, schema]
    settings.update({ campus: { pageSchemas: next } })
    return settings.getAll().campus.pageSchemas
  })

  handle(IPC.campusPageSchemaDelete, (id) => {
    const target = typeof id === 'string' ? id.trim() : ''
    if (!target) throw new Error('请提供要删除的页面结构编号。')
    const current = settings.getAll().campus.pageSchemas
    if (!current.some((item) => item.id === target)) throw new Error('未找到对应的页面结构。')
    settings.update({ campus: { pageSchemas: current.filter((item) => item.id !== target) } })
    return settings.getAll().campus.pageSchemas
  })

  handle(IPC.interopImportEster, async () => {
    const win = getMainWindow()
    const options: Electron.OpenDialogOptions = {
      title: '导入 Ester Studio 项目',
      properties: ['openFile'],
      filters: [{ name: 'Ester Studio 项目（.es）', extensions: ['es'] }]
    }
    const result = win ? await dialog.showOpenDialog(win, options) : await dialog.showOpenDialog(options)
    if (result.canceled || !result.filePaths[0]) return null
    return readEsterProject(result.filePaths[0])
  })

  handle(IPC.interopExportPapilot, async (value) => {
    const draft = value as import('../shared/types').Draft
    if (!draft || typeof draft !== 'object' || !Array.isArray(draft.sections)) throw new Error('文稿数据无效。')
    if (JSON.stringify(draft).length > 8_000_000) throw new Error('文稿超过 8 MB，暂不支持导出到 Papilot。')
    const win = getMainWindow()
    const options: Electron.OpenDialogOptions = {
      title: '选择 Papilot 项目保存位置',
      properties: ['openDirectory', 'createDirectory']
    }
    const result = win ? await dialog.showOpenDialog(win, options) : await dialog.showOpenDialog(options)
    if (result.canceled || !result.filePaths[0]) return null
    return exportPapilotProject(draft, result.filePaths[0])
  })

  handle(IPC.interopImportPapilot, async (folder?: unknown) => {
    if (typeof folder === 'string' && folder.trim()) {
      if (!existsSync(folder.trim())) throw new Error('Papilot 项目文件夹不存在。')
      return readPapilotProject(folder.trim())
    }
    const win = getMainWindow()
    const options: Electron.OpenDialogOptions = {
      title: '选择 Papilot 项目文件夹',
      properties: ['openDirectory']
    }
    const result = win ? await dialog.showOpenDialog(win, options) : await dialog.showOpenDialog(options)
    if (result.canceled || !result.filePaths[0]) return null
    return readPapilotProject(result.filePaths[0])
  })

  // Validate that sensitive top-level files still exist; useful for diagnostics.
  void ctx.preloadPath
  const files = settings.dataFiles()
  if (!existsSync(files.settings)) {
    // The settings store creates on first update; nothing to do here.
  }
}



