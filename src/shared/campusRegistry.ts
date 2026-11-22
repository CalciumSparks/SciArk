import { CAMPUS_DATABASES } from './sources'
import type {
  CampusPageField,
  CampusPageSchema,
  CampusRegistryStats,
  CampusSchoolAccess,
  CampusSchoolSelection,
  CampusSchoolSummary,
  CampusSettings
} from './types'

/**
 * Bundled national campus registry (WakeUp reverse-engineering output).
 *
 * The data itself lives in `resources/campus/university-wvpn.json` and is read
 * by the main process / Rust core. This module only keeps the small, shared
 * pieces: platform mapping, ranking and normalisation.
 */
export const CAMPUS_REGISTRY_SCHEMA = 'sciark-campus-registry@1'

/** One school record as stored in the bundled registry. */
export interface CampusRegistrySchool {
  name: string
  roots: string[]
  aliases: string[]
  jwc: string
  carsi: { idp: string; onlineSince: string } | null
  vpn: {
    host: string
    type: string
    product: string
    login: string
    key: string
    customKey: boolean
    confidence: string
    source: string
  } | null
  entries: Record<string, string>
  unsupported: { reason: string; workaround: string } | null
}

export interface CampusRegistryPlatform {
  id: string
  name: string
  category: string
  hosts: string[]
  path: string
  carsiLikely: boolean
  note: string
}

export interface CampusRegistry {
  schema: string
  generatedAt: string
  source: {
    title: string
    derivedFrom: string
    apkSha256: string
    algorithm: Record<string, string>
    privacy: string
  }
  stats: CampusRegistryStats
  platforms: CampusRegistryPlatform[]
  schools: CampusRegistrySchool[]
}

/**
 * SciArk database index (0-based) -> WakeUp platform id. `null` means the
 * database has no platform entry in the bundled registry (软件通).
 * The order must match `CAMPUS_DATABASES`.
 */
export const CAMPUS_DATABASE_PLATFORMS: readonly (string | null)[] = [
  'web_of_science',
  'sciencedirect',
  'scifinder',
  'wiley',
  'acs',
  'rsc',
  'ieee',
  'dds',
  'metel',
  'foreign_ebooks',
  'traditional_culture_video',
  'yanzhi',
  'cnki',
  'drcnet',
  'bjinfobank',
  'pkulaw',
  'cqvip',
  'wanfang',
  'chaoxing',
  'apabi',
  'zhixin_psy',
  'zhibo',
  'zhangyue',
  'jd_reading',
  'chineseall',
  'qq_reading',
  'cipread',
  'zhiyue',
  'lrts',
  null
]

export interface CampusDatabaseTarget {
  /** `campus-db-N`, matching `LITERATURE_SOURCES`. */
  key: string
  database: string
  platformId: string | null
  host: string
  path: string
  /** Query template; may still contain `{q}`. */
  query: string
  home: string
}

/** Combines the database catalogue with the platform mapping. */
export function campusDatabaseTargets(): CampusDatabaseTarget[] {
  return CAMPUS_DATABASES.map((database, index) => {
    const raw = database.searchUrl || database.url
    let host = ''
    let path = '/'
    let query = ''
    try {
      const parsed = new URL(raw)
      host = parsed.hostname
      path = parsed.pathname === '/' ? '/' : parsed.pathname.replace(/\/$/, '')
      query = parsed.search ? parsed.search.slice(1) : ''
    } catch {
      // A malformed catalogue entry should not break the whole list.
    }
    return {
      key: `campus-db-${index + 1}`,
      database: database.name,
      platformId: CAMPUS_DATABASE_PLATFORMS[index] ?? null,
      host,
      path,
      query,
      home: database.url
    }
  })
}

export function campusDatabaseTarget(key: string): CampusDatabaseTarget | null {
  const match = /^campus-db-(\d+)$/.exec(key)
  if (!match) return null
  const index = Number(match[1]) - 1
  return campusDatabaseTargets()[index] ?? null
}

export function campusSchoolAccess(school: {
  vpn: { host: string } | null
  carsi: { idp: string } | null
  roots: string[]
}): CampusSchoolAccess {
  if (school.vpn && school.vpn.host) return 'webvpn'
  if (school.carsi && school.carsi.idp) return 'carsi'
  if (school.roots.length > 0) return 'portal'
  return 'none'
}

export const CAMPUS_SCHOOL_ACCESS_LABEL: Record<CampusSchoolAccess, string> = {
  webvpn: 'WebVPN 可用',
  carsi: 'CARSI 登录',
  portal: '仅学校门户',
  none: '未收录入口'
}

/** Scores a school against a query; 0 means "no match". */
export function campusSchoolScore(school: CampusRegistrySchool, query: string): number {
  const needle = query.trim().toLowerCase()
  if (!needle) return 1
  const name = school.name.toLowerCase()
  if (name === needle) return 100
  if (name.startsWith(needle)) return 80
  if (name.includes(needle)) return 60
  for (const alias of school.aliases) {
    const value = alias.toLowerCase()
    if (value === needle) return 70
    if (value.includes(needle)) return 40
  }
  for (const root of school.roots) {
    if (root.toLowerCase().includes(needle)) return 30
  }
  if (school.vpn && school.vpn.host.toLowerCase().includes(needle)) return 20
  return 0
}

export function campusSchoolSummary(school: CampusRegistrySchool): CampusSchoolSummary {
  return {
    name: school.name,
    roots: school.roots,
    vpnHost: school.vpn?.host ?? '',
    vpnProduct: school.vpn?.product ?? '',
    carsiIdp: school.carsi?.idp ?? '',
    entryCount: Object.keys(school.entries).length,
    access: campusSchoolAccess(school)
  }
}

export function searchCampusRegistry(
  schools: CampusRegistrySchool[],
  query: string,
  limit = 30
): { total: number; matches: CampusRegistrySchool[] } {
  const scored: { school: CampusRegistrySchool; score: number }[] = []
  for (const school of schools) {
    const score = campusSchoolScore(school, query)
    if (score > 0) scored.push({ school, score })
  }
  scored.sort((a, b) => b.score - a.score || a.school.name.localeCompare(b.school.name, 'zh'))
  return { total: scored.length, matches: scored.slice(0, Math.max(1, limit)).map((item) => item.school) }
}

/** Merges the selected school's derived templates with explicit user overrides. */
export function effectiveCampusTemplates(
  campus: Pick<CampusSettings, 'school' | 'searchUrls'>
): Record<string, string> {
  const merged: Record<string, string> = { ...(campus.school?.templates ?? {}) }
  for (const [key, value] of Object.entries(campus.searchUrls ?? {})) {
    const trimmed = typeof value === 'string' ? value.trim() : ''
    if (!trimmed) delete merged[key]
    else merged[key] = trimmed
  }
  return merged
}

function stringValue(value: unknown): string {
  return typeof value === 'string' ? value : ''
}

function stringList(value: unknown): string[] {
  if (!Array.isArray(value)) return []
  return value.filter((item): item is string => typeof item === 'string' && item.trim() !== '')
}

function stringRecord(value: unknown): Record<string, string> {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return {}
  const out: Record<string, string> = {}
  for (const [key, item] of Object.entries(value as Record<string, unknown>)) {
    if (typeof item === 'string' && item.trim() !== '') out[key] = item
  }
  return out
}

export function normalizeCampusSchoolSelection(value: unknown): CampusSchoolSelection | null {
  if (!value || typeof value !== 'object') return null
  const record = value as Record<string, unknown>
  const name = stringValue(record.name).trim()
  if (!name) return null
  return {
    name,
    roots: stringList(record.roots),
    vpnHost: stringValue(record.vpnHost).trim(),
    vpnType: stringValue(record.vpnType),
    vpnLogin: stringValue(record.vpnLogin),
    carsiIdp: stringValue(record.carsiIdp),
    templates: stringRecord(record.templates),
    entries: stringRecord(record.entries),
    derivedAt: stringValue(record.derivedAt)
  }
}

export const CAMPUS_PAGE_FIELDS: CampusPageField[] = [
  'queryInputSelector',
  'submitSelector',
  'itemSelector',
  'titleSelector',
  'linkSelector',
  'authorsSelector',
  'yearSelector',
  'venueSelector',
  'abstractSelector',
  'nextPageSelector'
]

export const CAMPUS_PAGE_FIELD_LABEL: Record<CampusPageField, string> = {
  queryInputSelector: '检索框',
  submitSelector: '检索提交',
  itemSelector: '结果条目',
  titleSelector: '标题',
  linkSelector: '详情链接',
  authorsSelector: '作者',
  yearSelector: '年份',
  venueSelector: '期刊/来源',
  abstractSelector: '摘要',
  nextPageSelector: '下一页'
}

export function normalizeCampusPageSchema(value: unknown): CampusPageSchema | null {
  if (!value || typeof value !== 'object') return null
  const record = value as Record<string, unknown>
  const url = stringValue(record.url).trim()
  const source = stringValue(record.source).trim()
  if (!url && !source) return null
  const schema: CampusPageSchema = {
    id: stringValue(record.id).trim() || `page-${Date.now().toString(36)}`,
    school: stringValue(record.school),
    source,
    platformId: stringValue(record.platformId),
    url,
    title: stringValue(record.title),
    queryInputSelector: '',
    submitSelector: '',
    itemSelector: '',
    titleSelector: '',
    linkSelector: '',
    authorsSelector: '',
    yearSelector: '',
    venueSelector: '',
    abstractSelector: '',
    nextPageSelector: '',
    generatedBy:
      record.generatedBy === 'ai' || record.generatedBy === 'user'
        ? record.generatedBy
        : 'heuristic',
    confidence:
      typeof record.confidence === 'number' && Number.isFinite(record.confidence)
        ? Math.min(1, Math.max(0, record.confidence))
        : 0,
    aiModel: stringValue(record.aiModel),
    capturedAt: stringValue(record.capturedAt),
    notes: stringValue(record.notes)
  }
  for (const field of CAMPUS_PAGE_FIELDS) schema[field] = stringValue(record[field]).trim()
  return schema
}
