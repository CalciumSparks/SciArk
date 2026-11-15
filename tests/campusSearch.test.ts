import { describe, expect, it } from 'vitest'
import {
  buildCampusSearchUrl,
  campusPageSource,
  campusSearchTemplateMissingQuery,
  CAMPUS_SEARCH_LABELS,
  looksLikeCampusLoginPage,
  normalizeCampusSearchSource,
  normalizeCampusSearchUrls
} from '../src/shared/campusSearch'

describe('campus search helpers', () => {
  it('builds CNKI subject search URLs', () => {
    const url = buildCampusSearchUrl('cnki', '硬碳 首效')
    expect(url).toContain('kns.cnki.net')
    expect(url).toContain('korder=SU')
    expect(url).toContain(encodeURIComponent('硬碳 首效'))
  })

  it('builds Wanfang and Scholar URLs', () => {
    expect(buildCampusSearchUrl('wanfang', 'sodium anode')).toContain('s.wanfangdata.com.cn')
    const scholar = buildCampusSearchUrl('scholar', 'hard carbon', 25)
    expect(scholar).toContain('scholar.google.com')
    expect(scholar).toContain('num=20')
  })

  it('detects login and verification pages', () => {
    expect(looksLikeCampusLoginPage('https://example.edu/login', '')).toBe(true)
    expect(looksLikeCampusLoginPage('https://example.edu/search', '请完成滑块验证后继续')).toBe(true)
    expect(looksLikeCampusLoginPage('https://example.edu/search', '研究结果 20 条')).toBe(false)
  })

  it('exposes Chinese source labels', () => {
    expect(CAMPUS_SEARCH_LABELS.cnki).toBe('中国知网')
    expect(CAMPUS_SEARCH_LABELS.wanfang).toBe('万方')
  })

  it('normalizes short, literature-id and campus-db source names', () => {
    expect(normalizeCampusSearchSource('cnki')).toBe('cnki')
    expect(normalizeCampusSearchSource('campus-cnki')).toBe('cnki')
    expect(normalizeCampusSearchSource('campus-wanfang')).toBe('wanfang')
    expect(normalizeCampusSearchSource('campus-scholar')).toBe('scholar')
    expect(normalizeCampusSearchSource('campus-db-2')).toBe('campus-db-2')
    expect(normalizeCampusSearchSource('campus-db-30')).toBe('campus-db-30')
    expect(normalizeCampusSearchSource('campus-db-31')).toBeNull()
    expect(normalizeCampusSearchSource('campus-db-0')).toBeNull()
    expect(normalizeCampusSearchSource('nope')).toBeNull()
    expect(buildCampusSearchUrl('campus-cnki', 'hard carbon')).toContain('kns.cnki.net')
    expect(CAMPUS_SEARCH_LABELS[normalizeCampusSearchSource('campus-cnki')!]).toBe('中国知网')
  })

  it('normalizes per-source URL templates and rejects unsafe values', () => {
    const urls = normalizeCampusSearchUrls({
      cnki: '  https://wvpn.example.edu/https/token/kns8s/defaultresult/index?kw={q}  ',
      'campus-wanfang': 'https://wvpn.example.edu/wanfang?q={q}',
      'campus-db-2': 'javascript:alert(1)',
      nope: 'https://example.com/?q={q}'
    })
    expect(urls.cnki).toContain('{q}')
    expect(urls.cnki).not.toContain('https://wvpn.example.edu/other')
    expect(urls['campus-db-2']).toBeUndefined()
    expect(urls.nope).toBeUndefined()
  })

  it('builds a query from a configured template and detects missing placeholders', () => {
    const url = buildCampusSearchUrl('cnki', 'hard carbon', 12, {
      cnki: 'https://wvpn.example.edu/https/token/kns8s/defaultresult/index?kw={q}&n={limit}'
    })
    expect(url).toContain(encodeURIComponent('hard carbon'))
    expect(url).toContain('n=12')
    expect(campusSearchTemplateMissingQuery('https://example.com/search?q={Q}')).toBe(false)
    expect(campusSearchTemplateMissingQuery('https://example.com/search')).toBe(true)
    expect(campusSearchTemplateMissingQuery('')).toBe(false)
  })

  it('matches the currently open WebVPN database page by URL or title', () => {
    expect(campusPageSource('https://wvpn.example.edu/https/token/', '检索-中国知网')).toBe('cnki')
    expect(campusPageSource('https://wvpn.example.edu/https/token/', '万方数据知识服务平台')).toBe('wanfang')
    expect(campusPageSource('https://scholar.google.com/scholar?q=x', 'Google Scholar')).toBe('scholar')
    expect(campusPageSource('https://wvpn.example.edu/https/token/', '图书馆数字资源')).toBeNull()
  })
})
