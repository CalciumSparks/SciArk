import { createCipheriv } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { electronApi } from './electronFacade'
import {
  CAMPUS_REGISTRY_SCHEMA,
  campusDatabaseTargets,
  campusSchoolAccess,
  campusSchoolSummary,
  normalizeCampusSchoolSelection,
  searchCampusRegistry,
  type CampusDatabaseTarget,
  type CampusRegistry,
  type CampusRegistrySchool
} from '../shared/campusRegistry'
import type {
  AppSettings,
  CampusRegistryStats,
  CampusSchoolAccess,
  CampusSchoolSearchResult,
  CampusSchoolSelection,
  CampusSettings
} from '../shared/types'

/**
 * WebVPN (网瑞达 wengine) token scheme used by the bundled national registry.
 * `token = hex(key) + hex(AES-128-CFB(key = iv = key, plaintext = target host))`
 * and the entrance URL is `https://{vpnHost}/https/{token}{path}`.
 */
export const WENGINE_DEFAULT_KEY = 'wrdvpnisthebest!'

export const CAMPUS_DEFAULT_NOTE =
  '从全国高校 WebVPN 入口库选择学校，或直接填写学校 WebVPN / 校园门户地址；登录后可从学校门户进入已购数据库。SciArk 不绕过任何访问控制。'

/** Result of `schoolDetail()`; mirrors the M2.4 protocol contract. */
export interface CampusSchoolDetail {
  name: string
  roots: string[]
  aliases: string[]
  jwc: string
  carsi: { idp: string; onlineSince: string } | null
  vpn: CampusRegistrySchool['vpn']
  entries: Record<string, string>
  templates: Record<string, string>
  access: CampusSchoolAccess
  unsupported: { reason: string; workaround: string } | null
}

/** The slice of the settings store the registry service needs (keeps tests light). */
export interface CampusSettingsPort {
  getAll(): AppSettings
  update(patch: { campus: Partial<CampusSettings> }): AppSettings
}

export interface WebvpnTargetParts {
  host: string
  path: string
  query: string
}

export type WebvpnTarget = string | Pick<CampusDatabaseTarget, 'host' | 'path' | 'query'>

const HOST_PATTERN = /^[a-z0-9](?:[a-z0-9._-]*[a-z0-9])?(?::\d{1,5})?$/i

function short(value: string, max = 120): string {
  return value.length > max ? `${value.slice(0, max)}…` : value
}

function cleanHost(value: string): string {
  const host = String(value ?? '')
    .trim()
    .toLowerCase()
    .replace(/^https?:\/\//, '')
    .replace(/\/.*$/, '')
  if (!host) throw new Error('WebVPN 目标主机为空。')
  if (!HOST_PATTERN.test(host)) throw new Error(`WebVPN 目标主机无效：${short(host)}`)
  return host
}

/** Normalises a user supplied VPN host (URL or bare host) for URL building. */
export function normalizeVpnHost(value: string): string {
  const raw = String(value ?? '').trim()
  if (!raw) throw new Error('尚未配置可用的 WebVPN 主机地址。')
  let host = raw.replace(/^https?:\/\//i, '').replace(/\/+$/, '')
  const slash = host.indexOf('/')
  if (slash >= 0) host = host.slice(0, slash)
  if (!host) throw new Error('WebVPN 主机地址无效。')
  if (!HOST_PATTERN.test(host)) throw new Error(`WebVPN 主机地址无效：${short(host)}`)
  return host.toLowerCase()
}

/**
 * Accepts a bare host, an absolute URL, or a database target
 * (`{host, path, query}` from `campusDatabaseTargets()`).
 */
export function parseWebvpnTarget(target: WebvpnTarget): WebvpnTargetParts {
  if (!target || typeof target !== 'object') {
    const raw = String(target ?? '').trim()
    if (!raw) throw new Error('WebVPN 目标地址为空。')
    if (/^[a-z][a-z0-9+.-]*:\/\//i.test(raw)) {
      let parsed: URL
      try {
        parsed = new URL(raw)
      } catch {
        throw new Error(`WebVPN 目标地址无效：${short(raw)}`)
      }
      return {
        host: cleanHost(parsed.hostname),
        path: parsed.pathname && parsed.pathname !== '/' ? parsed.pathname : parsed.pathname === '/' ? '/' : '',
        query: parsed.search ? parsed.search.slice(1) : ''
      }
    }
    const question = raw.indexOf('?')
    const withoutQuery = question >= 0 ? raw.slice(0, question) : raw
    const query = question >= 0 ? raw.slice(question + 1) : ''
    const slash = withoutQuery.indexOf('/')
    return {
      host: cleanHost(slash >= 0 ? withoutQuery.slice(0, slash) : withoutQuery),
      path: slash >= 0 ? withoutQuery.slice(slash) : '',
      query
    }
  }
  const host = cleanHost(target.host ?? '')
  const rawPath = String(target.path ?? '')
  const path = rawPath ? (rawPath.startsWith('/') ? rawPath : `/${rawPath}`) : ''
  const query = String(target.query ?? '')
  return { host, path, query }
}

function wengineKeyBytes(key?: string): Buffer {
  const raw = Buffer.from(String(key ?? '').trim() || WENGINE_DEFAULT_KEY, 'utf8')
  const bytes = Buffer.alloc(16)
  raw.copy(bytes, 0, 0, Math.min(16, raw.length))
  return bytes
}

/** `hex(key) + hex(ciphertext)` for a target host; exported for test vectors. */
export function deriveWebvpnToken(target: string, key?: string): string {
  const { host } = parseWebvpnTarget(target)
  const keyBytes = wengineKeyBytes(key)
  const cipher = createCipheriv('aes-128-cfb', keyBytes, keyBytes)
  const ciphertext = Buffer.concat([cipher.update(host, 'utf8'), cipher.final()])
  return `${keyBytes.toString('hex')}${ciphertext.toString('hex')}`
}

/** Derives a WebVPN entrance URL: `https://{vpnHost}/https/{token}{path}?{query}`. */
export function deriveWebvpnUrl(vpnHost: string, key: string | undefined, target: WebvpnTarget): string {
  const host = normalizeVpnHost(vpnHost)
  const parts = parseWebvpnTarget(target)
  const token = deriveWebvpnToken(parts.host, key)
  const query = parts.query ? `?${parts.query}` : ''
  return `https://${host}/https/${token}${parts.path}${query}`
}

/** Non-database channels every WebVPN school gets a template for. */
export const CAMPUS_WEBVPN_CHANNELS: readonly { key: string; host: string; path: string; query: string }[] = [
  { key: 'cnki', host: 'kns.cnki.net', path: '/kns8s/defaultresult/index', query: 'kw={q}&korder=SU' },
  { key: 'wanfang', host: 's.wanfangdata.com.cn', path: '/paper', query: 'q={q}' },
  { key: 'scholar', host: 'scholar.google.com', path: '/scholar', query: 'hl=zh-CN&q={q}' }
]

/**
 * Builds the 33 school templates (`campus-db-1`…`campus-db-30` plus
 * `cnki`/`wanfang`/`scholar`) from the catalogue and the school's VPN key.
 * Returns `{}` when the school has no WebVPN host.
 */
export function buildCampusTemplates(
  school: Pick<CampusRegistrySchool, 'vpn'>
): Record<string, string> {
  const vpn = school.vpn
  if (!vpn || !vpn.host) return {}
  const key = vpn.key || WENGINE_DEFAULT_KEY
  const templates: Record<string, string> = {}
  for (const target of campusDatabaseTargets()) {
    try {
      templates[target.key] = deriveWebvpnUrl(vpn.host, key, target)
    } catch {
      // A malformed catalogue entry must not break the remaining templates.
    }
  }
  for (const channel of CAMPUS_WEBVPN_CHANNELS) {
    try {
      templates[channel.key] = deriveWebvpnUrl(vpn.host, key, channel)
    } catch {
      // ignore malformed channel target
    }
  }
  return templates
}

function campusRegistryPath(): string {
  const api = electronApi()
  const root = api?.app
    ? api.app.isPackaged
      ? process.resourcesPath
      : join(api.app.getAppPath(), 'resources')
    : join(process.cwd(), 'resources')
  return join(root, 'campus', 'university-wvpn.json')
}

function readRegistryFile(path: string): CampusRegistry {
  if (!existsSync(path)) {
    throw new Error(`校园入口库数据缺失：${path}。请确认 resources/campus/university-wvpn.json 已随安装包发布。`)
  }
  let parsed: unknown
  try {
    parsed = JSON.parse(readFileSync(path, 'utf8'))
  } catch (error) {
    throw new Error(`校园入口库解析失败：${(error as Error).message}`)
  }
  if (!parsed || typeof parsed !== 'object') throw new Error('校园入口库格式无效。')
  const registry = parsed as CampusRegistry
  if (registry.schema !== CAMPUS_REGISTRY_SCHEMA) {
    throw new Error(`校园入口库版本不兼容：${String(registry.schema)}（需要 ${CAMPUS_REGISTRY_SCHEMA}）。`)
  }
  if (!Array.isArray(registry.schools)) throw new Error('校园入口库缺少学校列表。')
  if (!Array.isArray(registry.platforms)) registry.platforms = []
  return registry
}

/** Persists the "no school" state; also used by the Web console stub. */
export function clearCampusSchool(settings: CampusSettingsPort): AppSettings {
  return settings.update({
    campus: {
      vpnUrl: '',
      school: null,
      note: CAMPUS_DEFAULT_NOTE
    }
  })
}

export class CampusRegistryService {
  private registry: CampusRegistry | null = null

  constructor(
    private readonly settings: CampusSettingsPort,
    private readonly registryPath: string = campusRegistryPath()
  ) {}

  /** Lazy, memoised load of the bundled JSON registry. */
  load(): CampusRegistry {
    if (!this.registry) this.registry = readRegistryFile(this.registryPath)
    return this.registry
  }

  stats(): CampusRegistryStats & { platforms: number; generatedAt: string } {
    const registry = this.load()
    let withWebvpn = 0
    let withEntries = 0
    let carsi = 0
    let entries = 0
    for (const school of registry.schools) {
      if (school.vpn && school.vpn.host) withWebvpn += 1
      const count = Object.keys(school.entries ?? {}).length
      if (count > 0) withEntries += 1
      entries += count
      if (school.carsi && school.carsi.idp) carsi += 1
    }
    return {
      schools: registry.schools.length,
      withWebvpn,
      withEntries,
      carsi,
      entries,
      platforms: registry.platforms.length,
      generatedAt: registry.generatedAt ?? ''
    }
  }

  searchSchools(
    query: string,
    limit = 30,
    access: CampusSchoolAccess | 'all' = 'all'
  ): CampusSchoolSearchResult {
    const registry = this.load()
    const text = String(query ?? '').trim().slice(0, 80)
    const max = Math.min(200, Math.max(1, Math.floor(Number.isFinite(limit) ? limit : 30)))
    let pool = registry.schools
    if (access && access !== 'all') {
      pool = pool.filter((school) => campusSchoolAccess(school) === access)
    }
    const { total, matches } = searchCampusRegistry(pool, text, max)
    return {
      query: text,
      total,
      schools: matches.map((school) => campusSchoolSummary(school)),
      stats: this.stats()
    }
  }

  schoolDetail(name: string): CampusSchoolDetail {
    const registry = this.load()
    const value = String(name ?? '').trim()
    if (!value) throw new Error('学校名称不能为空。')
    const lower = value.toLowerCase()
    const school =
      registry.schools.find((item) => item.name === value) ??
      registry.schools.find((item) => item.name.toLowerCase() === lower)
    if (!school) {
      throw new Error(`未找到学校「${short(value, 40)}」。请检查名称是否与全国高校入口库一致。`)
    }
    return {
      name: school.name,
      roots: [...(school.roots ?? [])],
      aliases: [...(school.aliases ?? [])],
      jwc: school.jwc ?? '',
      carsi: school.carsi ? { ...school.carsi } : null,
      vpn: school.vpn ? { ...school.vpn } : null,
      entries: { ...(school.entries ?? {}) },
      templates: buildCampusTemplates(school),
      access: campusSchoolAccess(school),
      unsupported: school.unsupported ? { ...school.unsupported } : null
    }
  }

  /** Applies a school's derived WebVPN entrance to the persisted campus settings. */
  applySchool(name: string): AppSettings {
    const detail = this.schoolDetail(name)
    const host = detail.vpn?.host?.trim() ?? ''
    const templates = host ? buildCampusTemplates(detail) : {}
    const now = new Date().toISOString()
    const selection: CampusSchoolSelection = {
      name: detail.name,
      roots: detail.roots,
      vpnHost: host,
      vpnType: detail.vpn?.type ?? '',
      vpnLogin: detail.vpn?.login ?? '',
      carsiIdp: detail.carsi?.idp ?? '',
      templates,
      entries: detail.entries,
      derivedAt: now
    }
    const note = host
      ? `已选择「${detail.name}」：WebVPN 检索入口已按学校自动派生（${Object.keys(templates).length} 个数据库）。登录学校门户后即可访问已购资源；SciArk 不绕过任何访问控制。`
      : `已选择「${detail.name}」，但全国高校入口库未收录该校 WebVPN 入口。可手动填写学校门户地址后登录；SciArk 不绕过任何访问控制。`
    return this.settings.update({
      campus: {
        vpnUrl: host ? `https://${host}/` : '',
        school: selection,
        note
      }
    })
  }

  clearSchool(): AppSettings {
    return clearCampusSchool(this.settings)
  }
}

/** Re-exported so callers only need this module for school selection normalisation. */
export { normalizeCampusSchoolSelection }
