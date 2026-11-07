import Papa from 'papaparse'
import type { CellValue, DataRow, DatasetColumn } from '@shared/types'
import { inferColumns } from '@shared/data'
import { toNumeric } from '@shared/statistics'
import { decodeTextBytes } from '@shared/encoding'

export interface ParsedDatasetFile {
  name: string
  fileName: string
  rows: DataRow[]
  columns: DatasetColumn[]
  sheetName?: string
  warnings: string[]
}

function cellFromExcel(value: unknown): CellValue {
  if (value === null || value === undefined) return null
  if (typeof value === 'number' || typeof value === 'boolean') return value
  if (value instanceof Date) return value.toISOString().slice(0, 10)
  if (typeof value === 'object') {
    const rec = value as Record<string, unknown>
    if (typeof rec.text === 'string') return rec.text
    if (Array.isArray(rec.richText)) {
      return rec.richText.map((part) => (part as { text?: string }).text ?? '').join('')
    }
    if ('result' in rec) return cellFromExcel(rec.result)
    if ('formula' in rec) return rec.formula ? `=${String(rec.formula)}` : null
    if ('error' in rec) return String(rec.error ?? '')
  }
  return String(value)
}

function uniqueHeaders(raw: string[]): string[] {
  const seen = new Map<string, number>()
  return raw.map((header, index) => {
    let name = String(header ?? '').replace(/^\uFEFF/, '').trim() || `列 ${index + 1}`
    const count = seen.get(name) ?? 0
    seen.set(name, count + 1)
    if (count > 0) name = `${name}_${count + 1}`
    return name
  })
}

function coerceNumericColumns(rows: DataRow[], columns: DatasetColumn[]): DataRow[] {
  const numericKeys = columns.filter((column) => column.type === 'number').map((column) => column.key)
  if (!numericKeys.length) return rows
  return rows.map((row) => {
    const next = { ...row }
    for (const key of numericKeys) {
      const raw = next[key]
      if (typeof raw === 'string') {
        const numeric = toNumeric(raw)
        if (numeric !== null) next[key] = numeric
      }
    }
    return next
  })
}

function buildFromMatrix(matrix: CellValue[][], fileName: string, sheetName?: string): ParsedDatasetFile {
  if (!matrix.length) throw new Error('文件里没有可读取的行。')
  const headerRow = matrix[0].map((cell) => String(cell ?? ''))
  const headers = uniqueHeaders(headerRow)
  const rawRows: DataRow[] = []
  for (let i = 1; i < matrix.length; i++) {
    const cells = matrix[i]
    if (!cells || cells.every((cell) => cell === null || cell === '')) continue
    const row: DataRow = {}
    headers.forEach((header, j) => {
      row[header] = cells[j] ?? null
    })
    rawRows.push(row)
  }
  if (!rawRows.length) throw new Error('没有识别到数据行。第一行应当是列标题。')
  let columns = inferColumns(rawRows)
  const rows = coerceNumericColumns(rawRows, columns)
  columns = inferColumns(rows)
  const warnings: string[] = []
  if (rawRows.length > 20_000) warnings.push(`数据包含 ${rawRows.length.toLocaleString('zh-CN')} 行，页面将只预览前 100 行。`)
  if (columns.filter((c) => c.type === 'number').length === 0) warnings.push('没有识别到数值列；请检查小数分隔符或列格式。')
  return {
    name: fileName.replace(/\.[^.]+$/, '').replace(/[_-]+/g, ' ').trim() || '未命名数据集',
    fileName,
    rows,
    columns,
    sheetName,
    warnings
  }
}

export async function parseCsvFile(file: File): Promise<ParsedDatasetFile> {
  const text = decodeTextBytes(await file.arrayBuffer())
  const parsed = Papa.parse<string[]>(text, {
    skipEmptyLines: 'greedy',
    dynamicTyping: false
  })
  if (parsed.errors.length && !parsed.data.length) {
    throw new Error(parsed.errors[0]?.message || 'CSV 解析失败。')
  }
  const matrix = parsed.data.map((row) => row.map((cell) => (cell ?? '').trim()))
  if (!matrix.length) throw new Error('CSV 文件为空。')
  const result = buildFromMatrix(matrix, file.name)
  if (parsed.errors.length) result.warnings.push(`CSV 有 ${parsed.errors.length} 处解析提示；已尽量读取。`)
  return result
}

export async function parseExcelFile(file: File): Promise<ParsedDatasetFile> {
  const { Workbook } = await import('exceljs')
  const buffer = await file.arrayBuffer()
  const workbook = new Workbook()
  await workbook.xlsx.load(buffer)
  const worksheet = workbook.worksheets[0]
  if (!worksheet) throw new Error('工作簿里没有工作表。')
  const matrix: CellValue[][] = []
  worksheet.eachRow({ includeEmpty: false }, (row) => {
    const values: CellValue[] = []
    for (let i = 1; i <= worksheet.columnCount; i++) values.push(cellFromExcel(row.getCell(i).value))
    matrix.push(values)
  })
  return buildFromMatrix(matrix, file.name, worksheet.name)
}

export async function parseDatasetFile(file: File): Promise<ParsedDatasetFile> {
  const extension = file.name.split('.').pop()?.toLowerCase() ?? ''
  if (extension === 'csv' || extension === 'tsv' || extension === 'txt') {
    return parseCsvFile(file)
  }
  if (extension === 'xlsx' || extension === 'xlsm') {
    return parseExcelFile(file)
  }
  throw new Error('只支持 CSV、TSV、TXT 与 XLSX 文件。请另存为 XLSX 或 CSV 后重试。')
}
