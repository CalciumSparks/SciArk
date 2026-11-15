import { describe, expect, it } from 'vitest'
import {
  buildCampusSearchUrl,
  CAMPUS_SEARCH_LABELS,
  looksLikeCampusLoginPage,
  normalizeCampusSearchSource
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
})
