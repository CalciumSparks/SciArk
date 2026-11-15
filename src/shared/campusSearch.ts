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

export function campusSearchLabel(source: CampusSearchSource | string): string {
  return CAMPUS_SEARCH_LABELS[source] ?? String(source)
}

export function buildCampusSearchUrl(source: CampusSearchSource | string, query: string, limit = 10): string {
  const q = query.trim().slice(0, 300)
  if (source === 'cnki') {
    return `https://kns.cnki.net/kns8s/defaultresult/index?kw=${encodeURIComponent(q)}&korder=SU`
  }
  if (source === 'wanfang') {
    return `https://s.wanfangdata.com.cn/paper?q=${encodeURIComponent(q)}`
  }
  if (source === 'scholar') {
    return `https://scholar.google.com/scholar?hl=zh-CN&num=${Math.min(20, Math.max(5, limit))}&q=${encodeURIComponent(q)}`
  }
  const match = /^campus-db-(\d+)$/.exec(String(source))
  if (match) {
    const database = CAMPUS_DATABASES[Number(match[1]) - 1]
    if (database?.searchUrl) return database.searchUrl.replace('{q}', encodeURIComponent(q))
  }
  return ''
}

export function looksLikeCampusLoginPage(url: string, body: string): boolean {
  if (/login|passport|signin|sso|authserver/i.test(url)) return true
  return /(请输入验证码|人机验证|安全验证|滑块验证|访问过于频繁|verify you are human|captcha)/i.test(body)
}
