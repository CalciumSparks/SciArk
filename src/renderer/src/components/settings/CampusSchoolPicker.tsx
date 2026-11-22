import { useEffect, useRef, useState } from 'react'
import {
  ArrowClockwise,
  CheckCircle,
  GraduationCap,
  MagnifyingGlass,
  ShieldCheck,
  Trash,
  Warning,
  X
} from '@phosphor-icons/react'
import type { CampusSchoolAccess, CampusSchoolSearchResult } from '@shared/types'
import { CAMPUS_SCHOOL_ACCESS_LABEL } from '@shared/campusRegistry'
import { useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'
import { LoadingRows } from '@/components/ui/Field'
import { cx, formatDate } from '@/lib/format'
import './campus-school-picker.css'

const NUMBER = new Intl.NumberFormat('zh-CN')

function selectionAccess(school: {
  vpnHost: string
  carsiIdp: string
  roots: string[]
}): CampusSchoolAccess {
  if (school.vpnHost) return 'webvpn'
  if (school.carsiIdp) return 'carsi'
  if (school.roots.length > 0) return 'portal'
  return 'none'
}

export function CampusSchoolPicker(): React.JSX.Element {
  const settings = useAppStore((s) => s.settings)!
  const setSettings = useAppStore((s) => s.setSettings)
  const school = settings.campus.school

  const [query, setQuery] = useState('')
  const [debounced, setDebounced] = useState('')
  const [reload, setReload] = useState(0)
  const [result, setResult] = useState<CampusSchoolSearchResult | null>(null)
  const [loading, setLoading] = useState(false)
  const [searchError, setSearchError] = useState('')
  const [actionError, setActionError] = useState('')
  const [applying, setApplying] = useState('')
  const [clearing, setClearing] = useState(false)
  const [clearArmed, setClearArmed] = useState(false)
  const [searchOpen, setSearchOpen] = useState(!school)
  const searchRef = useRef<HTMLInputElement>(null)
  const showSearch = !school || searchOpen

  useEffect(() => {
    const timer = window.setTimeout(() => setDebounced(query.trim()), 260)
    return () => window.clearTimeout(timer)
  }, [query])

  useEffect(() => {
    if (!showSearch) return
    let cancelled = false
    setLoading(true)
    setSearchError('')
    void getAPI()
      .campus.schools(debounced, 20)
      .then((response) => {
        if (!cancelled) setResult(response)
      })
      .catch((error: unknown) => {
        if (!cancelled) {
          setSearchError(readableError(error))
          setResult(null)
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false)
      })
    return () => {
      cancelled = true
    }
  }, [debounced, reload, showSearch])

  const apply = async (name: string): Promise<void> => {
    setApplying(name)
    setActionError('')
    try {
      const next = await getAPI().campus.applySchool(name)
      setSettings(next)
      setSearchOpen(false)
      setClearArmed(false)
      setQuery('')
      toast.success(
        next.campus.school?.vpnHost
          ? `已选择 ${name}，WebVPN 入口与检索模板已自动填入。`
          : `已选择 ${name}，但入口库未收录该校 WebVPN 地址；可手动填写入口，或从学校门户登录。`
      )
    } catch (error) {
      setActionError(readableError(error))
    } finally {
      setApplying('')
    }
  }

  const clear = async (): Promise<void> => {
    if (!clearArmed) {
      setClearArmed(true)
      return
    }
    setClearing(true)
    setActionError('')
    try {
      const next = await getAPI().campus.clearSchool()
      setSettings(next)
      setClearArmed(false)
      setSearchOpen(true)
      setQuery('')
      toast.info('已清除学校选择与自动填入的 VPN 入口；手动填写的检索模板保留。')
    } catch (error) {
      setActionError(readableError(error))
    } finally {
      setClearing(false)
    }
  }

  const access = school ? selectionAccess(school) : 'none'
  const entryCount = school ? Object.keys(school.entries).length : 0
  const templateCount = school ? Object.keys(school.templates).length : 0

  return (
    <section className="campus-school-picker" aria-label="学校 WebVPN 入口">
      {actionError ? (
        <div className="inline-error campus-school-picker__error">
          <span>
            <Warning size={13} /> {actionError}
          </span>
          <Button size="sm" variant="ghost" onClick={() => setActionError('')}>
            关闭
          </Button>
        </div>
      ) : null}

      {school ? (
        <div className="campus-school-card">
          <div className="campus-school-card__head">
            <div className="campus-school-card__title">
              <GraduationCap size={18} weight="duotone" />
              <div>
                <span className="eyebrow">SCHOOL REGISTRY / 当前学校</span>
                <h4>{school.name}</h4>
              </div>
            </div>
            <span className={cx('campus-school-access', `is-${access}`)}>{CAMPUS_SCHOOL_ACCESS_LABEL[access]}</span>
          </div>

          <dl className="campus-school-card__facts">
            <div>
              <dt>WebVPN 主机</dt>
              <dd title={school.vpnHost || undefined}>
                <code className="mono">{school.vpnHost || '未收录'}</code>
                {school.vpnType ? <small> · {school.vpnType}</small> : null}
              </dd>
            </div>
            <div>
              <dt>预置数据库入口</dt>
              <dd className="mono">{entryCount} 个</dd>
            </div>
            <div>
              <dt>派生检索模板</dt>
              <dd className="mono">{templateCount} 条</dd>
            </div>
            <div>
              <dt>学校域名</dt>
              <dd title={school.roots.join(' · ') || undefined}>
                <code className="mono">{school.roots.length ? school.roots.join(' · ') : '未收录'}</code>
              </dd>
            </div>
            {school.carsiIdp ? (
              <div>
                <dt>CARSI IdP</dt>
                <dd title={school.carsiIdp}>
                  <code className="mono">{school.carsiIdp}</code>
                </dd>
              </div>
            ) : null}
            {school.derivedAt ? (
              <div>
                <dt>快照时间</dt>
                <dd>{formatDate(school.derivedAt, true)}</dd>
              </div>
            ) : null}
          </dl>

          <p className="campus-school-card__privacy">
            <ShieldCheck size={13} /> 只使用学校公开的 WebVPN 入口，不保存账号与 Cookie。入口由公开页面推导，若学校已调整域名，可在下方手动覆盖。
          </p>

          <div className="campus-school-card__actions">
            <Button size="sm" icon={<MagnifyingGlass size={13} />} onClick={() => setSearchOpen((open) => !open)}>
              {searchOpen ? '收起学校搜索' : '重新选择'}
            </Button>
            <Button
              size="sm"
              variant={clearArmed ? 'danger' : 'ghost'}
              loading={clearing}
              icon={clearArmed ? <Warning size={13} /> : <Trash size={13} />}
              onClick={() => void clear()}
            >
              {clearArmed ? '确认清除学校' : '清除学校'}
            </Button>
            {clearArmed ? <span className="hint">会清除学校选择与自动填入的 VPN 入口，手动检索模板保留。</span> : null}
          </div>
        </div>
      ) : null}

      {showSearch ? (
        <div className="campus-school-search">
          <div className="campus-school-search__head">
            <div>
              <h4>{school ? '更换学校' : '选择你的学校'}</h4>
              <p>从内置的全国高校名录检索；选中后自动填入该校公开的 WebVPN 入口与检索模板。</p>
            </div>
            {school ? (
              <Button size="sm" variant="ghost" icon={<X size={12} />} onClick={() => setSearchOpen(false)}>
                收起
              </Button>
            ) : null}
          </div>

          <div className="input-wrap campus-school-search__box">
            <MagnifyingGlass size={13} className="input-wrap__icon" />
            <input
              ref={searchRef}
              className="input input--search"
              value={query}
              placeholder="输入学校名称、英文缩写或域名，例如：清华 / tsinghua"
              aria-label="搜索学校"
              autoComplete="off"
              spellCheck={false}
              onChange={(event) => setQuery(event.currentTarget.value)}
            />
            {query ? (
              <button
                type="button"
                className="campus-school-search__clear"
                aria-label="清空搜索"
                onClick={() => {
                  setQuery('')
                  searchRef.current?.focus()
                }}
              >
                <X size={12} />
              </button>
            ) : null}
          </div>

          {result ? (
            <p className="campus-school-search__stats mono">
              全国 {NUMBER.format(result.stats.schools)} 所高校 · {NUMBER.format(result.stats.withWebvpn)} 所可推导 WebVPN 入口 ·{' '}
              {NUMBER.format(result.stats.entries)} 个预置入口{loading ? ' · 检索中…' : ''}
            </p>
          ) : loading ? (
            <p className="campus-school-search__stats mono">正在读取学校名录…</p>
          ) : null}

          {searchError ? (
            <div className="inline-error campus-school-picker__error">
              <span>
                <Warning size={13} /> 学校名录读取失败：{searchError}
              </span>
              <Button
                size="sm"
                variant="ghost"
                icon={<ArrowClockwise size={12} />}
                onClick={() => setReload((value) => value + 1)}
              >
                重试
              </Button>
            </div>
          ) : loading && !result ? (
            <LoadingRows count={3} />
          ) : debounced ? (
            result && result.schools.length > 0 ? (
              <>
                <ul className="campus-school-results" aria-label="学校搜索结果">
                  {result.schools.map((item) => (
                    <li key={item.name} className={cx(item.name === school?.name && 'is-current')}>
                      <div className="campus-school-results__main">
                        <div className="campus-school-results__name">
                          <b>{item.name}</b>
                          {item.name === school?.name ? <CheckCircle size={13} weight="fill" /> : null}
                        </div>
                        <span className="campus-school-results__roots">
                          {item.roots.length ? item.roots.slice(0, 3).join(' · ') : '学校域名未收录'}
                          {item.vpnHost ? <em className="mono"> · {item.vpnHost}</em> : null}
                        </span>
                      </div>
                      <div className="campus-school-results__side">
                        <span className={cx('campus-school-access', `is-${item.access}`)}>
                          {CAMPUS_SCHOOL_ACCESS_LABEL[item.access]}
                        </span>
                        <span className="campus-school-results__entries mono">
                          {item.entryCount ? `${item.entryCount} 个入口` : '暂无入口'}
                        </span>
                        <Button
                          size="sm"
                          variant={item.name === school?.name ? 'ghost' : 'default'}
                          loading={applying === item.name}
                          disabled={Boolean(applying) || item.name === school?.name}
                          onClick={() => void apply(item.name)}
                        >
                          {item.name === school?.name ? '已选择' : '选择'}
                        </Button>
                      </div>
                    </li>
                  ))}
                </ul>
                {result.total > result.schools.length ? (
                  <p className="campus-school-search__more">
                    共 {NUMBER.format(result.total)} 所匹配，显示前 {result.schools.length} 所；输入更完整的校名可缩小范围。
                  </p>
                ) : null}
              </>
            ) : (
              <div className="campus-school-empty">
                <MagnifyingGlass size={16} />
                <div>
                  <b>没有找到「{debounced}」</b>
                  <p>试试完整校名、拼音缩写或学校域名；未收录的学校仍可在下方手动填写入口。</p>
                </div>
              </div>
            )
          ) : (
            <div className="campus-school-hint">
              <GraduationCap size={16} />
              <p>输入学校名称开始检索。选中后会自动填入 WebVPN 入口，并把派生的检索模板用于校园来源。</p>
            </div>
          )}

          <p className="campus-school-search__privacy">
            <ShieldCheck size={12} /> 只使用学校公开的 WebVPN 入口，不保存账号与 Cookie。名录覆盖{' '}
            {NUMBER.format(result?.stats.schools ?? 3278)} 所高校，入口由公开页面推导，个别学校可能已调整。
          </p>
        </div>
      ) : null}
    </section>
  )
}
