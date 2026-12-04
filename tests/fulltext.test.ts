import { describe, expect, it } from 'vitest'
import { mkdtempSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import {
  FULLTEXT_MAX_ATTEMPTS,
  FullTextError,
  FullTextService,
  type FullTextDb,
  type FullTextFetch
} from '../src/main/fulltext'
import type { FullTextJob, FullTextSourceCapability } from '../src/shared/fulltext'
import type { Paper } from '../src/shared/types'

function makePaper(patch: Partial<Paper> = {}): Paper {
  return {
    id: 'paper-1',
    projectId: 'project-1',
    title: 'Open access fixture',
    authors: ['A. Author'],
    year: 2024,
    venue: 'Fixture Journal',
    doi: null,
    abstract: '',
    url: null,
    pdfUrl: null,
    source: 'crossref',
    citationCount: null,
    openAccess: true,
    tags: [],
    notes: '',
    readingStatus: 'unread',
    starred: false,
    metadata: {},
    fullText: '',
    addedAt: '2026-01-01T00:00:00.000Z',
    updatedAt: '2026-01-01T00:00:00.000Z',
    ...patch
  }
}

class MemoryDb implements FullTextDb {
  paper: Paper
  job: FullTextJob | null = null
  readonly patches: Array<Partial<Paper>> = []

  constructor(paper: Paper) {
    this.paper = paper
  }

  getPaper(): Paper | null {
    return this.paper
  }

  updatePaper(_projectId: string, _paperId: string, patch: Partial<Paper>): Paper {
    this.patches.push(patch)
    this.paper = { ...this.paper, ...patch }
    return this.paper
  }

  saveFullTextJob(job: FullTextJob): FullTextJob {
    this.job = { ...job }
    return this.job
  }

  getFullTextJob(): FullTextJob | null {
    return this.job
  }

  listFullTextJobs(): FullTextJob[] {
    return this.job ? [this.job] : []
  }
}

interface Route {
  status?: number
  headers?: Record<string, string>
  body?: string | Uint8Array
  abort?: boolean
}

function stubFetch(routes: Record<string, Route>): { fetchImpl: FullTextFetch; calls: string[] } {
  const calls: string[] = []
  const fetchImpl: FullTextFetch = async (url) => {
    calls.push(url)
    const route = routes[url]
    if (!route) throw new Error(`unexpected url ${url}`)
    if (route.abort) {
      const error = new Error('aborted')
      error.name = 'AbortError'
      throw error
    }
    const bytes = typeof route.body === 'string' ? new TextEncoder().encode(route.body) : (route.body ?? new Uint8Array())
    return {
      ok: (route.status ?? 200) < 400,
      status: route.status ?? 200,
      headers: {
        get: (name: string) => route.headers?.[name.toLowerCase()] ?? null
      },
      arrayBuffer: async () => bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer
    }
  }
  return { fetchImpl, calls }
}

const PDF = new TextEncoder().encode('%PDF-1.7\nfixture pdf body')
const PDF_HEADERS = { 'content-type': 'application/pdf' }

function service(db: MemoryDb, routes: Record<string, Route>, folder?: string): FullTextService {
  return new FullTextService(db, {
    fetchImpl: stubFetch(routes).fetchImpl,
    parsePdf: async () => ({ text: 'x'.repeat(320), pages: 3 }),
    folderOf: () => folder ?? null,
    now: () => '2026-07-10T00:00:00.000Z'
  })
}

describe('full text acquisition', () => {
  it('publishes an honest source matrix', () => {
    const { fetchImpl } = stubFetch({})
    const matrix = new FullTextService(new MemoryDb(makePaper()), { fetchImpl }).matrix()
    const byId = new Map(matrix.map((row: FullTextSourceCapability) => [row.sourceId, row]))
    expect(byId.get('arxiv')?.acquisition).toBe('direct_pdf')
    expect(byId.get('europepmc')?.acquisition).toBe('oa_lookup')
    expect(byId.get('campus-cnki')?.acquisition).toBe('manual')
    expect(byId.get('campus-cnki')?.note).toContain('人工登录')
  })

  it('queues a paper once and reuses the queued job', () => {
    const db = new MemoryDb(makePaper({ pdfUrl: 'https://example.org/paper.pdf' }))
    const svc = service(db, {})
    const first = svc.enqueue('project-1', 'paper-1')
    const second = svc.enqueue('project-1', 'paper-1')
    expect(first.job.state).toBe('queued')
    expect(first.reused).toBe(false)
    expect(second.reused).toBe(true)
    expect(second.job.id).toBe(first.job.id)
  })

  it('marks a paper with an existing full text as parsed without fetching', async () => {
    const db = new MemoryDb(makePaper({ fullText: 'y'.repeat(400), metadata: { pdfPages: 9 } }))
    const svc = service(db, {})
    const { job } = svc.enqueue('project-1', 'paper-1')
    expect(job.state).toBe('parsed')
    expect(job.chars).toBe(400)
    expect(job.pages).toBe(9)
  })

  it('falls back to manual acquisition when no open link exists', async () => {
    const db = new MemoryDb(makePaper())
    const svc = service(db, {})
    svc.enqueue('project-1', 'paper-1')
    const job = await svc.run('project-1', 'paper-1')
    expect(job.state).toBe('needs_manual')
    expect(job.errorCode).toBe('no_open_access')
    expect(db.patches).toHaveLength(0)
  })

  it('treats 403 as a manual hand-off instead of retrying', async () => {
    const db = new MemoryDb(makePaper({ pdfUrl: 'https://example.org/blocked.pdf' }))
    const svc = service(db, { 'https://example.org/blocked.pdf': { status: 403, body: 'no' } })
    svc.enqueue('project-1', 'paper-1')
    const job = await svc.run('project-1', 'paper-1')
    expect(job.state).toBe('needs_manual')
    expect(job.errorCode).toBe('blocked')
  })

  it('rejects an HTML landing page', async () => {
    const db = new MemoryDb(makePaper({ pdfUrl: 'https://example.org/landing' }))
    const svc = service(db, {
      'https://example.org/landing': { headers: { 'content-type': 'text/html' }, body: '<html></html>' }
    })
    svc.enqueue('project-1', 'paper-1')
    const job = await svc.run('project-1', 'paper-1')
    expect(job.state).toBe('needs_manual')
    expect(job.errorCode).toBe('not_pdf')
  })

  it('refuses PDFs above the size limit using content-length', async () => {
    const db = new MemoryDb(makePaper({ pdfUrl: 'https://example.org/huge.pdf' }))
    const svc = service(db, {
      'https://example.org/huge.pdf': { headers: { ...PDF_HEADERS, 'content-length': String(41 * 1024 * 1024) }, body: PDF }
    })
    svc.enqueue('project-1', 'paper-1')
    const job = await svc.run('project-1', 'paper-1')
    expect(job.state).toBe('failed')
    expect(job.errorCode).toBe('too_large')
  })

  it('rejects content without a PDF header', async () => {
    const db = new MemoryDb(makePaper({ pdfUrl: 'https://example.org/not.pdf' }))
    const svc = service(db, {
      'https://example.org/not.pdf': { headers: { 'content-type': 'application/octet-stream' }, body: 'plain text' }
    })
    svc.enqueue('project-1', 'paper-1')
    const job = await svc.run('project-1', 'paper-1')
    expect(job.state).toBe('failed')
    expect(job.errorCode).toBe('not_pdf')
  })

  it('records a timeout as a retryable failure', async () => {
    const db = new MemoryDb(makePaper({ pdfUrl: 'https://example.org/slow.pdf' }))
    const svc = service(db, { 'https://example.org/slow.pdf': { abort: true } })
    svc.enqueue('project-1', 'paper-1')
    const job = await svc.run('project-1', 'paper-1')
    expect(job.state).toBe('failed')
    expect(job.errorCode).toBe('timeout')
    expect(job.attempts).toBe(1)
  })

  it('persists parsed text, archives the PDF and records metadata', async () => {
    const folder = mkdtempSync(join(tmpdir(), 'sciark-fulltext-'))
    const db = new MemoryDb(makePaper({ pdfUrl: 'https://example.org/open.pdf' }))
    const svc = service(db, {
      'https://example.org/open.pdf': { headers: PDF_HEADERS, body: PDF }
    }, folder)
    svc.enqueue('project-1', 'paper-1')
    const job = await svc.run('project-1', 'paper-1')
    expect(job.state).toBe('parsed')
    expect(job.pages).toBe(3)
    expect(job.chars).toBe(320)
    expect(db.paper.fullText).toHaveLength(320)
    expect(db.paper.metadata.pdfFile).toBe('attachments/paper-1.pdf')
    expect(db.paper.metadata.fullTextSource).toBe('paper')
    expect(readFileSync(join(folder, 'attachments', 'paper-1.pdf')).byteLength).toBe(PDF.byteLength)
  })

  it('resolves an open PDF through Europe PMC for a DOI', async () => {
    const lookup = 'https://www.ebi.ac.uk/europepmc/webservices/rest/search?query=DOI:%2210.1000%2Fexample%22&format=json&resultType=core'
    const db = new MemoryDb(makePaper({ source: 'pubmed', doi: '10.1000/example' }))
    const svc = service(db, {
      [lookup]: {
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          resultList: {
            result: [
              {
                fullTextUrlList: {
                  fullTextUrl: [
                    { url: 'https://example.org/pmc.pdf', documentStyle: 'pdf', availability: 'Open access' }
                  ]
                }
              }
            ]
          }
        })
      },
      'https://example.org/pmc.pdf': { headers: PDF_HEADERS, body: PDF }
    })
    svc.enqueue('project-1', 'paper-1')
    const job = await svc.run('project-1', 'paper-1')
    expect(job.state).toBe('parsed')
    expect(job.url).toBe('https://example.org/pmc.pdf')
    expect(db.paper.metadata.fullTextSource).toBe('europepmc')
  })

  it('reports empty text for scanned PDFs', async () => {
    const db = new MemoryDb(makePaper({ pdfUrl: 'https://example.org/scan.pdf' }))
    const svc = new FullTextService(db, {
      fetchImpl: stubFetch({ 'https://example.org/scan.pdf': { headers: PDF_HEADERS, body: PDF } }).fetchImpl,
      parsePdf: async () => ({ text: '   ', pages: 1 }),
      folderOf: () => null,
      now: () => '2026-07-10T00:00:00.000Z'
    })
    svc.enqueue('project-1', 'paper-1')
    const job = await svc.run('project-1', 'paper-1')
    expect(job.state).toBe('failed')
    expect(job.errorCode).toBe('empty_text')
  })

  it('caps retries at three attempts', () => {
    const db = new MemoryDb(makePaper())
    const svc = service(db, {})
    svc.enqueue('project-1', 'paper-1')
    db.job = { ...db.job!, attempts: FULLTEXT_MAX_ATTEMPTS, state: 'failed' }
    expect(() => svc.retry('project-1', 'paper-1')).toThrowError(FullTextError)
  })

  it('cancels a queued job and resets it for retry', () => {
    const db = new MemoryDb(makePaper())
    const svc = service(db, {})
    svc.enqueue('project-1', 'paper-1')
    expect(svc.cancel('project-1', 'paper-1').state).toBe('cancelled')
    expect(svc.retry('project-1', 'paper-1').state).toBe('queued')
  })
})
