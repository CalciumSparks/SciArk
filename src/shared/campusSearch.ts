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
  const normalized = normalizeCampusSearchSource(source) ?? source
  const q = query.trim().slice(0, 300)
  const template = templates[normalized]?.trim()
  if (template) {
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
    if (database?.searchUrl) return database.searchUrl.replace('{q}', encodeURIComponent(q))
  }
  return ''
}

/**
 * Match the currently open campus window to a searchable source. WebVPN URLs
 * often hide the target host, so the page title is part of the signal.
 */
export function campusPageSource(url: string, title: string): CampusSearchSource | null {
  const text = `${url} ${title}`.toLowerCase()
  if (/cnki\.net|kns\.cnki|中国知网|知网/.test(`${url} ${title}`)) return 'cnki'
  if (/wanfangdata|万方/.test(`${url} ${title}`)) return 'wanfang'
  if (/scholar\.google|google\s*scholar/.test(text)) return 'scholar'
  return null
}

export function campusSearchTemplateMissingQuery(template: string): boolean {
  return Boolean(template.trim()) && !/\{q\}/i.test(template)
}

export function looksLikeCampusLoginPage(url: string, body: string): boolean {
  if (/login|passport|signin|sso|authserver/i.test(url)) return true
  return /(请输入验证码|人机验证|安全验证|滑块验证|访问过于频繁|verify you are human|captcha)/i.test(body)
}
