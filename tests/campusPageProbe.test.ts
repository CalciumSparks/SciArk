import { describe, expect, it } from 'vitest'
import {
  probeCampusPage,
  proposeCampusPageSchema,
  refineCampusPageSchemaWithAI
} from '../src/main/campusPageProbe'
import { CAMPUS_DATABASE_PLATFORMS, CAMPUS_PAGE_FIELDS } from '../src/shared/campusRegistry'
import type { CampusBrowser } from '../src/main/campus'
import type { AIService } from '../src/main/ai'
import type { SettingsStore } from '../src/main/settings'
import type { CampusPageProbe } from '../src/shared/types'

function makeProbe(overrides: Partial<CampusPageProbe> = {}): CampusPageProbe {
  return {
    url: 'https://kns.cnki.net/kns8s/defaultresult/index?kw=hard+carbon',
    title: '中国知网 - 文献检索',
    source: '',
    platformId: '',
    loginWall: false,
    captcha: false,
    forms: [],
    candidates: [],
    text: '',
    capturedAt: '2026-01-01T00:00:00.000Z',
    ...overrides
  }
}

const CNKI_PROBE = makeProbe({
  forms: [
    {
      selector: '#search-form',
      action: '/kns8s/defaultresult/index',
      method: 'get',
      inputs: [
        { name: 'kw', type: 'text', placeholder: '请输入检索关键词', selector: '#kw' },
        { name: 'submit', type: 'submit', placeholder: '', selector: '#search-btn' }
      ]
    }
  ],
  candidates: [
    {
      selector: 'table.result-table tbody',
      count: 20,
      sampleTitles: [
        '硬碳负极首效提升策略',
        '生物质硬碳的储钠机制',
        '沥青基硬碳孔结构调控',
        '预钠化对硬碳首效的影响'
      ]
    },
    {
      selector: '.secondary-list > li',
      count: 4,
      sampleTitles: ['相关下载', '使用帮助', '关于我们']
    }
  ],
  text: '检索结果 20 条 硬碳 首效 排序 相关度 发表时间'
})

const LOGIN_PROBE = makeProbe({
  url: 'https://wvpn.qust.edu.cn/login',
  title: '统一身份认证',
  loginWall: true,
  forms: [
    {
      selector: '#login-form',
      action: '/login',
      method: 'post',
      inputs: [
        { name: 'username', type: 'text', placeholder: '学号/工号', selector: '#username' },
        { name: 'password', type: 'password', placeholder: '密码', selector: '#password' },
        { name: 'submit', type: 'submit', placeholder: '', selector: '#login-btn' }
      ]
    }
  ],
  text: '请登录 统一身份认证 账号 密码'
})

describe('proposeCampusPageSchema', () => {
  it('maps a CNKI-like result page to all ten selector fields', () => {
    const schema = proposeCampusPageSchema(CNKI_PROBE)
    expect(schema).not.toBeNull()
    if (!schema) return
    expect(schema.source).toBe('campus-db-13')
    expect(schema.platformId).toBe(CAMPUS_DATABASE_PLATFORMS[12])
    expect(schema.generatedBy).toBe('heuristic')
    for (const field of CAMPUS_PAGE_FIELDS) {
      expect(schema[field], `${field} 应为非空选择器`).toBeTruthy()
    }
    expect(schema.queryInputSelector).toBe('#kw')
    expect(schema.submitSelector).toBe('#search-btn')
    expect(schema.itemSelector).toBe('table.result-table tbody')
    expect(schema.titleSelector).toBe('table.result-table tbody a')
    expect(schema.nextPageSelector).toContain('rel="next"')
    expect(schema.confidence).toBeGreaterThan(0.8)
    expect(schema.notes).toContain('2 组候选条目')
    expect(schema.capturedAt).toBe(CNKI_PROBE.capturedAt)
  })

  it('prefers the candidate with the most sample titles', () => {
    const schema = proposeCampusPageSchema(
      makeProbe({
        candidates: [
          { selector: '.few', count: 100, sampleTitles: ['甲', '乙', '丙'] },
          { selector: '.rich', count: 8, sampleTitles: ['一', '二', '三', '四', '五'] }
        ]
      })
    )
    expect(schema?.itemSelector).toBe('.rich')
  })

  it('flags a login wall and leaves the item fields empty', () => {
    const schema = proposeCampusPageSchema(LOGIN_PROBE)
    expect(schema).not.toBeNull()
    if (!schema) return
    expect(schema.notes).toContain('登录墙')
    expect(schema.notes).toContain('未识别到稳定的结果条目容器')
    expect(schema.itemSelector).toBe('')
    expect(schema.titleSelector).toBe('')
    expect(schema.nextPageSelector).toBe('')
    expect(schema.confidence).toBeLessThanOrEqual(0.1)
  })

  it('rejects an unknown explicit source', () => {
    expect(() => proposeCampusPageSchema(CNKI_PROBE, 'not-a-source')).toThrow(/不支持的校园页面来源/)
  })

  it('honours an explicit source override', () => {
    const schema = proposeCampusPageSchema(CNKI_PROBE, 'wanfang')
    expect(schema?.source).toBe('wanfang')
    expect(schema?.platformId).toBe('wanfang')
  })
})

describe('refineCampusPageSchemaWithAI', () => {
  const fakeAI = (content: string): AIService =>
    ({
      complete: async () => ({ content, model: 'fake-model' })
    }) as unknown as AIService

  it('merges JSON selectors returned by the AI', async () => {
    const base = proposeCampusPageSchema(CNKI_PROBE)
    expect(base).not.toBeNull()
    if (!base) return
    const refined = await refineCampusPageSchemaWithAI(
      fakeAI('{"itemSelector":".result-item","titleSelector":".result-item .title","queryInputSelector":"#kw"}'),
      CNKI_PROBE,
      base
    )
    expect(refined).not.toBeNull()
    expect(refined?.itemSelector).toBe('.result-item')
    expect(refined?.titleSelector).toBe('.result-item .title')
    expect(refined?.queryInputSelector).toBe('#kw')
    expect(refined?.generatedBy).toBe('ai')
    expect(refined?.aiModel).toBe('fake-model')
    expect(refined?.confidence).toBeCloseTo(0.62, 2)
  })

  it('returns null when the AI output is not usable JSON', async () => {
    const base = proposeCampusPageSchema(CNKI_PROBE)
    if (!base) throw new Error('fixture should propose a schema')
    expect(await refineCampusPageSchemaWithAI(fakeAI('抱歉，我无法完成。'), CNKI_PROBE, base)).toBeNull()
    expect(await refineCampusPageSchemaWithAI(fakeAI('{"itemSelector": 42}'), CNKI_PROBE, base)).toBeNull()
  })
})

describe('probeCampusPage', () => {
  const settings = { getApiKey: () => '' } as unknown as SettingsStore

  it('returns a Chinese warning when no campus window exists', async () => {
    const result = await probeCampusPage({
      browser: null,
      settings,
      ai: {} as unknown as AIService
    })
    expect(result.proposed).toBeNull()
    expect(result.warning).toContain('校园窗口不可用')
    expect(result.probe.url).toBe('')
  })

  it('captures the live page structure and marks login walls', async () => {
    const raw = {
      url: 'https://wvpn.qust.edu.cn/login',
      title: '统一身份认证',
      loginWall: true,
      captcha: true,
      forms: [
        {
          selector: '#login-form',
          action: '/login',
          method: 'post',
          inputs: [{ name: 'password', type: 'password', placeholder: '密码', selector: '#password' }]
        }
      ],
      candidates: [{ selector: 'table tbody', count: 20, sampleTitles: ['甲', '乙', '丙', '丁'] }],
      text: '请登录 请输入验证码'
    }
    const browser = {
      currentPage: () => ({ url: raw.url, title: raw.title, loading: false }),
      executeInPage: async () => raw
    } as unknown as CampusBrowser
    const result = await probeCampusPage({ browser, settings, ai: {} as unknown as AIService })
    expect(result.warning).toContain('登录页')
    expect(result.probe.loginWall).toBe(true)
    expect(result.probe.captcha).toBe(true)
    expect(result.probe.forms).toHaveLength(1)
    expect(result.probe.candidates[0].count).toBe(20)
    expect(result.proposed).not.toBeNull()
    expect(result.proposed?.generatedBy).toBe('heuristic')
  })

  it('falls back with a warning when the page script returns nothing', async () => {
    const browser = {
      currentPage: () => ({ url: 'https://kns.cnki.net/', title: '中国知网', loading: false }),
      executeInPage: async () => null
    } as unknown as CampusBrowser
    const result = await probeCampusPage({ browser, settings, ai: {} as unknown as AIService })
    expect(result.proposed).toBeNull()
    expect(result.warning).toContain('无法读取校园页面结构')
  })
})
