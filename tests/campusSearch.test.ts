import { describe, expect, it } from 'vitest'
import {
  buildCampusSearchUrl,
  campusPageMatches,
  campusPageSource,
  campusSearchAccess,
  campusSearchEntryUrl,
  campusSearchTemplate,
  campusSearchTemplateMissingQuery,
  CAMPUS_SEARCH_LABELS,
  looksLikeCampusLoginPage,
  normalizeCampusSearchSource,
  normalizeCampusSearchUrls
} from '../src/shared/campusSearch'
import { CAMPUS_DATABASES } from '../src/shared/sources'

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
    expect(campusPageSource('https://wvpn.example.edu/https/token/', '检索-中国知网')).toBe('campus-db-13')
    expect(campusPageSource('https://wvpn.example.edu/https/token/', '万方数据知识服务平台')).toBe('campus-db-18')
    expect(campusPageSource('https://scholar.google.com/scholar?q=x', 'Google Scholar')).toBe('scholar')
    expect(campusPageSource('https://wvpn.example.edu/https/token/', '图书馆数字资源')).toBeNull()
  })

  it('recognises all 30 campus platforms and their aliases', () => {
    for (const [index, database] of CAMPUS_DATABASES.entries()) {
      const detected = campusPageSource(`https://wvpn.example.edu/https/token/${database.url}`, database.name)
      expect(detected).toBe(`campus-db-${index + 1}`)
    }
    expect(campusPageMatches('cnki', 'campus-db-13')).toBe(true)
    expect(campusPageMatches('campus-cnki', 'campus-db-13')).toBe(true)
    expect(campusPageMatches('campus-db-13', 'cnki')).toBe(true)
    expect(campusPageMatches('wanfang', 'campus-db-18')).toBe(true)
    expect(campusPageMatches('campus-db-2', 'campus-db-13')).toBe(false)
  })

  it('replaces every query placeholder and exposes entry pages', () => {
    const url = buildCampusSearchUrl('campus-db-12', 'hard carbon', 10, {
      'campus-db-12': 'https://example.com/search?k={q}&n={limit}&back={q}'
    })
    expect(url).not.toContain('{q}')
    expect(url).not.toContain('{limit}')
    expect(url).toContain(encodeURIComponent('hard carbon'))
    expect(campusSearchEntryUrl('campus-db-12')).toContain('yanzhi.kingbooks.com.cn')
    expect(campusSearchEntryUrl('campus-db-13')).toContain('cnki.net')
    expect(campusSearchEntryUrl('campus-db-1')).toContain('webofscience')
  })

  it('classifies built-in and custom templates as automatic', () => {
    expect(campusSearchAccess('campus-db-2')).toBe('auto')
    expect(campusSearchAccess('campus-db-1')).toBe('manual')
    expect(campusSearchAccess('campus-db-1', { 'campus-db-1': 'https://example.com/?q={q}' })).toBe('auto')
    expect(campusSearchAccess('cnki')).toBe('auto')
    expect(campusSearchTemplate('campus-db-13', { cnki: 'https://example.com/?q={q}' })).toContain('{q}')
  })

  it('has 17 query templates and 13 manual search entries across the 30 platforms', () => {
    const auto = CAMPUS_DATABASES.filter((_, index) => campusSearchAccess(`campus-db-${index + 1}`) === 'auto')
    expect(auto).toHaveLength(17)
    expect(campusSearchAccess('campus-db-1')).toBe('manual')
    expect(campusSearchAccess('campus-db-8')).toBe('auto')
  })
})
