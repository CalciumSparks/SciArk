import type { CampusSearchSource } from './types'
import { CAMPUS_DATABASES } from './sources'

export const CAMPUS_SEARCH_LABELS: Record<string, string> = {
  cnki: '中国知网',
  wanfang: '万方',
  scholar: 'Google Scholar'
}

for (const [index, database] of CAMPUS_DATABASES.entries()) {
  CAMPUS_SEARCH_LABELS[`campus-db-${index + 1}`] = database.name
}

/**
 * Accept both the short campus-search names (`cnki`, `wanfang`, `scholar`),
 * the literature-source ids (`campus-cnki`), and `campus-db-N`.
 */
export function normalizeCampusSearchSource(value: string): CampusSearchSource | null {
  const source = String(value ?? '').trim()
  if (source === 'cnki' || source === 'wanfang' || source === 'scholar') return source
  if (source === 'campus-cnki') return 'cnki'
  if (source === 'campus-wanfang') return 'wanfang'
  if (source === 'campus-scholar') return 'scholar'
  const match = /^campus-db-(\d+)$/.exec(source)
  if (match) {
    const index = Number(match[1])
    if (index >= 1 && index <= CAMPUS_DATABASES.length) return `campus-db-${index}`
  }
  return null
}

export function campusSearchLabel(source: CampusSearchSource | string): string {
  const normalized = normalizeCampusSearchSource(source)
  return CAMPUS_SEARCH_LABELS[normalized ?? String(source)] ?? String(source)
}

function legacyCampusDatabase(source: 'cnki' | 'wanfang'): CampusSearchSource {
  const pattern = source === 'cnki' ? /cnki|中国知网/i : /万方|wanfang/i
  const index = CAMPUS_DATABASES.findIndex((database) => pattern.test(database.name))
  return (index >= 0 ? `campus-db-${index + 1}` : source) as CampusSearchSource
}

function templateForSource(
  source: CampusSearchSource,
  templates: Record<string, string>
): string | undefined {
  const direct = templates[source]?.trim()
  if (direct) return direct
  if (source === 'cnki' || source === legacyCampusDatabase('cnki')) {
    return templates.cnki?.trim() || templates[legacyCampusDatabase('cnki')]?.trim()
  }
  if (source === 'wanfang' || source === legacyCampusDatabase('wanfang')) {
    return templates.wanfang?.trim() || templates[legacyCampusDatabase('wanfang')]?.trim()
  }
  return undefined
}

export function campusSearchTemplate(
  source: CampusSearchSource | string,
  templates: Record<string, string> = {}
): string {
  const normalized = normalizeCampusSearchSource(source)
  const template = normalized ? templateForSource(normalized, templates) ?? '' : ''
  return /\{q\}/i.test(template) ? template : ''
}

export function normalizeCampusSearchUrls(input: unknown): Record<string, string> {
  if (!input || typeof input !== 'object' || Array.isArray(input)) return {}
  const result: Record<string, string> = {}
  for (const [rawKey, rawValue] of Object.entries(input as Record<string, unknown>)) {
    const key = normalizeCampusSearchSource(rawKey)
    if (!key || typeof rawValue !== 'string') continue
    const value = rawValue.trim().slice(0, 3000)
    if (!/^https?:\/\//i.test(value)) continue
    result[key] = value
  }
  return result
}

export function buildCampusSearchUrl(
  source: CampusSearchSource | string,
  query: string,
  limit = 10,
  templates: Record<string, string> = {}
): string {
  const normalized = (normalizeCampusSearchSource(source) ?? source) as CampusSearchSource
  const q = query.trim().slice(0, 300)
  const template = templateForSource(normalized, templates)
  if (template && /\{q\}/i.test(template)) {
    return template
      .replace(/\{q\}/gi, encodeURIComponent(q))
      .replace(/\{limit\}/gi, String(Math.min(20, Math.max(5, limit))))
  }
  if (normalized === 'cnki') {
    return `https://kns.cnki.net/kns8s/defaultresult/index?kw=${encodeURIComponent(q)}&korder=SU`
  }
  if (normalized === 'wanfang') {
    return `https://s.wanfangdata.com.cn/paper?q=${encodeURIComponent(q)}`
  }
  if (normalized === 'scholar') {
    return `https://scholar.google.com/scholar?hl=zh-CN&num=${Math.min(20, Math.max(5, limit))}&q=${encodeURIComponent(q)}`
  }
  const match = /^campus-db-(\d+)$/.exec(String(normalized))
  if (match) {
    const database = CAMPUS_DATABASES[Number(match[1]) - 1]
    if (database?.searchUrl && /\{q\}/i.test(database.searchUrl)) {
      return database.searchUrl
        .replace(/\{q\}/gi, encodeURIComponent(q))
        .replace(/\{limit\}/gi, String(Math.min(20, Math.max(5, limit))))
    }
  }
  return ''
}

/**
 * Match the currently open campus window to a searchable source. WebVPN URLs
 * often hide the target host, so the page title is part of the signal.
 */
export function campusPageSource(url: string, title: string): CampusSearchSource | null {
  const text = `${url} ${title}`.toLowerCase()
  if (/scholar\.google|google\s*scholar/.test(text)) return 'scholar'
  for (const [index, database] of CAMPUS_DATABASES.entries()) {
    const patterns = database.pagePatterns ?? [database.name]
    if (patterns.some((pattern) => pattern.trim() && text.includes(pattern.trim().toLowerCase()))) {
      return `campus-db-${index + 1}` as CampusSearchSource
    }
  }
  return null
}

/** The platform's built-in search page, without a query placeholder. */
export function campusSearchEntryUrl(source: CampusSearchSource | string): string {
  const normalized = normalizeCampusSearchSource(source)
  if (!normalized) return ''
  if (normalized === 'cnki') return 'https://kns.cnki.net/kns8s/defaultresult/index'
  if (normalized === 'wanfang') return 'https://s.wanfangdata.com.cn/paper'
  if (normalized === 'scholar') return 'https://scholar.google.com/'
  const match = /^campus-db-(\d+)$/.exec(String(normalized))
  if (!match) return ''
  const database = CAMPUS_DATABASES[Number(match[1]) - 1]
  if (!database) return ''
  return (database.searchUrl || database.url)
    .replace(/\{q\}/gi, '')
    .replace(/\{limit\}/gi, '10')
}

/** Treat the short CNKI/Wanfang aliases and their campus-db ids as the same page. */
export function campusPageMatches(
  requested: CampusSearchSource | string,
  detected: CampusSearchSource | string | null
): boolean {
  if (!detected) return false
  const a = normalizeCampusSearchSource(requested)
  const b = normalizeCampusSearchSource(detected)
  if (!a || !b) return false
  if (a === b) return true
  return (
    (a === 'cnki' && b === legacyCampusDatabase('cnki')) ||
    (b === 'cnki' && a === legacyCampusDatabase('cnki')) ||
    (a === 'wanfang' && b === legacyCampusDatabase('wanfang')) ||
    (b === 'wanfang' && a === legacyCampusDatabase('wanfang'))
  )
}

/** Whether a source can run an automatic query or requires opening its portal page. */
export function campusSearchAccess(
  source: CampusSearchSource | string,
  templates: Record<string, string> = {}
): 'auto' | 'manual' {
  return buildCampusSearchUrl(source, 'query', 10, templates) ? 'auto' : 'manual'
}

export function campusSearchTemplateMissingQuery(template: string): boolean {
  return Boolean(template.trim()) && !/\{q\}/i.test(template)
}

export function looksLikeCampusLoginPage(url: string, body: string): boolean {
  if (/login|passport|signin|sso|authserver/i.test(url)) return true
  return /(请输入验证码|人机验证|安全验证|滑块验证|访问过于频繁|verify you are human|captcha)/i.test(body)
}
