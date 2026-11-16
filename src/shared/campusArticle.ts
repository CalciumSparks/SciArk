import type { ImportRecord } from './types'

export interface CampusArticlePayload {
  title?: string
  authors?: string[] | string
  year?: number | string | null
  venue?: string
  doi?: string | null
  abstract?: string
  url?: string | null
  pageTitle?: string
  pageUrl?: string
}

export interface CampusArticleImportResult {
  ok: boolean
  message: string
  title: string
  source: ImportRecord['source']
  added: boolean
  duplicate: boolean
  paperId?: string
}

const MAX_TITLE = 500
const MAX_AUTHORS = 40
const MAX_ABSTRACT = 20_000
const JUNK_TITLE =
  /^(search|search results|检索结果|检索|高级检索|数据库导航|数据库列表|home|首页|登录|log in|sign in|web of science|sciencedirect|中国知网|万方数据|维普期刊|wiley online library|acs publications)$/i
const TITLE_SUFFIX =
  /\s*[|–-]\s*(ScienceDirect|Web of Science|Wiley Online Library|ACS Publications|RSC Publishing|IEEE Xplore|CNKI|中国知网|万方数据|维普期刊|SpringerLink|Taylor & Francis Online)\s*$/i

function cleanText(value: unknown, max: number): string {
  if (typeof value !== 'string') return ''
  return value
    .replace(/<[^>]*>/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, max)
}

function cleanTitle(value: unknown): string {
  return cleanText(value, MAX_TITLE).replace(TITLE_SUFFIX, '').trim()
}

function cleanAuthors(value: CampusArticlePayload['authors']): string[] {
  const list = Array.isArray(value)
    ? value
    : typeof value === 'string'
      ? value.split(/\s*[;,]\s*|\s+and\s+/i)
      : []
  const seen = new Set<string>()
  const authors: string[] = []
  for (const item of list) {
    const name = cleanText(item, 200)
    if (!name) continue
    const key = name.toLowerCase()
    if (seen.has(key)) continue
    seen.add(key)
    authors.push(name)
    if (authors.length >= MAX_AUTHORS) break
  }
  return authors
}

function parseYear(value: CampusArticlePayload['year']): number | null {
  if (typeof value === 'number' && Number.isFinite(value)) {
    const year = Math.trunc(value)
    return year >= 1800 && year <= 2100 ? year : null
  }
  const match = String(value ?? '').match(/(?:18|19|20|21)\d{2}/)
  if (!match) return null
  const year = Number.parseInt(match[0], 10)
  return year >= 1800 && year <= 2100 ? year : null
}

function normalizeDoi(value: unknown): string | null {
  const text = String(value ?? '')
    .trim()
    .replace(/^https?:\/\/(?:dx\.)?doi\.org\//i, '')
    .replace(/^doi:\s*/i, '')
  const match = text.match(/10\.\d{4,9}\/[-._;()/:A-Z0-9]+/i)
  return match ? match[0].replace(/[.,;)\]}]+$/, '').toLowerCase() : null
}

function normalizeUrl(value: unknown): string | null {
  if (typeof value !== 'string' || !/^https?:\/\//i.test(value.trim())) return null
  try {
    return new URL(value.trim()).toString()
  } catch {
    return null
  }
}

export function articleToImportRecord(
  payload: CampusArticlePayload | null | undefined,
  page: { url: string; title: string },
  source: ImportRecord['source']
): ImportRecord | null {
  if (!payload || typeof payload !== 'object') return null
  if (payload.title !== undefined && !cleanTitle(payload.title)) return null
  const title = cleanTitle(payload.title) || cleanTitle(page.title)
  if (!title || title.length < 4 || JUNK_TITLE.test(title)) return null
  const authors = cleanAuthors(payload.authors)
  const year = parseYear(payload.year)
  const doi = normalizeDoi(payload.doi)
  const url = normalizeUrl(payload.url) ?? normalizeUrl(page.url)
  const abstract = cleanText(payload.abstract, MAX_ABSTRACT)
  const venue = cleanText(payload.venue, 300)
  return {
    title,
    authors,
    year,
    venue,
    doi,
    abstract,
    url,
    pdfUrl: null,
    source,
    openAccess: false,
    metadata: {
      campusPageUrl: normalizeUrl(page.url) ?? page.url,
      campusPageTitle: cleanText(page.title, 500),
      campusImportedAt: new Date().toISOString(),
      campusImport: 'click',
      manualEntry: true
    }
  }
}
