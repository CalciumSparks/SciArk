import { z } from 'zod'
import type { ChartSpec, ExperimentPlan } from './types'

const stringArray = z.array(z.string()).catch([])

export const SearchStrategySchema = z.object({
  concepts: z
    .array(
      z.object({
        label: z.string().catch(''),
        terms: z.array(z.string()).catch([]),
        mesh: z.array(z.string()).catch([]),
        lcsh: z.array(z.string()).catch([]),
        fast: z.array(z.string()).catch([])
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

function stripInvisible(text: string): string {
  return text.replace(/^\uFEFF/, '').replace(/[\u200B-\u200D\u2060\uFEFF]/g, '')
}

/** Index just past the balanced object/array starting at `start`, ignoring braces inside strings. */
function balancedEnd(text: string, start: number): number {
  const first = text[start]
  if (first !== '{' && first !== '[') return -1
  const stack: string[] = []
  let inString = false
  let escaped = false
  for (let i = start; i < text.length; i++) {
    const ch = text[i]
    if (inString) {
      if (escaped) escaped = false
      else if (ch === '\\') escaped = true
      else if (ch === '"') inString = false
      continue
    }
    if (ch === '"') {
      inString = true
      continue
    }
    if (ch === '{' || ch === '[') stack.push(ch)
    else if (ch === '}' || ch === ']') {
      const expected = ch === '}' ? '{' : '['
      if (stack[stack.length - 1] !== expected) return -1
      stack.pop()
      if (stack.length === 0) return i + 1
    }
  }
  return -1
}

/** Close strings/brackets left open by a truncated model response. */
function closeTruncatedJson(text: string): string | null {
  const stack: string[] = []
  let inString = false
  let escaped = false
  for (let i = 0; i < text.length; i++) {
    const ch = text[i]
    if (inString) {
      if (escaped) escaped = false
      else if (ch === '\\') escaped = true
      else if (ch === '"') inString = false
      continue
    }
    if (ch === '"') inString = true
    else if (ch === '{' || ch === '[') stack.push(ch)
    else if (ch === '}' || ch === ']') {
      const expected = ch === '}' ? '{' : '['
      if (stack[stack.length - 1] !== expected) return null
      stack.pop()
    }
  }
  if (stack.length === 0 && !inString) return null
  let repaired = text
  if (inString) repaired += '"'
  repaired = repaired.replace(/,\s*$/, '')
  for (let i = stack.length - 1; i >= 0; i--) repaired += stack[i] === '{' ? '}' : ']'
  return repaired
}

/** Escape raw newlines/tabs that models sometimes emit inside JSON strings. */
function escapeControlCharsInStrings(text: string): string {
  let out = ''
  let inString = false
  let escaped = false
  for (const ch of text) {
    if (inString) {
      if (escaped) {
        out += ch
        escaped = false
      } else if (ch === '\\') {
        out += ch
        escaped = true
      } else if (ch === '"') {
        out += ch
        inString = false
      } else if (ch === '\n') {
        out += '\\n'
      } else if (ch === '\r') {
        // drop CR inside strings
      } else if (ch === '\t') {
        out += '\\t'
      } else {
        out += ch
      }
      continue
    }
    out += ch
    if (ch === '"') inString = true
  }
  return out
}

function tryParse(text: string): unknown | null {
  const candidates = [
    text,
    text.replace(/,\s*([}\]])/g, '$1'),
    escapeControlCharsInStrings(text),
    escapeControlCharsInStrings(text).replace(/,\s*([}\]])/g, '$1'),
    closeTruncatedJson(text)
  ].filter((value): value is string => Boolean(value))
  for (const candidate of candidates) {
    try {
      return JSON.parse(candidate)
    } catch {
      // try the next repair
    }
  }
  return null
}

export function extractJson(raw: string): unknown | null {
  if (!raw) return null
  let text = stripInvisible(String(raw)).trim()
  const fenced = text.match(/```(?:json|jsonc)?\s*([\s\S]*?)```/i)
  if (fenced?.[1]) text = fenced[1].trim()

  const whole = tryParse(text)
  if (whole !== null) return whole

  // Scan every `{`/`[` start and take the first balanced structure that parses.
  for (let i = 0; i < text.length; i++) {
    const ch = text[i]
    if (ch !== '{' && ch !== '[') continue
    const end = balancedEnd(text, i)
    const slice = end > 0 ? text.slice(i, end) : text.slice(i)
    const parsed = tryParse(slice)
    if (parsed !== null) return parsed
  }
  return null
}

function decodeJsonString(value: string): string {
  try {
    return JSON.parse(`"${value}"`) as string
  } catch {
    return value.replace(/\\(["\\/bfnrt])/g, '$1')
  }
}

function pickStringField(raw: string, key: string): string {
  const match = raw.match(new RegExp(`"${key}"\\s*:\\s*"((?:\\\\.|[^"\\\\])*)"`))
  return match?.[1] ? decodeJsonString(match[1]).trim() : ''
}

function pickArrayField(raw: string, key: string): string[] {
  const match = raw.match(new RegExp(`"${key}"\\s*:\\s*\\[([\\s\\S]*?)\\]`))
  if (!match?.[1]) return []
  const items = match[1].match(/"(?:\\.|[^"\\])*"/g) ?? []
  return items.map((item) => decodeJsonString(item.slice(1, -1)).trim()).filter(Boolean)
}

function salvageConcepts(raw: string): SearchStrategy['concepts'] {
  const concepts: SearchStrategy['concepts'] = []
  const pattern = /"label"\s*:\s*"((?:\\.|[^"\\])*)"[\s\S]{0,600}?"terms"\s*:\s*\[([\s\S]*?)\]/g
  let match: RegExpExecArray | null
  while ((match = pattern.exec(raw)) !== null && concepts.length < 8) {
    const terms = (match[2].match(/"(?:\\.|[^"\\])*"/g) ?? [])
      .map((item) => decodeJsonString(item.slice(1, -1)).trim())
      .filter(Boolean)
    if (!terms.length) continue
    concepts.push({ label: decodeJsonString(match[1]).trim(), terms, mesh: [], lcsh: [], fast: [] })
  }
  return concepts
}

/**
 * Last-resort recovery when the model returns prose, a fragment or a truncated
 * object. Keeps the UI usable instead of dead-ending on "cannot parse".
 */
export function salvageSearchStrategy(raw: string): SearchStrategy | null {
  if (!raw) return null
  const booleanQuery = pickStringField(raw, 'booleanQuery')
  const chineseQuery = pickStringField(raw, 'chineseQuery')
  const concepts = salvageConcepts(raw)
  if (!booleanQuery && !chineseQuery && concepts.length === 0) return null
  return {
    concepts,
    booleanQuery,
    chineseQuery,
    inclusion: pickArrayField(raw, 'inclusion'),
    exclusion: pickArrayField(raw, 'exclusion'),
    sourceSuggestions: pickArrayField(raw, 'sourceSuggestions'),
    warnings: [
      '模型输出不是严格 JSON，已从原始文本恢复检索式与概念；请人工核对后再使用。'
    ]
  }
}

export function parseSearchStrategy(raw: string): SearchStrategy | null {
  const json = extractJson(raw)
  let candidate: unknown = json
  if (Array.isArray(json) && json.every((item) => item && typeof item === 'object' && 'terms' in item)) {
    candidate = { concepts: json }
  }
  if (candidate && typeof candidate === 'object') {
    const result = SearchStrategySchema.safeParse(candidate)
    if (result.success) {
      const strategy = result.data
      if (strategy.concepts.length || strategy.booleanQuery.trim() || strategy.chineseQuery.trim()) {
        return strategy
      }
    }
  }
  return salvageSearchStrategy(raw)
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
