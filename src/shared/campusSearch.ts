import type { CampusSearchSource } from './types'

export const CAMPUS_SEARCH_LABELS: Record<CampusSearchSource, string> = {
  cnki: '中国知网',
  wanfang: '万方',
  scholar: 'Google Scholar'
}

export function buildCampusSearchUrl(source: CampusSearchSource, query: string, limit = 10): string {
  const q = query.trim().slice(0, 300)
  if (source === 'cnki') {
    return `https://kns.cnki.net/kns8s/defaultresult/index?kw=${encodeURIComponent(q)}&korder=SU`
  }
  if (source === 'wanfang') {
    return `https://s.wanfangdata.com.cn/paper?q=${encodeURIComponent(q)}`
  }
  return `https://scholar.google.com/scholar?hl=zh-CN&num=${Math.min(20, Math.max(5, limit))}&q=${encodeURIComponent(q)}`
}

export function looksLikeCampusLoginPage(url: string, body: string): boolean {
  if (/login|passport|signin|sso|authserver/i.test(url)) return true
  return /(请输入验证码|人机验证|安全验证|滑块验证|访问过于频繁|verify you are human|captcha)/i.test(body)
}
