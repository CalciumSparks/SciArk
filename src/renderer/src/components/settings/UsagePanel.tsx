import { useCallback, useEffect, useMemo, useState } from 'react'
import { ArrowClockwise, Coins, Gauge, Leaf, Lightning, Warning } from '@phosphor-icons/react'
import type { ContextBreakdown, UsageRecord, UsageSummary } from '@shared/usage'
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'
import { EmptyState, Spinner } from '@/components/ui/Field'
import { cx, timeAgo } from '@/lib/format'
import './usage-panel.css'

const FEATURE_LABEL: Record<string, string> = {
  'search-strategy': '检索策略',
  review: '综述与审读',
  draft: '起草',
  polish: '润色',
  humanizer: '文体检查',
  'paper-ask': '论文问答',
  rag: '文献库 RAG',
  'deep-research': '深度研究',
  cluster: '多智能体集群',
  manuscript: '一键成稿',
  'campus-search': '校园智能检索',
  agent: '研究代理',
  chat: '对话',
  other: '其它'
}

function money(value: number): string {
  if (!value) return '$0'
  return value < 0.01 ? `$${value.toFixed(4)}` : `$${value.toFixed(2)}`
}

function compact(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)}M`
  if (value >= 1000) return `${(value / 1000).toFixed(1)}k`
  return String(Math.round(value))
}

const CONTEXT_PARTS: { key: keyof ContextBreakdown; label: string; className: string }[] = [
  { key: 'system', label: '系统提示', className: 'is-system' },
  { key: 'tools', label: '工具定义', className: 'is-tools' },
  { key: 'user', label: '用户消息', className: 'is-user' },
  { key: 'injected', label: '注入上下文', className: 'is-injected' },
  { key: 'toolResults', label: '工具结果', className: 'is-tools-result' },
  { key: 'assistant', label: '回答', className: 'is-assistant' }
]

function fallbackBreakdown(record: UsageRecord): ContextBreakdown {
  const prompt = record.promptTokens
  const window = 128_000
  return {
    system: Math.round(prompt * 0.18),
    tools: 0,
    user: Math.round(prompt * 0.72),
    injected: Math.round(prompt * 0.1),
    toolResults: 0,
    assistant: record.completionTokens,
    reserved: Math.max(0, window - prompt - record.completionTokens),
    window
  }
}

function slicesOf(record: UsageRecord | undefined): ContextBreakdown | null {
  if (!record) return null
  return record.breakdown ?? fallbackBreakdown(record)
}

export function UsagePanel(): React.JSX.Element {
  const project = useActiveProject()
  const settings = useAppStore((state) => state.settings)
  const setSettings = useAppStore((state) => state.setSettings)
  const [summary, setSummary] = useState<UsageSummary | null>(null)
  const [records, setRecords] = useState<UsageRecord[]>([])
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')
  const [rates, setRates] = useState({ budgetUsd: 0, inputPerM: 0.28, outputPerM: 0.42, cacheReadPerM: 0.028 })
  const [saving, setSaving] = useState(false)

  const load = useCallback(async (): Promise<void> => {
    if (!project) return
    setLoading(true)
    setError('')
    try {
      const [nextSummary, nextRecords] = await Promise.all([
        getAPI().usage.summary(project.id, 30),
        getAPI().usage.records(project.id, 12)
      ])
      setSummary(nextSummary)
      setRecords(nextRecords)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setLoading(false)
    }
  }, [project])

  useEffect(() => {
    void load()
  }, [load])

  useEffect(() => {
    if (settings?.usage) setRates(settings.usage)
  }, [settings?.usage])

  const maxDay = useMemo(
    () => Math.max(1, ...(summary?.byDay ?? []).map((day) => day.costUsd)),
    [summary]
  )
  const maxFeature = useMemo(
    () => Math.max(1, ...(summary?.byFeature ?? []).map((item) => item.costUsd)),
    [summary]
  )
  const latestRecord = records[0]
  const current = slicesOf(latestRecord)
  const currentUsed = current
    ? CONTEXT_PARTS.reduce((sum, part) => sum + current[part.key], 0)
    : 0
  const currentWindow = current?.window || 128_000
  const currentPercent = Math.min(100, Math.round((currentUsed / currentWindow) * 100))
  const maxRecordContext = useMemo(
    () =>
      Math.max(
        1,
        ...records.map((record) => {
          const breakdown = slicesOf(record)
          return breakdown
            ? CONTEXT_PARTS.reduce((sum, part) => sum + breakdown[part.key], 0) +
                breakdown.reserved
            : record.promptTokens + record.completionTokens
        })
      ),
    [records]
  )

  const saveRates = async (): Promise<void> => {
    setSaving(true)
    try {
      const next = await getAPI().settings.save({
        usage: {
          budgetUsd: Math.max(0, Number(rates.budgetUsd) || 0),
          inputPerM: Math.max(0, Number(rates.inputPerM) || 0),
          outputPerM: Math.max(0, Number(rates.outputPerM) || 0),
          cacheReadPerM: Math.max(0, Number(rates.cacheReadPerM) || 0)
        }
      })
      setSettings(next)
      toast.success('用量费率已保存，只影响本机估算。')
      void load()
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setSaving(false)
    }
  }

  if (!project) {
    return <EmptyState title="先打开一个课题" description="用量账本按课题记录，打开课题后可查看。" />
  }

  if (loading && !summary) {
    return (
      <div className="usage-loading">
        <Spinner size={15} /> 正在汇总本机用量…
      </div>
    )
  }

  return (
    <div className="usage-panel">
      <div className="usage-head">
        <div>
          <div className="eyebrow">TOKEN LEDGER / 用量账本</div>
          <h2>把每次调用都记在本机。</h2>
          <p>按课题记录 token、缓存命中与估算成本；数据只写入项目数据库。</p>
        </div>
        <Button variant="ghost" onClick={() => void load()} disabled={loading}>
          <ArrowClockwise size={14} /> 刷新
        </Button>
      </div>

      {error ? <div className="usage-error">{error}</div> : null}
      {summary && summary.requests === 0 ? (
        <div className="usage-empty">
          <Leaf size={18} />
          <div>
            <b>还没有 AI 调用记录。</b>
            <p>检索策略、综述、写作或代理调用后，这里会出现真实的 token 与成本。</p>
          </div>
        </div>
      ) : null}

      {summary ? (
        <>
          <div className="usage-stats">
            <div className="usage-stat">
              <span>30 天请求</span>
              <strong>{summary.requests}</strong>
              <small>次模型调用</small>
            </div>
            <div className="usage-stat">
              <span>总 tokens</span>
              <strong>{compact(summary.totalTokens)}</strong>
              <small>输入 {compact(summary.promptTokens)} · 输出 {compact(summary.completionTokens)}</small>
            </div>
            <div className="usage-stat usage-stat--cache">
              <span>缓存命中</span>
              <strong>{summary.cacheHitRate}%</strong>
              <small>{compact(summary.cachedTokens)} 个输入 token 走缓存价</small>
            </div>
            <div className="usage-stat">
              <span>估算成本</span>
              <strong>{money(summary.costUsd)}</strong>
              <small>{summary.budgetUsd > 0 ? `预算 ${money(summary.budgetUsd)}` : '未设置预算'}</small>
            </div>
          </div>

          <div className="usage-context-grid">
            <div className="usage-card usage-context">
              <div className="usage-card__head">
                <span>当前上下文</span>
                <small>{currentPercent}% · {compact(currentUsed)} / {compact(currentWindow)}</small>
              </div>
              {current ? (
                <>
                  <div className="usage-context__bar" aria-label="当前上下文构成">
                    {CONTEXT_PARTS.map((part) => (
                      <span
                        key={part.key}
                        className={cx('usage-context__seg', part.className)}
                        style={{ width: `${(current[part.key] / currentWindow) * 100}%` }}
                        title={`${part.label} ${compact(current[part.key])} tokens`}
                      />
                    ))}
                    <span
                      className="usage-context__seg is-reserved"
                      style={{ width: `${(current.reserved / currentWindow) * 100}%` }}
                      title={`剩余窗口 ${compact(current.reserved)} tokens`}
                    />
                  </div>
                  <div className="usage-context__legend">
                    {CONTEXT_PARTS.filter((part) => current[part.key] > 0).map((part) => (
                      <span key={part.key}>
                        <i className={part.className} /> {part.label} {compact(current[part.key])}
                      </span>
                    ))}
                    <span><i className="is-reserved" /> 剩余 {compact(current.reserved)}</span>
                  </div>
                  <div className="usage-context__relative-label">本次请求的构成</div>
                  <div className="usage-context__bar is-relative" aria-label="本次请求 token 构成">
                    {CONTEXT_PARTS.filter((part) => current[part.key] > 0).map((part) => (
                      <span
                        key={part.key}
                        className={cx('usage-context__seg', part.className)}
                        style={{ width: `${(current[part.key] / Math.max(1, currentUsed)) * 100}%` }}
                        title={`${part.label} ${compact(current[part.key])} tokens`}
                      />
                    ))}
                  </div>
                  <p className="usage-context__note">
                    最近一次调用（{latestRecord ? timeAgo(latestRecord.createdAt) : '—'}）。构成为本地估算，
                    与服务商计费 token 并列展示。
                  </p>
                </>
              ) : (
                <p className="usage-card__empty">还没有可分析的调用。</p>
              )}
            </div>

            <div className="usage-card usage-token-table">
              <div className="usage-card__head">
                <span>Token 构成</span>
                <small>最近一次请求</small>
              </div>
              {current ? (
                <div className="usage-token-table__rows">
                  {CONTEXT_PARTS.map((part) => (
                    <div className="usage-token-table__row" key={part.key}>
                      <span><i className={part.className} /> {part.label}</span>
                      <b>{compact(current[part.key])}</b>
                    </div>
                  ))}
                  <div className="usage-token-table__row">
                    <span><i className="is-reasoning" /> 推理</span>
                    <b>{compact(latestRecord?.reasoningTokens ?? 0)}</b>
                  </div>
                  <div className="usage-token-table__row is-total">
                    <span>提示 + 回答</span>
                    <b>
                      {compact((latestRecord?.promptTokens ?? 0) + (latestRecord?.completionTokens ?? 0))}
                    </b>
                  </div>
                </div>
              ) : (
                <p className="usage-card__empty">暂无数据</p>
              )}
            </div>
          </div>

          <div className="usage-context-grid">
            <div className="usage-card usage-trend">
              <div className="usage-card__head">
                <span>逐次请求</span>
                <small>上下文占用趋势</small>
              </div>
              {records.length === 0 ? (
                <p className="usage-card__empty">暂无记录</p>
              ) : (
                <>
                  <div className="usage-trend__bars">
                    {records
                      .slice()
                      .reverse()
                      .map((record) => {
                        const breakdown = slicesOf(record)
                        const used = breakdown
                          ? CONTEXT_PARTS.reduce((sum, part) => sum + breakdown[part.key], 0)
                          : record.promptTokens
                        return (
                          <div
                            className="usage-trend__bar"
                            key={record.id}
                            style={{ height: `${Math.max(4, (used / maxRecordContext) * 100)}%` }}
                            title={`${FEATURE_LABEL[record.feature] ?? record.feature} · ${compact(used)} tokens · ${timeAgo(record.createdAt)}`}
                          >
                            {breakdown
                              ? CONTEXT_PARTS.filter((part) => breakdown[part.key] > 0).map((part) => (
                                  <span
                                    key={part.key}
                                    className={part.className}
                                    style={{ flex: breakdown[part.key] }}
                                  />
                                ))
                              : <span className="is-user" style={{ flex: 1 }} />}
                          </div>
                        )
                      })}
                  </div>
                  <div className="usage-days__axis">
                    <span>较早</span>
                    <span>最近</span>
                  </div>
                </>
              )}
            </div>

            <div className="usage-card usage-events">
              <div className="usage-card__head">
                <span>上下文事件</span>
                <small>按调用时间</small>
              </div>
              {records.length === 0 ? (
                <p className="usage-card__empty">暂无记录</p>
              ) : (
                <div className="usage-events__list">
                  {records.slice(0, 6).map((record) => (
                    <div className="usage-events__row" key={record.id}>
                      <span className={`usage-events__dot${record.cachedTokens > 0 ? ' is-cached' : ''}`} />
                      <span className="usage-events__feature">
                        {FEATURE_LABEL[record.feature] ?? record.feature}
                      </span>
                      <span className="usage-events__tokens">
                        {compact(record.promptTokens)} in / {compact(record.completionTokens)} out
                      </span>
                      <span className="usage-events__time">{timeAgo(record.createdAt)}</span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>

          {summary.budgetUsd > 0 ? (
            <div className="usage-budget">
              <div className="usage-budget__label">
                <Gauge size={14} />
                <span>预算使用</span>
                <b>{money(summary.costUsd)} / {money(summary.budgetUsd)}</b>
              </div>
              <div className="usage-budget__track">
                <span style={{ width: `${Math.min(100, summary.budgetUsed)}%` }} />
              </div>
              <small>{summary.budgetUsed >= 100 ? '已达到预算上限，请调高预算或检查模型费率。' : `已用 ${summary.budgetUsed}%`}</small>
            </div>
          ) : null}

          <div className="usage-grid">
            <div className="usage-card">
              <div className="usage-card__head">
                <span>按功能</span>
                <small>成本占比</small>
              </div>
              {(summary.byFeature ?? []).filter((item) => item.requests > 0).length === 0 ? (
                <p className="usage-card__empty">暂无数据</p>
              ) : (
                (summary.byFeature ?? [])
                  .filter((item) => item.requests > 0)
                  .sort((a, b) => b.costUsd - a.costUsd)
                  .map((item) => (
                    <div className="usage-bar" key={item.feature}>
                      <span className="usage-bar__name">{FEATURE_LABEL[item.feature] ?? item.feature}</span>
                      <div className="usage-bar__track">
                        <span style={{ width: `${Math.max(2, (item.costUsd / maxFeature) * 100)}%` }} />
                      </div>
                      <span className="usage-bar__value">{money(item.costUsd)}</span>
                    </div>
                  ))
              )}
            </div>

            <div className="usage-card">
              <div className="usage-card__head">
                <span>近 30 天</span>
                <small>每日估算</small>
              </div>
              <div className="usage-days">
                {(summary.byDay ?? []).map((day) => (
                  <div className="usage-day" key={day.date} title={`${day.date} · ${compact(day.tokens)} tokens · ${money(day.costUsd)}`}>
                    <span
                      className={cx('usage-day__bar', day.costUsd === 0 && 'is-zero')}
                      style={{ height: `${day.costUsd === 0 ? 2 : Math.max(4, (day.costUsd / maxDay) * 100)}%` }}
                    />
                  </div>
                ))}
              </div>
              <div className="usage-days__axis">
                <span>{summary.byDay?.[0]?.date.slice(5)}</span>
                <span>今天</span>
              </div>
            </div>
          </div>

          <div className="usage-card usage-card--recent">
            <div className="usage-card__head">
              <span>最近调用</span>
              <small>本机记录</small>
            </div>
            {records.length === 0 ? (
              <p className="usage-card__empty">暂无记录</p>
            ) : (
              <div className="usage-records">
                {records.map((record) => (
                  <div className="usage-record" key={record.id}>
                    <span className="usage-record__feature">{FEATURE_LABEL[record.feature] ?? record.feature}</span>
                    <span className="usage-record__model">{record.model}</span>
                    <span className="usage-record__tokens">
                      {compact(record.promptTokens)} in / {compact(record.completionTokens)} out
                    </span>
                    <span className="usage-record__cost">{money(record.costUsd)}</span>
                    <span className="usage-record__time">{timeAgo(record.createdAt)}</span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </>
      ) : null}

      <div className="usage-settings">
        <div className="usage-settings__head">
          <Coins size={15} />
          <div>
            <b>估算费率</b>
            <p>不同网关价格不同，按你实际账单填写；0 表示不计该项。</p>
          </div>
        </div>
        <div className="usage-settings__grid">
          <label>
            <span>输入 $/1M</span>
            <input
              type="number"
              min="0"
              step="0.01"
              value={rates.inputPerM}
              onChange={(event) => setRates((value) => ({ ...value, inputPerM: Number(event.target.value) }))}
            />
          </label>
          <label>
            <span>输出 $/1M</span>
            <input
              type="number"
              min="0"
              step="0.01"
              value={rates.outputPerM}
              onChange={(event) => setRates((value) => ({ ...value, outputPerM: Number(event.target.value) }))}
            />
          </label>
          <label>
            <span>缓存读 $/1M</span>
            <input
              type="number"
              min="0"
              step="0.001"
              value={rates.cacheReadPerM}
              onChange={(event) => setRates((value) => ({ ...value, cacheReadPerM: Number(event.target.value) }))}
            />
          </label>
          <label>
            <span>30 天预算 $</span>
            <input
              type="number"
              min="0"
              step="1"
              value={rates.budgetUsd}
              onChange={(event) => setRates((value) => ({ ...value, budgetUsd: Number(event.target.value) }))}
            />
          </label>
        </div>
        <div className="usage-settings__foot">
          <span className="usage-settings__note">
            <Lightning size={12} /> 命中缓存的输入按缓存价计算；未报告缓存的网关按普通输入计。
          </span>
          <Button onClick={() => void saveRates()} disabled={saving}>
            {saving ? '保存中…' : '保存费率'}
          </Button>
        </div>
        {summary && summary.budgetUsed >= 80 && summary.budgetUsd > 0 ? (
          <div className="usage-warning">
            <Warning size={13} /> 本月已用到预算的 {summary.budgetUsed}%。
          </div>
        ) : null}
      </div>
    </div>
  )
}
