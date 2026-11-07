import type { CellValue, DataRow, DatasetColumn } from './types'
import { describeColumn, mean, median, sd, toNumeric, quantile } from './statistics'

const DATE_RE = /^\d{4}[-/年]\d{1,2}([-/月]\d{1,2}日?)?([ T]\d{1,2}:\d{2}(:\d{2})?)?$/
const BOOL_TRUE = new Set(['true', 'false', 'yes', 'no', '是', '否', '1', '0'])

export function inferCellNumber(value: CellValue): number | null {
  return toNumeric(value)
}

export function inferColumnType(values: CellValue[]): DatasetColumn['type'] {
  const nonEmpty = values.filter((v) => v !== null && v !== '' && v !== undefined)
  if (!nonEmpty.length) return 'string'
  const sampled = nonEmpty.slice(0, 500)
  const bools = sampled.filter((v) => typeof v === 'boolean' || /^(true|false|yes|no|是|否)$/i.test(String(v).trim())).length
  if (bools / sampled.length >= 0.9) return 'boolean'
  const numeric = sampled.filter((v) => toNumeric(v) !== null).length
  if (numeric / sampled.length >= 0.88) return 'number'
  const dates = sampled.filter((v) => typeof v === 'string' && DATE_RE.test(v.trim())).length
  if (dates / sampled.length >= 0.8) return 'date'
  return 'string'
}

export function inferColumns(rows: DataRow[], keys?: string[]): DatasetColumn[] {
  const allKeys = keys ?? Array.from(new Set(rows.flatMap((r) => Object.keys(r))))
  return allKeys.map((key) => {
    const values = rows.map((r) => r[key] ?? null)
    const type = inferColumnType(values)
    const nonEmpty = values.filter((v) => v !== null && v !== '')
    const unique = new Set(values.map((v) => (v === null ? '∅' : String(v)))).size
    const descriptor = type === 'number' ? describeColumn(key, key, rows) : null
    return {
      key,
      name: key,
      type,
      missing: rows.length - nonEmpty.length,
      unique,
      min: descriptor?.min ?? undefined,
      max: descriptor?.max ?? undefined,
      mean: descriptor?.mean ?? undefined,
      median: descriptor?.median ?? undefined,
      sd: descriptor?.sd ?? undefined
    }
  })
}

export function normalizeRows(raw: Record<string, unknown>[]): DataRow[] {
  const keys = Array.from(new Set(raw.flatMap((row) => Object.keys(row))))
  return raw.map((row) => {
    const out: DataRow = {}
    for (const key of keys) {
      const value = row[key]
      if (value === null || value === undefined) out[key] = null
      else if (typeof value === 'number' || typeof value === 'boolean') out[key] = value
      else out[key] = String(value).trim()
    }
    return out
  })
}

export interface CleaningOptions {
  trimWhitespace: boolean
  dropDuplicates: boolean
  impute: { column: string; method: 'mean' | 'median' | 'mode' | 'drop' }[]
  removeOutliers: { columns: string[]; threshold: number } | null
}

export const DEFAULT_CLEANING: CleaningOptions = {
  trimWhitespace: true,
  dropDuplicates: false,
  impute: [],
  removeOutliers: null
}

export interface CleaningResult {
  rows: DataRow[]
  columns: DatasetColumn[]
  log: string[]
}

function mostCommon(values: CellValue[]): CellValue {
  const counts = new Map<string, { value: CellValue; count: number }>()
  for (const value of values) {
    if (value === null || value === '') continue
    const key = String(value)
    const entry = counts.get(key) ?? { value, count: 0 }
    entry.count++
    counts.set(key, entry)
  }
  return Array.from(counts.values()).sort((a, b) => b.count - a.count)[0]?.value ?? null
}

export function cleanData(rows: DataRow[], columns: DatasetColumn[], options: CleaningOptions): CleaningResult {
  const log: string[] = []
  let next = rows.map((row) => ({ ...row }))
  if (options.trimWhitespace) {
    next = next.map((row) => {
      const out: DataRow = {}
      for (const [key, value] of Object.entries(row)) {
        out[key] = typeof value === 'string' ? value.trim() : value
      }
      return out
    })
    log.push('已清理文本首尾空白。')
  }
  if (options.dropDuplicates) {
    const seen = new Set<string>()
    const deduped: DataRow[] = []
    for (const row of next) {
      const signature = JSON.stringify(columns.map((c) => row[c.key] ?? null))
      if (seen.has(signature)) continue
      seen.add(signature)
      deduped.push(row)
    }
    const removed = next.length - deduped.length
    next = deduped
    log.push(`移除重复行 ${removed} 行。`)
  }
  for (const imputation of options.impute) {
    const column = columns.find((c) => c.key === imputation.column)
    if (!column) continue
    const values = next.map((r) => r[column.key])
    const missingCount = values.filter((v) => v === null || v === '').length
    if (!missingCount) continue
    if (imputation.method === 'drop') {
      const before = next.length
      next = next.filter((r) => r[column.key] !== null && r[column.key] !== '')
      log.push(`“${column.name}”按缺失删除 ${before - next.length} 行。`)
      continue
    }
    let fill: CellValue = null
    if (imputation.method === 'mode') {
      fill = mostCommon(values)
    } else {
      const numeric = values.map(toNumeric).filter((v): v is number => v !== null)
      if (!numeric.length) {
        fill = mostCommon(values)
        log.push(`“${column.name}”没有可计算均值/中位数的数值，回退为众数填充。`)
      } else {
        fill = imputation.method === 'mean' ? mean(numeric) : median(numeric)
      }
    }
    next = next.map((r) => (r[column.key] === null || r[column.key] === '' ? { ...r, [column.key]: fill } : r))
    log.push(`“${column.name}”填充 ${missingCount} 个缺失值（${imputation.method === 'mean' ? '均值' : imputation.method === 'median' ? '中位数' : '众数'} = ${typeof fill === 'number' ? fill.toFixed(3) : fill}）。`)
  }
  if (options.removeOutliers && options.removeOutliers.columns.length) {
    const threshold = Math.max(1.5, Math.min(5, options.removeOutliers.threshold))
    const stats = options.removeOutliers.columns
      .map((key) => {
        const values = next.map((r) => toNumeric(r[key])).filter((v): v is number => v !== null)
        return { key, m: mean(values), s: sd(values) }
      })
      .filter((s) => s.s > 0)
    const before = next.length
    next = next.filter((row) => {
      for (const s of stats) {
        const v = toNumeric(row[s.key])
        if (v !== null && Math.abs((v - s.m) / s.s) > threshold) return false
      }
      return true
    })
    log.push(`按 |z| > ${threshold} 移除 ${before - next.length} 行离群值。`)
  }
  const updatedColumns = inferColumns(next, columns.map((c) => c.key)).map((c, i) => ({
    ...c,
    name: columns[i]?.name ?? c.name
  }))
  return { rows: next, columns: updatedColumns, log }
}

export function removeRowsWithMissing(rows: DataRow[], columns: string[]): { rows: DataRow[]; removed: number } {
  const filtered = rows.filter((row) =>
    columns.every((key) => row[key] !== null && row[key] !== undefined && row[key] !== '')
  )
  return { rows: filtered, removed: rows.length - filtered.length }
}

export function uniqueValues(rows: DataRow[], key: string): CellValue[] {
  return Array.from(new Set(rows.map((r) => r[key] ?? null))).filter((v) => v !== null && v !== '')
}

export function topValues(rows: DataRow[], key: string, limit = 8): { label: string; count: number }[] {
  const counts = new Map<string, number>()
  for (const row of rows) {
    const raw = row[key]
    if (raw === null || raw === '') continue
    const label = String(raw)
    counts.set(label, (counts.get(label) ?? 0) + 1)
  }
  return Array.from(counts.entries())
    .sort((a, b) => b[1] - a[1])
    .slice(0, limit)
    .map(([label, count]) => ({ label, count }))
}

export function aggregateRows(
  rows: DataRow[],
  groupKey: string,
  valueKey: string,
  aggregate: 'mean' | 'median' | 'sum' | 'count'
): { label: string; value: number; n: number; sd: number }[] {
  const groups = new Map<string, number[]>()
  for (const row of rows) {
    if (aggregate === 'count') {
      const label = String(row[groupKey] ?? '未分类')
      const list = groups.get(label) ?? []
      list.push(1)
      groups.set(label, list)
    } else {
      const label = String(row[groupKey] ?? '未分类')
      const value = toNumeric(row[valueKey])
      if (value === null) continue
      const list = groups.get(label) ?? []
      list.push(value)
      groups.set(label, list)
    }
  }
  return Array.from(groups.entries()).map(([label, values]) => ({
    label,
    value:
      aggregate === 'mean'
        ? mean(values)
        : aggregate === 'median'
          ? median(values)
          : aggregate === 'sum'
            ? values.reduce((s, v) => s + v, 0)
            : values.length,
    n: values.length,
    sd: values.length > 1 ? sd(values) : 0
  }))
}

export function histogram(rows: DataRow[], key: string, bins = 20): { label: string; value: number; range: [number, number] }[] {
  const values = rows.map((r) => toNumeric(r[key])).filter((v): v is number => v !== null)
  if (!values.length) return []
  const min = Math.min(...values)
  const max = Math.max(...values)
  const width = (max - min) / bins || 1
  const counts = new Array(bins).fill(0)
  for (const value of values) {
    let idx = Math.floor((value - min) / width)
    if (idx >= bins) idx = bins - 1
    if (idx < 0) idx = 0
    counts[idx]++
  }
  return counts.map((count, i) => {
    const start = min + i * width
    const end = i === bins - 1 ? max : min + (i + 1) * width
    return {
      label: `${start.toFixed(1)}–${end.toFixed(1)}`,
      value: count,
      range: [start, end]
    }
  })
}

export function boxStats(values: number[]): { min: number; q1: number; median: number; q3: number; max: number; iqr: number } | null {
  if (values.length < 2) return null
  const sorted = [...values].sort((a, b) => a - b)
  return {
    min: sorted[0],
    q1: quantile(sorted, 0.25),
    median: quantile(sorted, 0.5),
    q3: quantile(sorted, 0.75),
    max: sorted[sorted.length - 1],
    iqr: quantile(sorted, 0.75) - quantile(sorted, 0.25)
  }
}

export function toCsv(columns: DatasetColumn[], rows: DataRow[]): string {
  const escape = (value: CellValue): string => {
    if (value === null || value === undefined) return ''
    const text = String(value)
    return /[",\n\r]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text
  }
  const header = columns.map((c) => escape(c.name)).join(',')
  const body = rows.map((row) => columns.map((c) => escape(row[c.key] ?? null)).join(',')).join('\r\n')
  return `${header}\r\n${body}\r\n`
}

export function formatNumber(value: number | null | undefined, digits = 2): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—'
  if (Math.abs(value) >= 1000) return value.toLocaleString('zh-CN', { maximumFractionDigits: digits })
  return value.toFixed(digits)
}

export function formatCell(value: CellValue): string {
  if (value === null || value === undefined) return ''
  if (typeof value === 'number') {
    if (Number.isInteger(value)) return String(value)
    return value.toLocaleString('zh-CN', { maximumFractionDigits: 3 })
  }
  return String(value)
}

export function displayColumnName(column: DatasetColumn): string {
  return column.description ? `${column.name}` : column.name
}
