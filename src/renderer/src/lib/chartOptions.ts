import type { ChartSpec, ChartType, DataRow, Dataset, DatasetColumn } from '@shared/types'
import { aggregateRows, boxStats, histogram, topValues, toCsv } from '@shared/data'
import { correlation, toNumeric } from '@shared/statistics'
import { FIGURE_DEFAULT_COLORS, FIGURE_PALETTE, FIGURE_STYLE } from '@shared/figureSkill'

const PALETTES: Record<ChartSpec['palette'], string[]> = {
  field: ['#244D40', '#C84B31', '#B08D57', '#6C8FA3', '#88B5A5', '#879E56', '#8A6F8E'],
  ink: ['#17201C', '#4C5952', '#7C877F', '#A7AFA8', '#C5CBC5', '#D9DED8'],
  signal: ['#D9ED72', '#A6BC35', '#5F7A3A', '#244D40', '#B7C96A', '#E9F5AD'],
  mono: ['#244D40', '#2E5F50', '#397161', '#4B8774', '#649B89', '#8BB5A6'],
  publication: FIGURE_DEFAULT_COLORS
}

const CHART_FONT = '"Microsoft YaHei UI", "Noto Sans SC", sans-serif'

export interface ChartDataResult {
  option: Record<string, unknown>
  tableColumns: string[]
  tableRows: (string | number)[][]
  warnings: string[]
  summary: string
}

function numericName(dataset: Dataset, key: string): string {
  return dataset.columns.find((column) => column.key === key)?.name ?? key
}

function applySort<T extends { label: string; value: number }>(items: T[], sort: ChartSpec['sort']): T[] {
  if (sort === 'asc') return [...items].sort((a, b) => a.value - b.value)
  if (sort === 'desc') return [...items].sort((a, b) => b.value - a.value)
  return items
}

function baseOption(spec: ChartSpec): Record<string, unknown> {
  if (spec.palette === 'publication') {
    return {
      backgroundColor: FIGURE_STYLE.background,
      animationDuration: 300,
      textStyle: { fontFamily: FIGURE_STYLE.fontFamily.join(', '), color: '#222222' },
      color: FIGURE_DEFAULT_COLORS,
      grid: { left: 64, right: 30, top: spec.showLegend ? 48 : 30, bottom: 62, containLabel: false },
      legend: spec.showLegend
        ? { top: 10, left: 0, itemWidth: 12, itemHeight: 8, icon: 'rect', textStyle: { fontSize: 11, color: '#333333' } }
        : undefined,
      tooltip: {
        trigger: 'item',
        backgroundColor: '#FFFFFF',
        borderColor: '#BBBBBB',
        borderWidth: 1,
        textStyle: { color: '#222222', fontSize: 11 },
        padding: [7, 10]
      },
      xAxis: {
        axisLine: { lineStyle: { color: '#333333', width: FIGURE_STYLE.axisLinewidth } },
        axisTick: { show: false },
        axisLabel: { color: '#333333', fontSize: 11, hideOverlap: true, width: 110, overflow: 'truncate' },
        splitLine: { show: false },
        nameTextStyle: { fontSize: 11, color: '#222222' },
        nameGap: 30
      },
      yAxis: {
        axisLine: { show: false },
        axisTick: { show: false },
        axisLabel: { color: '#333333', fontSize: 11 },
        splitLine: spec.showGrid ? { lineStyle: { color: '#E5E5E5', width: 1 } } : { show: false },
        nameTextStyle: { fontSize: 11, color: '#222222' },
        nameGap: 42
      }
    }
  }
  return {
    backgroundColor: '#F8F5EC',
    animationDuration: 420,
    textStyle: { fontFamily: CHART_FONT, color: '#33443B' },
    color: PALETTES[spec.palette] ?? PALETTES.field,
    grid: { left: 58, right: 28, top: spec.showLegend ? 46 : 28, bottom: 60, containLabel: false },
    legend: spec.showLegend
      ? { top: 10, left: 0, itemWidth: 10, itemHeight: 8, icon: 'roundRect', textStyle: { fontSize: 10, color: '#5F6E63' } }
      : undefined,
    tooltip: {
      trigger: 'item',
      backgroundColor: '#17201C',
      borderWidth: 0,
      textStyle: { color: '#F2EFE6', fontSize: 11 },
      padding: [7, 10]
    },
    xAxis: {
      axisLine: { lineStyle: { color: '#BFB6A4' } },
      axisTick: { show: false },
      axisLabel: { color: '#78847C', fontSize: 9, hideOverlap: true, width: 100, overflow: 'truncate' },
      splitLine: { show: false },
      nameTextStyle: { fontSize: 9, color: '#78847C' },
      nameGap: 28
    },
    yAxis: {
      axisLine: { show: false },
      axisTick: { show: false },
      axisLabel: { color: '#78847C', fontSize: 9 },
      splitLine: { show: spec.showGrid, lineStyle: { color: '#E2DCCD', type: 'dashed' } },
      nameTextStyle: { fontSize: 9, color: '#78847C' },
      nameGap: 38
    }
  }
}

export function buildChart(dataset: Dataset, spec: ChartSpec): ChartDataResult {
  const warnings: string[] = []
  const rows = dataset.rows
  const tableColumns: string[] = []
  const tableRows: (string | number)[][] = []
  const xName = numericName(dataset, spec.xField)
  const yName = numericName(dataset, spec.yField)
  const groupName = spec.groupField ? numericName(dataset, spec.groupField) : ''
  const palette = PALETTES[spec.palette] ?? PALETTES.field
  let summary = ''

  if (spec.chartType === 'histogram') {
    const bins = histogram(rows, spec.yField, spec.bins || 20)
    const option = {
      ...baseOption(spec),
      tooltip: { ...(baseOption(spec).tooltip as object), trigger: 'axis', axisPointer: { type: 'shadow' } },
      xAxis: { ...(baseOption(spec).xAxis as object), type: 'category', data: bins.map((b) => b.label), name: yName, nameLocation: 'middle' },
      yAxis: { ...(baseOption(spec).yAxis as object), type: 'value', name: '频数' },
      series: [{ type: 'bar', data: bins.map((b) => b.value), barMaxWidth: 28, itemStyle: { color: palette[0], borderRadius: [2, 2, 0, 0] } }]
    }
    tableColumns.push('区间', '频数')
    bins.forEach((b) => tableRows.push([b.label, b.value]))
    summary = `${yName} 的频数分布 · ${bins.length} 个组距`
    return { option, tableColumns, tableRows, warnings, summary }
  }

  if (spec.chartType === 'heatmap') {
    const numeric = dataset.columns.filter((column) => column.type === 'number').slice(0, 8)
    const values: number[][] = []
    const axis: string[] = []
    numeric.forEach((row) => {
      axis.push(row.name)
      const line: number[] = []
      numeric.forEach((col) => {
        const pairs = rows
          .map((r) => [toNumeric(r[row.key]), toNumeric(r[col.key])] as const)
          .filter((pair): pair is readonly [number, number] => pair[0] !== null && pair[1] !== null)
        const result = correlation(pairs.map((p) => p[0]), pairs.map((p) => p[1]), 'pearson')
        line.push(Number.isFinite(result.r) ? Number(result.r.toFixed(3)) : 0)
      })
      values.push(line)
    })
    const data: [number, number, number][] = []
    values.forEach((line, i) => line.forEach((v, j) => data.push([j, i, v])))
    const option = {
      ...baseOption(spec),
      tooltip: {
        ...(baseOption(spec).tooltip as object),
        formatter: (params: { value: [number, number, number] }) =>
          `${axis[params.value[1]]} × ${axis[params.value[0]]}<br/>r = ${params.value[2].toFixed(2)}`
      },
      grid: { left: 80, right: 30, top: 24, bottom: 82 },
      xAxis: { ...(baseOption(spec).xAxis as object), type: 'category', data: axis, axisLabel: { color: '#78847C', fontSize: 9, rotate: axis.length > 4 ? 30 : 0, width: 90, overflow: 'truncate' } },
      yAxis: { ...(baseOption(spec).yAxis as object), type: 'category', data: axis, splitLine: { show: false }, axisLabel: { color: '#78847C', fontSize: 9, width: 90, overflow: 'truncate' } },
      visualMap: {
        min: -1,
        max: 1,
        calculable: false,
        orient: 'horizontal',
        left: 'center',
        bottom: 6,
        itemWidth: 10,
        itemHeight: 80,
        textStyle: { fontSize: 8, color: '#78847C' },
        inRange: { color: ['#C84B31', '#F2EFE6', '#244D40'] }
      },
      series: [{
        type: 'heatmap',
        data,
        label: { show: axis.length <= 6, fontSize: 8, color: '#17201C' },
        itemStyle: { borderColor: '#F8F5EC', borderWidth: 2 }
      }]
    }
    tableColumns.push('变量', ...axis)
    values.forEach((line, i) => tableRows.push([axis[i], ...line.map((v) => v.toFixed(2))]))
    summary = `Pearson 相关矩阵 · ${axis.length} 个数值变量`
    if (axis.length < 2) warnings.push('至少需要两个数值变量才能绘制相关热图。')
    return { option, tableColumns, tableRows, warnings, summary }
  }

  if (spec.chartType === 'scatter') {
    const raw = rows
      .map((row) => ({
        x: toNumeric(row[spec.xField]),
        y: toNumeric(row[spec.yField]),
        group: spec.groupField ? String(row[spec.groupField] ?? '未分类') : ''
      }))
      .filter((point): point is { x: number; y: number; group: string } => point.x !== null && point.y !== null)
    const groups = spec.groupField ? Array.from(new Set(raw.map((p) => p.group))) : ['']
    const series = groups.map((group, index) => ({
      name: group || yName,
      type: 'scatter',
      data: raw.filter((p) => group === '' || p.group === group).map((p) => [p.x, p.y]),
      symbolSize: 7,
      itemStyle: { color: palette[index % palette.length], opacity: 0.72, borderColor: '#F8F5EC', borderWidth: 0.5 }
    }))
    const option = {
      ...baseOption(spec),
      tooltip: {
        ...(baseOption(spec).tooltip as object),
        trigger: 'item',
        formatter: (params: { seriesName: string; value: [number, number] }) =>
          `${params.seriesName}<br/>${xName}: ${params.value[0]}<br/>${yName}: ${params.value[1]}`
      },
      grid: { left: 66, right: 28, top: spec.showLegend && spec.groupField ? 46 : 28, bottom: 62 },
      xAxis: { ...(baseOption(spec).xAxis as object), type: 'value', name: xName, nameLocation: 'middle', scale: true, splitLine: { show: spec.showGrid, lineStyle: { color: '#E2DCCD', type: 'dashed' } } },
      yAxis: { ...(baseOption(spec).yAxis as object), type: 'value', name: yName, scale: true },
      series
    }
    tableColumns.push(xName, yName)
    raw.slice(0, 500).forEach((p) => tableRows.push([p.x, p.y]))
    summary = `${xName} 与 ${yName} 的散点关系 · n = ${raw.length}`
    if (raw.length < 3) warnings.push('有效散点少于 3 个，图形不足以支持相关判断。')
    return { option, tableColumns, tableRows, warnings, summary }
  }

  if (spec.chartType === 'box') {
    const categories = Array.from(new Set(rows.map((row) => String(row[spec.xField] ?? '未分类')))).slice(0, 12)
    const boxes = categories.map((category) => {
      const values = rows
        .filter((row) => String(row[spec.xField] ?? '未分类') === category)
        .map((row) => toNumeric(row[spec.yField]))
        .filter((v): v is number => v !== null)
      const stats = boxStats(values)
      return { category, values, stats }
    }).filter((box) => box.stats)
    const option = {
      ...baseOption(spec),
      tooltip: { ...(baseOption(spec).tooltip as object), trigger: 'item' },
      grid: { left: 62, right: 28, top: 28, bottom: 72 },
      xAxis: { ...(baseOption(spec).xAxis as object), type: 'category', data: boxes.map((b) => b.category), axisLabel: { color: '#78847C', fontSize: 9, width: 90, overflow: 'truncate' }, name: xName, nameLocation: 'middle' },
      yAxis: { ...(baseOption(spec).yAxis as object), type: 'value', name: yName, scale: true },
      series: [{
        type: 'boxplot',
        data: boxes.map((b) => [b.stats!.min, b.stats!.q1, b.stats!.median, b.stats!.q3, b.stats!.max]),
        itemStyle: { color: '#F2EFE6', borderColor: palette[0], borderWidth: 1.2 },
        boxWidth: ['35%', '55%']
      }]
    }
    tableColumns.push('组别', 'n', '中位数', 'Q1', 'Q3', '最小值', '最大值')
    boxes.forEach((b) => tableRows.push([
      b.category, b.values.length,
      Number(b.stats!.median.toFixed(2)), Number(b.stats!.q1.toFixed(2)), Number(b.stats!.q3.toFixed(2)),
      Number(b.stats!.min.toFixed(2)), Number(b.stats!.max.toFixed(2))
    ]))
    summary = `${yName} 在不同 ${xName} 上的分布 · ${boxes.length} 组`
    if (boxes.some((b) => b.values.length < 5)) warnings.push('部分组别有效观测少于 5 个，箱线图可能不稳定。')
    return { option, tableColumns, tableRows, warnings, summary }
  }

  // Categorical charts: bar / line / pie
  const categoryKey = spec.xField || dataset.columns[0]?.key
  const valueKey = spec.yField || dataset.columns.find((c) => c.type === 'number')?.key
  if (!categoryKey || !valueKey) {
    const option = baseOption(spec)
    return { option, tableColumns, tableRows, warnings: ['请选择分类字段与数值字段。'], summary: '' }
  }
  const aggregate = spec.aggregate === 'none' ? 'mean' : spec.aggregate
  const rawGroupKey = spec.groupField?.trim() || ''
  const groupKey = rawGroupKey === spec.xField ? spec.yField : rawGroupKey
  const grouped = groupKey
    ? Array.from(new Set(rows.map((row) => String(row[groupKey] ?? '未分类')))).slice(0, 8)
    : ['']
  let categories = Array.from(new Set(rows.map((row) => String(row[categoryKey] ?? '未分类'))))
  if (spec.chartType === 'pie') {
    categories = topValues(rows, categoryKey, 8).map((item) => item.label)
  }
  if (spec.sort === 'asc' || spec.sort === 'desc') {
    const totals = categories.map((category) => ({
      category,
      total: rows.filter((row) => String(row[categoryKey] ?? '未分类') === category).reduce((sum, row) => sum + (toNumeric(row[valueKey]) ?? 0), 0)
    }))
    categories = (spec.sort === 'asc' ? totals.sort((a, b) => a.total - b.total) : totals.sort((a, b) => b.total - a.total)).map((v) => v.category)
  }
  const series = grouped.map((group, index) => {
    const data = categories.map((category) => {
      const filtered = rows.filter((row) => {
        if (String(row[categoryKey] ?? '未分类') !== category) return false
        if (!group || !groupKey) return true
        return String(row[groupKey] ?? '未分类') === group
      })
      const values = filtered.map((row) => toNumeric(row[valueKey])).filter((v): v is number => v !== null)
      if (aggregate === 'count') return values.length
      if (!values.length) return 0
      if (aggregate === 'sum') return Number(values.reduce((s, v) => s + v, 0).toFixed(3))
      if (aggregate === 'median') {
        const sorted = [...values].sort((a, b) => a - b)
        const mid = Math.floor(sorted.length / 2)
        return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2
      }
      return Number((values.reduce((s, v) => s + v, 0) / values.length).toFixed(3))
    })
    return {
      name: group || yName,
      type: spec.chartType === 'pie' ? 'pie' : spec.chartType,
      data: spec.chartType === 'pie'
        ? categories.map((category, i) => ({ name: category, value: data[i] }))
        : data,
      ...(spec.chartType === 'line' ? { smooth: false, showSymbol: true, symbolSize: 5, lineStyle: { width: 1.7 } } : {}),
      ...(spec.chartType === 'bar'
        ? {
            barMaxWidth: grouped.length > 1 ? 22 : 34,
            itemStyle: { borderRadius: [2, 2, 0, 0] },
            label: {
              show: true,
              position: 'top',
              fontSize: 9,
              color: '#5F6E63',
              formatter: (params: { value?: unknown }) => {
                const value = Number(params.value)
                return Number.isFinite(value)
                  ? value.toLocaleString('zh-CN', { maximumFractionDigits: 1 })
                  : ''
              }
            }
          }
        : {}),
      emphasis: { focus: 'series' }
    }
  })
  let option: Record<string, unknown>
  if (spec.chartType === 'pie') {
    option = {
      ...baseOption(spec),
      tooltip: { ...(baseOption(spec).tooltip as object), trigger: 'item', formatter: '{b}: {c} ({d}%)' },
      legend: { ...(baseOption(spec).legend as object), bottom: 6, top: 'auto', left: 'center' },
      series: [{
        type: 'pie',
        radius: ['42%', '68%'],
        center: ['50%', '46%'],
        data: series[0]?.data ?? [],
        label: { fontSize: 9, color: '#5F6E63', formatter: '{b}\n{d}%' },
        itemStyle: { borderColor: '#F8F5EC', borderWidth: 2 }
      }]
    }
  } else {
    option = {
      ...baseOption(spec),
      tooltip: { ...(baseOption(spec).tooltip as object), trigger: 'axis', axisPointer: { type: spec.chartType === 'bar' ? 'shadow' : 'line' } },
      xAxis: { ...(baseOption(spec).xAxis as object), type: 'category', data: categories, name: xName !== spec.xField ? numericName(dataset, categoryKey) : xName, nameLocation: 'middle', nameGap: 36, axisLabel: { color: '#78847C', fontSize: 9, width: 80, overflow: 'truncate', hideOverlap: true } },
      yAxis: { ...(baseOption(spec).yAxis as object), type: 'value', name: aggregate === 'count' ? '频数' : numericName(dataset, valueKey), nameLocation: 'middle', nameGap: 46, scale: spec.chartType === 'line' },
      series
    }
  }
  const displayKeyName = numericName(dataset, categoryKey)
  tableColumns.push(displayKeyName)
  if (grouped.length > 1) {
    grouped.forEach((group) => tableColumns.push(group || '值'))
    categories.forEach((category, rowIndex) => {
      const row: (string | number)[] = [category]
      grouped.forEach((group) => {
        const source = series.find((s) => s.name === (group || yName))
        row.push(Number(source?.data?.[rowIndex] ?? 0))
      })
      tableRows.push(row)
    })
  } else {
    tableColumns.push(numericName(dataset, valueKey))
    categories.forEach((category, index) => tableRows.push([category, Number((series[0]?.data?.[index] as number) ?? 0)]))
  }
  summary = `${numericName(dataset, valueKey)} 按 ${displayKeyName} ${aggregate === 'count' ? '计数' : aggregate === 'sum' ? '求和' : aggregate === 'median' ? '取中位数' : '取均值'}${grouped.length > 1 && grouped[0] ? `，按 ${groupName} 分组` : ''}`
  if (spec.chartType === 'pie' && categories.length >= 8) warnings.push('饼图最多显示 8 个类别，较多类别可能不利于比较。')
  return { option, tableColumns, tableRows, warnings, summary }
}

export function chartTypeLabel(type: ChartType): string {
  return (
    {
      bar: '柱状图',
      line: '折线图',
      scatter: '散点图',
      box: '箱线图',
      histogram: '直方图',
      heatmap: '相关热图',
      pie: '饼图',
      errorbar: '均值±SD'
    } as Record<ChartType, string>
  )[type]
}

export function suggestChart(dataset: Dataset): { spec: ChartSpec; reason: string } {
  const numeric = dataset.columns.filter((column) => column.type === 'number')
  const categorical = dataset.columns.filter((column) => column.type !== 'number' && column.unique > 1 && column.unique <= 20)
  const pickNumeric = (): DatasetColumn | undefined => {
    const scored = numeric
      .map((column) => {
        let score = 0
        if (/后测|结局|得分|正确率|反应时|准确|水平|质量|outcome|score|accuracy|reaction/i.test(column.name)) score += 4
        if (/前测|基线|baseline/i.test(column.name)) score -= 3
        if (/编号|id$|^id|年龄|age|序号|时间戳/i.test(column.name)) score -= 5
        if (column.unique < 2) score -= 5
        return { column, score }
      })
      .sort((a, b) => b.score - a.score)
    return scored.find((item) => item.score > -2)?.column ?? numeric[0]
  }
  const pickCategorical = (): DatasetColumn | undefined => {
    const scored = categorical
      .map((column) => {
        let score = 0
        if (/组别|分组|组|条件|处理|队列|group|condition|arm|cohort|treatment/i.test(column.name)) score += 6
        if (/性别|sex|gender/i.test(column.name)) score -= 1
        return { column, score }
      })
      .sort((a, b) => b.score - a.score)
    return scored[0]?.column
  }
  const outcome = pickNumeric()
  const category = pickCategorical()
  if (category && outcome) {
    return {
      spec: {
        chartType: 'bar',
        title: `${outcome.name} 按 ${category.name}`,
        subtitle: '按组均值比较',
        xField: category.key,
        yField: outcome.key,
        groupField: '',
        aggregate: 'mean',
        palette: 'field',
        showGrid: true,
        showLegend: false,
        xLabel: category.name,
        yLabel: outcome.name,
        sort: 'none',
        bins: 20
      },
      reason: '分类变量配合一个数值结局，柱状图最适合直接比较组均值。'
    }
  }
  if (numeric.length >= 2) {
    return {
      spec: {
        chartType: 'scatter',
        title: `${numeric[1].name} 与 ${numeric[0].name} 的关系`,
        subtitle: '每个点代表一个观测单位',
        xField: numeric[0].key,
        yField: numeric[1].key,
        groupField: '',
        aggregate: 'none',
        palette: 'field',
        showGrid: true,
        showLegend: false,
        xLabel: numeric[0].name,
        yLabel: numeric[1].name,
        sort: 'none',
        bins: 20
      },
      reason: '两个连续变量适合用散点图检查方向、离散与非线性关系。'
    }
  }
  return {
    spec: {
      chartType: 'histogram',
      title: `${outcome?.name ?? '变量'} 的分布`,
      subtitle: '组距由数据范围自动生成',
      xField: outcome?.key ?? '',
      yField: outcome?.key ?? '',
      groupField: '',
      aggregate: 'count',
      palette: 'field',
      showGrid: true,
      showLegend: false,
      xLabel: outcome?.name ?? '',
      yLabel: '频数',
      sort: 'none',
      bins: 18
    },
    reason: '只有一个数值变量时，先看分布比先画关系更可靠。'
  }
}

export function chartDataToCsv(columns: string[], rows: (string | number)[][]): string {
  const escape = (value: string | number): string => {
    const text = String(value ?? '')
    return /[",\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text
  }
  return `${columns.map(escape).join(',')}\r\n${rows.map((row) => row.map(escape).join(',')).join('\r\n')}\r\n`
}

export function dependencyHint(dataset: Dataset): string {
  return dataset.columns.length ? `基于 ${dataset.rowCount} 行 · ${dataset.columns.length} 列` : '数据为空'
}

export { toCsv }

