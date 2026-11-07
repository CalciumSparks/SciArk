import { useEffect, useMemo, useState } from 'react'
import { ArrowRight, Broom, CheckCircle, Drop, Eraser, Warning } from '@phosphor-icons/react'
import type { Dataset } from '@shared/types'
import { cleanData, DEFAULT_CLEANING, type CleaningOptions, type CleaningResult } from '@shared/data'
import { formatCell } from '@shared/data'
import { Button } from '@/components/ui/Button'
import { Field } from '@/components/ui/Field'
import { cx } from '@/lib/format'

export function CleanPanel({
  dataset,
  onCreateDataset,
  creating
}: {
  dataset: Dataset
  onCreateDataset: (input: { name: string; fileName: string; columns: Dataset['columns']; rows: Dataset['rows'] }) => Promise<void>
  creating: boolean
}): React.JSX.Element {
  const [trim, setTrim] = useState(true)
  const [dedupe, setDedupe] = useState(false)
  const [impute, setImpute] = useState<Record<string, 'none' | 'mean' | 'median' | 'mode' | 'drop'>>({})
  const [outlierColumns, setOutlierColumns] = useState<string[]>([])
  const [threshold, setThreshold] = useState('3')
  const [preview, setPreview] = useState<CleaningResult | null>(null)
  const [name, setName] = useState(`${dataset.name} · 已清洗`)

  useEffect(() => {
    setTrim(true)
    setDedupe(false)
    setImpute({})
    setOutlierColumns([])
    setPreview(null)
    setName(`${dataset.name} · 已清洗`)
  }, [dataset.id, dataset.name])

  const missingColumns = dataset.columns.filter((column) => column.missing > 0)
  const numericColumns = dataset.columns.filter((column) => column.type === 'number')
  const duplicateEstimate = useMemo(() => {
    const seen = new Set<string>()
    let duplicates = 0
    for (const row of dataset.rows) {
      const signature = JSON.stringify(dataset.columns.map((column) => row[column.key] ?? null))
      if (seen.has(signature)) duplicates++
      else seen.add(signature)
    }
    return duplicates
  }, [dataset])

  const activeOps = useMemo(() => {
    let count = 0
    if (trim) count++
    if (dedupe) count++
    count += Object.values(impute).filter((method) => method !== 'none').length
    if (outlierColumns.length) count++
    return count
  }, [trim, dedupe, impute, outlierColumns])

  const buildOptions = (): CleaningOptions => ({
    ...DEFAULT_CLEANING,
    trimWhitespace: trim,
    dropDuplicates: dedupe,
    impute: Object.entries(impute)
      .filter(([, method]) => method !== 'none')
      .map(([column, method]) => ({ column, method: method as 'mean' | 'median' | 'mode' | 'drop' })),
    removeOutliers: outlierColumns.length
      ? { columns: outlierColumns, threshold: Number(threshold) || 3 }
      : null
  })

  const runPreview = (): void => {
    setPreview(cleanData(dataset.rows, dataset.columns, buildOptions()))
  }

  const apply = async (): Promise<void> => {
    const result = preview ?? cleanData(dataset.rows, dataset.columns, buildOptions())
    if (!preview) setPreview(result)
    await onCreateDataset({
      name: name.trim() || `${dataset.name} · 已清洗`,
      fileName: dataset.fileName,
      columns: result.columns,
      rows: result.rows
    })
  }

  const toggleOutlierColumn = (key: string): void => {
    setOutlierColumns((prev) => (prev.includes(key) ? prev.filter((k) => k !== key) : [...prev, key]))
    setPreview(null)
  }

  return (
    <div className="clean-panel">
      <div className="clean-intro">
        <div className="clean-intro__mark"><Broom size={25} weight="thin" /></div>
        <div>
          <div className="eyebrow">NON-DESTRUCTIVE / 非破坏性</div>
          <h3>先记录规则，再改变数据。</h3>
          <p>原始数据集不会被覆盖。每次清洗都会生成一个新版本，并在结果中留下操作日志。</p>
        </div>
      </div>

      <section className="clean-block">
        <div className="clean-block__head"><span className="mono">01</span><h4>结构处理</h4></div>
        <div className="clean-options">
          <button type="button" className={cx('clean-option', trim && 'is-on')} onClick={() => { setTrim((v) => !v); setPreview(null) }}>
            <span className="clean-option__check">{trim ? '✓' : ''}</span>
            <div><b>清理文本空白</b><span>去除字符串首尾空格，不改变空白字符内部结构。</span></div>
          </button>
          <button type="button" className={cx('clean-option', dedupe && 'is-on')} onClick={() => { setDedupe((v) => !v); setPreview(null) }}>
            <span className="clean-option__check">{dedupe ? '✓' : ''}</span>
            <div><b>移除完全重复行</b><span>按所有列的值判断；预计 {duplicateEstimate} 行重复。</span></div>
          </button>
        </div>
      </section>

      <section className="clean-block">
        <div className="clean-block__head"><span className="mono">02</span><h4>缺失值处理</h4><span className="tag">{missingColumns.length} 列存在缺失</span></div>
        {missingColumns.length ? (
          <div className="impute-list">
            {missingColumns.map((column) => {
              const method = impute[column.key] ?? 'none'
              return (
                <div key={column.key} className="impute-row">
                  <div className="impute-row__info">
                    <b>{column.name}</b>
                    <span>{column.missing} / {dataset.rowCount} 缺失（{((column.missing / Math.max(1, dataset.rowCount)) * 100).toFixed(1)}%）</span>
                  </div>
                  <select
                    className="select-native"
                    value={method}
                    onChange={(event) => {
                      const selectedMethod = event.currentTarget.value as typeof method
                      setImpute((prev) => ({ ...prev, [column.key]: selectedMethod }))
                      setPreview(null)
                    }}
                  >
                    <option value="none">不处理</option>
                    <option value="drop">删除缺失行（按此列）</option>
                    {column.type === 'number' ? <option value="mean">均值填充</option> : null}
                    {column.type === 'number' ? <option value="median">中位数填充</option> : null}
                    <option value="mode">众数填充</option>
                  </select>
                </div>
              )
            })}
          </div>
        ) : (
          <div className="clean-empty"><CheckCircle size={15} /> 当前数据没有缺失值。</div>
        )}
        {missingColumns.length ? (
          <div className="clean-note"><Warning size={13} /> 均值/中位数填充会缩小方差；正式分析应报告缺失机制并考虑多重插补。</div>
        ) : null}
      </section>

      <section className="clean-block">
        <div className="clean-block__head"><span className="mono">03</span><h4>离群值筛查</h4></div>
        <p className="clean-description">按单变量 z 分数标记并移除超出阈值的行。这不是自动判断“错误值”的依据，建议先回看原始记录。</p>
        <div className="outlier-fields">
          {numericColumns.map((column) => {
            const on = outlierColumns.includes(column.key)
            return (
              <button
                key={column.key}
                type="button"
                className={cx('field-chip', on && 'is-on')}
                onClick={() => toggleOutlierColumn(column.key)}
              >
                <span>{on ? '✓' : '+'}</span>{column.name}
              </button>
            )
          })}
          {!numericColumns.length ? <span className="hint">没有数值列。</span> : null}
        </div>
        <div className="field-row" style={{ marginTop: 10, maxWidth: 320 }}>
          <Field label="阈值 |z| >">
            <select className="select-native" value={threshold} onChange={(event) => { setThreshold(event.currentTarget.value); setPreview(null) }}>
              <option value="2.5">2.5 · 较敏感</option>
              <option value="3">3.0 · 常用</option>
              <option value="3.5">3.5 · 较保守</option>
            </select>
          </Field>
        </div>
      </section>

      <div className="clean-actions">
        <div>
          <span className="eyebrow">OPERATIONS</span>
          <b>{activeOps} 项规则</b>
        </div>
        <div className="row" style={{ gap: 7 }}>
          <Button variant="ghost" disabled={!activeOps} onClick={runPreview}>预览清洗结果</Button>
          <Button variant="primary" icon={<ArrowRight size={14} />} loading={creating} disabled={!preview} onClick={() => void apply()}>
            生成新数据集
          </Button>
        </div>
      </div>

      {preview ? (
        <section className="clean-preview">
          <div className="clean-preview__head">
            <div>
              <div className="eyebrow">PREVIEW / 清洗预览</div>
              <h4>{dataset.rowCount} 行 → {preview.rows.length} 行</h4>
            </div>
            <div className="clean-preview__stats">
              <span>移除 <b>{dataset.rowCount - preview.rows.length}</b> 行</span>
              <span>变量 <b>{preview.columns.length}</b></span>
            </div>
          </div>
          <div className="clean-log">
            {preview.log.map((line) => <span key={line}><Drop size={11} />{line}</span>)}
            {!preview.log.length ? <span className="muted">没有应用任何规则。</span> : null}
          </div>
          <div className="field-row" style={{ marginTop: 12 }}>
            <Field label="新数据集名称">
              <input className="input" value={name} onChange={(event) => setName(event.currentTarget.value)} />
            </Field>
            <div className="clean-preview__savehint">
              <Eraser size={14} />
              <span>应用后会自动切换到新版本；原始数据仍可在左侧数据集列表找到。</span>
            </div>
          </div>
          <div className="table-wrap clean-table">
            <table className="data-table">
              <thead><tr><th>#</th>{preview.columns.map((c) => <th key={c.key}>{c.name}</th>)}</tr></thead>
              <tbody>
                {preview.rows.slice(0, 6).map((row, index) => (
                  <tr key={index}><td className="row-index">{index + 1}</td>{preview.columns.map((column) => <td key={column.key}>{formatCell(row[column.key] ?? null) || '—'}</td>)}</tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      ) : null}
    </div>
  )
}
