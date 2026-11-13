import { app, safeStorage } from 'electron'
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { randomUUID } from 'node:crypto'
import { join } from 'node:path'
import type { AppSettings, ThemeId, UserProfile } from '../shared/types'
import { DEFAULT_CAMPUS_URL } from '../shared/sources'
import { rememberModel } from '../shared/aiProvider'
import { DEFAULT_USAGE_SETTINGS } from '../shared/usage'
import type { SettingsPatch } from '../shared/ipc'

interface SecretBundle {
  aiApiKey?: string
  semanticScholarApiKey?: string
  openAlexApiKey?: string
}

const DEFAULT_SETTINGS: AppSettings = {
  version: 1,
  onboarded: false,
  profile: { name: '', role: '研究生', field: '', institution: '青岛科技大学' },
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
    vpnUrl: DEFAULT_CAMPUS_URL,
    autoOpenOnLaunch: false,
    note: '登录青岛科技大学 VPN 后，可在知网等已购数据库检索并导出题录；SciArk 不绕过任何访问控制。'
  },
  ui: { reduceMotion: false, density: 'comfortable', fontScale: 1, theme: 'voyage' },
  usage: { ...DEFAULT_USAGE_SETTINGS },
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

  constructor() {
    const dataDir = app.getPath('userData')
    if (!existsSync(dataDir)) mkdirSync(dataDir, { recursive: true })
    this.settingsPath = join(dataDir, 'settings.json')
    this.secretsPath = join(dataDir, 'secrets.bin')
    this.secretsAvailable = safeStorage.isEncryptionAvailable()
    this.settings = this.loadSettings()
    this.secrets = this.loadSecrets()
    this.refreshSecretsState()
    if (!this.settings.ai.sessionId) {
      this.settings.ai.sessionId = randomUUID()
      this.persistSettings()
    }
  }

  private loadSettings(): AppSettings {
    try {
      if (!existsSync(this.settingsPath)) return structuredClone(DEFAULT_SETTINGS)
      const raw = JSON.parse(readFileSync(this.settingsPath, 'utf8')) as DeepPartial<AppSettings>
      const settings = merge(structuredClone(DEFAULT_SETTINGS), raw)
      if (!THEMES.includes(settings.ui.theme)) settings.ui.theme = 'voyage'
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
      const decoded = safeStorage.decryptString(raw)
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
    const payload = safeStorage.encryptString(JSON.stringify(this.secrets))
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
    this.settings.usage.inputPerM = Math.max(0, Number(this.settings.usage.inputPerM) || 0)
    this.settings.usage.outputPerM = Math.max(0, Number(this.settings.usage.outputPerM) || 0)
    this.settings.usage.cacheReadPerM = Math.max(0, Number(this.settings.usage.cacheReadPerM) || 0)
    this.settings.usage.budgetUsd = Math.max(0, Number(this.settings.usage.budgetUsd) || 0)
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

