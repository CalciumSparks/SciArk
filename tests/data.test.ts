import { describe, expect, it } from 'vitest'
import { cleanData, inferColumns, inferColumnType, toCsv } from '../src/shared/data'
import type { DataRow } from '../src/shared/types'

describe('data profiling', () => {
  const rows: DataRow[] = [
    { group: 'A', value: 1, note: ' x ' },
    { group: 'B', value: 2, note: 'y' },
    { group: 'A', value: 3, note: ' z ' },
    { group: 'B', value: null, note: 'w' },
    { group: 'A', value: 5, note: 'v' }
  ]

  it('infers numeric, string and boolean columns', () => {
    expect(inferColumnType([1, 2, 3])).toBe('number')
    expect(inferColumnType(['a', 'b', 'c'])).toBe('string')
    expect(inferColumnType([true, false])).toBe('boolean')
    expect(inferColumnType(['2024-01-02', '2024-03-04'])).toBe('date')
    const columns = inferColumns(rows)
    expect(columns.find((c) => c.key === 'value')?.missing).toBe(1)
    expect(columns.find((c) => c.key === 'group')?.unique).toBe(2)
  })

  it('cleans duplicates, whitespace and mean imputation non-destructively', () => {
    const columns = inferColumns(rows)
    const result = cleanData(rows, columns, {
      trimWhitespace: true,
      dropDuplicates: false,
      impute: [{ column: 'value', method: 'mean' }],
      removeOutliers: null
    })
    expect(result.rows).toHaveLength(5)
    expect(result.rows[3].note).toBe('w')
    expect(result.log.some((line) => line.includes('填充'))).toBe(true)
    expect(rows[0].note).toBe(' x ')
  })

  it('serializes CSV with quoting', () => {
    const columns = inferColumns([{ a: 'x,y', b: 1 }])
    const csv = toCsv(columns, [{ a: 'x,y', b: 1 }])
    expect(csv).toContain('"x,y"')
    expect(csv.startsWith('a,b')).toBe(true)
  })
})

