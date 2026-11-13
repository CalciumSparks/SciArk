import { useEffect, useState } from 'react'
import type { ReactElement } from 'react'
import { Check, Palette, WarningCircle } from '@phosphor-icons/react'
import { getAPI, readableError } from '@/lib/api'
import { useAppStore } from '@/store/app'
import type { ThemeId } from '@shared/types'
import '@/styles/theme-gallery.css'

interface ThemeMeta {
  id: ThemeId
  name: string
  en: string
  concept: string
  specs: string[]
  palette: string[]
}

export interface ThemeGalleryProps {
  compact?: boolean
}

const DEFAULT_THEME: ThemeId = 'voyage'

const THEMES: ThemeMeta[] = [
  {
    id: 'voyage',
    name: '航程',
    en: 'VOYAGE',
    concept:
      'atelier-zero：羊皮纸、活字衬线、珊瑚色书签。侧栏像一册书的目录，面板是平铺的印刷页。',
    specs: ['衬线 · 2px 直角', '书目录侧栏', '羊皮纸纹'],
    palette: ['#efe7d2', '#15140f', '#ed6f5c', '#e9b94a', '#5f6444']
  },
  {
    id: 'observatory',
    name: '观星台',
    en: 'OBSERVATORY',
    concept:
      'mission-control：深空网格、遥测等宽字、青色信号与琥珀警示。侧栏是一条仪表轨道，信息密度最高。',
    specs: ['等宽 · 4px 网格', '仪表轨道', '扫描线'],
    palette: ['#0b1120', '#111827', '#00d4ff', '#ffb800', '#ff4757']
  },
  {
    id: 'herbarium',
    name: '标本册',
    en: 'HERBARIUM',
    concept:
      'kami：压花米白纸、墨蓝手写目录、苔绿抽屉。细衬线标题与虚线分隔，阴影几乎为零。',
    specs: ['标本衬线 · 8px', '抽屉侧栏', '压花纸纹'],
    palette: ['#f5f4ed', '#1b365d', '#4f6b4a', '#a9713f', '#c9b25c']
  },
  {
    id: 'celadon',
    name: '青瓷',
    en: 'CELADON',
    concept:
      '青瓷展柜：灰青釉面、釉白卡片、宋体大字与开片纹理。大留白、胶囊控件、柔和圆角。',
    specs: ['宋体 · 20px 圆角', '展柜侧栏', '釉面开片'],
    palette: ['#dfe8e3', '#eef3ef', '#1f3b32', '#356c5c', '#d9cda8']
  }
]

const THEME_IDS: string[] = THEMES.map((theme) => theme.id)

function isThemeId(value: unknown): value is ThemeId {
  return typeof value === 'string' && THEME_IDS.includes(value)
}

export default function ThemeGallery({ compact = false }: ThemeGalleryProps): ReactElement {
  const [current, setCurrent] = useState<ThemeId>(DEFAULT_THEME)
  const [busy, setBusy] = useState<ThemeId | null>(null)
  const [ready, setReady] = useState(false)
  const [available, setAvailable] = useState(false)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    let cancelled = false

    const load = async (): Promise<void> => {
      try {
        const settings = await getAPI().settings.get()
        if (cancelled) return
        const stored = settings.ui?.theme
        const theme = isThemeId(stored) ? stored : DEFAULT_THEME
        setCurrent(theme)
        setAvailable(true)
        document.documentElement.dataset.theme = theme
      } catch (err) {
        if (!cancelled) setError(readableError(err))
      } finally {
        if (!cancelled) setReady(true)
      }
    }

    void load()
    return () => {
      cancelled = true
    }
  }, [])

  const selectTheme = async (theme: ThemeId): Promise<void> => {
    if (!ready || !available || busy !== null || theme === current) return
    const previous = current
    setCurrent(theme)
    setError(null)
    setBusy(theme)
    document.documentElement.dataset.theme = theme
    try {
      const next = await getAPI().settings.save({ ui: { theme } })
      useAppStore.getState().setSettings(next)
    } catch (err) {
      setCurrent(previous)
      document.documentElement.dataset.theme = previous
      setError(readableError(err))
    } finally {
      setBusy(null)
    }
  }

  return (
    <div className={compact ? 'theme-gallery theme-gallery--compact' : 'theme-gallery'}>
      <div className="theme-gallery__head">
        <span className="theme-gallery__eyebrow">THEMES / 主题材质</span>
        <span className="theme-gallery__count">04</span>
      </div>

      <div className="theme-gallery__grid" role="radiogroup" aria-label="界面主题">
        {THEMES.map((theme) => {
          const active = theme.id === current
          const saving = busy === theme.id
          return (
            <button
              key={theme.id}
              type="button"
              role="radio"
              aria-checked={active}
              aria-busy={saving || undefined}
              aria-label={`${theme.name}主题`}
              data-theme={theme.id}
              className={[
                'theme-card',
                active ? 'is-current' : '',
                saving ? 'is-busy' : ''
              ]
                .filter(Boolean)
                .join(' ')}
              disabled={!ready || !available || busy !== null}
              onClick={() => {
                void selectTheme(theme.id)
              }}
            >
              <span className="theme-card__preview" data-theme={theme.id} aria-hidden="true">
                <span className="theme-preview__rail">
                  <i className="theme-preview__dot" />
                  <i className="theme-preview__line" />
                  <i className="theme-preview__line theme-preview__line--short" />
                  <i className="theme-preview__line" />
                  <i className="theme-preview__line theme-preview__line--short" />
                </span>
                <span className="theme-preview__page">
                  <i className="theme-preview__eyebrow" />
                  <b className="theme-preview__title">Aa</b>
                  <i className="theme-preview__meta" />
                  <span className="theme-preview__card">
                    <i />
                    <i />
                  </span>
                </span>
                <i className="theme-preview__accent theme-preview__accent--pine" />
                <i className="theme-preview__accent theme-preview__accent--red" />
                <i className="theme-preview__accent theme-preview__accent--signal" />
              </span>

              <span className="theme-card__body">
                <span className="theme-card__title">
                  <span className="theme-card__name">{theme.name}</span>
                  {active ? (
                    <span className="theme-card__mark">
                      <Check size={10} weight="bold" />
                      当前
                    </span>
                  ) : (
                    <span className="theme-card__en">{theme.en}</span>
                  )}
                </span>
                <span className="theme-card__concept">{theme.concept}</span>
                <span className="theme-card__specs">
                  {theme.specs.map((spec) => (
                    <span key={`${theme.id}-${spec}`} className="theme-card__spec">
                      {spec}
                    </span>
                  ))}
                </span>
                <span className="theme-card__swatches">
                  {theme.palette.map((color, index) => (
                    <i key={`${theme.id}-${index}`} style={{ background: color }} />
                  ))}
                </span>
              </span>
            </button>
          )
        })}
      </div>

      {error ? (
        <p className="theme-gallery__error" role="alert">
          <WarningCircle size={14} weight="fill" />
          {error}
        </p>
      ) : null}

      <p className="theme-gallery__note">
        <Palette size={13} />
        主题保存在本机设置中，选中后立即生效。每套主题会同时改写字体、圆角、密度与侧栏形态；跟随系统外观尚未接入。
      </p>
    </div>
  )
}
