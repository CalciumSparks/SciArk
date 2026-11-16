import type {
  CampusSearchRequest,
  CampusSearchResponse,
  LiteratureSourceId,
  RawSearchResult,
  SearchRequest,
  SearchResponse,
  SearchSourceReport
} from '../shared/types'
import { queryForSource } from '../shared/queryClean'
import type { SettingsStore } from './settings'

const USER_AGENT = 'SciArk/1.0 (academic research desktop app; local-first)'
const SOURCE_TIMEOUT = 22_000

export interface CampusSearchChannel {
  search(request: CampusSearchRequest): Promise<CampusSearchResponse>
}

interface ProviderContext {
  request: SearchRequest
  limit: number
  email: string
  s2Key?: string
  openAlexKey?: string
  campusSearch?: CampusSearchChannel | null
}

interface ProviderResult {
  records: RawSearchResult[]
  warning?: string
}

interface ProviderDefinition {
  id: LiteratureSourceId
  search: (ctx: ProviderContext) => Promise<ProviderResult>
}

function stripTags(value: string): string {
  return value
    .replace(/<[^>]+>/g, ' ')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&apos;/g, "'")
    .replace(/&#x([0-9a-f]+);/gi, (_, hex: string) => String.fromCodePoint(parseInt(hex, 16)))
    .replace(/&#(\d+);/g, (_, dec: string) => String.fromCodePoint(parseInt(dec, 10)))
    .replace(/\s+/g, ' ')
    .trim()
}

function trimText(value: unknown, max = 6000): string {
  if (typeof value !== 'string') return ''
  return value.replace(/\s+/g, ' ').trim().slice(0, max)
}

function parseYear(value: unknown): number | null {
  if (typeof value === 'number' && Number.isFinite(value)) return value
  if (typeof value === 'string') {
    const match = value.match(/(19|20)\d{2}/)
    if (match) return Number(match[0])
  }
  return null
}

function normalizeDoi(value: unknown): string | null {
  if (typeof value !== 'string') return null
  return value
    .trim()
    .replace(/^https?:\/\/(dx\.)?doi\.org\//i, '')
    .replace(/^doi:\s*/i, '')
    .trim() || null
}

function cleanAuthors(value: unknown): string[] {
  if (Array.isArray(value)) {
    return value
      .map((a) => {
        if (typeof a === 'string') return a
        if (a && typeof a === 'object') {
          const rec = a as Record<string, unknown>
          return [rec.given, rec.family].filter(Boolean).join(' ').trim()
        }
        return ''
      })
      .filter(Boolean)
      .slice(0, 30)
  }
  if (typeof value === 'string') {
    return value
      .split(/[;,](?![^(]*\))/)
      .map((a) => a.trim())
      .filter(Boolean)
      .slice(0, 30)
  }
  return []
}

async function getJson<T>(url: string, init?: RequestInit, timeout = SOURCE_TIMEOUT): Promise<T> {
  const signal = AbortSignal.timeout(timeout)
  const response = await fetch(url, {
    ...init,
    signal,
    headers: {
      Accept: 'application/json',
      'User-Agent': USER_AGENT,
      ...(init?.headers ?? {})
    }
  })
  if (!response.ok) {
    const body = await response.text()
    throw new Error(`HTTP ${response.status}: ${trimText(body, 240)}`)
  }
  return (await response.json()) as T
}

function rankRecord(record: Omit<RawSearchResult, 'rank' | 'source'>, idx: number): number {
  return idx
}

async function getText(url: string, init?: RequestInit, timeout = SOURCE_TIMEOUT): Promise<string> {
  const response = await fetch(url, {
    ...init,
    signal: AbortSignal.timeout(timeout),
    headers: {
      Accept: 'text/html,application/xhtml+xml',
      'Accept-Language': 'en-US,en;q=0.9,zh-CN;q=0.8',
      'User-Agent': USER_AGENT,
      ...(init?.headers ?? {})
    }
  })
  if (!response.ok) throw new Error(`HTTP ${response.status}`)
  return response.text()
}

function scholarHtmlToRecords(html: string, limit: number): RawSearchResult[] {
  const blocks = html.split('<div class="gs_ri">').slice(1)
  const records: RawSearchResult[] = []
  for (const block of blocks.slice(0, limit)) {
    const link = block.match(/<h3 class="gs_rt"[^>]*>([\s\S]*?)<\/h3>/i)?.[1] ?? ''
    const href = link.match(/href="([^"]+)"/i)?.[1] ?? null
    const title = stripTags(link.replace(/<span[^>]*>[\s\S]*?<\/span>/gi, ''))
    if (!title) continue
    const meta = stripTags(block.match(/<div class="gs_a">([\s\S]*?)<\/div>/i)?.[1] ?? '')
    const snippet = stripTags(block.match(/<div class="gs_rs">([\s\S]*?)<\/div>/i)?.[1] ?? '')
    const year = parseYear(meta)
    const [authorPart = '', venuePart = ''] = meta.split(' - ')
    const authors = authorPart
      .split(',')
      .map((name) => name.replace(/…/g, '').trim())
      .filter((name) => name && !/^\d+$/.test(name))
      .slice(0, 20)
    records.push({
      externalId: `scholar-${records.length + 1}`,
      title,
      authors,
      year,
      venue: venuePart.split(',')[0]?.trim() ?? '',
      doi: null,
      abstract: snippet,
      url: href ? (href.startsWith('/') ? `https://scholar.google.com${href}` : href) : null,
      pdfUrl: null,
      source: 'google-scholar',
      citationCount: null,
      openAccess: false,
      type: 'journal-article',
      metadata: { scholarMeta: meta },
      rank: rankRecord({ title } as Omit<RawSearchResult, 'rank' | 'source'>, records.length)
    })
  }
  return records
}

async function searchGoogleScholar(ctx: ProviderContext): Promise<ProviderResult> {
  const params = new URLSearchParams({
    q: queryForSource('google-scholar', ctx.request.query),
    hl: 'en',
    num: String(Math.min(ctx.limit, 20)),
    as_sdt: '0,5'
  })
  const html = await getText(`https://scholar.google.com/scholar?${params.toString()}`)
  if (/Verifying\.\.\.|sgsync-verification|unusual traffic|captcha/i.test(html)) {
    return {
      records: [],
      warning: 'Google Scholar 要求人机验证。请先在校园通道或系统浏览器打开 scholar.google.com 完成验证后重试；其余来源不受影响。'
    }
  }
  return { records: scholarHtmlToRecords(html, ctx.limit) }
}

async function searchGoogleResearch(ctx: ProviderContext): Promise<ProviderResult> {
  const params = new URLSearchParams({
    search: queryForSource('google-research', ctx.request.query),
    'per-page': String(Math.min(ctx.limit, 50)),
    filter: 'institutions.id:I1291425158',
    select:
      'id,title,display_name,authorships,publication_year,primary_location,doi,abstract_inverted_index,cited_by_count,open_access,best_oa_location,type'
  })
  if (ctx.request.yearFrom) params.set('filter', `${params.get('filter')},from_publication_date:${ctx.request.yearFrom}-01-01`)
  if (ctx.request.yearTo) params.set('filter', `${params.get('filter')},to_publication_date:${ctx.request.yearTo}-12-31`)
  const data = await getJson<{
    results?: {
      id?: string
      title?: string
      display_name?: string
      authorships?: { author?: { display_name?: string } }[]
      publication_year?: number
      primary_location?: { source?: { display_name?: string } }
      doi?: string
      abstract_inverted_index?: Record<string, number[]>
      cited_by_count?: number
      open_access?: { is_oa?: boolean; oa_url?: string }
      best_oa_location?: { pdf_url?: string; landing_page_url?: string }
      type?: string
    }[]
  }>(`https://api.openalex.org/works?${params.toString()}`)
  return {
    records: (data.results ?? []).map((item, idx) => {
      const abstract = item.abstract_inverted_index
        ? Object.entries(item.abstract_inverted_index)
            .flatMap(([word, positions]) => positions.map((position) => [position, word] as const))
            .sort((a, b) => a[0] - b[0])
            .map(([, word]) => word)
            .join(' ')
            .slice(0, 6000)
        : ''
      return {
        externalId: item.id?.split('/').pop(),
        title: stripTags(item.title ?? item.display_name ?? ''),
        authors: (item.authorships ?? []).map((a) => a.author?.display_name ?? '').filter(Boolean),
        year: item.publication_year ?? null,
        venue: item.primary_location?.source?.display_name ?? '',
        doi: normalizeDoi(item.doi),
        abstract,
        url: item.best_oa_location?.landing_page_url ?? (item.id ? `https://openalex.org/${item.id.split('/').pop()}` : null),
        pdfUrl: item.best_oa_location?.pdf_url ?? null,
        source: 'google-research',
        citationCount: item.cited_by_count ?? null,
        openAccess: Boolean(item.open_access?.is_oa),
        type: item.type,
        metadata: { institution: 'Google (OpenAlex)', openAlexId: item.id },
        rank: rankRecord({ title: '' } as Omit<RawSearchResult, 'rank' | 'source'>, idx)
      }
    })
  }
}

async function searchCampusSource(
  ctx: ProviderContext,
  source: string
): Promise<ProviderResult> {
  if (!ctx.campusSearch) {
    throw new Error('校园隐藏检索仅在桌面版可用；Web 控制台暂不支持。')
  }
  const response = await ctx.campusSearch.search({
    query: ctx.request.query,
    source: source as CampusSearchRequest['source'],
    limit: ctx.limit
  })
  return {
    records: response.records,
    warning: response.warning
  }
}

function openAlexAbstract(inverted: unknown): string {  if (!inverted || typeof inverted !== 'object') return ''
  const index = inverted as Record<string, number[]>
  const positions: { word: string; pos: number }[] = []
  for (const [word, list] of Object.entries(index)) {
    if (!Array.isArray(list)) continue
    for (const pos of list) positions.push({ word, pos })
  }
  positions.sort((a, b) => a.pos - b.pos)
  return positions
    .map((p) => p.word)
    .join(' ')
    .slice(0, 8000)
}

async function searchCrossref(ctx: ProviderContext): Promise<ProviderResult> {
  const params = new URLSearchParams({
    'query.bibliographic': queryForSource('crossref', ctx.request.query),
    rows: String(ctx.limit),
    select:
      'DOI,title,author,abstract,issued,published-print,published-online,container-title,URL,link,is-referenced-by-count,license,type,publisher,volume,issue,page'
  })
  if (ctx.email) params.set('mailto', ctx.email)
  const filters: string[] = []
  if (ctx.request.yearFrom) filters.push(`from-pub-date:${ctx.request.yearFrom}-01-01`)
  if (ctx.request.yearTo) filters.push(`until-pub-date:${ctx.request.yearTo}-12-31`)
  filters.push('type:journal-article')
  if (ctx.request.openAccessOnly) filters.push('has-license:true')
  params.set('filter', filters.join(','))
  const data = await getJson<{ message?: { items?: Record<string, unknown>[] } }>(
    `https://api.crossref.org/works?${params.toString()}`
  )
  const items = data.message?.items ?? []
  return {
    records: items.map((item, idx) => {
      const dateParts =
        (item['published-print'] as { 'date-parts'?: number[][] } | undefined)?.['date-parts'] ??
        (item['published-online'] as { 'date-parts'?: number[][] } | undefined)?.['date-parts'] ??
        (item.issued as { 'date-parts'?: number[][] } | undefined)?.['date-parts']
      const links = Array.isArray(item.link) ? (item.link as Record<string, unknown>[]) : []
      const pdfLink = links.find(
        (l) => String(l['content-type'] ?? '').includes('pdf') && String(l['content-version'] ?? '') !== 'tdm'
      )
      const licenses = Array.isArray(item.license) ? (item.license as Record<string, unknown>[]) : []
      const oa = licenses.some((l) => /creativecommons|open access/i.test(String(l.URL ?? '')))
      return {
        externalId: normalizeDoi(item.DOI) ?? undefined,
        title: stripTags(Array.isArray(item.title) ? String(item.title[0] ?? '') : String(item.title ?? '')),
        authors: cleanAuthors(item.author),
        year: dateParts?.[0]?.[0] ?? null,
        venue: stripTags(Array.isArray(item['container-title']) ? String(item['container-title'][0] ?? '') : ''),
        doi: normalizeDoi(item.DOI),
        abstract: stripTags(String(item.abstract ?? '')).replace(/^Abstract\s*/i, ''),
        url: typeof item.URL === 'string' ? item.URL : null,
        pdfUrl: typeof pdfLink?.URL === 'string' ? pdfLink.URL : null,
        source: 'crossref',
        citationCount: typeof item['is-referenced-by-count'] === 'number' ? item['is-referenced-by-count'] : null,
        openAccess: oa,
        type: trimText(item.type, 80),
        metadata: {
          publisher: item.publisher,
          volume: item.volume,
          issue: item.issue,
          page: item.page,
          license: licenses.map((l) => l.URL).filter(Boolean)
        },
        rank: rankRecord({ title: '' } as Omit<RawSearchResult, 'rank' | 'source'>, idx)
      }
    })
  }
}

async function searchEuropePmc(ctx: ProviderContext): Promise<ProviderResult> {
  const params = new URLSearchParams({
    query: ctx.request.query,
    format: 'json',
    pageSize: String(ctx.limit),
    resultType: 'core',
    synonym: 'true'
  })
  if (ctx.request.yearFrom || ctx.request.yearTo) {
    params.set(
      'query',
      `${ctx.request.query} AND (FIRST_PDATE:[${ctx.request.yearFrom ?? 1900}-01-01 TO ${ctx.request.yearTo ?? 2100}-12-31])`
    )
  }
  if (ctx.request.openAccessOnly) params.set('query', `${params.get('query')} AND OPEN_ACCESS:Y`)
  if (ctx.request.language === 'en') params.set('query', `${params.get('query')} AND LANG:eng`)
  const data = await getJson<{
    resultList?: {
      result?: {
        id?: string
        source?: string
        pmid?: string
        pmcid?: string
        doi?: string
        title?: string
        authorString?: string
        authorList?: { author?: { fullName?: string }[] }
        pubYear?: string
        journalTitle?: string
        abstractText?: string
        citedByCount?: number
        isOpenAccess?: string
        fullTextUrlList?: { fullTextUrl?: { availability?: string; documentStyle?: string; url?: string }[] }
        pubTypeList?: { pubType?: string[] }
      }[]
    }
  }>(`https://www.ebi.ac.uk/europepmc/webservices/rest/search?${params.toString()}`)
  const items = data.resultList?.result ?? []
  return {
    records: items.map((item, idx) => {
      const pmcid = item.pmcid || ''
      const links = item.fullTextUrlList?.fullTextUrl ?? []
      const pdf = links.find((l) => l.documentStyle === 'pdf' && /open access|free/i.test(l.availability ?? ''))
      return {
        externalId: pmcid || item.id || undefined,
        title: stripTags(item.title ?? ''),
        authors: cleanAuthors(
          item.authorList?.author?.map((a) => a.fullName ?? '').filter(Boolean) ?? item.authorString ?? []
        ),
        year: parseYear(item.pubYear),
        venue: stripTags(item.journalTitle ?? ''),
        doi: normalizeDoi(item.doi),
        abstract: stripTags(item.abstractText ?? ''),
        url: pmcid
          ? `https://europepmc.org/article/PMC/${pmcid.replace(/^PMC/i, '')}`
          : `https://europepmc.org/article/${item.source ?? 'MED'}/${item.id ?? ''}`,
        pdfUrl: typeof pdf?.url === 'string' ? pdf.url : pmcid ? `https://europepmc.org/articles/${pmcid}?pdf=render` : null,
        source: 'europepmc',
        citationCount: typeof item.citedByCount === 'number' ? item.citedByCount : null,
        openAccess: item.isOpenAccess === 'Y',
        type: item.pubTypeList?.pubType?.[0],
        metadata: { pmid: item.pmid, pmcid, journal: item.journalTitle },
        rank: rankRecord({ title: '' } as Omit<RawSearchResult, 'rank' | 'source'>, idx)
      }
    })
  }
}

function escapeXml(value: string): string {
  return value.replace(/[<>&'"]/g, (c) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', "'": '&apos;', '"': '&quot;' })[c] ?? c)
}

async function searchArxiv(ctx: ProviderContext): Promise<ProviderResult> {
  const searchQuery = queryForSource('arxiv', ctx.request.query)
  const params = new URLSearchParams({
    search_query: searchQuery,
    start: '0',
    max_results: String(ctx.limit),
    sortBy: 'relevance',
    sortOrder: 'descending'
  })
  const response = await fetch(`https://export.arxiv.org/api/query?${params.toString()}`, {
    signal: AbortSignal.timeout(SOURCE_TIMEOUT),
    headers: { 'User-Agent': USER_AGENT, Accept: 'application/atom+xml' }
  })
  if (!response.ok) {
    if (response.status === 429) {
      throw new Error('arXiv 暂限流（HTTP 429）。请稍后重试；其余来源不受影响。')
    }
    throw new Error(`HTTP ${response.status}`)
  }
  const xml = await response.text()
  const entries = xml.match(/<entry>[\s\S]*?<\/entry>/g) ?? []
  const records = entries.map((entry, idx) => {
    const pick = (tag: string): string => {
      const match = entry.match(new RegExp(`<${tag}[^>]*>([\\s\\S]*?)</${tag}>`))
      return match ? stripTags(match[1]) : ''
    }
    const authors = Array.from(entry.matchAll(/<author>[\s\S]*?<name>([\s\S]*?)<\/name>[\s\S]*?<\/author>/g)).map((m) =>
      stripTags(m[1])
    )
    const id = pick('id')
    const published = pick('published')
    const pdfMatch = entry.match(/<link[^>]*title="pdf"[^>]*href="([^"]+)"/)
    return {
      externalId: id.split('/abs/')[1] || undefined,
      title: pick('title'),
      authors,
      year: parseYear(published),
      venue: pick('journal_ref') || 'arXiv',
      doi: normalizeDoi(pick('doi')),
      abstract: pick('summary'),
      url: id || null,
      pdfUrl: pdfMatch?.[1]?.replace('http://', 'https://') ?? null,
      source: 'arxiv' as const,
      citationCount: null,
      openAccess: true,
      type: 'preprint',
      metadata: { primaryCategory: pick('arxiv:primary_category') },
      rank: rankRecord({ title: '' } as Omit<RawSearchResult, 'rank' | 'source'>, idx)
    }
  })
  return { records }
}

async function searchOpenAlex(ctx: ProviderContext): Promise<ProviderResult> {
  const params = new URLSearchParams({
    search: queryForSource('openalex', ctx.request.query),
    'per-page': String(ctx.limit),
    select:
      'id,title,display_name,authorships,publication_year,primary_location,doi,abstract_inverted_index,cited_by_count,open_access,best_oa_location,type,language,primary_topic'
  })
  if (ctx.email) params.set('mailto', ctx.email)
  if (ctx.openAlexKey) params.set('api_key', ctx.openAlexKey)
  const filters: string[] = ['type:article']
  if (ctx.request.yearFrom) filters.push(`from_publication_date:${ctx.request.yearFrom}-01-01`)
  if (ctx.request.yearTo) filters.push(`to_publication_date:${ctx.request.yearTo}-12-31`)
  if (ctx.request.openAccessOnly) filters.push('is_oa:true')
  params.set('filter', filters.join(','))
  const data = await getJson<{
    results?: {
      id?: string
      title?: string
      display_name?: string
      authorships?: { author?: { display_name?: string } }[]
      publication_year?: number
      primary_location?: { source?: { display_name?: string }; landing_page_url?: string }
      doi?: string
      abstract_inverted_index?: Record<string, number[]>
      cited_by_count?: number
      open_access?: { is_oa?: boolean; oa_url?: string }
      best_oa_location?: { pdf_url?: string; landing_page_url?: string }
      type?: string
      primary_topic?: { display_name?: string }
    }[]
  }>(`https://api.openalex.org/works?${params.toString()}`)
  const results = data.results ?? []
  return {
    records: results.map((item, idx) => ({
      externalId: item.id?.replace('https://openalex.org/', ''),
      title: stripTags(item.title || item.display_name || ''),
      authors: (item.authorships ?? []).map((a) => a.author?.display_name ?? '').filter(Boolean),
      year: item.publication_year ?? null,
      venue: item.primary_location?.source?.display_name ?? '',
      doi: normalizeDoi(item.doi),
      abstract: openAlexAbstract(item.abstract_inverted_index),
      url: item.primary_location?.landing_page_url ?? item.best_oa_location?.landing_page_url ?? item.id ?? null,
      pdfUrl: item.best_oa_location?.pdf_url ?? item.open_access?.oa_url ?? null,
      source: 'openalex',
      citationCount: item.cited_by_count ?? null,
      openAccess: Boolean(item.open_access?.is_oa),
      type: item.type,
      metadata: { topic: item.primary_topic?.display_name },
      rank: rankRecord({ title: '' } as Omit<RawSearchResult, 'rank' | 'source'>, idx)
    }))
  }
}

async function searchSemanticScholar(ctx: ProviderContext): Promise<ProviderResult> {
  const params = new URLSearchParams({
    query: queryForSource('semanticscholar', ctx.request.query),
    limit: String(Math.min(ctx.limit, 100)),
    fields: 'title,abstract,year,venue,authors,externalIds,openAccessPdf,citationCount,url,isOpenAccess,publicationTypes'
  })
  if (ctx.request.yearFrom || ctx.request.yearTo) {
    params.set('year', `${ctx.request.yearFrom ?? 1900}-${ctx.request.yearTo ?? 2100}`)
  }
  if (ctx.request.openAccessOnly) params.set('openAccessPdf', '')
  const headers: Record<string, string> = {}
  if (ctx.s2Key) headers['x-api-key'] = ctx.s2Key
  let data: {
    data?: {
      paperId?: string
      title?: string
      abstract?: string
      year?: number
      venue?: string
      authors?: { name?: string }[]
      externalIds?: { DOI?: string; ArXiv?: string }
      openAccessPdf?: { url?: string }
      citationCount?: number
      url?: string
      isOpenAccess?: boolean
      publicationTypes?: string[]
    }[]
  }
  try {
    data = await getJson<typeof data>(`https://api.semanticscholar.org/graph/v1/paper/search?${params.toString()}`, {
      headers
    })
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error)
    if (/429|too many requests/i.test(message)) {
      return {
        records: [],
        warning: 'Semantic Scholar 暂限流（HTTP 429）。请稍后重试，或在设置中配置 Semantic Scholar API Key；其余来源不受影响。'
      }
    }
    throw error
  }
  const results = data.data ?? []
  return {
    records: results.map((item, idx) => ({
      externalId: item.paperId,
      title: stripTags(item.title ?? ''),
      authors: (item.authors ?? []).map((a) => a.name ?? '').filter(Boolean),
      year: item.year ?? null,
      venue: item.venue ?? '',
      doi: normalizeDoi(item.externalIds?.DOI),
      abstract: item.abstract ?? '',
      url: item.url ?? (item.paperId ? `https://www.semanticscholar.org/paper/${item.paperId}` : null),
      pdfUrl: item.openAccessPdf?.url ?? null,
      source: 'semanticscholar',
      citationCount: item.citationCount ?? null,
      openAccess: Boolean(item.isOpenAccess),
      type: item.publicationTypes?.[0],
      metadata: { arxivId: item.externalIds?.ArXiv },
      rank: rankRecord({ title: '' } as Omit<RawSearchResult, 'rank' | 'source'>, idx)
    }))
  }
}

async function searchDoaj(ctx: ProviderContext): Promise<ProviderResult> {
  const query = queryForSource('doaj', ctx.request.query)
  const params = new URLSearchParams({ pageSize: String(Math.min(ctx.limit, 100)) })
  const data = await getJson<{
    results?: {
      id?: string
      bibjson?: {
        title?: string
        author?: { name?: string }[]
        year?: string
        journal?: { title?: string; publisher?: string }
        identifier?: { type?: string; id?: string }[]
        abstract?: string
        link?: { type?: string; url?: string }[]
        keywords?: string[]
      }
    }[]
  }>(`https://doaj.org/api/v3/search/articles/${encodeURIComponent(query)}?${params.toString()}`)
  const results = data.results ?? []
  return {
    records: results.map((item, idx) => {
      const bib = item.bibjson ?? {}
      const doi = bib.identifier?.find((i) => (i.type ?? '').toLowerCase() === 'doi')?.id
      const links = bib.link ?? []
      const fulltext = links.find((l) => (l.type ?? '').toLowerCase() === 'fulltext')
      const pdf = links.find((l) => (l.url ?? '').toLowerCase().endsWith('.pdf'))
      return {
        externalId: item.id,
        title: stripTags(bib.title ?? ''),
        authors: (bib.author ?? []).map((a) => a.name ?? '').filter(Boolean),
        year: parseYear(bib.year),
        venue: bib.journal?.title ?? '',
        doi: normalizeDoi(doi),
        abstract: stripTags(bib.abstract ?? ''),
        url: fulltext?.url ?? null,
        pdfUrl: pdf?.url ?? null,
        source: 'doaj',
        citationCount: null,
        openAccess: true,
        type: 'journal-article',
        metadata: { publisher: bib.journal?.publisher, keywords: bib.keywords },
        rank: rankRecord({ title: '' } as Omit<RawSearchResult, 'rank' | 'source'>, idx)
      }
    })
  }
}

async function searchPubMed(ctx: ProviderContext): Promise<ProviderResult> {
  const base = 'https://eutils.ncbi.nlm.nih.gov/entrez/eutils'
  const common = new URLSearchParams({ db: 'pubmed', tool: 'SciArk', email: ctx.email || 'sciark@example.invalid' })
  const term = ctx.request.query
  const esearchParams = new URLSearchParams(common)
  esearchParams.set('term', term)
  esearchParams.set('retmode', 'json')
  esearchParams.set('retmax', String(ctx.limit))
  esearchParams.set('sort', 'relevance')
  const esearch = await getJson<{ esearchresult?: { idlist?: string[] } }>(`${base}/esearch.fcgi?${esearchParams.toString()}`)
  const ids = esearch.esearchresult?.idlist ?? []
  if (!ids.length) return { records: [] }
  const summaryParams = new URLSearchParams(common)
  summaryParams.set('id', ids.join(','))
  summaryParams.set('retmode', 'json')
  const summary = await getJson<{
    result?: Record<
      string,
      {
        title?: string
        authors?: { name?: string }[]
        pubdate?: string
        source?: string
        volume?: string
        issue?: string
        pages?: string
        articleids?: { idtype?: string; value?: string }[]
        pubtype?: string[]
        abstract?: string
      }
    >
  }>(`${base}/esummary.fcgi?${summaryParams.toString()}`)
  // Fetch abstracts once for all ids.
  const fetchParams = new URLSearchParams(common)
  fetchParams.set('id', ids.join(','))
  fetchParams.set('retmode', 'xml')
  let abstracts: Record<string, string> = {}
  try {
    const xmlResponse = await fetch(`${base}/efetch.fcgi?${fetchParams.toString()}`, {
      signal: AbortSignal.timeout(SOURCE_TIMEOUT),
      headers: { 'User-Agent': USER_AGENT, Accept: 'application/xml' }
    })
    if (xmlResponse.ok) {
      const xml = await xmlResponse.text()
      abstracts = {}
      const articles = xml.split(/<PubmedArticle>/).slice(1)
      for (const article of articles) {
        const pmid = article.match(/<PMID[^>]*>(\d+)<\/PMID>/)?.[1]
        if (!pmid) continue
        const abstractParts = Array.from(article.matchAll(/<AbstractText[^>]*>([\s\S]*?)<\/AbstractText>/g)).map((m) =>
          stripTags(m[1])
        )
        abstracts[pmid] = abstractParts.join(' ').slice(0, 8000)
      }
    }
  } catch {
    abstracts = {}
  }
  return {
    records: ids
      .map((id, idx) => {
        const item = summary.result?.[id]
        if (!item) return null
        const articleIds = item.articleids ?? []
        const pmcid = articleIds.find((a) => a.idtype === 'pmc')?.value
        const doi = articleIds.find((a) => a.idtype === 'doi')?.value
        const authors = (item.authors ?? []).map((a) => a.name ?? '')
        return {
          externalId: id,
          title: stripTags(item.title ?? ''),
          authors,
          year: parseYear(item.pubdate),
          venue: item.source ?? '',
          doi: normalizeDoi(doi),
          abstract: abstracts[id] ?? '',
          url: `https://pubmed.ncbi.nlm.nih.gov/${id}/`,
          pdfUrl: pmcid ? `https://pmc.ncbi.nlm.nih.gov/articles/${pmcid}/pdf/` : null,
          source: 'pubmed' as const,
          citationCount: null,
          openAccess: Boolean(pmcid),
          type: item.pubtype?.[0],
          metadata: { pmid: id, pmcid, volume: item.volume, issue: item.issue, pages: item.pages },
          rank: rankRecord({ title: '' } as Omit<RawSearchResult, 'rank' | 'source'>, idx)
        }
      })
      .filter(Boolean) as RawSearchResult[]
  }
}

const PROVIDERS: Partial<Record<LiteratureSourceId, ProviderDefinition>> = {
  crossref: { id: 'crossref', search: searchCrossref },
  europepmc: { id: 'europepmc', search: searchEuropePmc },
  arxiv: { id: 'arxiv', search: searchArxiv },
  pubmed: { id: 'pubmed', search: searchPubMed },
  openalex: { id: 'openalex', search: searchOpenAlex },
  doaj: { id: 'doaj', search: searchDoaj },
  'google-scholar': { id: 'google-scholar', search: searchGoogleScholar },
  'google-research': { id: 'google-research', search: searchGoogleResearch },
  'campus-cnki': { id: 'campus-cnki', search: (ctx) => searchCampusSource(ctx, 'cnki') },
  'campus-wanfang': { id: 'campus-wanfang', search: (ctx) => searchCampusSource(ctx, 'wanfang') },
  'campus-scholar': { id: 'campus-scholar', search: (ctx) => searchCampusSource(ctx, 'scholar') },
  semanticscholar: { id: 'semanticscholar', search: searchSemanticScholar }
}

function normalizeTitleKey(title: string): string {
  return title
    .toLowerCase()
    .replace(/&amp;/g, 'and')
    .replace(/[\s\u3000]+/g, ' ')
    .replace(/[^\p{L}\p{N} ]/gu, '')
    .trim()
}

function mergeRecords(primary: RawSearchResult, secondary: RawSearchResult): RawSearchResult {
  return {
    ...primary,
    title: primary.title || secondary.title,
    authors: primary.authors.length ? primary.authors : secondary.authors,
    year: primary.year ?? secondary.year,
    venue: primary.venue || secondary.venue,
    doi: primary.doi ?? secondary.doi,
    abstract: primary.abstract.length >= secondary.abstract.length ? primary.abstract : secondary.abstract,
    url: primary.url ?? secondary.url,
    pdfUrl: primary.pdfUrl ?? secondary.pdfUrl,
    citationCount: primary.citationCount ?? secondary.citationCount,
    openAccess: primary.openAccess || secondary.openAccess,
    metadata: { ...(secondary.metadata ?? {}), ...(primary.metadata ?? {}) }
  }
}

export function dedupeRecords(records: RawSearchResult[]): { records: RawSearchResult[]; duplicates: number } {
  const byDoi = new Map<string, number>()
  const byTitle = new Map<string, number>()
  const merged: RawSearchResult[] = []
  let duplicates = 0
  for (const record of records) {
    if (!record.title?.trim()) continue
    const doi = normalizeDoi(record.doi ?? '')?.toLowerCase()
    const title = normalizeTitleKey(record.title)
    const existingIndex = (doi ? byDoi.get(doi) : undefined) ?? byTitle.get(title)
    if (existingIndex !== undefined && merged[existingIndex]) {
      merged[existingIndex] = mergeRecords(merged[existingIndex], record)
      duplicates++
      if (doi) byDoi.set(doi, existingIndex)
      if (title) byTitle.set(title, existingIndex)
      continue
    }
    const idx = merged.push(record) - 1
    if (doi) byDoi.set(doi, idx)
    if (title) byTitle.set(title, idx)
  }
  return { records: merged, duplicates }
}

function relevanceScore(record: RawSearchResult, index: number): number {
  const year = record.year ?? 0
  const recency = year ? Math.max(0, 1 - Math.max(0, new Date().getFullYear() - year) / 30) : 0.2
  const citations = record.citationCount ? Math.log10(record.citationCount + 1) / 6 : 0
  const oa = record.openAccess ? 0.06 : 0
  return recency * 0.12 + citations * 0.16 + oa + Math.max(0, 0.75 - index * 0.012)
}

export class LiteratureService {
  private settings: SettingsStore
  private campusSearch: CampusSearchChannel | null

  constructor(settings: SettingsStore, campusSearch: CampusSearchChannel | null = null) {
    this.settings = settings
    this.campusSearch = campusSearch
  }

  async search(request: SearchRequest): Promise<SearchResponse> {
    const started = Date.now()
    const query = (request.query ?? '').trim()
    if (!query || query.length < 2) {
      return { results: [], reports: [], query, tookMs: 0, totalBeforeDedupe: 0, duplicatesRemoved: 0 }
    }
    const allSettings = this.settings.getAll()
    const secrets = this.settings.getSecrets()
    const sources = Array.from(
      new Set(
        (request.sources?.length ? request.sources : allSettings.literature.enabledSources).filter(
          (s): s is LiteratureSourceId =>
            Object.prototype.hasOwnProperty.call(PROVIDERS, s) || String(s).startsWith('campus-')
        )
      )
    ) as LiteratureSourceId[]
    const limit = Math.min(50, Math.max(5, request.limit ?? allSettings.literature.maxResultsPerSource))
    const ctx: ProviderContext = {
      request,
      limit,
      email: allSettings.literature.contactEmail,
      s2Key: secrets.semanticScholarApiKey,
      openAlexKey: secrets.openAlexApiKey,
      campusSearch: this.campusSearch
    }
    const reports: SearchSourceReport[] = []
    const batches = await Promise.all(
      sources.map(async (source) => {
        const t0 = Date.now()
        try {
          const provider =
            PROVIDERS[source] ??
            ({ id: source, search: (providerCtx: ProviderContext) => searchCampusSource(providerCtx, source) } as ProviderDefinition)
          const result = await provider.search(ctx)
          const records = result.records.filter((r) => r.title.trim())
          reports.push({
            source,
            status: records.length ? 'ok' : 'empty',
            count: records.length,
            ms: Date.now() - t0,
            message: result.warning
          })
          return records
        } catch (error) {
          reports.push({
            source,
            status: 'error',
            count: 0,
            ms: Date.now() - t0,
            message: (error as Error).message.replace(/^HTTP \d+:\s*/, '')
          })
          return [] as RawSearchResult[]
        }
      })
    )
    const flat = batches.flat()
    const { records, duplicates } = dedupeRecords(flat)
    const ranked = records
      .map((record, index) => ({ record, score: relevanceScore(record, index) }))
      .sort((a, b) => b.score - a.score)
      .map(({ record }) => record)
      .slice(0, Math.min(160, limit * Math.max(3, sources.length)))
    return {
      results: ranked,
      reports: reports.sort((a, b) => sources.indexOf(a.source) - sources.indexOf(b.source)),
      query,
      tookMs: Date.now() - started,
      totalBeforeDedupe: flat.length,
      duplicatesRemoved: duplicates
    }
  }

  async lookupDoi(doi: string): Promise<RawSearchResult | null> {
    const normalized = normalizeDoi(doi)
    if (!normalized) return null
    const data = await getJson<{
      message?: {
        DOI?: string
        title?: string[]
        author?: { given?: string; family?: string }[]
        issued?: { 'date-parts'?: number[][] }
        'container-title'?: string[]
        abstract?: string
        URL?: string
        link?: { URL?: string; 'content-type'?: string }[]
        'is-referenced-by-count'?: number
        license?: { URL?: string }[]
        type?: string
      }
    }>(`https://api.crossref.org/works/${encodeURIComponent(normalized)}`)
    const item = data.message
    if (!item) return null
    const links = item.link ?? []
    const pdf = links.find((l) => (l['content-type'] ?? '').includes('pdf'))
    const licenses = item.license ?? []
    return {
      externalId: normalized,
      title: stripTags(Array.isArray(item.title) ? item.title[0] ?? '' : ''),
      authors: (item.author ?? []).map((a) => [a.given, a.family].filter(Boolean).join(' ')),
      year: item.issued?.['date-parts']?.[0]?.[0] ?? null,
      venue: stripTags(item['container-title']?.[0] ?? ''),
      doi: normalized,
      abstract: stripTags(item.abstract ?? ''),
      url: item.URL ?? `https://doi.org/${normalized}`,
      pdfUrl: pdf?.URL ?? null,
      source: 'crossref',
      citationCount: item['is-referenced-by-count'] ?? null,
      openAccess: licenses.length > 0,
      type: item.type,
      metadata: { resolvedFromDoi: true },
      rank: 0
    }
  }
}


