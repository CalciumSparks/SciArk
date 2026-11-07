import { describe, expect, it } from 'vitest'
import { extractJson, parseChartAI, parseExperimentAI, parseLiteratureMatrix, parseSearchStrategy } from '../src/shared/validation'

describe('AI JSON parsing', () => {
  it('extracts fenced JSON', () => {
    expect(extractJson('```json\n{"a":1}\n```')).toEqual({ a: 1 })
  })

  it('parses a search strategy fallback', () => {
    const parsed = parseSearchStrategy(JSON.stringify({
      concepts: [{ label: '睡眠限制', terms: ['sleep restriction'], mesh: ['Sleep Deprivation'] }],
      booleanQuery: '"sleep restriction" AND "inhibitory control"',
      chineseQuery: '睡眠限制 AND 抑制控制',
      inclusion: ['健康成人'],
      exclusion: [],
      sourceSuggestions: ['pubmed'],
      warnings: []
    }))
    expect(parsed?.booleanQuery).toContain('sleep restriction')
    expect(parsed?.concepts).toHaveLength(1)
  })

  it('accepts a chart plan but maps unsupported fields safely', () => {
    const parsed = parseChartAI(JSON.stringify({
      chartType: 'bar',
      title: '测试图',
      xField: '组别',
      yField: '得分',
      aggregate: 'mean',
      palette: 'field'
    }))
    expect(parsed?.chartType).toBe('bar')
    expect(parsed?.xField).toBe('组别')
    expect(parseChartAI('not json')).toBeNull()
  })

  it('parses a minimal experiment plan with defaults', () => {
    const parsed = parseExperimentAI(JSON.stringify({
      title: '测试方案',
      summary: '摘要',
      designType: 'RCT',
      hypothesis: '假设',
      variables: [],
      groups: [],
      sampleSize: { total: 40, perGroup: 20, rationale: '依据', power: 0.8, alpha: 0.05, effectSize: 'd=0.5' },
      materials: [],
      protocol: [],
      outcomes: [],
      analysisPlan: [],
      risks: [],
      checklist: [],
      sections: []
    }))
    expect(parsed?.title).toBe('测试方案')
    expect(parsed?.sampleSize.total).toBe(40)
  })

  it('parses a literature matrix', () => {
    const parsed = parseLiteratureMatrix(JSON.stringify({
      scope: '范围',
      themes: [],
      methods: [],
      qualityNotes: [],
      gaps: [],
      caveats: []
    }))
    expect(parsed?.scope).toBe('范围')
  })
})
