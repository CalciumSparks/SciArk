import { describe, expect, it } from 'vitest'
import { fileURLToPath } from 'node:url'
import {
  CAMPUS_DEFAULT_NOTE,
  CampusRegistryService,
  WENGINE_DEFAULT_KEY,
  deriveWebvpnToken,
  deriveWebvpnUrl,
  type CampusSettingsPort
} from '../src/main/campusRegistry'
import {
  campusDatabaseTarget,
  effectiveCampusTemplates,
  normalizeCampusPageSchema,
  normalizeCampusSchoolSelection
} from '../src/shared/campusRegistry'
import type { AppSettings, CampusSettings, CampusSchoolSelection } from '../src/shared/types'

const REGISTRY_PATH = fileURLToPath(new URL('../resources/campus/university-wvpn.json', import.meta.url))

/** Minimal settings store; exercises apply/clear without touching disk. */
function fakeSettings(initial?: Partial<CampusSettings>): {
  port: CampusSettingsPort
  state: AppSettings
} {
  const state = {
    campus: {
      vpnUrl: '',
      autoOpenOnLaunch: false,
      note: '',
      searchUrls: {},
      school: null,
      pageSchemas: [],
      ...initial
    }
  } as unknown as AppSettings
  const port: CampusSettingsPort = {
    getAll: () => structuredClone(state),
    update: (patch) => {
      Object.assign(state.campus, patch.campus)
      return structuredClone(state)
    }
  }
  return { port, state }
}

function selection(templates: Record<string, string>): CampusSchoolSelection {
  return {
    name: '测试大学',
    roots: ['test.edu.cn'],
    vpnHost: 'wvpn.test.edu.cn',
    vpnType: 'wrdvpn',
    vpnLogin: 'https://wvpn.test.edu.cn/login',
    carsiIdp: '',
    templates,
    entries: {},
    derivedAt: '2026-01-01T00:00:00.000Z'
  }
}

function registry(): CampusRegistryService {
  return new CampusRegistryService(fakeSettings().port, REGISTRY_PATH)
}

describe('campus registry service', () => {
  it('reports the bundled registry stats', () => {
    const stats = registry().stats()
    expect(stats.schools).toBe(3278)
    expect(stats.withWebvpn).toBe(835)
    expect(stats.withEntries).toBe(291)
    expect(stats.carsi).toBe(993)
    expect(stats.entries).toBe(8730)
    expect(stats.platforms).toBe(30)
    expect(typeof stats.generatedAt).toBe('string')
    expect(stats.generatedAt.length).toBeGreaterThan(0)
  })

  it('derives 33 QUST templates that all carry the WebVPN prefix', () => {
    const detail = registry().schoolDetail('青岛科技大学')
    expect(detail.vpn?.host).toBe('wvpn.qust.edu.cn')
    expect(detail.access).toBe('webvpn')
    expect(Object.keys(detail.entries)).toHaveLength(30)
    const keys = Object.keys(detail.templates)
    expect(keys).toHaveLength(33)
    for (let index = 1; index <= 30; index += 1) {
      expect(keys).toContain(`campus-db-${index}`)
    }
    expect(keys).toEqual(expect.arrayContaining(['cnki', 'wanfang', 'scholar']))
    for (const value of Object.values(detail.templates)) {
      expect(value).toMatch(/^https:\/\/wvpn\.qust\.edu\.cn\/https\//)
    }
  })

  it('matches the reference wengine token vectors', () => {
    expect(deriveWebvpnToken('www.webofscience.com')).toBe(
      '77726476706e69737468656265737421e7e056d230356a5f781b8aa59d5b20301c1db852'
    )
    expect(deriveWebvpnToken('library.qust.edu.cn')).toBe(
      '77726476706e69737468656265737421fcfe438e2622711e6f1d9ab8d6502720771750'
    )
    expect(WENGINE_DEFAULT_KEY).toBe('wrdvpnisthebest!')
  })

  it('builds WebVPN entrance URLs with path and query', () => {
    const token = deriveWebvpnToken('www.webofscience.com')
    const target = campusDatabaseTarget('campus-db-1')
    expect(target).not.toBeNull()
    const url = deriveWebvpnUrl('wvpn.qust.edu.cn', 'wrdvpnisthebest!', {
      host: 'www.webofscience.com',
      path: target?.path ?? '',
      query: ''
    })
    expect(url).toBe(`https://wvpn.qust.edu.cn/https/${token}${target?.path ?? ''}`)
    expect(deriveWebvpnUrl('wvpn.qust.edu.cn', WENGINE_DEFAULT_KEY, 'library.qust.edu.cn')).toBe(
      'https://wvpn.qust.edu.cn/https/77726476706e69737468656265737421fcfe438e2622711e6f1d9ab8d6502720771750'
    )
    expect(() => deriveWebvpnUrl('', undefined, 'www.webofscience.com')).toThrow(/WebVPN 主机/)
  })

  it('ranks exact school names first and honours the access filter', () => {
    const service = registry()
    const result = service.searchSchools('青岛科技大学', 10)
    expect(result.query).toBe('青岛科技大学')
    expect(result.total).toBeGreaterThanOrEqual(2)
    expect(result.schools[0].name).toBe('青岛科技大学')
    expect(result.schools[0].access).toBe('webvpn')
    const gaomi = result.schools.find((school) => school.name.includes('高密'))
    expect(gaomi?.access).toBe('none')

    const webvpnOnly = service.searchSchools('青岛科技大学', 10, 'webvpn')
    expect(webvpnOnly.schools.length).toBeGreaterThan(0)
    expect(webvpnOnly.schools.every((school) => school.access === 'webvpn')).toBe(true)
    expect(webvpnOnly.schools.some((school) => school.name.includes('高密'))).toBe(false)

    const carsiOnly = service.searchSchools('大学', 10, 'carsi')
    expect(carsiOnly.schools.every((school) => school.access === 'carsi')).toBe(true)
  })

  it('clamps the search limit and reports the unpaged total', () => {
    const result = registry().searchSchools('大学', 5)
    expect(result.schools).toHaveLength(5)
    expect(result.total).toBeGreaterThan(5)
    expect(result.stats.schools).toBe(3278)
    expect(registry().searchSchools('大学', 0).schools.length).toBe(1)
  })

  it('rejects unknown schools with a Chinese message', () => {
    expect(() => registry().schoolDetail('不存在的学校')).toThrow(/未找到学校/)
    expect(() => registry().applySchool('')).toThrow(/学校名称不能为空/)
  })

  it('applies a school and restores the empty campus state', () => {
    const fake = fakeSettings()
    const service = new CampusRegistryService(fake.port, REGISTRY_PATH)
    const applied = service.applySchool('青岛科技大学')
    expect(applied.campus.vpnUrl).toBe('https://wvpn.qust.edu.cn/')
    expect(applied.campus.school?.name).toBe('青岛科技大学')
    expect(Object.keys(applied.campus.school?.templates ?? {})).toHaveLength(33)
    expect(applied.campus.note).toContain('青岛科技大学')
    expect(applied.campus.note).toContain('不绕过任何访问控制')

    const cleared = service.clearSchool()
    expect(cleared.campus.vpnUrl).toBe('')
    expect(cleared.campus.school).toBeNull()
    expect(cleared.campus.note).toBe(CAMPUS_DEFAULT_NOTE)
  })

  it('keeps schools without a WebVPN host empty', () => {
    const detail = registry().schoolDetail('青岛科技大学高密校区')
    expect(detail.vpn).toBeNull()
    expect(detail.access).toBe('none')
    expect(detail.templates).toEqual({})
  })
})

describe('campus settings helpers', () => {
  it('merges school templates before explicit user overrides', () => {
    const merged = effectiveCampusTemplates({
      school: selection({ a: 'https://school/a?q={q}', b: 'https://school/b?q={q}' }),
      searchUrls: { b: 'https://user/b?q={q}', c: 'https://user/c?q={q}', d: '   ' }
    })
    expect(merged).toEqual({
      a: 'https://school/a?q={q}',
      b: 'https://user/b?q={q}',
      c: 'https://user/c?q={q}'
    })
  })

  it('removes school templates overridden by an empty user value', () => {
    const merged = effectiveCampusTemplates({
      school: selection({ cnki: 'https://school/cnki?q={q}' }),
      searchUrls: { 'campus-db-1': '', cnki: 'https://user/cnki?q={q}' }
    })
    expect(merged.cnki).toBe('https://user/cnki?q={q}')
    expect(Object.keys(merged)).toEqual(['cnki'])
  })

  it('normalises persisted school selections', () => {
    const value = normalizeCampusSchoolSelection({
      name: ' 青岛科技大学 ',
      roots: [' qust.edu.cn ', 42],
      vpnHost: ' wvpn.qust.edu.cn ',
      vpnType: 'wrdvpn',
      templates: { cnki: 'https://x?q={q}', broken: 7, blank: '  ' },
      entries: { 'campus-db-1': 'https://y' },
      derivedAt: '2026-01-01T00:00:00.000Z'
    })
    expect(value?.name).toBe('青岛科技大学')
    expect(value?.roots).toEqual([' qust.edu.cn '])
    expect(value?.vpnHost).toBe('wvpn.qust.edu.cn')
    expect(value?.templates).toEqual({ cnki: 'https://x?q={q}' })
    expect(normalizeCampusSchoolSelection({ name: '   ' })).toBeNull()
  })

  it('normalises page schemas and clamps confidence', () => {
    expect(normalizeCampusPageSchema({})).toBeNull()
    expect(normalizeCampusPageSchema({ title: '只有标题' })).toBeNull()
    const schema = normalizeCampusPageSchema({
      id: ' page-1 ',
      url: ' https://kns.cnki.net/kns8s/defaultresult/index ',
      source: 'campus-db-13',
      generatedBy: 'ai',
      confidence: 9,
      itemSelector: ' table.result-table tbody > tr '
    })
    expect(schema).not.toBeNull()
    expect(schema?.id).toBe('page-1')
    expect(schema?.confidence).toBe(1)
    expect(schema?.generatedBy).toBe('ai')
    expect(schema?.itemSelector).toBe('table.result-table tbody > tr')
    const fallback = normalizeCampusPageSchema({ url: 'https://x.test/', generatedBy: 'weird' })
    expect(fallback?.id.startsWith('page-')).toBe(true)
    expect(fallback?.generatedBy).toBe('heuristic')
  })
})
