import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { createCipheriv, createDecipheriv, randomBytes, randomUUID } from 'node:crypto'
import { join } from 'node:path'
import { resolveUserDataDir } from './paths'
import { electronApi } from './electronFacade'
import type { AppSettings, ThemeId, UserProfile } from '../shared/types'
import { rememberModel } from '../shared/aiProvider'
import { normalizeCampusSearchUrls } from '../shared/campusSearch'
import {
  normalizeCampusPageSchema,
  normalizeCampusSchoolSelection
} from '../shared/campusRegistry'
import { DEFAULT_USAGE_SETTINGS } from '../shared/usage'
import { createDefaultStudioSettings, normalizeStudioSettings } from '../shared/studioDefaults'
import type { SettingsPatch } from '../shared/ipc'

interface SecretBundle {
  aiApiKey?: string
  semanticScholarApiKey?: string
  openAlexApiKey?: string
}

const DEFAULT_SETTINGS: AppSettings = {
  version: 2,
  onboarded: false,
  profile: { name: '', role: '研究生', field: '', institution: '' },
  ai: {
    provider: 'deepseek',
    baseUrl: 'https://api.deepseek.com',
    model: 'deepseek-chat',
    temperature: 0.35,
    maxTokens: 4096,
    sessionId: '',
    hasApiKey: false,
    keyHint: ''
  },
  literature: {
    enabledSources: ['crossref', 'europepmc', 'arxiv', 'pubmed', 'openalex', 'doaj'],
    contactEmail: '',
    defaultOpenAccessOnly: false,
    defaultYearFrom: null,
    maxResultsPerSource: 20,
    hasSemanticScholarKey: false,
    hasOpenAlexKey: false
  },
  campus: {
    vpnUrl: '',
    autoOpenOnLaunch: false,
    note: '从全国高校 WebVPN 入口库选择学校，或直接填写学校 WebVPN / 校园门户地址；登录后可从学校门户进入已购数据库。SciArk 不绕过任何访问控制。',
    searchUrls: {},
    school: null,
    pageSchemas: []
  },
  ui: { reduceMotion: false, density: 'comfortable', fontScale: 1, theme: 'voyage' },
  usage: { ...DEFAULT_USAGE_SETTINGS },
  compute: { pythonPath: '', rPath: '' },
  desktop: { closeAction: 'ask', skipClosePrompt: false },
  studio: createDefaultStudioSettings(),
  lastBackupAt: null
}

const THEMES: ThemeId[] = ['voyage', 'observatory', 'herbarium', 'celadon']

type DeepPartial<T> = { [P in keyof T]?: T[P] extends object ? DeepPartial<T[P]> : T[P] }

function merge<T>(base: T, patch: DeepPartial<T>): T {
  if (!patch || typeof patch !== 'object' || Array.isArray(patch)) return (patch as T) ?? base
  const result: Record<string, unknown> = { ...(base as Record<string, unknown>) }
  for (const [key, value] of Object.entries(patch as Record<string, unknown>)) {
    if (value === undefined) continue
    const prev = result[key]
    if (
      prev &&
      typeof prev === 'object' &&
      !Array.isArray(prev) &&
      value &&
      typeof value === 'object' &&
      !Array.isArray(value)
    ) {
      result[key] = merge(prev, value as Record<string, unknown>)
    } else {
      result[key] = value
    }
  }
  return result as T
}

export class SettingsStore {
  private settingsPath: string
  private secretsPath: string
  private settings: AppSettings
  private secrets: SecretBundle
  private secretsAvailable: boolean
  private keyPath: string

  constructor(options: { dataDir?: string } = {}) {
    const dataDir = options.dataDir ?? resolveUserDataDir()
    if (!existsSync(dataDir)) mkdirSync(dataDir, { recursive: true })
    this.settingsPath = join(dataDir, 'settings.json')
    this.secretsPath = join(dataDir, 'secrets.bin')
    this.keyPath = join(dataDir, 'secrets.key')
    // OS keychain when available; portable AES-GCM envelope for headless hosts.
    this.secretsAvailable = true
    this.settings = this.loadSettings()
    this.secrets = this.loadSecrets()
    this.refreshSecretsState()
    if (this.settings.version < 2) {
      this.settings.campus.vpnUrl = ''
      this.settings.profile.institution = ''
      this.settings.campus.note =
        '在设置中填写你所在学校的 WebVPN / 校园门户地址；登录后可从学校门户进入已购数据库。SciArk 不绕过任何访问控制。'
      this.settings.version = 2
      this.persistSettings()
    }

    if (!this.settings.ai.sessionId) {
      this.settings.ai.sessionId = randomUUID()
      this.persistSettings()
    }
  }

  private fallbackKey(): Buffer {
    try {
      if (existsSync(this.keyPath)) {
        const raw = readFileSync(this.keyPath, 'utf8').trim()
        const key = Buffer.from(raw, 'base64')
        if (key.length === 32) return key
      }
      const key = randomBytes(32)
      writeFileSync(this.keyPath, key.toString('base64'), { encoding: 'utf8', mode: 0o600 })
      return key
    } catch {
      // Last-resort deterministic key keeps the server usable on read-only
      // home directories; desktop builds always use the OS keychain instead.
      return Buffer.alloc(32, 7)
    }
  }

  private decryptSecret(raw: Buffer): string {
    const safeStorage = electronApi()?.safeStorage
    if (safeStorage?.isEncryptionAvailable()) {
      try {
        return safeStorage.decryptString(raw)
      } catch {
        // fall through to the portable AES envelope
      }
    }
    const parsed = JSON.parse(raw.toString('utf8')) as {
      alg?: string
      iv?: string
      tag?: string
      data?: string
    }
    if (parsed.alg !== 'aes-256-gcm' || !parsed.iv || !parsed.tag || !parsed.data) {
      throw new Error('unsupported secret format')
    }
    const decipher = createDecipheriv('aes-256-gcm', this.fallbackKey(), Buffer.from(parsed.iv, 'base64'))
    decipher.setAuthTag(Buffer.from(parsed.tag, 'base64'))
    return Buffer.concat([decipher.update(Buffer.from(parsed.data, 'base64')), decipher.final()]).toString('utf8')
  }

  private encryptSecret(text: string): Buffer {
    const safeStorage = electronApi()?.safeStorage
    if (safeStorage?.isEncryptionAvailable()) return safeStorage.encryptString(text)
    const iv = randomBytes(12)
    const cipher = createCipheriv('aes-256-gcm', this.fallbackKey(), iv)
    const ciphertext = Buffer.concat([cipher.update(text, 'utf8'), cipher.final()])
    return Buffer.from(
      JSON.stringify({
        alg: 'aes-256-gcm',
        iv: iv.toString('base64'),
        tag: cipher.getAuthTag().toString('base64'),
        data: ciphertext.toString('base64')
      }),
      'utf8'
    )
  }

  private loadSettings(): AppSettings {
    try {
      if (!existsSync(this.settingsPath)) return structuredClone(DEFAULT_SETTINGS)
      const raw = JSON.parse(readFileSync(this.settingsPath, 'utf8')) as DeepPartial<AppSettings>
      const settings = merge(structuredClone(DEFAULT_SETTINGS), raw)
      if (typeof raw.version !== 'number') settings.version = 1
      if (!THEMES.includes(settings.ui.theme)) settings.ui.theme = 'voyage'
      if (!['ask', 'tray', 'quit'].includes(settings.desktop?.closeAction)) settings.desktop = { ...settings.desktop, closeAction: 'ask' }
      settings.campus.searchUrls = normalizeCampusSearchUrls(settings.campus.searchUrls)
      settings.campus.school = normalizeCampusSchoolSelection(settings.campus.school)
      settings.campus.pageSchemas = Array.isArray(settings.campus.pageSchemas)
        ? settings.campus.pageSchemas
            .map((schema) => normalizeCampusPageSchema(schema))
            .filter((schema): schema is NonNullable<typeof schema> => schema !== null)
        : []
      settings.studio = normalizeStudioSettings(settings.studio)
      return settings
    } catch {
      return structuredClone(DEFAULT_SETTINGS)
    }
  }

  private loadSecrets(): SecretBundle {
    try {
      if (!existsSync(this.secretsPath)) return {}
      const raw = readFileSync(this.secretsPath)
      if (!this.secretsAvailable) return {}
      const decoded = this.decryptSecret(raw)
      return JSON.parse(decoded) as SecretBundle
    } catch {
      return {}
    }
  }

  private persistSettings(): void {
    const tmp = `${this.settingsPath}.tmp`
    writeFileSync(tmp, JSON.stringify(this.settings, null, 2), 'utf8')
    renameSync(tmp, this.settingsPath)
  }

  private persistSecrets(): void {
    if (!this.secretsAvailable) {
      throw new Error('当前系统无法使用安全存储，API Key 未保存。请检查系统凭据服务后重试。')
    }
    const payload = this.encryptSecret(JSON.stringify(this.secrets))
    const tmp = `${this.secretsPath}.tmp`
    writeFileSync(tmp, payload)
    renameSync(tmp, this.secretsPath)
  }

  private refreshSecretsState(): void {
    this.settings.ai.hasApiKey = Boolean(this.secrets.aiApiKey)
    this.settings.ai.keyHint = this.secrets.aiApiKey ? this.secrets.aiApiKey.slice(-4) : ''
    this.settings.literature.hasSemanticScholarKey = Boolean(this.secrets.semanticScholarApiKey)
    this.settings.literature.hasOpenAlexKey = Boolean(this.secrets.openAlexApiKey)
  }

  getAll(): AppSettings {
    this.refreshSecretsState()
    return structuredClone(this.settings)
  }

  getSecrets(): SecretBundle {
    return { ...this.secrets }
  }

  getApiKey(): string {
    return this.secrets.aiApiKey ?? ''
  }

  getAISessionId(): string {
    if (!this.settings.ai.sessionId) {
      this.settings.ai.sessionId = randomUUID()
      this.persistSettings()
    }
    return this.settings.ai.sessionId
  }

  update(patch: SettingsPatch): AppSettings {
    const { ai, literature, ...rest } = patch
    if (ai) {
      const { apiKey, clearApiKey, ...publicAi } = ai
      this.settings.ai = merge(this.settings.ai, publicAi)
      if (clearApiKey) delete this.secrets.aiApiKey
      if (typeof apiKey === 'string' && apiKey.trim()) this.secrets.aiApiKey = apiKey.trim()
    }
    if (literature) {
      const { semanticScholarApiKey, openAlexApiKey, clearSemanticScholarKey, clearOpenAlexKey, ...publicLit } = literature
      this.settings.literature = merge(this.settings.literature, publicLit)
      if (clearSemanticScholarKey) delete this.secrets.semanticScholarApiKey
      if (clearOpenAlexKey) delete this.secrets.openAlexApiKey
      if (typeof semanticScholarApiKey === 'string' && semanticScholarApiKey.trim())
        this.secrets.semanticScholarApiKey = semanticScholarApiKey.trim()
      if (typeof openAlexApiKey === 'string' && openAlexApiKey.trim())
        this.secrets.openAlexApiKey = openAlexApiKey.trim()
    }
    this.settings = merge(this.settings, rest)
    // A template map is replaced, not deep-merged: otherwise clearing the
    // last template via `{}` would silently keep the old entry.
    if (Object.prototype.hasOwnProperty.call(patch.campus ?? {}, 'searchUrls')) {
      this.settings.campus.searchUrls = normalizeCampusSearchUrls(patch.campus?.searchUrls)
    }
    if (ai && typeof ai.model === 'string' && ai.model.trim()) {
      this.settings.ai.customModels = rememberModel(this.settings.ai.customModels, ai.model)
    }
    this.settings.ai.temperature = Math.min(2, Math.max(0, Number(this.settings.ai.temperature) || 0.35))
    this.settings.ai.maxTokens = Math.min(131072, Math.max(512, Math.round(Number(this.settings.ai.maxTokens) || 4096)))
    this.settings.literature.maxResultsPerSource = Math.min(
      50,
      Math.max(5, Math.round(Number(this.settings.literature.maxResultsPerSource) || 20))
    )
    this.settings.ui.fontScale = Math.min(1.2, Math.max(0.9, Number(this.settings.ui.fontScale) || 1))
    if (!THEMES.includes(this.settings.ui.theme)) this.settings.ui.theme = 'voyage'
    if (!['ask', 'tray', 'quit'].includes(this.settings.desktop?.closeAction)) this.settings.desktop = { ...this.settings.desktop, closeAction: 'ask' }
    this.settings.desktop.skipClosePrompt = Boolean(this.settings.desktop.skipClosePrompt)
    this.settings.usage.inputPerM = Math.max(0, Number(this.settings.usage.inputPerM) || 0)
    this.settings.usage.outputPerM = Math.max(0, Number(this.settings.usage.outputPerM) || 0)
    this.settings.usage.cacheReadPerM = Math.max(0, Number(this.settings.usage.cacheReadPerM) || 0)
    this.settings.usage.budgetUsd = Math.max(0, Number(this.settings.usage.budgetUsd) || 0)
    this.settings.compute = {
      pythonPath: String(this.settings.compute?.pythonPath ?? '').trim().slice(0, 2000),
      rPath: String(this.settings.compute?.rPath ?? '').trim().slice(0, 2000)
    }
    this.settings.campus.searchUrls = normalizeCampusSearchUrls(this.settings.campus.searchUrls)
    this.settings.campus.school = normalizeCampusSchoolSelection(this.settings.campus.school)
    this.settings.campus.pageSchemas = Array.isArray(this.settings.campus.pageSchemas)
      ? this.settings.campus.pageSchemas
          .map((schema) => normalizeCampusPageSchema(schema))
          .filter((schema): schema is NonNullable<typeof schema> => schema !== null)
      : []
    this.settings.studio = normalizeStudioSettings(this.settings.studio)
    this.persistSettings()
    if (ai?.apiKey || ai?.clearApiKey || literature?.semanticScholarApiKey || literature?.openAlexApiKey || literature?.clearSemanticScholarKey || literature?.clearOpenAlexKey) {
      this.persistSecrets()
    }
    this.refreshSecretsState()
    return this.getAll()
  }

  completeOnboarding(profile: UserProfile): AppSettings {
    this.settings.profile = merge(this.settings.profile, profile)
    this.settings.onboarded = true
    this.persistSettings()
    return this.getAll()
  }

  resetOnboarding(): AppSettings {
    this.settings.onboarded = false
    this.persistSettings()
    return this.getAll()
  }

  markBackup(): void {
    this.settings.lastBackupAt = new Date().toISOString()
    this.persistSettings()
  }

  isEncryptionAvailable(): boolean {
    return this.secretsAvailable
  }

  dataFiles(): { settings: string; secrets: string } {
    return { settings: this.settingsPath, secrets: this.secretsPath }
  }
}






