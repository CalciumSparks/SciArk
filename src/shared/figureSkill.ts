import type { ChartType } from './types'

/**
 * Distilled conventions from the bundled scientific-figure-making skill.
 * The full SKILL.md and references live in resources/skills/scientific-figure-making.
 */
export const FIGURE_PALETTE = {
  blueMain: '#0F4D92',
  blueSecondary: '#3775BA',
  green1: '#DDF3DE',
  green2: '#AADCA9',
  green3: '#8BCF8B',
  red1: '#F6CFCB',
  red2: '#E9A6A1',
  redStrong: '#B64342',
  neutral: '#CFCECE',
  highlight: '#FFD700',
  teal: '#42949E',
  violet: '#9A4D8E'
} as const

export const FIGURE_DEFAULT_COLORS = [
  FIGURE_PALETTE.blueMain,
  FIGURE_PALETTE.green3,
  FIGURE_PALETTE.redStrong,
  FIGURE_PALETTE.teal,
  FIGURE_PALETTE.violet,
  FIGURE_PALETTE.neutral
]

export const FIGURE_STYLE = {
  fontFamily: ['Helvetica', 'Arial', 'DejaVu Sans', 'sans-serif'],
  fontSize: 16,
  axisLinewidth: 2.5,
  exportDpi: 300,
  formats: ['pdf', 'svg', 'png'] as const,
  background: '#FFFFFF'
}

export interface FigureTemplate {
  id: string
  label: string
  hint: string
  chartType: ChartType
  showLegend: boolean
  showGrid: boolean
}

export const FIGURE_TEMPLATES: FigureTemplate[] = [
  {
    id: 'grouped-bar',
    label: '分组柱 · 方法对比',
    hint: '蓝=提出的方法，绿=改进，红=基线；柱缘加黑边，灰度打印仍可分辨。',
    chartType: 'bar',
    showLegend: true,
    showGrid: false
  },
  {
    id: 'trend',
    label: '趋势 · 多条件',
    hint: '左细右粗、实线+标记点；图例置于图内上方，避免遮挡数据。',
    chartType: 'line',
    showLegend: true,
    showGrid: false
  },
  {
    id: 'heatmap',
    label: '热图 · 相关矩阵',
    hint: '色阶从低到高、保留色标与单位；单元格数值保留两位小数，图注说明样本量。',
    chartType: 'heatmap',
    showLegend: false,
    showGrid: false
  },
  {
    id: 'scatter',
    label: '散点 · 连续关系',
    hint: '点透明度 0.7、统一点大小；如有多组，用形状+颜色双重编码。',
    chartType: 'scatter',
    showLegend: true,
    showGrid: false
  },
  {
    id: 'box',
    label: '箱线 · 分布对比',
    hint: '箱线图显示中位数与四分位；须在图注中说明须线与离群点规则。',
    chartType: 'box',
    showLegend: true,
    showGrid: false
  }
]

export const FIGURE_RULES = [
  '图表遵循 scientific-figure-making：白底、无上/右边框、无图表垃圾；字体不小于 11px，轴标题与单位齐全。',
  '语义配色固定：蓝色=提出方法/关键结果，绿色=改进，红色=基线/对照，灰色=参考；不要用彩虹色表达连续变量。',
  '对比图必须考虑灰度打印：柱形加黑色边缘，必要时用斜线/点状纹理区分组别；不要只靠填充色。',
  '导出优先 PDF/SVG 矢量，位图至少 300 dpi；图注写清样本量、误差线含义、检验方法与显著性标记。',
  '多面板图用 A/B/C 标签、统一字号与坐标范围；图例独立成栏，避免覆盖数据。'
]

export const FIGURE_GUIDE_PATH = 'resources/skills/scientific-figure-making/SKILL.md'

export function figureSkillGuide(): string {
  return [
    '# scientific-figure-making（内置）',
    '',
    `完整说明：${FIGURE_GUIDE_PATH}`,
    '',
    '## 调色板',
    ...Object.entries(FIGURE_PALETTE).map(([name, color]) => `- ${name}: ${color}`),
    '',
    '## 版式',
    `- 字体：${FIGURE_STYLE.fontFamily.join(', ')}；基准字号 ${FIGURE_STYLE.fontSize}px；轴线 ${FIGURE_STYLE.axisLinewidth}px。`,
    `- 导出：${FIGURE_STYLE.formats.join(' / ')}，位图 ${FIGURE_STYLE.exportDpi} dpi。`,
    '',
    '## 规则',
    ...FIGURE_RULES.map((rule) => `- ${rule}`),
    '',
    '## 模板',
    ...FIGURE_TEMPLATES.map((item) => `- ${item.label}：${item.hint}`)
  ].join('\n')
}

export function figureTemplateFor(chartType: ChartType): FigureTemplate {
  return FIGURE_TEMPLATES.find((item) => item.chartType === chartType) ?? FIGURE_TEMPLATES[0]
}
