import { z } from 'zod'
import type { ChartSpec, ExperimentPlan } from './types'

const stringArray = z.array(z.string()).catch([])

export const SearchStrategySchema = z.object({
  concepts: z
    .array(
      z.object({
        label: z.string().catch(''),
        terms: z.array(z.string()).catch([]),
        mesh: z.array(z.string()).catch([])
      })
    )
    .catch([]),
  booleanQuery: z.string().catch(''),
  chineseQuery: z.string().catch(''),
  inclusion: stringArray,
  exclusion: stringArray,
  sourceSuggestions: z.array(z.string()).catch([]),
  warnings: stringArray
})
export type SearchStrategy = z.infer<typeof SearchStrategySchema>

export const LiteratureMatrixSchema = z.object({
  scope: z.string().catch(''),
  themes: z
    .array(
      z.object({
        title: z.string().catch(''),
        claim: z.string().catch(''),
        evidence: z
          .array(
            z.object({
              paper: z.string().catch(''),
              finding: z.string().catch('')
            })
          )
          .catch([]),
        tension: z.string().catch('')
      })
    )
    .catch([]),
  methods: z
    .array(
      z.object({
        paper: z.string().catch(''),
        design: z.string().catch(''),
        sample: z.string().catch(''),
        measures: z.string().catch(''),
        analysis: z.string().catch(''),
        limitations: z.string().catch('')
      })
    )
    .catch([]),
  qualityNotes: stringArray,
  gaps: z
    .array(
      z.object({
        gap: z.string().catch(''),
        why: z.string().catch(''),
        opportunity: z.string().catch('')
      })
    )
    .catch([]),
  caveats: stringArray
})
export type LiteratureMatrix = z.infer<typeof LiteratureMatrixSchema>

export const ExperimentAISchema = z.object({
  title: z.string().catch(''),
  summary: z.string().catch(''),
  designType: z.string().catch(''),
  hypothesis: z.string().catch(''),
  variables: z
    .array(
      z.object({
        name: z.string().catch(''),
        role: z.string().catch(''),
        levels: z.string().catch('')
      })
    )
    .catch([]),
  groups: z
    .array(
      z.object({
        name: z.string().catch(''),
        description: z.string().catch(''),
        n: z.union([z.number(), z.string(), z.null()]).catch(null)
      })
    )
    .catch([]),
  sampleSize: z
    .object({
      total: z.union([z.number(), z.string(), z.null()]).catch(null),
      perGroup: z.union([z.number(), z.string(), z.null()]).catch(null),
      rationale: z.string().catch(''),
      power: z.union([z.number(), z.string()]).catch(0.8),
      alpha: z.union([z.number(), z.string()]).catch(0.05),
      effectSize: z.string().catch('')
    })
    .catch({ total: null, perGroup: null, rationale: '', power: 0.8, alpha: 0.05, effectSize: '' }),
  materials: stringArray,
  protocol: z
    .array(
      z.object({
        step: z.union([z.number(), z.string()]).catch(0),
        title: z.string().catch(''),
        detail: z.string().catch(''),
        duration: z.string().catch('')
      })
    )
    .catch([]),
  outcomes: z
    .array(
      z.object({
        name: z.string().catch(''),
        measure: z.string().catch(''),
        timepoint: z.string().catch('')
      })
    )
    .catch([]),
  analysisPlan: stringArray,
  risks: z
    .array(
      z.object({
        risk: z.string().catch(''),
        mitigation: z.string().catch('')
      })
    )
    .catch([]),
  checklist: stringArray,
  sections: z
    .array(
      z.object({
        key: z.string().catch(''),
        title: z.string().catch(''),
        content: z.string().catch('')
      })
    )
    .catch([])
})

export const ChartAISchema = z.object({
  chartType: z.enum(['bar', 'line', 'scatter', 'box', 'histogram', 'heatmap', 'pie', 'errorbar']).catch('bar'),
  title: z.string().catch(''),
  subtitle: z.string().catch(''),
  xField: z.string().catch(''),
  yField: z.string().catch(''),
  groupField: z.string().catch(''),
  aggregate: z.enum(['none', 'mean', 'median', 'sum', 'count']).catch('mean'),
  palette: z.enum(['field', 'ink', 'signal', 'mono']).catch('field'),
  showGrid: z.boolean().catch(true),
  showLegend: z.boolean().catch(true),
  xLabel: z.string().catch(''),
  yLabel: z.string().catch(''),
  sort: z.enum(['none', 'asc', 'desc']).catch('none'),
  bins: z.number().catch(20),
  reason: z.string().catch(''),
  caption: z.string().catch(''),
  accessibility: stringArray
})

export function extractJson(raw: string): unknown | null {
  if (!raw) return null
  let text = raw.trim()
  const fenced = text.match(/```(?:json)?\s*([\s\S]*?)```/i)
  if (fenced?.[1]) text = fenced[1].trim()
  try {
    return JSON.parse(text)
  } catch {
    const start = text.indexOf('{')
    const end = text.lastIndexOf('}')
    if (start >= 0 && end > start) {
      try {
        return JSON.parse(text.slice(start, end + 1))
      } catch {
        return null
      }
    }
    return null
  }
}

export function parseSearchStrategy(raw: string): SearchStrategy | null {
  const json = extractJson(raw)
  const result = SearchStrategySchema.safeParse(json)
  return result.success ? result.data : null
}

export const StatsAdviceSchema = z.object({
  summary: z.string().catch(''),
  testKind: z
    .enum(['descriptive', 'group-compare', 'correlation', 'regression', 'outliers'])
    .catch('group-compare'),
  recommendedTest: z.string().catch(''),
  reason: z.string().catch(''),
  assumptions: z
    .array(
      z.object({
        name: z.string().catch(''),
        status: z.enum(['met', 'violated', 'unknown']).catch('unknown'),
        evidence: z.string().catch('')
      })
    )
    .catch([]),
  fallback: z.string().catch(''),
  reporting: z.string().catch(''),
  warnings: stringArray
})
export type StatsAdviceResult = z.infer<typeof StatsAdviceSchema>

export function parseStatsAdvice(raw: string): StatsAdviceResult | null {
  const parsed = StatsAdviceSchema.safeParse(extractJson(raw))
  return parsed.success ? parsed.data : null
}

export function parseLiteratureMatrix(raw: string): LiteratureMatrix | null {
  const json = extractJson(raw)
  const result = LiteratureMatrixSchema.safeParse(json)
  return result.success ? result.data : null
}

export function parseExperimentAI(raw: string): typeof ExperimentAISchema._output | null {
  const json = extractJson(raw)
  const result = ExperimentAISchema.safeParse(json)
  return result.success ? result.data : null
}

export function parseChartAI(raw: string): typeof ChartAISchema._output | null {
  const json = extractJson(raw)
  const result = ChartAISchema.safeParse(json)
  return result.success ? result.data : null
}

function asNumber(value: number | string | null, fallback: number | null): number | null {
  if (typeof value === 'number' && Number.isFinite(value)) return value
  if (typeof value === 'string') {
    const parsed = Number(value.replace(/[^\d.]/g, ''))
    if (Number.isFinite(parsed)) return parsed
  }
  return fallback
}

export function aiPlanToExperimentPlan(
  ai: NonNullable<ReturnType<typeof parseExperimentAI>>,
  projectId: string,
  id: string,
  titleFallback: string
): ExperimentPlan {
  const now = new Date().toISOString()
  return {
    id,
    projectId,
    title: ai.title || titleFallback,
    status: 'draft',
    summary: ai.summary,
    designType: ai.designType,
    hypothesis: ai.hypothesis,
    variables: ai.variables,
    groups: ai.groups.map((g) => ({ ...g, n: asNumber(g.n, null) })),
    sampleSize: {
      total: asNumber(ai.sampleSize.total, null),
      perGroup: asNumber(ai.sampleSize.perGroup, null),
      rationale: ai.sampleSize.rationale,
      power: asNumber(ai.sampleSize.power, 0.8) ?? 0.8,
      alpha: asNumber(ai.sampleSize.alpha, 0.05) ?? 0.05,
      effectSize: ai.sampleSize.effectSize
    },
    materials: ai.materials,
    protocol: ai.protocol.map((s, i) => ({
      step: asNumber(s.step, i + 1) ?? i + 1,
      title: s.title,
      detail: s.detail,
      duration: s.duration
    })),
    outcomes: ai.outcomes,
    analysisPlan: ai.analysisPlan,
    risks: ai.risks,
    checklist: ai.checklist,
    sections: ai.sections,
    createdAt: now,
    updatedAt: now
  }
}

export function chartSpecFromAI(
  ai: NonNullable<ReturnType<typeof parseChartAI>>,
  fallback: ChartSpec
): ChartSpec {
  return {
    chartType: ai.chartType,
    title: ai.title || fallback.title,
    subtitle: ai.subtitle,
    xField: ai.xField || fallback.xField,
    yField: ai.yField || fallback.yField,
    groupField: ai.groupField || '',
    aggregate: ai.aggregate,
    palette: ai.palette,
    showGrid: ai.showGrid,
    showLegend: ai.showLegend,
    xLabel: ai.xLabel || ai.xField,
    yLabel: ai.yLabel || ai.yField,
    sort: ai.sort,
    bins: ai.bins || 20
  }
}
