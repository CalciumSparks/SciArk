import { useMemo } from 'react'
import { ChartBar, CheckCircle, Database, Warning, XCircle } from '@phosphor-icons/react'
import type { Dataset } from '@shared/types'
import { detectOutliers } from '@shared/statistics'
import { formatCell, formatNumber, topValues } from '@shared/data'
import { cx } from '@/lib/format'

export function DatasetProfile({ dataset }: { dataset: Dataset }): React.JSX.Element {
  const numericColumns = useMemo(() => dataset.columns.filter((c) => c.type === 'number'), [dataset])
  const quality = useMemo(() => {
    const missing = dataset.columns.reduce((sum, c) => sum + c.missing, 0)
    const signatures = new Set<string>()
    let duplicates = 0
    for (const row of dataset.rows) {
      const signature = JSON.stringify(dataset.columns.map((column) => row[column.key] ?? null))
      if (signatures.has(signature)) duplicates++
      else signatures.add(signature)
    }
    const outliers = detectOutliers(
      dataset.rows,
      numericColumns.map((column) => ({ key: column.key, name: column.name })),
      3
    )
    const constant = dataset.columns.filter((c) => c.unique <= 1)
    const highMissing = dataset.columns.filter((c) => c.missing / Math.max(1, dataset.rowCount) > 0.2)
    return { missing, duplicates, outliers, constant, highMissing }
  }, [dataset, numericColumns])

  const previewRows = dataset.rows.slice(0, 100)
  const totalMissingRatio = (quality.missing / Math.max(1, dataset.rowCount * dataset.columns.length)) * 100

  return (
    <div className="dataset-profile">
      <div className="profile-kpis">
        <div className="profile-kpi">
          <Database size={15} />
          <span className="display">{dataset.rowCount.toLocaleString('zh-CN')}</span>
          <small>行 × {dataset.columns.length} 列</small>
        </div>
        <div className="profile-kpi">
          <ChartBar size={15} />
          <span className="display">{numericColumns.length}</span>
          <small>数值变量</small>
        </div>
        <div className={cx('profile-kpi', quality.missing > 0 && 'is-warn')}>
          <Warning size={15} />
          <span className="display">{totalMissingRatio.toFixed(1)}%</span>
          <small>缺失率 · {quality.missing} 格</small>
        </div>
        <div className={cx('profile-kpi', quality.duplicates > 0 && 'is-warn')}>
          <XCircle size={15} />
          <span className="display">{quality.duplicates}</span>
          <small>重复行 · |z|&gt;3 异常 {quality.outliers.length}</small>
        </div>
      </div>

      <div className="profile-quality">
        <div className="profile-quality__head">
          <span className="eyebrow">DATA HYGIENE / 数据质量</span>
          <span className={cx('tag', quality.missing === 0 && quality.duplicates === 0 ? 'tag--signal' : 'tag--red')}>
            {quality.missing === 0 && quality.duplicates === 0 ? '未见明显问题' : '需要检查'}
          </span>
        </div>
        <div className="quality-items">
          <QualityItem
            state={quality.missing ? 'warn' : 'ok'}
            title={`${quality.missing} 个缺失值`}
            detail={quality.highMissing.length ? `${quality.highMissing.map((c) => c.name).join('、')} 缺失超过 20%` : '可在“清洗”中按列处理'}
          />
          <QualityItem
            state={quality.duplicates ? 'warn' : 'ok'}
            title={`${quality.duplicates} 行完全重复`}
            detail={quality.duplicates ? '确认是否为重复录入后再决定删除' : '未检测到完全重复行'}
          />
          <QualityItem
            state={quality.constant.length ? 'info' : 'ok'}
            title={quality.constant.length ? `${quality.constant.length} 个常量列` : '变量均有变化'}
            detail={quality.constant.length ? quality.constant.map((c) => c.name).join('、') : '适合进入相关与回归分析'}
          />
          <QualityItem
            state={quality.outliers.length ? 'info' : 'ok'}
            title={`${quality.outliers.length} 个 |z| > 3 的观测`}
            detail="单变量 z 分数不是删除规则；请回看原始记录与测量过程"
          />
        </div>
      </div>

      <section className="profile-block">
        <div className="profile-block__head">
          <h3>变量画像</h3>
          <span className="mono text-xs muted">{dataset.columns.length} VARIABLES</span>
        </div>
        <div className="table-wrap">
          <table className="data-table column-table">
            <thead>
              <tr>
                <th>变量</th>
                <th>类型</th>
                <th className="num">有效 n</th>
                <th className="num">缺失</th>
                <th className="num">唯一值</th>
                <th className="num">均值</th>
                <th className="num">中位数</th>
                <th className="num">SD</th>
                <th className="num">范围</th>
                <th>示例 / 分布</th>
              </tr>
            </thead>
            <tbody>
              {dataset.columns.map((column) => {
                const examples = topValues(dataset.rows, column.key, 4)
                return (
                  <tr key={column.key}>
                    <td><b>{column.name}</b></td>
                    <td><span className={`column-type type-${column.type}`}>{column.type === 'number' ? '数值' : column.type === 'date' ? '日期' : column.type === 'boolean' ? '布尔' : '文本'}</span></td>
                    <td className="num">{dataset.rowCount - column.missing}</td>
                    <td className={cx('num', column.missing > 0 && 'warn-text')}>{column.missing}</td>
                    <td className="num">{column.unique}</td>
                    <td className="num">{column.type === 'number' ? formatNumber(column.mean, 2) : '—'}</td>
                    <td className="num">{column.type === 'number' ? formatNumber(column.median, 2) : '—'}</td>
                    <td className="num">{column.type === 'number' ? formatNumber(column.sd, 2) : '—'}</td>
                    <td className="num">{column.type === 'number' ? `${formatNumber(column.min, 1)} – ${formatNumber(column.max, 1)}` : '—'}</td>
                    <td>
                      <div className="column-examples">
                        {examples.map((item, index) => (
                          <span key={`${item.label}-${index}`} className="tag" title={`${item.label}（${item.count}）`}>
                            {item.label.length > 18 ? `${item.label.slice(0, 18)}…` : item.label}
                          </span>
                        ))}
                      </div>
                    </td>
                  </tr>
                )
              })}
            </tbody>
          </table>
        </div>
      </section>

      <section className="profile-block">
        <div className="profile-block__head">
          <h3>数据预览</h3>
          <span className="mono text-xs muted">FIRST {previewRows.length} ROWS</span>
        </div>
        <div className="table-wrap dataset-table-wrap">
          <table className="data-table dataset-table">
            <thead>
              <tr>
                <th className="row-index">#</th>
                {dataset.columns.map((column) => (
                  <th key={column.key} title={column.name}>
                    {column.name}
                    <span className={`th-type type-${column.type}`}>{column.type === 'number' ? '123' : column.type === 'date' ? 'date' : column.type === 'boolean' ? 'T/F' : 'abc'}</span>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {previewRows.map((row, index) => (
                <tr key={index}>
                  <td className="row-index">{index + 1}</td>
                  {dataset.columns.map((column) => {
                    const value = row[column.key] ?? null
                    return (
                      <td key={column.key} className={column.type === 'number' ? 'num' : undefined}>
                        {formatCell(value) || <span className="cell-empty">NA</span>}
                      </td>
                    )
                  })}
                </tr>
              ))}
            </tbody>
          </table>
          <div className="table-note">显示前 {previewRows.length} 行 · 完整数据保存在本地 SQLite，可导出为 CSV。</div>
        </div>
      </section>

      <div className="profile-tip">
        <CheckCircle size={14} />
        <span>类型由抽样自动推断。若数字被识别为文本，请在源文件中移除千分位或单位后重新导入，或在清洗中统一格式。</span>
      </div>
    </div>
  )
}

function QualityItem({ state, title, detail }: { state: 'ok' | 'warn' | 'info'; title: string; detail: string }): React.JSX.Element {
  return (
    <div className={cx('quality-item', `is-${state}`)}>
      <span className="quality-item__dot" />
      <div>
        <b>{title}</b>
        <span>{detail}</span>
      </div>
    </div>
  )
}
