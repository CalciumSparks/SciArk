import { useEffect, useMemo, useRef, useState } from 'react'
import * as echarts from 'echarts'
import {
  ArrowRight,
  ChartBar,
  ChartLine,
  ChartPie,
  DownloadSimple,
  Image,
  Sparkle,
  Table,
  Trash
} from '@phosphor-icons/react'
import type { ChartArtifact, ChartSpec, ChartType, Dataset } from '@shared/types'
import { buildChartPlanMessages, buildChartCaptionMessages } from '@shared/prompts'
import { parseChartAI } from '@shared/validation'
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { runAI } from '@/lib/ai'
import { toast } from '@/store/toast'
import { buildChart, chartDataToCsv, chartTypeLabel, suggestChart } from '@/lib/chartOptions'
import { PageHead } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { Segmented } from '@/components/ui/Tabs'
import { EmptyState, Spinner } from '@/components/ui/Field'
import { cx, formatDate, timeAgo } from '@/lib/format'
import { FIGURE_DEFAULT_COLORS, FIGURE_TEMPLATES, FIGURE_RULES, FIGURE_STYLE, type FigureTemplate } from '@shared/figureSkill'

const CHART_TYPES: { type: ChartType; label: string }[] = [
  { type: 'bar', label: '柱状' },
  { type: 'line', label: '折线' },
  { type: 'scatter', label: '散点' },
  { type: 'box', label: '箱线' },
  { type: 'histogram', label: '直方' },
  { type: 'heatmap', label: '热图' },
  { type: 'pie', label: '饼图' }
]

const PALETTE_OPTIONS: { value: ChartSpec['palette']; label: string; colors: string[] }[] = [
  { value: 'field', label: '场域', colors: ['#244D40', '#C84B31', '#B08D57', '#6C8FA3'] },
  { value: 'signal', label: '航标', colors: ['#D9ED72', '#A6BC35', '#5F7A3A', '#244D40'] },
  { value: 'ink', label: '墨阶', colors: ['#17201C', '#4C5952', '#7C877F', '#C5CBC5'] },
  { value: 'mono', label: '单色', colors: ['#244D40', '#397161', '#649B89', '#8BB5A6'] },
  { value: 'publication', label: '出版级', colors: FIGURE_DEFAULT_COLORS.slice(0, 4) }
]

function defaultSpec(dataset: Dataset): ChartSpec {
  return suggestChart(dataset).spec
}

function typeIcon(type: ChartType): React.JSX.Element {
  if (type === 'line') return <ChartLine size={15} />
  if (type === 'pie') return <ChartPie size={15} />
  if (type === 'scatter') return <span className="chart-glyph">⋰</span>
  if (type === 'box') return <span className="chart-glyph">▥</span>
  if (type === 'histogram') return <span className="chart-glyph">▮▮</span>
  if (type === 'heatmap') return <span className="chart-glyph">▦</span>
  return <ChartBar size={15} />
}

export function ChartsPage(): React.JSX.Element {
  const project = useActiveProject()
  const intent = useAppStore((s) => s.intent)
  const clearIntent = useAppStore((s) => s.clearIntent)
  const setPage = useAppStore((s) => s.setPage)
  const hasKey = useAppStore((s) => Boolean(s.settings?.ai.hasApiKey))
  const [datasets, setDatasets] = useState<Dataset[]>([])
  const [charts, setCharts] = useState<ChartArtifact[]>([])
  const [activeDatasetId, setActiveDatasetId] = useState<string | null>(null)
  const [dataset, setDataset] = useState<Dataset | null>(null)
  const [spec, setSpec] = useState<ChartSpec | null>(null)
  const [caption, setCaption] = useState('')
  const [selectedChartId, setSelectedChartId] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const [saving, setSaving] = useState(false)
  const [aiBusy, setAiBusy] = useState(false)
  const [captionBusy, setCaptionBusy] = useState(false)
  const [error, setError] = useState('')
  const [showData, setShowData] = useState(false)
  const [deleteArmed, setDeleteArmed] = useState<string | null>(null)
  const chartEl = useRef<HTMLDivElement | null>(null)
  const chartInstance = useRef<echarts.ECharts | null>(null)

  const loadCharts = async (): Promise<void> => {
    if (!project) return
    setCharts(await getAPI().charts.list(project.id))
  }

  const loadDataset = async (id: string): Promise<void> => {
    if (!project) return
    const full = await getAPI().datasets.get(project.id, id)
    setDataset(full)
  }

  const init = async (): Promise<void> => {
    if (!project) return
    setLoading(true)
    try {
      const [nextDatasets, nextCharts] = await Promise.all([
        getAPI().datasets.list(project.id),
        getAPI().charts.list(project.id)
      ])
      setDatasets(nextDatasets)
      setCharts(nextCharts)
      const target = intent?.target
      const chosen = nextDatasets.find((item) => item.id === target) ?? nextDatasets[0] ?? null
      if (chosen) {
        setActiveDatasetId(chosen.id)
        const full = await getAPI().datasets.get(project.id, chosen.id)
        setDataset(full)
        if (full) setSpec(defaultSpec(full))
      }
      clearIntent()
    } catch (err) {
      setError(readableError(err))
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void init()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project?.id])

  const chartResult = useMemo(() => {
    if (!dataset || !spec) return null
    return buildChart(dataset, spec)
  }, [dataset, spec])

  useEffect(() => {
    if (!chartEl.current || !dataset) return
    const instance = echarts.init(chartEl.current, undefined, { renderer: 'canvas', devicePixelRatio: 2 })
    chartInstance.current = instance
    const resize = (): void => instance.resize()
    const observer = new ResizeObserver(resize)
    observer.observe(chartEl.current)
    return () => {
      observer.disconnect()
      instance.dispose()
      chartInstance.current = null
    }
  }, [dataset?.id])

  useEffect(() => {
    if (!chartInstance.current || !chartResult) return
    chartInstance.current.setOption(chartResult.option as echarts.EChartsOption, { notMerge: true })
  }, [chartResult])

  useEffect(() => {
    if (!chartInstance.current) return
    const timer = window.setTimeout(() => chartInstance.current?.resize(), 60)
    return () => window.clearTimeout(timer)
  }, [showData])

  if (!project) return <div className="page" />

  const updateSpec = (patch: Partial<ChartSpec>): void => {
    setSpec((prev) => (prev ? { ...prev, ...patch } : prev))
  }

  const selectChartKind = (type: ChartType): void => {
    if (!dataset || !spec) return
    const numeric = dataset.columns.filter((c) => c.type === 'number')
    const categorical = dataset.columns.filter((c) => c.type !== 'number')
    let xField = spec.xField
    let yField = spec.yField
    if (type === 'scatter' || type === 'heatmap') {
      xField = numeric[0]?.key ?? xField
      yField = numeric[1]?.key ?? numeric[0]?.key ?? yField
    } else if (type === 'box') {
      xField = categorical[0]?.key ?? dataset.columns[0]?.key ?? xField
      yField = numeric[0]?.key ?? yField
    } else if (type === 'histogram') {
      yField = numeric[0]?.key ?? yField
    } else if (type === 'bar' || type === 'line' || type === 'pie') {
      xField = categorical[0]?.key ?? dataset.columns[0]?.key ?? xField
      yField = numeric[0]?.key ?? yField
    }
    updateSpec({ chartType: type, xField, yField, groupField: type === 'scatter' || type === 'bar' || type === 'line' ? spec.groupField : '' })
  }

  const chooseDataset = async (id: string): Promise<void> => {
    if (!id) return
    setActiveDatasetId(id)
    setSelectedChartId(null)
    setCaption('')
    setDeleteArmed(null)
    try {
      const full = await getAPI().datasets.get(project.id, id)
      setDataset(full)
      if (full) setSpec(defaultSpec(full))
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const loadChart = async (chart: ChartArtifact): Promise<void> => {
    try {
      setSelectedChartId(chart.id)
      setSpec(chart.spec)
      setCaption(chart.caption)
      setActiveDatasetId(chart.datasetId)
      if (dataset?.id !== chart.datasetId) await loadDataset(chart.datasetId)
      toast.info(`已打开：${chart.title}`)
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const saveChart = async (): Promise<void> => {
    if (!dataset || !spec) return
    if (!spec.title.trim()) {
      setError('图标题不能为空。')
      return
    }
    setSaving(true)
    setError('')
    try {
      const saved = await getAPI().charts.save(
        {
          projectId: project.id,
          datasetId: dataset.id,
          title: spec.title.trim(),
          chartType: spec.chartType,
          spec,
          caption
        },
        selectedChartId ?? undefined
      )
      setSelectedChartId(saved.id)
      await loadCharts()
      toast.success('图表已保存到项目。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setSaving(false)
    }
  }

  const recommend = async (): Promise<void> => {
    if (!dataset || !spec) return
    if (!hasKey) {
      const suggested = suggestChart(dataset)
      setSpec(suggested.spec)
      toast.info(`已按数据结构推荐：${suggested.reason} 连接 AI 后可获得更细的图注与映射。`)
      return
    }
    setAiBusy(true)
    setError('')
    try {
      const columns = dataset.columns.map((c) => ({ name: c.name, type: c.type, unique: c.unique, missing: c.missing }))
      const sampleRows = dataset.rows.slice(0, 8)
      const raw = await runAI({
        messages: buildChartPlanMessages({ question: project.question, columns, sampleRows }),
        agentId: 'chart-director',
        json: true
      })
      const fallback = suggestChart(dataset)
      const ai = parseChartAI(raw)
      if (!ai) throw new Error('图表结构无法解析，已保留当前设置。')
      const validField = (key: string) => dataset.columns.some((c) => c.key === key)
      const next: ChartSpec = {
        ...fallback.spec,
        chartType: ai.chartType === 'errorbar' ? 'bar' : ai.chartType,
        title: ai.title || fallback.spec.title,
        subtitle: ai.subtitle,
        xField: validField(ai.xField) ? ai.xField : fallback.spec.xField,
        yField: validField(ai.yField) ? ai.yField : fallback.spec.yField,
        groupField: ai.groupField && validField(ai.groupField) ? ai.groupField : '',
        aggregate: ai.aggregate,
        palette: ai.palette,
        showGrid: ai.showGrid,
        showLegend: ai.showLegend,
        xLabel: ai.xLabel,
        yLabel: ai.yLabel,
        sort: ai.sort,
        bins: ai.bins
      }
      setSpec(next)
      if (ai.caption) setCaption(ai.caption)
      toast.success(ai.reason || '图表编辑已给出新的映射。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setAiBusy(false)
    }
  }

  const writeCaption = async (): Promise<void> => {
    if (!dataset || !spec) return
    if (!hasKey) {
      setError('生成图注需要连接 AI 引擎。')
      return
    }
    setCaptionBusy(true)
    try {
      const text = await runAI({
        messages: buildChartCaptionMessages(spec, chartResult?.summary ?? ''),
        agentId: 'chart-director',
        maxTokens: 900
      })
      setCaption(text.trim())
      toast.success('图注草稿已生成，请核对统计信息。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setCaptionBusy(false)
    }
  }

  const applyFigureTemplate = (template: FigureTemplate): void => {
    if (!dataset || !spec) return
    selectChartKind(template.chartType)
    updateSpec({ palette: 'publication', showLegend: template.showLegend, showGrid: template.showGrid })
    toast.info(`已套用 ${template.label}：${template.hint}`)
  }

  const exportSvg = async (): Promise<void> => {
    if (!spec || !chartResult) return
    const host = document.createElement('div')
    host.style.cssText = 'position:fixed;left:-99999px;top:0;width:1200px;height:720px'
    document.body.appendChild(host)
    try {
      const temp = echarts.init(host, undefined, { renderer: 'svg' })
      temp.setOption(chartResult.option as echarts.EChartsOption, { notMerge: true })
      const svg = (temp as unknown as { renderToSVGString: () => string }).renderToSVGString()
      const blob = new Blob([svg], { type: 'image/svg+xml;charset=utf-8' })
      const url = URL.createObjectURL(blob)
      const link = document.createElement('a')
      link.href = url
      link.download = `${(spec.title || 'figure').replace(/[\\/:*?"<>|]+/g, '-')}.svg`
      document.body.appendChild(link)
      link.click()
      link.remove()
      URL.revokeObjectURL(url)
      toast.success('已导出 SVG（矢量，可用于论文排版）。')
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      host.remove()
    }
  }

  const downloadBytes = (bytes: Uint8Array, name: string, mime: string): void => {
    const blob = new Blob([bytes as unknown as BlobPart], { type: mime })
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = name.replace(/[\\/:*?"<>|]+/g, '-')
    document.body.appendChild(link)
    link.click()
    link.remove()
    window.setTimeout(() => URL.revokeObjectURL(url), 2000)
  }

  const exportPng = async (): Promise<void> => {
    if (!chartInstance.current || !spec) return
    try {
      const dataUrl = chartInstance.current.getDataURL({ pixelRatio: 3.2, backgroundColor: '#FFFFFF' })
      const image = new window.Image()
      await new Promise<void>((resolve, reject) => {
        image.onload = () => resolve()
        image.onerror = () => reject(new Error('图表渲染失败。'))
        image.src = dataUrl
      })
      const width = 2400
      const margin = 80
      const titleBlock = 150
      const captionBlock = caption ? 150 : 60
      const drawWidth = width - margin * 2
      const drawHeight = Math.round((image.height / image.width) * drawWidth)
      const canvas = document.createElement('canvas')
      canvas.width = width
      canvas.height = titleBlock + drawHeight + captionBlock + margin
      const ctx = canvas.getContext('2d')!
      ctx.fillStyle = '#FFFFFF'
      ctx.fillRect(0, 0, canvas.width, canvas.height)
      ctx.fillStyle = '#17201C'
      ctx.font = '600 40px "Microsoft YaHei UI", "Noto Sans SC", sans-serif'
      ctx.fillText(spec.title || '图表', margin, 64)
      ctx.fillStyle = '#78847C'
      ctx.font = '18px "Microsoft YaHei UI", sans-serif'
      ctx.fillText(spec.subtitle || chartResult?.summary || '', margin, 96)
      ctx.strokeStyle = '#D4CDBC'
      ctx.beginPath()
      ctx.moveTo(margin, 120)
      ctx.lineTo(width - margin, 120)
      ctx.stroke()
      ctx.drawImage(image, margin, titleBlock, drawWidth, drawHeight)
      if (caption) {
        ctx.fillStyle = '#5F6E63'
        ctx.font = '17px "Microsoft YaHei UI", sans-serif'
        wrapText(ctx, caption, margin, titleBlock + drawHeight + 36, drawWidth, 25, 4)
      }
      ctx.fillStyle = '#9AA399'
      ctx.font = '12px "Cascadia Mono", Consolas, monospace'
      ctx.fillText(`SCIARK · ${project.title} · ${new Date().toLocaleDateString('zh-CN')}`, margin, canvas.height - 24)
      const blobData = canvas.toDataURL('image/png').split(',')[1] ?? ''
      const binary = atob(blobData)
      const bytes = new Uint8Array(binary.length)
      for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i)
      if ((window as unknown as { __sciarkWeb?: boolean }).__sciarkWeb) {
        downloadBytes(bytes, `${spec.title || 'figure'}.png`, 'image/png')
        toast.success('图表已导出为 PNG（2400px，300dpi）。')
        return
      }
      const result = await getAPI().app.saveAs({
        suggestedName: `${spec.title || 'figure'}.png`,
        data: bytes,
        filters: [{ name: 'PNG', extensions: ['png'] }]
      })
      if (!result.canceled) toast.success('图表已导出为 PNG。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const exportData = async (): Promise<void> => {
    if (!chartResult || !spec) return
    try {
      const bytes = new TextEncoder().encode(chartDataToCsv(chartResult.tableColumns, chartResult.tableRows))
      if ((window as unknown as { __sciarkWeb?: boolean }).__sciarkWeb) {
        downloadBytes(bytes, `${spec.title || 'chart-data'}.csv`, 'text/csv;charset=utf-8')
        toast.success('图表数据已导出。')
        return
      }
      const result = await getAPI().app.saveAs({
        suggestedName: `${spec.title || 'chart-data'}.csv`,
        data: bytes,
        filters: [{ name: 'CSV', extensions: ['csv'] }]
      })
      if (!result.canceled) toast.success('图表数据已导出。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const removeChart = async (id: string): Promise<void> => {
    if (deleteArmed !== id) {
      setDeleteArmed(id)
      return
    }
    try {
      await getAPI().charts.remove(project.id, id)
      await loadCharts()
      if (selectedChartId === id) {
        setSelectedChartId(null)
        setSpec(dataset ? defaultSpec(dataset) : null)
        setCaption('')
      }
      setDeleteArmed(null)
      toast.success('图表已删除。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  if (loading) {
    return <div className="page"><div className="data-loading"><Spinner size={20} /><span>正在准备画布…</span></div></div>
  }

  return (
    <div className="page charts-page">
      <PageHead
        index="05"
        kicker="FIGURE STUDIO · ACADEMIC PLOTS"
        title={<>图表工坊<span className="dot">.</span></>}
        lede="让数据结构决定图形。字段映射、聚合方式和图注都随项目保存，导出前先核对统计口径与样本量。"
        actions={
          <>
            {dataset ? (
              <Button variant="ghost" icon={<DownloadSimple size={15} />} onClick={() => void exportPng()}>导出 PNG · 300dpi</Button>
            ) : null}
            {dataset ? (
              <Button variant="ghost" icon={<DownloadSimple size={15} />} onClick={() => void exportSvg()}>导出 SVG</Button>
            ) : null}
            <Button
              variant="primary"
              loading={saving}
              disabled={!dataset || !spec}
              icon={<Image size={15} />}
              onClick={() => void saveChart()}
            >
              保存图表
            </Button>
          </>
        }
      />

      {!datasets.length ? (
        <div className="charts-empty">
          <EmptyState
            index="05"
            title="先有数据，才有图形。"
            description="图表工坊直接读取数据工作台中的数据集。导入一组数据后，系统会先给出一个可读的初始图形。"
            action={<Button variant="primary" onClick={() => setPage('data', { target: 'import' })}>去导入数据</Button>}
          />
        </div>
      ) : dataset && spec ? (
        <>
          {error ? <div className="inline-error"><span>{error}</span><button type="button" className="link-btn" onClick={() => setError('')}>关闭</button></div> : null}
          <div className="chart-layout">
            <aside className="chart-controls">
              <div className="chart-controls__section">
                <div className="chart-control-group">
                  <span className="eyebrow">DATA SOURCE / 数据</span>
                  <select className="select-native" value={activeDatasetId ?? ''} onChange={(e) => void chooseDataset(e.currentTarget.value)}>
                    {datasets.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}
                  </select>
                  <span className="hint">{dataset.rowCount.toLocaleString('zh-CN')} 行 · {dataset.columns.length} 列</span>
                </div>
                <div className="chart-control-group">
                  <span className="eyebrow">FIGURE TYPE / 图形</span>
                  <div className="chart-type-grid">
                    {CHART_TYPES.map((item) => (
                      <button
                        type="button"
                        key={item.type}
                        className={cx('chart-type-btn', spec.chartType === item.type && 'is-active')}
                        onClick={() => selectChartKind(item.type)}
                      >
                        {typeIcon(item.type)}
                        <span>{item.label}</span>
                      </button>
                    ))}
                  </div>
                </div>

                <div className="chart-control-group chart-skill">
                  <span className="eyebrow">SCIENTIFIC FIGURE / 出版级模板</span>
                  <div className="chart-skill__templates">
                    {FIGURE_TEMPLATES.map((template) => (
                      <button
                        key={template.id}
                        type="button"
                        className="chart-skill__template"
                        onClick={() => applyFigureTemplate(template)}
                        title={template.hint}
                      >
                        {template.label}
                      </button>
                    ))}
                  </div>
                  <div className="chart-skill__palette">
                    {FIGURE_DEFAULT_COLORS.map((color) => (
                      <span key={color} style={{ background: color }} title={color} />
                    ))}
                  </div>
                  <p className="hint">
                    白底、无上/右边框、语义配色与灰度可读；导出 SVG/PDF 或 300dpi 位图。图注需写样本量、误差线含义与检验方法。
                  </p>
                  <details className="chart-skill__rules">
                    <summary>图表规范（{FIGURE_RULES.length} 条）</summary>
                    <ul>
                      {FIGURE_RULES.map((rule) => <li key={rule}>{rule}</li>)}
                    </ul>
                  </details>
                </div>

                {!['heatmap'].includes(spec.chartType) ? (
                  <div className="chart-control-group">
                    <span className="eyebrow">MAPPING / 字段映射</span>
                    {spec.chartType !== 'histogram' ? (
                      <label className="field">
                        <span className="label">{spec.chartType === 'scatter' ? 'X 轴（连续）' : '分类 / X 轴'}</span>
                        <select className="select-native" value={spec.xField} onChange={(e) => updateSpec({ xField: e.currentTarget.value })}>
                          {dataset.columns
                            .filter((c) => spec.chartType === 'scatter' ? c.type === 'number' : true)
                            .map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}
                        </select>
                      </label>
                    ) : null}
                    <label className="field">
                      <span className="label">{spec.chartType === 'scatter' ? 'Y 轴（连续）' : spec.chartType === 'box' || spec.chartType === 'histogram' ? '数值变量' : '数值 / Y 轴'}</span>
                      <select className="select-native" value={spec.yField} onChange={(e) => updateSpec({ yField: e.currentTarget.value })}>
                        {dataset.columns.filter((c) => c.type === 'number').map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}
                      </select>
                    </label>
                    {['bar', 'line', 'scatter'].includes(spec.chartType) ? (
                      <label className="field">
                        <span className="label">分组（可选）</span>
                        <select className="select-native" value={spec.groupField ?? ''} onChange={(e) => updateSpec({ groupField: e.currentTarget.value })}>
                          <option value="">不分组</option>
                          {dataset.columns.filter((c) => c.type !== 'number' && c.unique > 1 && c.unique <= 10).map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}
                        </select>
                      </label>
                    ) : null}
                    {['bar', 'line', 'pie', 'histogram'].includes(spec.chartType) ? (
                      <div className="field-row">
                        <label className="field">
                          <span className="label">聚合</span>
                          <select className="select-native" value={spec.aggregate} onChange={(e) => updateSpec({ aggregate: e.currentTarget.value as ChartSpec['aggregate'] })}>
                            <option value="mean">均值</option>
                            <option value="median">中位数</option>
                            <option value="sum">求和</option>
                            <option value="count">计数</option>
                          </select>
                        </label>
                        <label className="field">
                          <span className="label">排序</span>
                          <select className="select-native" value={spec.sort} onChange={(e) => updateSpec({ sort: e.currentTarget.value as ChartSpec['sort'] })}>
                            <option value="none">原始顺序</option>
                            <option value="asc">数值升序</option>
                            <option value="desc">数值降序</option>
                          </select>
                        </label>
                      </div>
                    ) : null}
                    {spec.chartType === 'histogram' ? (
                      <label className="field">
                        <span className="label">组距数量</span>
                        <input className="input" type="number" min={5} max={40} value={spec.bins ?? 20} onChange={(e) => updateSpec({ bins: Math.max(5, Math.min(40, Number(e.currentTarget.value) || 20)) })} />
                      </label>
                    ) : null}
                  </div>
                ) : (
                  <div className="chart-control-group">
                    <span className="eyebrow">HEATMAP / 热图</span>
                    <p className="hint">自动读取最多 8 个数值变量，计算 Pearson 相关矩阵。相关不等于因果。</p>
                  </div>
                )}

                <div className="chart-control-group">
                  <span className="eyebrow">APPEARANCE / 外观</span>
                  <div className="palette-picker">
                    {PALETTE_OPTIONS.map((option) => (
                      <button
                        type="button"
                        key={option.value}
                        className={cx('palette-option', spec.palette === option.value && 'is-active')}
                        onClick={() => updateSpec({ palette: option.value })}
                        title={option.label}
                      >
                        {option.colors.map((color) => <span key={color} style={{ background: color }} />)}
                      </button>
                    ))}
                  </div>
                  <div className="chart-switches">
                    <label className="check"><input type="checkbox" checked={spec.showGrid} onChange={(e) => updateSpec({ showGrid: e.currentTarget.checked })} /><span>显示网格</span></label>
                    <label className="check"><input type="checkbox" checked={spec.showLegend} onChange={(e) => updateSpec({ showLegend: e.currentTarget.checked })} /><span>显示图例</span></label>
                  </div>
                </div>
              </div>

              <div className="chart-ai-actions">
                <Button
                  variant="default"
                  block
                  size="sm"
                  loading={aiBusy}
                  icon={<Sparkle size={13} />}
                  onClick={() => void recommend()}
                >
                  AI 推荐映射
                </Button>
                <Button
                  variant="ghost"
                  block
                  size="sm"
                  loading={captionBusy}
                  disabled={!hasKey}
                  onClick={() => void writeCaption()}
                >
                  生成图注草稿
                </Button>
                {!hasKey ? <button type="button" className="link-btn" onClick={() => setPage('settings')}>连接 AI 引擎以启用推荐 →</button> : null}
              </div>
            </aside>

            <section className="chart-stage">
              <div className="chart-stage__head">
                <div className="chart-title-fields">
                  <input
                    className="chart-title-input"
                    value={spec.title}
                    onChange={(e) => updateSpec({ title: e.currentTarget.value })}
                    aria-label="图标题"
                    placeholder="图标题"
                  />
                  <input
                    className="chart-subtitle-input"
                    value={spec.subtitle}
                    onChange={(e) => updateSpec({ subtitle: e.currentTarget.value })}
                    aria-label="图副标题"
                    placeholder="副标题 / 数据口径"
                  />
                </div>
                <div className="chart-stage__actions">
                  <Segmented
                    value={showData ? 'data' : 'figure'}
                    options={[
                      { value: 'figure', label: '图形' },
                      { value: 'data', label: '数据' }
                    ]}
                    onChange={(value) => setShowData(value === 'data')}
                  />
                  <Button size="sm" variant="ghost" icon={<DownloadSimple size={13} />} onClick={() => void exportData()}>数据</Button>
                </div>
              </div>
              {showData ? (
                <div className="chart-data-table">
                  <table className="data-table">
                    <thead><tr>{chartResult?.tableColumns.map((column) => <th key={column}>{column}</th>)}</tr></thead>
                    <tbody>
                      {chartResult?.tableRows.map((row, index) => (
                        <tr key={index}>{row.map((cell, i) => <td key={i} className={typeof cell === 'number' ? 'num' : undefined}>{typeof cell === 'number' ? (Number.isInteger(cell) ? cell : cell.toFixed(2)) : cell}</td>)}</tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              ) : null}
              <div className="chart-canvas-wrap" style={{ display: showData ? 'none' : 'block' }}>
                <div ref={chartEl} className="chart-canvas" />
                <div className="chart-annotation mono">FIG. {String(charts.length + 1).padStart(2, '0')} · {chartTypeLabel(spec.chartType).toUpperCase()}</div>
              </div>
              <div className="chart-stage__foot">
                <div className="chart-caption">
                  <div className="row row--between"><span className="eyebrow">CAPTION / 图注</span><span className="hint">导出时包含在图下方</span></div>
                  <textarea
                    className="textarea chart-caption-input"
                    rows={3}
                    value={caption}
                    onChange={(e) => setCaption(e.currentTarget.value)}
                    placeholder="图注应说明样本量、误差线含义、聚合方式与统计检验，例如：误差线为 ±1 SD。"
                  />
                </div>
                <div className="chart-summary">
                  <span className="eyebrow">METHOD NOTE / 图注依据</span>
                  <p>{chartResult?.summary}</p>
                  {chartResult?.warnings.map((warning) => <span key={warning} className="chart-warning">{warning}</span>)}
                  <span className="chart-summary__data">{dataset.fileName} · {dataset.rowCount} 行</span>
                </div>
              </div>
            </section>
          </div>

          <section className="saved-charts">
            <div className="saved-charts__head">
              <div className="row" style={{ gap: 8 }}><Table size={14} /><h3>已保存图表</h3><span className="mono text-xs muted">{charts.length}</span></div>
              <span className="hint">点击载入配置；保存会更新当前图表。</span>
            </div>
            {charts.length ? (
              <div className="saved-charts-grid">
                {charts.map((chart) => (
                  <div key={chart.id} className={cx('saved-chart-card', selectedChartId === chart.id && 'is-active')}>
                    <button type="button" className="saved-chart-main" onClick={() => void loadChart(chart)}>
                      <span className="saved-chart-type">{typeIcon(chart.chartType)} {chartTypeLabel(chart.chartType)}</span>
                      <b>{chart.title}</b>
                      <span>{formatDate(chart.updatedAt, true)} · {chart.caption ? '含图注' : '无图注'}</span>
                    </button>
                    <button type="button" className="saved-chart-delete" onClick={() => void removeChart(chart.id)} aria-label="删除图表" title="删除图表">
                      <Trash size={12} />
                    </button>
                    {deleteArmed === chart.id ? <span className="saved-chart-confirm">再次点击确认</span> : null}
                  </div>
                ))}
              </div>
            ) : (
              <div className="saved-charts__empty">还没有保存的图表。调整好映射后点击右上角“保存图表”。</div>
            )}
          </section>
          <div className="data-footnote"><ArrowRight size={11} /><span>图表结果依赖数据清洗与聚合口径；正式发表前请核对坐标轴范围、误差线与图注。</span></div>
        </>
      ) : (
        <div className="charts-empty"><EmptyState index="05" title="正在读取数据集…" description="请稍候。" /></div>
      )}
    </div>
  )
}

function wrapText(ctx: CanvasRenderingContext2D, text: string, x: number, y: number, maxWidth: number, lineHeight: number, maxLines: number): void {
  const paragraphs = text.split(/\n/)
  let line = 0
  for (const paragraph of paragraphs) {
    let current = ''
    for (const char of paragraph) {
      if (ctx.measureText(current + char).width > maxWidth) {
        ctx.fillText(current, x, y + line * lineHeight)
        line++
        if (line >= maxLines) return
        current = char
      } else {
        current += char
      }
    }
    if (current) {
      ctx.fillText(current, x, y + line * lineHeight)
      line++
      if (line >= maxLines) return
    }
  }
}

