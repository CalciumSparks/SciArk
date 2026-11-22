import { useEffect, useRef, useState } from 'react'
import {
  ArrowSquareOut,
  ArrowsClockwise,
  BookOpen,
  CheckCircle,
  Coins,
  Database,
  Eye,
  EyeSlash,
  GearSix,
  Key,
  LockKey,
  MagicWand,
  MagnifyingGlass,
  Monitor,
  Palette,
  Plug,
  Sparkle,
  Trash,
  Warning,
  X
} from '@phosphor-icons/react'
import type { AppSettings, AIProviderId, LiteratureSourceId } from '@shared/types'
import { CAMPUS_DATABASES, LITERATURE_SOURCES } from '@shared/sources'
import { campusSearchAccess, campusSearchLabel, normalizeCampusSearchSource } from '@shared/campusSearch'
import { effectiveCampusTemplates } from '@shared/campusRegistry'
import { AI_PROVIDERS, isOpenCodeEndpoint, providerPreset, type AIModelInfo } from '@shared/aiProvider'
import { useAppStore } from '@/store/app'
import { formatCoordinates, useGeoLocation } from '@/lib/geo'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { PageHead } from '@/components/layout/Sidebar'
import { openCampus } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { Field, Switch } from '@/components/ui/Field'
import { Segmented } from '@/components/ui/Tabs'
import { Modal } from '@/components/ui/Modal'
import { LogoMark } from '@/components/brand/Logo'
import { cx } from '@/lib/format'
import { StudioSettingsPanel } from '@/components/settings/StudioSettingsPanel'
import { UsagePanel } from '@/components/settings/UsagePanel'
import ThemeGallery from '@/components/settings/ThemeGallery'
import { CampusDatabases } from '@/components/literature/CampusDatabases'
import { CampusPageSchemas } from '@/components/literature/CampusPageSchemas'
import { CampusSchoolPicker } from '@/components/settings/CampusSchoolPicker'

type SettingsSection = 'ai' | 'sources' | 'campus' | 'appearance' | 'desktop' | 'studio' | 'usage' | 'data' | 'about'

const SECTIONS: { id: SettingsSection; label: string; icon: React.ReactNode }[] = [
  { id: 'ai', label: 'AI 引擎', icon: <Sparkle size={14} /> },
  { id: 'sources', label: '文献来源', icon: <BookOpen size={14} /> },
  { id: 'campus', label: '校园通道', icon: <LockKey size={14} /> },
  { id: 'appearance', label: '外观与动效', icon: <Palette size={14} /> },
  { id: 'desktop', label: '桌面与关闭', icon: <Monitor size={14} /> },
  { id: 'studio', label: '写作舱', icon: <MagicWand size={14} /> },
  { id: 'usage', label: '用量与预算', icon: <Coins size={14} /> },
  { id: 'data', label: '数据与隐私', icon: <Database size={14} /> },
  { id: 'about', label: '引导与关于', icon: <GearSix size={14} /> }
]

const PRIMARY_CAMPUS_TEMPLATES = [
  { key: 'cnki', label: '中国知网', placeholder: 'https://wvpn.your-university.edu.cn/https/.../kns8s/defaultresult/index?kw={q}' },
  { key: 'wanfang', label: '万方数据', placeholder: 'https://wvpn.your-university.edu.cn/https/.../paper?q={q}' },
  { key: 'scholar', label: 'Google Scholar', placeholder: 'https://scholar.google.com/scholar?q={q}' }
]

const OTHER_CAMPUS_TEMPLATES = CAMPUS_DATABASES.map((database, index) => ({
  key: `campus-db-${index + 1}`,
  label: database.name,
  builtin: Boolean(database.searchUrl)
})).filter((row) => !/CNKI|中国知网|万方/i.test(row.label))

export function SettingsPage(): React.JSX.Element {
  const geo = useGeoLocation()
  const settings = useAppStore((s) => s.settings)!
  const setSettings = useAppStore((s) => s.setSettings)
  const bootstrap = useAppStore((s) => s.bootstrap)
  const setPage = useAppStore((s) => s.setPage)
  const setHelpOpen = useAppStore((s) => s.setHelpOpen)
  const refresh = useAppStore((s) => s.refresh)
  const [section, setSection] = useState<SettingsSection>('ai')
  const [provider, setProvider] = useState<AIProviderId>(settings.ai.provider)
  const [baseUrl, setBaseUrl] = useState(settings.ai.baseUrl)
  const [model, setModel] = useState(settings.ai.model)
  const [apiKey, setApiKey] = useState('')
  const [showKey, setShowKey] = useState(false)
  const [revealed, setRevealed] = useState(false)
  const revealTimer = useRef<number | null>(null)
  const schoolPickerRef = useRef<HTMLDivElement>(null)
  const [temperature, setTemperature] = useState(String(settings.ai.temperature))
  const [maxTokens, setMaxTokens] = useState(String(settings.ai.maxTokens))
  const [sourceIds, setSourceIds] = useState<LiteratureSourceId[]>(settings.literature.enabledSources)
  const [email, setEmail] = useState(settings.literature.contactEmail)
  const [openOnly, setOpenOnly] = useState(settings.literature.defaultOpenAccessOnly)
  const [maxResults, setMaxResults] = useState(String(settings.literature.maxResultsPerSource))
  const [s2Key, setS2Key] = useState('')
  const [vpnUrl, setVpnUrl] = useState(settings.campus.vpnUrl)
  const [searchUrls, setSearchUrls] = useState<Record<string, string>>(settings.campus.searchUrls ?? {})
  const [aiBusy, setAiBusy] = useState(false)
  const [sourceBusy, setSourceBusy] = useState(false)
  const [campusBusy, setCampusBusy] = useState(false)
  const [testResult, setTestResult] = useState<{ ok: boolean; message: string; latencyMs?: number; model?: string } | null>(null)
  const [keyError, setKeyError] = useState('')
  const [clearKeyArmed, setClearKeyArmed] = useState(false)
  const [clearS2Armed, setClearS2Armed] = useState(false)
  const [resetOpen, setResetOpen] = useState(false)
  const [models, setModels] = useState<AIModelInfo[]>([])
  const [modelsOpen, setModelsOpen] = useState(false)
  const [modelsBusy, setModelsBusy] = useState(false)
  const [modelsError, setModelsError] = useState('')
  const [modelsFilter, setModelsFilter] = useState('')
  const [customModelInput, setCustomModelInput] = useState('')
  const activePreset = providerPreset(provider)
  const customModels = settings.ai.customModels ?? []
  const campusTemplates = effectiveCampusTemplates({ school: settings.campus.school, searchUrls })

  useEffect(() => {
    setProvider(settings.ai.provider)
    setBaseUrl(settings.ai.baseUrl)
    setModel(settings.ai.model)
    setTemperature(String(settings.ai.temperature))
    setMaxTokens(String(settings.ai.maxTokens))
    setSourceIds(settings.literature.enabledSources)
    setEmail(settings.literature.contactEmail)
    setOpenOnly(settings.literature.defaultOpenAccessOnly)
    setMaxResults(String(settings.literature.maxResultsPerSource))
    setVpnUrl(settings.campus.vpnUrl)
    setSearchUrls(settings.campus.searchUrls ?? {})
  }, [settings])

  useEffect(() => () => {
    if (revealTimer.current) window.clearTimeout(revealTimer.current)
  }, [])

  const hideRevealedKey = (): void => {
    if (revealTimer.current) {
      window.clearTimeout(revealTimer.current)
      revealTimer.current = null
    }
    setShowKey(false)
    setRevealed(false)
    setApiKey('')
  }

  const selectProvider = (id: AIProviderId): void => {
    const preset = providerPreset(id)
    setProvider(id)
    if (preset.baseUrl) setBaseUrl(preset.baseUrl)
    if (preset.models.length && !preset.models.includes(model)) setModel(preset.models[0])
    setTestResult(null)
    setKeyError('')
    setModels([])
    setModelsOpen(false)
  }

  const useCustomModel = (value?: string): void => {
    const id = (value ?? customModelInput).trim()
    if (!id) return
    setModel(id)
    setCustomModelInput('')
    setModelsOpen(false)
    setTestResult(null)
    toast.info(`将使用模型 ${id}；保存后会记住这个 id。`)
  }

  const loadModels = async (): Promise<void> => {    setModelsBusy(true)
    setModelsError('')
    setModelsOpen(true)
    try {
      const list = await getAPI().settings.listModels()
      setModels(list)
      if (!list.length) setModelsError('服务商没有返回任何模型。请检查 Base URL 是否以 /v1 结尾。')
      else toast.success(`已获取 ${list.length} 个可用模型。`)
    } catch (error) {
      setModels([])
      setModelsError(readableError(error))
    } finally {
      setModelsBusy(false)
    }
  }

  const toggleReveal = async (): Promise<void> => {
    if (showKey) {
      hideRevealedKey()
      return
    }
    if (apiKey.trim()) {
      setShowKey(true)
      return
    }
    if (!settings.ai.hasApiKey) {
      setKeyError('本机还没有保存 API Key，请先填写并保存。')
      return
    }
    try {
      const { key } = await getAPI().settings.revealAIKey()
      setApiKey(key)
      setShowKey(true)
      setRevealed(true)
      setKeyError('')
      if (revealTimer.current) window.clearTimeout(revealTimer.current)
      revealTimer.current = window.setTimeout(() => {
        revealTimer.current = null
        setShowKey(false)
        setRevealed(false)
        setApiKey('')
      }, 20000)
      toast.info('已在本机解密显示已保存的 Key，20 秒后自动隐藏。')
    } catch (err) {
      setKeyError(readableError(err))
    }
  }

  const saveAI = async (): Promise<void> => {
    setAiBusy(true)
    setKeyError('')
    setTestResult(null)
    const preset = providerPreset(provider)
    const effectiveBase =
      provider === 'opencode-go' && !isOpenCodeEndpoint(baseUrl) ? preset.baseUrl : baseUrl.trim()
    const effectiveModel = model.trim() || preset.models[0] || ''
    if (!effectiveModel) {
      setKeyError('请填写模型名称。')
      setAiBusy(false)
      return
    }
    try {
      const next = await getAPI().settings.save({
        ai: {
          provider,
          baseUrl: effectiveBase,
          model: effectiveModel,
          temperature: Number(temperature) || 0.35,
          maxTokens: Number(maxTokens) || 4096,
          ...(apiKey.trim() ? { apiKey: apiKey.trim() } : {})
        }
      })
      setBaseUrl(next.ai.baseUrl)
      setModel(next.ai.model)
      setSettings(next)
      setApiKey('')
      setShowKey(false)
      setRevealed(false)
      if (revealTimer.current) {
        window.clearTimeout(revealTimer.current)
        revealTimer.current = null
      }
      if (!next.ai.hasApiKey) {
        setKeyError('还没有保存 API Key。文献检索和数据工具仍可正常使用。')
        return
      }
      const result = await getAPI().settings.testAI()
      setTestResult(result)
      if (result.ok) toast.success('AI 引擎连接成功。')
      else toast.error(result.message)
    } catch (err) {
      setKeyError(readableError(err))
    } finally {
      setAiBusy(false)
    }
  }

  const clearKey = async (): Promise<void> => {
    if (!clearKeyArmed) {
      setClearKeyArmed(true)
      return
    }
    try {
      const next = await getAPI().settings.save({ ai: { clearApiKey: true } })
      setSettings(next)
      setClearKeyArmed(false)
      setTestResult(null)
      toast.success('本机保存的 API Key 已移除。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const saveSources = async (): Promise<void> => {
    if (!sourceIds.length) {
      toast.error('至少保留一个文献来源。')
      return
    }
    setSourceBusy(true)
    try {
      const next = await getAPI().settings.save({
        literature: {
          enabledSources: sourceIds,
          contactEmail: email.trim(),
          defaultOpenAccessOnly: openOnly,
          maxResultsPerSource: Number(maxResults) || 20,
          ...(s2Key.trim() ? { semanticScholarApiKey: s2Key.trim() } : {})
        }
      })
      setSettings(next)
      setS2Key('')
      toast.success('文献来源设置已保存。')
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setSourceBusy(false)
    }
  }

  const clearS2Key = async (): Promise<void> => {
    if (!clearS2Armed) {
      setClearS2Armed(true)
      return
    }
    try {
      const next = await getAPI().settings.save({ literature: { clearSemanticScholarKey: true } })
      setSettings(next)
      setClearS2Armed(false)
      toast.success('Semantic Scholar Key 已移除。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const saveCampus = async (): Promise<void> => {
    setCampusBusy(true)
    try {
      if (vpnUrl && !/^https?:\/\//i.test(vpnUrl)) throw new Error('VPN 地址必须以 http:// 或 https:// 开头。')
      const cleaned: Record<string, string> = {}
      for (const [rawKey, rawValue] of Object.entries(searchUrls)) {
        const key = normalizeCampusSearchSource(rawKey)
        if (!key) continue
        const value = String(rawValue ?? '').trim()
        if (!value) continue
        const label = campusSearchLabel(key)
        if (!/^https?:\/\//i.test(value)) throw new Error(`${label}检索模板必须以 http:// 或 https:// 开头。`)
        if (!/\{q\}/i.test(value)) throw new Error(`${label}检索模板需要包含 {q} 作为检索词占位符。`)
        cleaned[key] = value.slice(0, 3000)
      }
      const next = await getAPI().settings.save({ campus: { vpnUrl: vpnUrl.trim(), searchUrls: cleaned } })
      setSettings(next)
      toast.success('校园通道与检索模板已保存。')
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setCampusBusy(false)
    }
  }

  const updateUI = async (patch: Partial<AppSettings['ui']>): Promise<void> => {
    try {
      const next = await getAPI().settings.save({ ui: patch })
      setSettings(next)
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const updateDesktop = async (patch: Partial<AppSettings['desktop']>): Promise<void> => {
    try {
      const next = await getAPI().settings.save({ desktop: patch })
      setSettings(next)
    } catch (err) {
      toast.error(readableError(err))
    }
  }
  const resetOnboarding = async (): Promise<void> => {
    try {
      const next = await getAPI().settings.resetOnboarding()
      setSettings(next)
      setResetOpen(false)
      toast.info('引导已重新开启。已有项目、文献和数据不会被删除。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const openExternal = (url: string): void => {
    void getAPI().app.openExternal(url).catch(() => toast.error('无法打开链接。'))
  }

  return (
    <div className="page settings-page">
      <PageHead
        index="09"
        kicker="SETTINGS · LOCAL CONFIGURATION"
        title={<>设置<span className="dot">.</span></>}
        lede="配置模型、文献来源与界面偏好。密钥只保存在本机，所有改动立即生效。"
      />
      <div className="settings-layout">
        <aside className="settings-nav">
          {SECTIONS.map((item) => (
            <button
              key={item.id}
              type="button"
              className={cx('settings-nav__item', section === item.id && 'is-active')}
              onClick={() => setSection(item.id)}
            >
              {item.icon}
              {item.label}
            </button>
          ))}
          <div className="settings-nav__foot">
            <LogoMark size={23} />
            <span>SciArk {bootstrap?.appVersion ?? '1.0.0'}</span>
            <small>Electron {bootstrap?.electronVersion ?? '—'}</small>
          </div>
        </aside>

        <main className="settings-main">
          {section === 'ai' ? (
            <section className="settings-panel">
              <div className="settings-panel__head">
                <div>
                  <div className="eyebrow">AI ENGINE / 模型</div>
                  <h2>连接你的模型。</h2>
                  <p>智研方舟不代理 AI 请求。Key 由 Windows 系统凭据能力加密，只有主进程可读取。</p>
                </div>
                <span className={cx('ai-conn-state', settings.ai.hasApiKey ? 'is-on' : '')}>
                  <span className={cx('status-dot', settings.ai.hasApiKey ? 'status-dot--live' : 'status-dot--warn')} />
                  {settings.ai.hasApiKey ? '已连接' : '未连接'}
                </span>
              </div>
              <div className="provider-choice settings-provider">
                {AI_PROVIDERS.map((preset) => (
                  <button
                    key={preset.id}
                    type="button"
                    className={cx('provider-card', provider === preset.id && 'is-selected')}
                    onClick={() => selectProvider(preset.id)}
                  >
                    <span className="provider-card__mark">{preset.mark}</span>
                    <span><b>{preset.name}</b><small>{preset.description}</small></span>
                    {provider === preset.id ? <CheckCircle size={17} weight="fill" /> : null}
                  </button>
                ))}
              </div>
              <div className="settings-form">
                <Field
                  label="API Key"
                  hint={
                    revealed
                      ? '已在本机解密显示，20 秒后自动隐藏；请勿截屏或分享。'
                      : showKey && apiKey
                        ? '正在显示输入的 Key。'
                        : settings.ai.hasApiKey
                          ? `已保存 Key · 尾号 ${settings.ai.keyHint} · 点击眼睛可查看`
                          : '仅保存在本机。若系统不支持安全存储，将拒绝保存。'
                  }
                >
                  <div className="input-wrap">
                    <input
                      className="input"
                      style={{ paddingRight: 44 }}
                      type={showKey ? 'text' : 'password'}
                      value={apiKey}
                      autoComplete="off"
                      placeholder={settings.ai.hasApiKey ? '输入新 Key 可覆盖现有凭据' : 'sk-…'}
                      onChange={(event) => {
                        setApiKey(event.currentTarget.value)
                        setRevealed(false)
                      }}
                    />
                    <button
                      type="button"
                      className="input-wrap__action btn btn--ghost btn--icon"
                      onClick={() => void toggleReveal()}
                      aria-label={showKey ? '隐藏 Key' : '显示 Key'}
                      title={showKey ? '隐藏 Key' : settings.ai.hasApiKey ? '显示已保存的 Key' : '显示 Key'}
                    >
                      {showKey ? <EyeSlash size={16} /> : <Eye size={16} />}
                    </button>
                  </div>
                </Field>
                <div className="field-row">
                  <Field label="Base URL" hint="可直接填 https://api.deepseek.com，或包含 /v1 的兼容网关。">
                    <input className="input" value={baseUrl} onChange={(event) => setBaseUrl(event.currentTarget.value)} />
                  </Field>
                  <Field label="模型">
                    <input className="input" value={model} onChange={(event) => setModel(event.currentTarget.value)} />
                  </Field>
                </div>
                <div className="model-presets">
                  <span className="hint">{activePreset.models.length ? `${activePreset.name} 常用预设：` : '模型名称：'}</span>
                  {activePreset.models.map((name) => (
                    <button key={name} type="button" className={cx('model-chip', model === name && 'is-active')} onClick={() => { setModel(name); setTestResult(null) }}>
                      {name}
                    </button>
                  ))}
                  <button type="button" className="link-btn" onClick={() => void loadModels()} disabled={modelsBusy}>
                    <ArrowsClockwise size={12} style={{ verticalAlign: '-1px', marginRight: 3 }} />
                    {modelsBusy ? '正在获取模型…' : '获取模型列表'}
                  </button>
                  {activePreset.keyUrl ? (
                    <button type="button" className="link-btn" onClick={() => openExternal(activePreset.keyUrl)}>获取 API Key ↗</button>
                  ) : null}
                  {activePreset.docsUrl ? (
                    <button type="button" className="link-btn" onClick={() => openExternal(activePreset.docsUrl!)}>接口文档 ↗</button>
                  ) : null}
                </div>
                {modelsOpen ? (
                  <div className="model-picker panel panel--flat">
                    <div className="model-picker__head">
                      <MagnifyingGlass size={14} />
                      <input
                        className="model-picker__filter"
                        value={modelsFilter}
                        onChange={(event) => setModelsFilter(event.currentTarget.value)}
                        placeholder="筛选模型 id…"
                        autoFocus
                      />
                      <span className="hint">{models.length ? `${models.length} 个` : ''}</span>
                      <button type="button" className="modal__close" style={{ width: 24, height: 24 }} onClick={() => setModelsOpen(false)} aria-label="关闭模型列表">
                        <X size={13} />
                      </button>
                    </div>
                    {modelsError ? <div className="inline-error" style={{ margin: '8px 0 0' }}>{modelsError}</div> : null}
                    {modelsBusy ? <div className="hint" style={{ padding: '10px 0' }}>正在向服务商读取 /models…</div> : null}
                    <div className="model-picker__list">
                      {customModels
                        .filter((id) => !models.some((item) => item.id === id))
                        .map((id) => (
                          <button
                            key={`custom-${id}`}
                            type="button"
                            className={cx('model-picker__item', model === id && 'is-active')}
                            onClick={() => useCustomModel(id)}
                          >
                            <span className="model-picker__id mono">{id}</span>
                            <span className="tag">手动</span>
                          </button>
                        ))}
                      {models
                        .filter((item) => !modelsFilter.trim() || item.id.toLowerCase().includes(modelsFilter.trim().toLowerCase()))
                        .map((item) => (
                          <button
                            key={item.id}
                            type="button"
                            className={cx('model-picker__item', model === item.id && 'is-active')}
                            onClick={() => {
                              setModel(item.id)
                              setModelsOpen(false)
                              setTestResult(null)
                            }}
                          >
                            <span className="model-picker__id mono">{item.id}</span>
                            {item.free ? <span className="tag tag--signal">FREE</span> : null}
                            {item.ownedBy ? <small>{item.ownedBy}</small> : null}
                          </button>
                        ))}
                      {!modelsBusy && !modelsError && models.length > 0 && modelsFilter.trim() && !models.some((item) => item.id.toLowerCase().includes(modelsFilter.trim().toLowerCase())) ? (
                        <div className="hint" style={{ padding: '10px 0' }}>没有匹配的模型。</div>
                      ) : null}
                    </div>
                    <div className="model-picker__custom">
                      <input
                        className="input"
                        placeholder="手动输入模型 id，例如 deepseek-v4.1-flash-free"
                        value={customModelInput}
                        onChange={(event) => setCustomModelInput(event.currentTarget.value)}
                        onKeyDown={(event) => {
                          if (event.key === 'Enter') {
                            event.preventDefault()
                            useCustomModel()
                          }
                        }}
                      />
                      <Button size="sm" variant="primary" disabled={!customModelInput.trim()} onClick={() => useCustomModel()}>
                        使用
                      </Button>
                    </div>
                    {models.length > 0 && !models.some((item) => item.id === model) ? (
                      <div className="hint" style={{ padding: '6px 10px', borderTop: '1px solid var(--line)' }}>
                        当前模型「{model}」不在服务商公开列表中：可能是 OpenCode 客户端专属、地区受限或已下线；仍可保存并测试，失败时以服务端错误为准。
                      </div>
                    ) : null}
                  </div>
                ) : null}
                {activePreset.note ? (
                  <div className="provider-note">
                    <Sparkle size={14} />
                    <span>{activePreset.note}</span>
                  </div>
                ) : null}
                <div className="field-row">
                  <Field label={`温度 · ${temperature}`} hint="越低越稳定；学术改写建议 0.2–0.5。">
                    <input className="range" type="range" min="0" max="1" step="0.05" value={temperature} onChange={(event) => setTemperature(event.currentTarget.value)} />
                  </Field>
                  <Field label="单次最大输出 Token" hint="范围 512–131,072；1M 上下文模型可适当调高输出预算。">
                    <input className="input" type="number" min={512} max={131072} step={1024} value={maxTokens} onChange={(event) => setMaxTokens(event.currentTarget.value)} />
                  </Field>
                </div>
                {keyError ? <div className="inline-error" style={{ margin: 0 }}>{keyError}</div> : null}
                {testResult ? (
                  <div className={cx('settings-test', testResult.ok ? 'is-ok' : 'is-bad')}>
                    {testResult.ok ? <CheckCircle size={15} weight="fill" /> : <Warning size={15} />}
                    <div><b>{testResult.ok ? '连接成功' : '连接失败'}</b><span>{testResult.message}{testResult.ok ? ` · ${testResult.latencyMs ?? 0} ms · ${testResult.model ?? model}` : ''}</span></div>
                  </div>
                ) : null}
                <div className="settings-actions">
                  {settings.ai.hasApiKey ? (
                    <Button variant={clearKeyArmed ? 'danger' : 'ghost'} size="sm" icon={<Trash size={13} />} onClick={() => void clearKey()}>
                      {clearKeyArmed ? '再次点击确认移除' : '移除本机 Key'}
                    </Button>
                  ) : <span className="hint">Key 不会出现在导出文件或日志中。</span>}
                  <Button variant="primary" loading={aiBusy} icon={<Plug size={14} />} onClick={() => void saveAI()}>
                    保存并测试连接
                  </Button>
                </div>
              </div>
            </section>
          ) : null}

          {section === 'sources' ? (
            <section className="settings-panel">
              <div className="settings-panel__head">
                <div>
                  <div className="eyebrow">LITERATURE SOURCES / 来源</div>
                  <h2>默认只走向开放。</h2>
                  <p>免费来源只保证题录可检索。开放获取状态与全文权限以来源页面为准；学校订阅资源通过校园通道正常访问。</p>
                </div>
              </div>
              <div className="settings-source-grid">
                {LITERATURE_SOURCES.map((source) => {
                  const on = sourceIds.includes(source.id)
                  return (
                    <button
                      type="button"
                      key={source.id}
                      className={cx('settings-source', on && 'is-on')}
                      onClick={() => setSourceIds((prev) => (on ? prev.filter((s) => s !== source.id) : [...prev, source.id]))}
                    >
                      <span className="settings-source__check">{on ? '✓' : ''}</span>
                      <div>
                        <b>{source.name}</b>
                        <span>{source.description}</span>
                        <small>{source.domain} · {source.coverage}</small>
                      </div>
                    </button>
                  )
                })}
              </div>
              <div className="settings-form">
                <div className="field-row">
                  <Field label="API 礼貌联系邮箱" hint="可留空。部分开放 API 会用它识别礼貌流量。">
                    <input className="input" type="email" value={email} onChange={(event) => setEmail(event.currentTarget.value)} />
                  </Field>
                  <Field label="每个来源最多题录数">
                    <input className="input" type="number" min={5} max={50} value={maxResults} onChange={(event) => setMaxResults(event.currentTarget.value)} />
                  </Field>
                </div>
                <div className="settings-row-toggle">
                  <div><b>默认只看开放获取</b><span>会减少结果，但优先返回可直接阅读的记录。</span></div>
                  <Switch checked={openOnly} onChange={setOpenOnly} label="默认只看开放获取" />
                </div>
                <div className="settings-key-card">
                  <div className="row row--between" style={{ gap: 12 }}>
                    <div><span className="label">Semantic Scholar API Key · 可选</span><p>不填也能尝试，但共享速率可能返回 429。</p></div>
                    <span className={cx('ai-conn-state', settings.literature.hasSemanticScholarKey && 'is-on')}>
                      <span className={cx('status-dot', settings.literature.hasSemanticScholarKey ? 'status-dot--live' : 'status-dot--muted')} />
                      {settings.literature.hasSemanticScholarKey ? '已配置' : '可选'}
                    </span>
                  </div>
                  <div className="row" style={{ gap: 6, marginTop: 8 }}>
                    <input className="input" type="password" placeholder={settings.literature.hasSemanticScholarKey ? '输入新 Key 可覆盖' : '可选'} value={s2Key} onChange={(event) => setS2Key(event.currentTarget.value)} />
                    {settings.literature.hasSemanticScholarKey ? (
                      <Button size="sm" variant={clearS2Armed ? 'danger' : 'ghost'} onClick={() => void clearS2Key()}>
                        {clearS2Armed ? '确认移除' : '移除'}
                      </Button>
                    ) : null}
                  </div>
                </div>
                <div className="settings-actions">
                  <span className="hint">更改只影响之后的检索。</span>
                  <Button variant="primary" loading={sourceBusy} onClick={() => void saveSources()}>保存来源设置</Button>
                </div>
              </div>
            </section>
          ) : null}

          {section === 'campus' ? (
            <section className="settings-panel">
              <div className="settings-panel__head">
                <div>
                  <div className="eyebrow">CAMPUS ACCESS / 校园</div>
                  <h2>用你的学校订阅，正常访问。</h2>
                  <p>校园通道是一个独立的持久化浏览窗口。SciArk 不读取、不保存学校账号，也不会绕过知网或其他数据库的访问控制。</p>
                </div>
                <Button icon={<LockKey size={14} />} onClick={openCampus}>打开校园通道</Button>
              </div>
              <div className="settings-form">
                <div ref={schoolPickerRef}>
                  <CampusSchoolPicker />
                </div>
                <Field
                  label="学校 VPN / WebVPN 入口（高级覆盖）"
                  hint="在上方选择学校后会自动填入；自动入口不可用时，可在这里手动覆盖。下方手动填写的校园检索模板始终优先于学校派生模板。"
                >
                  <input
                    className="input"
                    value={vpnUrl}
                    placeholder="https://webvpn.your-university.edu.cn/"
                    onChange={(event) => setVpnUrl(event.currentTarget.value)}
                  />
                </Field>
                <div className="campus-search-templates">
                  <div className="campus-search-templates__head">
                    <h4>校园检索 URL 模板</h4>
                    <p>
                      可选。先在校园窗口中打开 WebVPN 版数据库并检索一次，复制地址栏，把检索词替换成 <code>{'{q}'}</code>。
                      已打开的校园结果页会被优先读取，不需要模板。
                    </p>
                    {settings.campus.school ? (
                      <p className="campus-search-templates__derived">
                        已按「{settings.campus.school.name}」自动生成 {Object.keys(settings.campus.school.templates).length} 条模板；
                        下方填写的内容优先于自动模板，留空则沿用。
                      </p>
                    ) : null}
                  </div>
                  {PRIMARY_CAMPUS_TEMPLATES.map((item) => {
                    const access = campusSearchAccess(item.key, campusTemplates)
                    return (
                      <Field
                        key={item.key}
                        label={
                          <span className="campus-template-label">
                            {item.label}检索模板
                            <span className={cx('campus-template-status', access === 'auto' && 'is-auto')}>
                              {access === 'auto' ? '自动检索' : '手动进入'}
                            </span>
                          </span>
                        }
                        hint={item.key === 'scholar' ? '校园网内可用的 Scholar 检索地址，可含 {q} 与 {limit}。' : '粘贴 WebVPN 版检索结果页 URL，用 {q} 代替检索词。'}
                      >
                        <input
                          className="input"
                          value={searchUrls[item.key] ?? ''}
                          placeholder={item.placeholder}
                          onChange={(event) => {
                            const value = event.currentTarget.value
                            setSearchUrls((current) => ({ ...current, [item.key]: value }))
                          }}
                        />
                      </Field>
                    )
                  })}
                  <details className="campus-search-more">
                    <summary>其他校园平台的检索模板（可选）· {OTHER_CAMPUS_TEMPLATES.length} 个</summary>
                    <p className="hint">
                      只有支持查询参数的平台才有内置地址；其余可粘贴 WebVPN 结果页地址并把检索词换成 <code>{'{q}'}</code>。
                    </p>
                    <div className="campus-search-more__grid">
                      {OTHER_CAMPUS_TEMPLATES.map((item) => {
                        const access = campusSearchAccess(item.key, campusTemplates)
                        return (
                          <Field
                            key={item.key}
                            label={
                              <span className="campus-template-label">
                                {item.label}
                                <span className={cx('campus-template-status', access === 'auto' && 'is-auto')}>
                                  {access === 'auto' ? '自动检索' : '手动进入'}
                                </span>
                              </span>
                            }
                          >
                            <input
                              className="input"
                              value={searchUrls[item.key] ?? ''}
                              placeholder={item.builtin ? '可覆盖内置检索地址' : 'https://wvpn.../path?q={q}'}
                              onChange={(event) => {
                                const value = event.currentTarget.value
                                setSearchUrls((current) => ({ ...current, [item.key]: value }))
                              }}
                            />
                          </Field>
                        )
                      })}
                    </div>
                  </details>
                  <p className="hint">
                    直连被验证码拦截时，模板会指向校园 WebVPN 内的检索页；没有模板的数据库仍可从校园窗口手动打开查询。
                  </p>
                </div>
                <CampusDatabases
                  onPickSchool={() => schoolPickerRef.current?.scrollIntoView({ behavior: 'smooth', block: 'center' })}
                />
                <CampusPageSchemas />
                <div className="campus-protocol">
                  <h4>推荐工作流</h4>
                  <ol>
                    <li>打开校园通道，在登录页使用自己的统一身份认证。</li>
                    <li>从学校数据库门户进入中国知网，检索并勾选题录。</li>
                    <li>使用“导出 / 参考文献”导出 RIS 或 EndNote。</li>
                    <li>回到文献雷达导入文件，全文 PDF 按学校许可使用。</li>
                  </ol>
                </div>
                <div className="settings-actions">
                  <span className="hint">会话与 Cookie 保存在独立的 Electron 分区中。</span>
                  <Button variant="primary" loading={campusBusy} onClick={() => void saveCampus()}>保存校园设置</Button>
                </div>
              </div>
            </section>
          ) : null}

          {section === 'desktop' ? (
            <section className="settings-panel">
              <div className="settings-panel__head">
                <div>
                  <div className="eyebrow">DESKTOP / 桌面</div>
                  <h2>关闭窗口时，交给后台还是退出。</h2>
                  <p>有任务运行时，SciArk 会先提醒你。默认询问一次，之后可在本页调整。</p>
                </div>
              </div>
              <div className="settings-form">
                <Field label="关闭主窗口时" hint="“最小化到托盘”会让计算、深度研究和写作任务继续在后台运行。">
                  <Segmented
                    value={settings.desktop.closeAction}
                    options={[
                      { value: 'ask', label: '每次询问' },
                      { value: 'tray', label: '最小化到托盘' },
                      { value: 'quit', label: '直接退出' }
                    ]}
                    onChange={(value) =>
                      void updateDesktop({
                        closeAction: value as AppSettings['desktop']['closeAction'],
                        ...(value === 'ask' ? { skipClosePrompt: false } : {})
                      })
                    }
                  />
                </Field>
                <Field label="运行任务时提醒" hint="任务包括计算队列、深度研究运行和正在执行的代理会话。关闭前会弹出警告并列出数量。">
                  <Switch
                    checked={!settings.desktop.skipClosePrompt}
                    onChange={(checked) => void updateDesktop({ skipClosePrompt: !checked })}
                    label="关闭前询问"
                  />
                </Field>
                <div className="appearance-note">
                  <Monitor size={16} />
                  <div>
                    <b>托盘仍在工作</b>
                    <p>最小化后可从系统托盘重新打开工作台。选择“直接退出”时，未完成的任务会被标记为中断，但已产生的输出会保留。</p>
                  </div>
                </div>
                <div className="settings-actions">
                  <Button
                    variant="ghost"
                    icon={<ArrowsClockwise size={14} />}
                    onClick={() => void updateDesktop({ closeAction: 'ask', skipClosePrompt: false })}
                  >
                    恢复每次询问
                  </Button>
                </div>
              </div>
            </section>
          ) : null}

          {section === 'studio' ? <StudioSettingsPanel /> : null}

          {section === 'usage' ? <UsagePanel /> : null}

          {section === 'appearance' ? (
            <section className="settings-panel">
              <div className="settings-panel__head">
                <div>
                  <div className="eyebrow">APPEARANCE / 界面</div>
                  <h2>把界面调到适合长时间工作。</h2>
                  <p>智研方舟采用低干扰的纸面与仪器风格。减少动效不会影响任何功能。</p>
                </div>
              </div>
              <div className="settings-form">
                <div className="settings-row-toggle">
                  <div><b>减少界面动效</b><span>关闭页面转场、扫描脉冲与印章动画。</span></div>
                  <Switch checked={settings.ui.reduceMotion} onChange={(checked) => void updateUI({ reduceMotion: checked })} label="减少界面动效" />
                </div>
                <Field label="界面缩放" hint="影响整个工作台的可读尺寸，不改变窗口尺寸。">
                  <Segmented
                    value={String(settings.ui.fontScale)}
                    options={[
                      { value: '0.95', label: '紧凑 95%' },
                      { value: '1', label: '标准 100%' },
                      { value: '1.08', label: '舒适 108%' }
                    ]}
                    onChange={(value) => void updateUI({ fontScale: Number(value) })}
                  />
                </Field>
                <ThemeGallery />
                <div className="appearance-note">
                  <Palette size={16} />
                  <div>
                    <b>纸面 / 海图</b>
                    <p>主色来自航海图与野外记录纸：暖纸底、深墨侧栏、黄绿航标和朱红校正。全应用可离线使用，不依赖 Web 字体。</p>
                  </div>
                </div>
              </div>
            </section>
          ) : null}

          {section === 'data' ? (
            <section className="settings-panel">
              <div className="settings-panel__head">
                <div>
                  <div className="eyebrow">DATA &amp; PRIVACY / 数据</div>
                  <h2>数据留在你的机器上。</h2>
                  <p>项目、文献、数据和文稿保存在本地 SQLite。只有你主动触发的模型请求会发送必要上下文。</p>
                </div>
              </div>
              <div className="privacy-blocks">
                <div className="privacy-card">
                  <LockKey size={18} />
                  <div><b>API Key 加密</b><p>使用 Electron safeStorage / Windows DPAPI。即使复制数据目录，Key 也不会以明文存在。</p></div>
                </div>
                <div className="privacy-card">
                  <Database size={18} />
                  <div><b>本地数据库</b><p>{bootstrap?.dataPath}<br />数据库包含项目、文献、数据与分析结果。删除课题会级联删除对应物证。</p></div>
                </div>
                <div className="privacy-card">
                  <Key size={18} />
                  <div><b>模型请求范围</b><p>AI 仅收到完成当前任务所需的片段，例如选中的文献摘要或计算结果。不会自动上传全部数据目录。</p></div>
                </div>
              </div>
              <div className="settings-actions" style={{ marginTop: 16 }}>
                <Button icon={<Database size={14} />} onClick={() => void getAPI().app.openDataFolder()}>打开数据目录</Button>
                <Button variant="ghost" icon={<LockKey size={14} />} onClick={() => setHelpOpen(true, 'privacy')}>查看隐私说明</Button>
              </div>
            </section>
          ) : null}

          {section === 'about' ? (
            <section className="settings-panel">
              <div className="settings-panel__head">
                <div>
                  <div className="eyebrow">GUIDE &amp; ABOUT / 关于</div>
                  <h2>重新走一遍，或看看方舟的边界。</h2>
                  <p>引导只影响首次配置流程，不会删除任何项目。所有 AI 输出都需要研究者的判断。</p>
                </div>
              </div>
              <div className="about-grid">
                <button type="button" className="about-card" onClick={() => setHelpOpen(true, 'start')}>
                  <BookOpen size={18} />
                  <b>使用手册</b>
                  <span>浏览模块说明、知网工作流、快捷键与常见问题。</span>
                </button>
                <button type="button" className="about-card" onClick={() => setResetOpen(true)}>
                  <GearSix size={18} />
                  <b>重新运行引导</b>
                  <span>重新检查 AI 引擎、文献来源与演示课题。已有数据保留。</span>
                </button>
                <button type="button" className="about-card" onClick={() => setPage('agents')}>
                  <Sparkle size={18} />
                  <b>查看智能体名册</b>
                  <span>阅读每个角色的系统指令、工作流与运行记录。</span>
                </button>
              </div>
              <div className="about-meta">
                <div><span className="eyebrow">VERSION</span><b>SciArk {bootstrap?.appVersion ?? '1.0.0'}</b><span>Electron {bootstrap?.electronVersion} · Windows</span></div>
                <div><span className="eyebrow">DATA MODE</span><b>Local-first</b><span>无遥测 · 无云同步 · 默认免费来源</span></div>
                <div><span className="eyebrow">AI POLICY</span><b>Human-in-the-loop</b><span>AI 产物必须核验，不能替代伦理审查</span></div>
              </div>
              <div className="about-foot">
                <LogoMark size={30} />
                <p>智研方舟 SciArk · 从问题到成稿的本地优先科研工作台。</p>
                <span className="mono">{formatCoordinates(geo)}</span>
              </div>
            </section>
          ) : null}
        </main>
      </div>

      <Modal
        open={resetOpen}
        onOpenChange={setResetOpen}
        title="重新运行引导？"
        description="引导会重新打开，但已有课题、文献、数据与文稿不会删除。"
        footer={
          <>
            <Button variant="ghost" onClick={() => setResetOpen(false)}>取消</Button>
            <Button variant="primary" onClick={() => void resetOnboarding()}>重新开启引导</Button>
          </>
        }
      >
        <div className="ob-warning"><Warning size={16} /><span>你会在下一步离开当前页面进入引导。API Key 与已有数据保持原样；可以随时再次跳过。</span></div>
      </Modal>
    </div>
  )
}




