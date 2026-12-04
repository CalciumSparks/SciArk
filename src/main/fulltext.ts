import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { randomUUID } from 'node:crypto'
import { extractPdf as defaultExtractPdf } from './pdf'
import { LITERATURE_SOURCES } from '../shared/sources'
import type { Paper } from '../shared/types'
import type { FullTextErrorCode, FullTextJob, FullTextSourceCapability } from '../shared/fulltext'

export const FULLTEXT_MAX_BYTES = 40 * 1024 * 1024
export const FULLTEXT_TIMEOUT_MS = 30_000
export const FULLTEXT_MIN_CHARS = 200
export const FULLTEXT_MAX_ATTEMPTS = 3

export interface FullTextFetchResponse {
  ok: boolean
  status: number
  headers: { get(name: string): string | null }
  arrayBuffer(): Promise<ArrayBuffer>
}

export type FullTextFetch = (url: string, init: { signal: AbortSignal }) => Promise<FullTextFetchResponse>

export interface FullTextDb {
  getPaper(projectId: string, paperId: string): Paper | null
  updatePaper(projectId: string, paperId: string, patch: Partial<Paper>): Paper
  saveFullTextJob(job: FullTextJob): FullTextJob
  getFullTextJob(projectId: string, paperId: string): FullTextJob | null
  listFullTextJobs(projectId: string, limit?: number): FullTextJob[]
}

export interface FullTextServiceOptions {
  fetchImpl?: FullTextFetch
  parsePdf?: (bytes: Uint8Array) => Promise<{ text: string; pages: number }>
  folderOf?: (projectId: string) => string | null
  now?: () => string
}

export class FullTextError extends Error {
  constructor(
    readonly code: FullTextErrorCode,
    message: string
  ) {
    super(message)
    this.name = 'FullTextError'
  }
}

interface ResolvedTarget {
  url: string
  source: 'paper' | 'europepmc' | 'arxiv'
}

const LOOKUP_SOURCES = new Set(['europepmc', 'pubmed', 'openalex', 'doaj'])

export class FullTextService {
  private readonly fetchImpl: FullTextFetch
  private readonly parsePdf: (bytes: Uint8Array) => Promise<{ text: string; pages: number }>
  private readonly now: () => string

  constructor(
    private readonly db: FullTextDb,
    private readonly options: FullTextServiceOptions = {}
  ) {
    this.fetchImpl = options.fetchImpl ?? (globalThis.fetch as unknown as FullTextFetch)
    this.parsePdf = options.parsePdf ?? (async (bytes) => {
      const extraction = await defaultExtractPdf(bytes)
      return { text: extraction.text, pages: extraction.pages }
    })
    this.now = options.now ?? (() => new Date().toISOString())
  }

  matrix(): FullTextSourceCapability[] {
    return LITERATURE_SOURCES.map((source) => {
      const acquisition: FullTextSourceCapability['acquisition'] =
        source.id === 'arxiv'
          ? 'direct_pdf'
          : LOOKUP_SOURCES.has(source.id)
            ? 'oa_lookup'
            : String(source.id).startsWith('campus-')
              ? 'manual'
              : 'landing'
      const note =
        acquisition === 'direct_pdf'
          ? '摘要页可拿到 PDF 直链，直接下载并校验文本层。'
          : acquisition === 'oa_lookup'
            ? '先按 DOI 查开放获取全文链接，命中 PDF 才下载；不绕过付费墙。'
            : acquisition === 'manual'
              ? '校园订阅需要人工登录下载，不自动抓取正文。'
              : '按落地页判断是否有开放 PDF；没有就转人工。'
      return {
        sourceId: source.id,
        label: source.name,
        access: source.access,
        acquisition,
        note
      }
    })
  }

  list(projectId: string): FullTextJob[] {
    return this.db.listFullTextJobs(projectId)
  }

  get(projectId: string, paperId: string): FullTextJob | null {
    return this.db.getFullTextJob(projectId, paperId)
  }

  enqueue(projectId: string, paperId: string): { job: FullTextJob; reused: boolean } {
    const paper = this.requirePaper(projectId, paperId)
    const existing = this.db.getFullTextJob(projectId, paperId)
    if (existing && (existing.state === 'queued' || existing.state === 'fetching')) {
      return { job: existing, reused: true }
    }
    if (existing && existing.state === 'parsed') return { job: existing, reused: true }
    if (paper.fullText.trim().length >= FULLTEXT_MIN_CHARS) {
      const parsed = this.save({
        ...(existing ?? this.baseJob(projectId, paper)),
        state: 'parsed',
        pages: Number(paper.metadata?.pdfPages ?? existing?.pages ?? 0),
        chars: paper.fullText.trim().length,
        errorCode: null,
        errorMessage: '',
        updatedAt: this.now()
      })
      return { job: parsed, reused: true }
    }
    const job = this.save({
      ...(existing ?? this.baseJob(projectId, paper)),
      state: 'queued',
      paperTitle: paper.title,
      url: '',
      errorCode: null,
      errorMessage: '',
      updatedAt: this.now()
    })
    return { job, reused: Boolean(existing) }
  }

  cancel(projectId: string, paperId: string): FullTextJob {
    const job = this.requireJob(projectId, paperId)
    if (job.state === 'parsed' || job.state === 'cancelled') return job
    return this.save({ ...job, state: 'cancelled', updatedAt: this.now() })
  }

  retry(projectId: string, paperId: string): FullTextJob {
    const job = this.requireJob(projectId, paperId)
    if (job.attempts >= FULLTEXT_MAX_ATTEMPTS) {
      throw new FullTextError('limit_reached', `这篇文献已经尝试 ${job.attempts} 次，请人工检查链接后绑定 PDF。`)
    }
    return this.save({ ...job, state: 'queued', errorCode: null, errorMessage: '', updatedAt: this.now() })
  }

  async run(projectId: string, paperId: string): Promise<FullTextJob> {
    const paper = this.requirePaper(projectId, paperId)
    const job = this.requireJob(projectId, paperId)
    if (job.state !== 'queued') return job
    let current = this.save({
      ...job,
      state: 'fetching',
      attempts: job.attempts + 1,
      errorCode: null,
      errorMessage: '',
      updatedAt: this.now()
    })
    try {
      const target = await this.resolve(paper)
      if (!target) {
        return this.fail(current, 'needs_manual', 'no_open_access', '没有找到开放获取的 PDF 链接，请人工下载后在文献详情里绑定 PDF。')
      }
      current = this.save({ ...current, url: target.url, updatedAt: this.now() })
      const response = await this.request(target.url)
      if (response.status === 401 || response.status === 403) {
        return this.fail(current, 'needs_manual', 'blocked', `目标站点拒绝了自动下载（HTTP ${response.status}），请人工打开原文页。`)
      }
      if (!response.ok) {
        return this.fail(current, 'failed', 'http_error', `下载失败：HTTP ${response.status}。`)
      }
      const declaredLength = Number(response.headers.get('content-length') ?? 0)
      if (declaredLength > FULLTEXT_MAX_BYTES) {
        return this.fail(current, 'failed', 'too_large', `PDF 声明大小 ${declaredLength} 字节，超过 40 MB 上限。`)
      }
      const buffer = new Uint8Array(await response.arrayBuffer())
      if (buffer.byteLength > FULLTEXT_MAX_BYTES) {
        return this.fail(current, 'failed', 'too_large', `PDF 实际大小 ${buffer.byteLength} 字节，超过 40 MB 上限。`)
      }
      const contentType = (response.headers.get('content-type') ?? '').toLowerCase()
      if (contentType.includes('text/html')) {
        return this.fail(current, 'needs_manual', 'not_pdf', '链接返回的是网页而不是 PDF，请人工确认开放全文地址。')
      }
      if (!looksLikePdf(buffer)) {
        return this.fail(current, 'failed', 'not_pdf', '下载内容不是有效的 PDF（缺少 %PDF 头）。')
      }
      let parsed: { text: string; pages: number }
      try {
        parsed = await this.parsePdf(buffer)
      } catch (error) {
        return this.fail(current, 'failed', 'parse_failed', `PDF 解析失败：${errorMessage(error)}`)
      }
      const text = String(parsed.text ?? '').trim()
      if (!parsed.pages || text.length < FULLTEXT_MIN_CHARS) {
        return this.fail(
          current,
          'failed',
          'empty_text',
          `解析结果不足：${parsed.pages || 0} 页、${text.length} 字，可能是扫描件或只有图片层。`
        )
      }
      const metadata = { ...(paper.metadata ?? {}) }
      const archived = this.archive(projectId, paperId, buffer)
      if (archived) metadata.pdfFile = archived
      metadata.fullTextFetchedAt = this.now()
      metadata.fullTextSource = target.source
      metadata.pdfPages = parsed.pages
      this.db.updatePaper(projectId, paperId, { fullText: text, metadata })
      return this.save({
        ...current,
        state: 'parsed',
        pages: parsed.pages,
        chars: text.length,
        errorCode: null,
        errorMessage: archived ? '' : '已提取全文，但课题文件夹不可写，未归档原始 PDF。',
        updatedAt: this.now()
      })
    } catch (error) {
      if (error instanceof FullTextError) {
        return this.fail(current, 'failed', error.code, error.message)
      }
      return this.fail(current, 'failed', 'network_error', `下载或解析中断：${errorMessage(error)}`)
    }
  }

  private async resolve(paper: Paper): Promise<ResolvedTarget | null> {
    const direct = String(paper.pdfUrl ?? '').trim()
    if (direct.startsWith('https://') || direct.startsWith('http://')) {
      return { url: direct, source: 'paper' }
    }
    const arxivUrl = String(paper.url ?? '').trim()
    if (paper.source === 'arxiv' && /arxiv\.org\/abs\//i.test(arxivUrl)) {
      return { url: arxivUrl.replace('/abs/', '/pdf/') + '.pdf', source: 'arxiv' }
    }
    const doi = String(paper.doi ?? '').trim()
    if (!doi || !LOOKUP_SOURCES.has(paper.source)) return null
    const endpoint = `https://www.ebi.ac.uk/europepmc/webservices/rest/search?query=DOI:%22${encodeURIComponent(doi)}%22&format=json&resultType=core`
    const response = await this.request(endpoint)
    if (!response.ok) return null
    const payload = (await response.json().catch(() => null)) as
      | { resultList?: { result?: Array<{ fullTextUrlList?: { fullTextUrl?: Array<{ url?: string; documentStyle?: string; availability?: string }> } }> } }
      | null
    const entries = payload?.resultList?.result?.[0]?.fullTextUrlList?.fullTextUrl ?? []
    const pdf = entries.find((entry) => {
      const style = String(entry.documentStyle ?? '').toLowerCase()
      const available = String(entry.availability ?? '').toLowerCase()
      return Boolean(entry.url) && style.includes('pdf') && (available.includes('open') || available.includes('free'))
    })
    return pdf?.url ? { url: pdf.url, source: 'europepmc' } : null
  }

  private async request(url: string): Promise<FullTextFetchResponse & { json: () => Promise<unknown> }> {
    const controller = new AbortController()
    const timer = setTimeout(() => controller.abort(), FULLTEXT_TIMEOUT_MS)
    try {
      const response = await this.fetchImpl(url, { signal: controller.signal })
      return Object.assign(response, { json: () => response.arrayBuffer().then((buffer) => JSON.parse(new TextDecoder().decode(buffer))) })
    } catch (error) {
      if ((error as { name?: string }).name === 'AbortError') {
        throw new FullTextError('timeout', `下载超过 ${FULLTEXT_TIMEOUT_MS / 1000} 秒未完成。`)
      }
      throw new FullTextError('network_error', `网络请求失败：${errorMessage(error)}`)
    } finally {
      clearTimeout(timer)
    }
  }

  private archive(projectId: string, paperId: string, bytes: Uint8Array): string {
    const folder = this.options.folderOf?.(projectId)
    if (!folder) return ''
    try {
      const target = join(folder, 'attachments', `${paperId}.pdf`)
      mkdirSync(dirname(target), { recursive: true })
      writeFileSync(target, bytes)
      return `attachments/${paperId}.pdf`
    } catch {
      return ''
    }
  }

  private baseJob(projectId: string, paper: Paper): FullTextJob {
    const stamp = this.now()
    return {
      id: randomUUID(),
      projectId,
      paperId: paper.id,
      paperTitle: paper.title,
      state: 'queued',
      url: '',
      attempts: 0,
      errorCode: null,
      errorMessage: '',
      pages: 0,
      chars: 0,
      createdAt: stamp,
      updatedAt: stamp
    }
  }

  private fail(job: FullTextJob, state: FullTextJob['state'], code: FullTextErrorCode, message: string): FullTextJob {
    return this.save({ ...job, state, errorCode: code, errorMessage: message, updatedAt: this.now() })
  }

  private save(job: FullTextJob): FullTextJob {
    return this.db.saveFullTextJob(job)
  }

  private requirePaper(projectId: string, paperId: string): Paper {
    const paper = this.db.getPaper(projectId, paperId)
    if (!paper) throw new FullTextError('not_found', '文献不存在或已从课题中移除。')
    return paper
  }

  private requireJob(projectId: string, paperId: string): FullTextJob {
    const job = this.db.getFullTextJob(projectId, paperId)
    if (!job) throw new FullTextError('not_found', '这篇文献还没有全文获取任务，请先加入队列。')
    return job
  }
}

function looksLikePdf(bytes: Uint8Array): boolean {
  return bytes.length > 5 && bytes[0] === 0x25 && bytes[1] === 0x50 && bytes[2] === 0x44 && bytes[3] === 0x46 && bytes[4] === 0x2d
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}


