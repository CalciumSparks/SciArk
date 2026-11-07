import { useEffect, useMemo, useState } from 'react'
import {
  ArrowRight,
  ChartBar,
  ChartLineUp,
  ChartScatter,
  Function,
  Info,
  Sparkle,
  Table,
  Warning
} from '@phosphor-icons/react'
import type { AnalysisKind, AnalysisRecord, AnalysisResults, Dataset, Project } from '@shared/types'
import {
  buildAnalysisResults,
  correlationMatrix,
  describeColumn,
  detectOutliers,
  formatP,
  groupCompare,
  linearRegression
} from '@shared/statistics'
import { formatNumber } from '@shared/data'
import { buildDataInsightMessages } from '@shared/prompts'
import { useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { runAI } from '@/lib/ai'
import { Markdown } from '@/components/ui/Markdown'
import { Button } from '@/components/ui/Button'
import { Field } from '@/components/ui/Field'
import { EmptyState } from '@/components/ui/Field'
import { AgentBadge } from '@/components/ui/AgentBadge'
import { cx, formatDate, timeAgo } from '@/lib/format'
import { toast } from '@/store/toast'
import { StatsAdvisor } from './StatsAdvisor'

const KINDS: { id: AnalysisKind; label: string; icon: React.ReactNode; note: string }[] = [
  { id: 'descriptive', label: '描述统计', icon: <Table size={14} />, note: '均值、中位数、离散度与分布' },
  { id: 'group-compare', label: '组间比较', icon: <ChartBar size={14} />, note: 'Welch t / 单因素 ANOVA' },
  { id: 'correlation', label: '相关矩阵', icon: <ChartScatter size={14} />, note: 'Pearson / Spearman' },
  { id: 'regression', label: '线性回归', icon: <Function size={14} />, note: 'OLS 系数、R² 与 p 值' },
  { id: 'outliers', label: '异常值', icon: <Warning size={14} />, note: '单变量 |z| > 3' }
]

export function AnalysisPanel({
  dataset,
  project,
  analyses,
  onSaved
}: {
  dataset: Dataset
  project: Project
  analyses: AnalysisRecord[]
  onSaved: (record: AnalysisRecord) => void
}): React.JSX.Element {
  const numericColumns = useMemo(() => dataset.columns.filter((c) => c.type === 'number'), [dataset])
  const categoricalColumns = useMemo(
    () => dataset.columns.filter((c) => c.type !== 'number' && c.unique > 1 && c.unique <= 12),
    [dataset]
  )
  const projectAnalyses = useMemo(
    () => analyses.filter((analysis) => analysis.datasetId === dataset.id),
    [analyses, dataset.id]
  )
  const setPage = useAppStore((s) => s.setPage)
  const hasKey = useAppStore((s) => Boolean(s.settings?.ai.hasApiKey))
  const [kind, setKind] = useState<AnalysisKind>('descriptive')
  const [groupField, setGroupField] = useState(categoricalColumns[0]?.key ?? '')
  const [valueField, setValueField] = useState(numericColumns[0]?.key ?? '')
  const [correlationFields, setCorrelationFields] = useState<string[]>(numericColumns.slice(0, 4).map((c) => c.key))
  const [method, setMethod] = useState<'pearson' | 'spearman'>('pearson')
  const [regressionY, setRegressionY] = useState(numericColumns[0]?.key ?? '')
  const [regressionX, setRegressionX] = useState<string[]>(numericColumns.slice(1, 3).map((c) => c.key))
  const [result, setResult] = useState<AnalysisResults | null>(null)
  const [savedRecord, setSavedRecord] = useState<AnalysisRecord | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [insight, setInsight] = useState('')
  const [insightBusy, setInsightBusy] = useState(false)
  const [historyId, setHistoryId] = useState('')

  useEffect(() => {
    setGroupField(categoricalColumns[0]?.key ?? '')
    setValueField(numericColumns[0]?.key ?? '')
    setCorrelationFields(numericColumns.slice(0, 4).map((c) => c.key))
    setRegressionY(numericColumns[0]?.key ?? '')
    setRegressionX(numericColumns.slice(1, 3).map((c) => c.key))
    setResult(null)
    setSavedRecord(null)
    setInsight('')
    setHistoryId('')
    setError('')
  }, [dataset.id]) // eslint-disable-line react-hooks/exhaustive-deps

  const labelFor = (key: string): string => dataset.columns.find((column) => column.key === key)?.name ?? key

  const run = async (): Promise<void> => {
    setBusy(true)
    setError('')
    setInsight('')
    try {
      let results: AnalysisResults = {}
      let title = ''
      let config: Record<string, unknown> = {}
      if (kind === 'descriptive') {
        results = buildAnalysisResults(dataset.rows, dataset.columns)
        results.summary = '描述性统计与单变量异常值筛查。'
        title = `描述统计 · ${dataset.name}`
        config = { columns: numericColumns.map((c) => c.key) }
      } else if (kind === 'group-compare') {
        if (!groupField || !valueField) throw new Error('请选择分组变量和数值结局。')
        const compared = groupCompare(dataset.rows, groupField, valueField)
        results = {
          groups: compared.groups,
          tests: compared.tests,
          warnings: compared.warnings,
          descriptors: numericColumns.map((c) => describeColumn(c.key, c.name, dataset.rows))
        }
        title = `组间比较 · ${labelFor(groupField)} × ${labelFor(valueField)}`
        config = { groupField, valueField }
      } else if (kind === 'correlation') {
        if (correlationFields.length < 2) throw new Error('至少选择两个数值变量。')
        const matrix = correlationMatrix(
          dataset.rows,
          correlationFields.map((key) => ({ key, name: labelFor(key) })),
          method
        )
        results = {
          correlations: matrix.pairs,
          warnings: matrix.warnings,
          descriptors: correlationFields.map((key) => describeColumn(key, labelFor(key), dataset.rows))
        }
        title = `相关矩阵 · ${correlationFields.length} 个变量`
        config = { fields: correlationFields, method }
      } else if (kind === 'regression') {
        if (!regressionY || !regressionX.length) throw new Error('请选择结局变量与至少一个预测变量。')
        if (regressionX.includes(regressionY)) throw new Error('结局变量不能同时作为预测变量。')
        const regression = linearRegression(dataset.rows, regressionY, regressionX)
        results = {
          regression: regression.result,
          warnings: regression.warnings,
          descriptors: [regressionY, ...regressionX].map((key) => describeColumn(key, labelFor(key), dataset.rows))
        }
        title = `线性回归 · ${labelFor(regressionY)}`
        config = { y: regressionY, x: regressionX }
      } else {
        const hits = detectOutliers(
          dataset.rows,
          numericColumns.map((column) => ({ key: column.key, name: column.name }))
        )
        results = {
          outliers: hits,
          warnings: hits.length ? ['|z| > 3 只是筛查规则，不代表该观测一定错误。'] : [],
          descriptors: numericColumns.map((c) => describeColumn(c.key, c.name, dataset.rows))
        }
        title = `异常值筛查 · ${numericColumns.length} 个变量`
        config = { threshold: 3 }
      }
      const record = await getAPI().analyses.save(project.id, {
        projectId: project.id,
        datasetId: dataset.id,
        title,
        kind,
        config,
        results
      })
      setResult(results)
      setSavedRecord(record)
      onSaved(record)
      if (project.stage !== 'data' && project.stage !== 'writing' && project.stage !== 'done') {
        const updated = await getAPI().projects.update(project.id, { stage: 'data' })
        useAppStore.setState({
          projects: useAppStore.getState().projects.map((p) => (p.id === updated.id ? updated : p))
        })
      }
      toast.success('分析结果已保存到本地。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const generateInsight = async (): Promise<void> => {
    if (!result) return
    if (!hasKey) {
      setError('数据分析师需要连接 AI 引擎。统计结果本身始终可离线计算。')
      return
    }
    setInsightBusy(true)
    setError('')
    setInsight('')
    try {
      const text = await runAI({
        messages: buildDataInsightMessages({
          question: project.question,
          datasetName: dataset.name,
          descriptors: result.descriptors ?? numericColumns.map((c) => describeColumn(c.key, c.name, dataset.rows)),
          tests: result.tests ?? [],
          correlations: result.correlations ?? [],
          warnings: result.warnings ?? [],
          analysisConfig: JSON.stringify(savedRecord?.config ?? { kind }, null, 2)
        }),
        agentId: 'analyst',
        onDelta: (_chunk, full) => setInsight(full)
      })
      const stamp = new Date().toISOString()
      await getAPI().notes.save(project.id, {
        id: crypto.randomUUID(),
        projectId: project.id,
        title: `数据解读 · ${dataset.name}`,
        content: text,
        tags: ['数据解读', '统计'],
        sourceType: 'note',
        sourceId: savedRecord?.id ?? null,
        createdAt: stamp,
        updatedAt: stamp
      })
      toast.success('解读已生成，并存入项目知识库。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setInsightBusy(false)
    }
  }

  const loadHistory = (id: string): void => {
    setHistoryId(id)
    const record = projectAnalyses.find((analysis) => analysis.id === id)
    if (!record) return
    setKind(record.kind)
    setResult(record.results)
    setSavedRecord(record)
    setInsight('')
    const config = record.config as Record<string, unknown>
    if (typeof config.groupField === 'string') setGroupField(config.groupField)
    if (typeof config.valueField === 'string') setValueField(config.valueField)
    if (Array.isArray(config.fields)) setCorrelationFields(config.fields as string[])
    if (typeof config.method === 'string') setMethod(config.method as typeof method)
    if (typeof config.y === 'string') setRegressionY(config.y)
    if (Array.isArray(config.x)) setRegressionX(config.x as string[])
  }

  const currentKind = KINDS.find((item) => item.id === kind)!

  return (
    <div className="analysis-panel">
      <div className="analysis-config">
        <div className="analysis-kind-grid">
          {KINDS.map((item) => (
            <button
              type="button"
              key={item.id}
              className={cx('analysis-kind', kind === item.id && 'is-active')}
              onClick={() => { setKind(item.id); setResult(null); setSavedRecord(null); setInsight(''); setHistoryId('') }}
            >
              {item.icon}
              <b>{item.label}</b>
              <span>{item.note}</span>
            </button>
          ))}
        </div>

        <div className="analysis-controls">
          {kind === 'group-compare' ? (
            <div className="field-row">
              <Field label="分组变量">
                <select className="select-native" value={groupField} onChange={(e) => setGroupField(e.currentTarget.value)}>
                  <option value="">选择分组列</option>
                  {dataset.columns.filter((c) => c.type !== 'number').map((c) => <option key={c.key} value={c.key}>{c.name}（{c.unique} 组）</option>)}
                </select>
              </Field>
              <Field label="数值结局">
                <select className="select-native" value={valueField} onChange={(e) => setValueField(e.currentTarget.value)}>
                  <option value="">选择数值列</option>
                  {numericColumns.map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}
                </select>
              </Field>
            </div>
          ) : null}
          {kind === 'correlation' ? (
            <>
              <div className="analysis-field-group">
                <span className="label">相关变量（2–6 个）</span>
                <div className="field-chips">
                  {numericColumns.map((column) => {
                    const on = correlationFields.includes(column.key)
                    return (
                      <button
                        type="button"
                        key={column.key}
                        className={cx('field-chip', on && 'is-on')}
                        onClick={() =>
                          setCorrelationFields((prev) =>
                            on ? prev.filter((key) => key !== column.key) : prev.length < 6 ? [...prev, column.key] : prev
                          )
                        }
                      >
                        <span>{on ? '✓' : '+'}</span>{column.name}
                      </button>
                    )
                  })}
                </div>
              </div>
              <div className="row" style={{ gap: 10 }}>
                <span className="label">相关方法</span>
                <div className="segmented">
                  {(['pearson', 'spearman'] as const).map((value) => (
                    <button key={value} type="button" className={cx('segmented__item', method === value && 'is-active')} onClick={() => setMethod(value)}>
                      {value === 'pearson' ? 'Pearson' : 'Spearman'}
                    </button>
                  ))}
                </div>
              </div>
            </>
          ) : null}
          {kind === 'regression' ? (
            <>
              <div className="field-row">
                <Field label="结局变量 Y">
                  <select className="select-native" value={regressionY} onChange={(e) => setRegressionY(e.currentTarget.value)}>
                    {numericColumns.map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}
                  </select>
                </Field>
                <div className="analysis-field-group">
                  <span className="label">预测变量 X</span>
                  <div className="field-chips">
                    {numericColumns.filter((c) => c.key !== regressionY).map((column) => {
                      const on = regressionX.includes(column.key)
                      return (
                        <button
                          type="button"
                          key={column.key}
                          className={cx('field-chip', on && 'is-on')}
                          onClick={() =>
                            setRegressionX((prev) =>
                              on ? prev.filter((key) => key !== column.key) : prev.length < 5 ? [...prev, column.key] : prev
                            )
                          }
                        >
                          <span>{on ? '✓' : '+'}</span>{column.name}
                        </button>
                      )
                    })}
                  </div>
                </div>
              </div>
            </>
          ) : null}
          {kind === 'descriptive' ? <p className="analysis-note"><Info size={13} />对全部数值列计算均值、中位数、标准差、分位数与单变量异常值。</p> : null}
          {kind === 'outliers' ? <p className="analysis-note"><Info size={13} />使用 |z| &gt; 3 作为筛查阈值；不会自动删除数据。</p> : null}
          <div className="analysis-run">
            <div>
              <span className="eyebrow">ANALYSIS / {currentKind.label}</span>
              <span>{currentKind.note}</span>
            </div>
            <Button variant="primary" loading={busy} icon={<ChartLineUp size={15} />} onClick={() => void run()}>
              运行分析
            </Button>
          </div>
          <StatsAdvisor
            dataset={dataset}
            project={project}
            kind={kind}
            groupField={groupField}
            valueField={valueField}
            correlationFields={correlationFields}
            method={method}
            regressionY={regressionY}
            regressionX={regressionX}
            result={result}
          />
          {error ? <div className="inline-error" style={{ margin: 0 }}>{error}</div> : null}
        </div>
      </div>

      {result ? (
        <div className="analysis-results">
          <div className="analysis-results__head">
            <div>
              <div className="eyebrow">RESULTS / 结果</div>
              <h3>{savedRecord?.title ?? currentKind.label}</h3>
              <span className="analysis-results__time">{savedRecord ? `已保存 · ${timeAgo(savedRecord.createdAt)}` : '尚未保存'}</span>
              <span className="analysis-results__context">{dataset.name} · {dataset.rowCount} 行 · 当前数据版本</span>
            </div>
            <div className="row" style={{ gap: 6 }}>
              {projectAnalyses.length > 1 ? (
                <select className="select-native analysis-history-select" value={historyId} onChange={(e) => loadHistory(e.currentTarget.value)}>
                  <option value="">历史分析</option>
                  {projectAnalyses.map((analysis) => <option key={analysis.id} value={analysis.id}>{formatDate(analysis.createdAt, true)} · {analysis.title}</option>)}
                </select>
              ) : null}
              <Button variant="ghost" size="sm" icon={<ChartBar size={13} />} onClick={() => setPage('charts', { target: dataset.id })}>
                去图表工坊
              </Button>
            </div>
          </div>

          <div className="analysis-result-body">
            <div className="analysis-output">
              <ResultView
                result={result}
                kind={kind}
                dataset={dataset}
                selectedFields={correlationFields}
                groupField={groupField}
                valueField={valueField}
                method={method}
              />
              {result.warnings?.length ? (
                <div className="analysis-warnings">
                  <Warning size={14} />
                  <div>{result.warnings.map((warning) => <span key={warning}>{warning}</span>)}</div>
                </div>
              ) : null}
            </div>
            <aside className="analysis-aside">
              <div className="analysis-aside__card">
                <div className="row" style={{ gap: 7 }}><AgentBadge agentId="analyst" compact /><span className="eyebrow">INTERPRET</span></div>
                <p>让数据分析师只解释已经计算出的数字，检查假设与局限。</p>
                <Button
                  variant="default"
                  block
                  size="sm"
                  loading={insightBusy}
                  icon={<Sparkle size={13} />}
                  disabled={!hasKey}
                  onClick={() => void generateInsight()}
                >
                  解释这些结果
                </Button>
                {!hasKey ? <button type="button" className="link-btn analysis-aside__link" onClick={() => setPage('settings')}>连接 AI 引擎 →</button> : null}
              </div>
              {(insight || insightBusy) ? (
                <div className="analysis-insight">
                  <div className="analysis-insight__head"><span>分析师的解释</span>{insightBusy ? <span className="status-dot status-dot--live" /> : null}</div>
                  {insight ? <Markdown>{insight}</Markdown> : <p className="hint">正在读取统计结果…</p>}
                </div>
              ) : null}
              <div className="analysis-aside__note">
                <Info size={12} />
                <span>分析结果保存在本地。AI 解释不会替代模型诊断、多重比较校正或领域判断。</span>
              </div>
            </aside>
          </div>
        </div>
      ) : (
        <div className="analysis-empty">
          <EmptyState
            index="∑"
            title="选择一种分析，得到可核验的数字。"
            description="SciArk 在本地计算统计量，再把结果交给 AI 角色解释。没有连接 AI 也可以完成全部统计。"
          />
        </div>
      )}
    </div>
  )
}

function ResultView({
  result,
  kind,
  dataset,
  selectedFields,
  groupField,
  valueField,
  method
}: {
  result: AnalysisResults
  kind: AnalysisKind
  dataset: Dataset
  selectedFields: string[]
  groupField: string
  valueField: string
  method: string
}): React.JSX.Element {
  const nameFor = (key: string): string => dataset.columns.find((column) => column.key === key)?.name ?? key
  return (
    <div className="result-view">
      {result.descriptors?.length && kind !== 'regression' && kind !== 'group-compare' ? (
        <section className="result-section">
          <div className="result-section__head"><h4>描述统计</h4><span className="mono">{result.descriptors.length} 变量</span></div>
          <div className="table-wrap">
            <table className="data-table">
              <thead><tr><th>变量</th><th className="num">n</th><th className="num">缺失</th><th className="num">M</th><th className="num">Mdn</th><th className="num">SD</th><th className="num">Q1</th><th className="num">Q3</th><th className="num">偏度</th></tr></thead>
              <tbody>
                {result.descriptors.map((d) => (
                  <tr key={d.key}>
                    <td><b>{d.name}</b></td><td className="num">{d.n}</td><td className="num">{d.missing}</td>
                    <td className="num">{formatNumber(d.mean, 2)}</td><td className="num">{formatNumber(d.median, 2)}</td>
                    <td className="num">{formatNumber(d.sd, 2)}</td><td className="num">{formatNumber(d.q1, 2)}</td>
                    <td className="num">{formatNumber(d.q3, 2)}</td><td className="num">{formatNumber(d.skewness, 2)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      ) : null}

      {kind === 'group-compare' ? (
        <>
          <section className="result-section">
            <div className="result-section__head"><h4>组别描述</h4><span className="tag">{nameFor(groupField)} × {nameFor(valueField)}</span></div>
            <div className="test-cards">
              {result.tests?.map((test) => (
                <div key={test.label} className={cx('test-card', test.significant && 'is-significant')}>
                  <div className="test-card__head">
                    <span>{test.label}</span>
                    <span className={cx('tag', test.significant ? 'tag--signal' : '')}>{test.significant ? 'p < .05' : '未达显著'}</span>
                  </div>
                  <div className="test-card__stats">
                    <div><small>统计量</small><b>{formatNumber(test.statistic, 3)}</b></div>
                    <div><small>df</small><b>{typeof test.df === 'number' ? formatNumber(test.df, 1) : test.df ?? '—'}</b></div>
                    <div><small>p</small><b>{test.p !== null ? `= ${formatP(test.p)}` : '—'}</b></div>
                    <div><small>效应量</small><b>{test.effectLabel}</b></div>
                  </div>
                  <p className="test-card__note">{test.note}</p>
                </div>
              ))}
            </div>
            <div className="table-wrap">
              <table className="data-table">
                <thead><tr><th>组别</th><th className="num">n</th><th className="num">均值</th><th className="num">标准差</th></tr></thead>
                <tbody>
                  {result.groups?.map((group) => (
                    <tr key={group.name}><td>{group.name}</td><td className="num">{group.n}</td><td className="num">{formatNumber(group.mean, 2)}</td><td className="num">{formatNumber(group.sd, 2)}</td></tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>
        </>
      ) : null}

      {kind === 'correlation' && result.correlations?.length ? (
        <section className="result-section">
          <div className="result-section__head"><h4>相关矩阵</h4><span className="tag">{method === 'pearson' ? 'Pearson r' : 'Spearman ρ'}</span></div>
          <CorrelationHeatmap pairs={result.correlations} fields={selectedFields.map(nameFor)} />
          <div className="table-wrap" style={{ marginTop: 12 }}>
            <table className="data-table">
              <thead><tr><th>变量 1</th><th>变量 2</th><th className="num">r / ρ</th><th className="num">p</th><th className="num">n</th></tr></thead>
              <tbody>
                {result.correlations.filter((pair) => pair.x !== pair.y).map((pair) => (
                  <tr key={`${pair.x}-${pair.y}`}><td>{pair.x}</td><td>{pair.y}</td><td className="num">{pair.r.toFixed(3)}</td><td className="num">{formatP(pair.p)}</td><td className="num">{pair.n}</td></tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      ) : null}

      {kind === 'regression' && result.regression ? (
        <section className="result-section">
          <div className="result-section__head"><h4>普通最小二乘回归</h4><span className="tag">OLS</span></div>
          <div className="regression-summary">
            <div><small>R²</small><b className="display">{formatNumber(result.regression.r2, 3)}</b></div>
            <div><small>调整 R²</small><b className="display">{formatNumber(result.regression.adjustedR2, 3)}</b></div>
            <div><small>F</small><b>{formatNumber(result.regression.f, 2)}</b></div>
            <div><small>模型 p</small><b>{formatP(result.regression.p)}</b></div>
            <div><small>n</small><b>{result.regression.n}</b></div>
          </div>
          <div className="table-wrap" style={{ marginTop: 10 }}>
            <table className="data-table">
              <thead><tr><th>项</th><th className="num">系数</th><th className="num">标准误</th><th className="num">t</th><th className="num">p</th></tr></thead>
              <tbody>
                {result.regression.coefficients.map((coefficient, index) => (
                  <tr key={`${coefficient.term}-${index}`}>
                    <td><b>{coefficient.term}</b></td>
                    <td className="num">{formatNumber(coefficient.estimate, 3)}</td>
                    <td className="num">{formatNumber(coefficient.se, 3)}</td>
                    <td className="num">{formatNumber(coefficient.t, 2)}</td>
                    <td className={cx('num', coefficient.p < 0.05 && 'significant')}>{formatP(coefficient.p)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p className="result-footnote">回归系数为未标准化值。正式报告应注明变量单位、缺失处理与模型假设检验。</p>
        </section>
      ) : null}

      {kind === 'outliers' ? (
        <section className="result-section">
          <div className="result-section__head"><h4>异常值清单</h4><span className="tag">{result.outliers?.length ?? 0} 条</span></div>
          {result.outliers?.length ? (
            <div className="table-wrap">
              <table className="data-table">
                <thead><tr><th>变量</th><th className="num">行号</th><th className="num">值</th><th className="num">z</th><th>方向</th></tr></thead>
                <tbody>
                  {result.outliers.map((outlier, index) => (
                    <tr key={`${outlier.column}-${outlier.row}-${index}`}>
                      <td>{outlier.column}</td><td className="num">{outlier.row}</td><td className="num">{formatNumber(outlier.value, 2)}</td>
                      <td className={cx('num', 'significant')}>{outlier.z.toFixed(2)}</td><td><span className="tag">{outlier.direction === 'high' ? '偏高' : '偏低'}</span></td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : <div className="clean-empty">没有 |z| &gt; 3 的观测。</div>}
        </section>
      ) : null}
      {result.summary && kind === 'descriptive' ? <p className="result-footnote">{result.summary}</p> : null}
    </div>
  )
}

function CorrelationHeatmap({ pairs, fields }: { pairs: AnalysisResults['correlations']; fields: string[] }): React.JSX.Element {
  const lookup = new Map<string, { r: number; p: number }>()
  for (const pair of pairs ?? []) {
    lookup.set(`${pair.x}::${pair.y}`, { r: pair.r, p: pair.p })
    lookup.set(`${pair.y}::${pair.x}`, { r: pair.r, p: pair.p })
  }
  return (
    <div className="corr-heatmap">
      <div
        className="corr-heatmap__row corr-heatmap__row--head"
        style={{ gridTemplateColumns: `88px repeat(${fields.length}, minmax(38px, 1fr))` }}
      >
        <span />
        {fields.map((field) => <span key={`head-${field}`} className="corr-heatmap__head">{field}</span>)}
      </div>
      {fields.map((row) => (
        <div
          key={`row-${row}`}
          className="corr-heatmap__row"
          style={{ gridTemplateColumns: `88px repeat(${fields.length}, minmax(38px, 1fr))` }}
        >
          <span className="corr-heatmap__label">{row}</span>
          {fields.map((col) => {
            if (row === col) return <span key={`${row}-${col}`} className="corr-cell corr-cell--diag">1</span>
            const item = lookup.get(`${row}::${col}`)
            if (!item) return <span key={`${row}-${col}`} className="corr-cell">—</span>
            const intensity = Math.min(0.82, Math.abs(item.r) * 0.82)
            const bg = item.r >= 0 ? `rgba(36,77,64,${intensity})` : `rgba(200,75,49,${intensity})`
            return (
              <span
                key={`${row}-${col}`}
                className="corr-cell"
                style={{ background: bg, color: intensity > 0.48 ? '#F8F5EC' : 'var(--ink)' }}
                title={`r = ${item.r.toFixed(3)}, p = ${formatP(item.p)}`}
              >
                {item.r.toFixed(2)}
              </span>
            )
          })}
        </div>
      ))}
    </div>
  )
}
