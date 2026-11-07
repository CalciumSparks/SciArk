import { describe, expect, it } from 'vitest'
import type { ChartSpec, Dataset } from '../src/shared/types'
import { buildChart, suggestChart } from '../src/renderer/src/lib/chartOptions'

const dataset: Dataset = {
  id: 'dataset-1',
  projectId: 'project-1',
  name: 'Test data',
  fileName: 'test.csv',
  rowCount: 6,
  createdAt: new Date().toISOString(),
  updatedAt: new Date().toISOString(),
  columns: [
    { key: '组别', name: '组别', type: 'string', missing: 0, unique: 2 },
    { key: '得分', name: '得分', type: 'number', missing: 0, unique: 6, mean: 4, median: 4, sd: 1.8, min: 1, max: 7 },
    { key: '年龄', name: '年龄', type: 'number', missing: 0, unique: 3, mean: 22, median: 22, sd: 1, min: 21, max: 23 }
  ],
  rows: [
    { 组别: '对照', 得分: 1, 年龄: 21 },
    { 组别: '对照', 得分: 2, 年龄: 22 },
    { 组别: '对照', 得分: 3, 年龄: 23 },
    { 组别: '干预', 得分: 5, 年龄: 21 },
    { 组别: '干预', 得分: 6, 年龄: 22 },
    { 组别: '干预', 得分: 7, 年龄: 23 }
  ]
}

describe('chart builder', () => {
  it('suggests a grouped bar using outcome-like numeric columns', () => {
    const { spec } = suggestChart(dataset)
    expect(spec.chartType).toBe('bar')
    expect(spec.xField).toBe('组别')
    expect(spec.yField).toBe('得分')
  })

  it('builds aggregated bar series and a data table', () => {
    const base = suggestChart(dataset).spec
    const result = buildChart(dataset, base)
    const option = result.option as { series?: { data?: number[] }[] }
    expect(option.series).toHaveLength(1)
    expect(option.series?.[0]?.data).toEqual([2, 6])
    expect(result.tableColumns).toEqual(['组别', '得分'])
    expect(result.tableRows).toEqual([
      ['对照', 2],
      ['干预', 6]
    ])
  })

  it('builds a histogram from numeric data', () => {
    const spec: ChartSpec = {
      chartType: 'histogram',
      title: '得分分布',
      subtitle: '',
      xField: '得分',
      yField: '得分',
      groupField: '',
      aggregate: 'count',
      palette: 'field',
      showGrid: true,
      showLegend: false,
      sort: 'none',
      bins: 4
    }
    const result = buildChart(dataset, spec)
    expect(result.tableRows.reduce((sum, row) => sum + Number(row[1]), 0)).toBe(6)
    expect(result.option).toHaveProperty('series')
  })

  it('builds a correlation heatmap with numeric columns', () => {
    const spec: ChartSpec = {
      chartType: 'heatmap',
      title: '相关',
      subtitle: '',
      xField: '',
      yField: '',
      groupField: '',
      aggregate: 'none',
      palette: 'field',
      showGrid: true,
      showLegend: false,
      sort: 'none',
      bins: 20
    }
    const result = buildChart(dataset, spec)
    expect(result.tableColumns.length).toBeGreaterThanOrEqual(2)
  })
})
