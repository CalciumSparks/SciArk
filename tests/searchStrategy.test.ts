import { describe, expect, it } from 'vitest'
import {
  buildLocalSearchStrategy,
  buildThesaurusQuery,
  collectThesaurusTerms
} from '../src/shared/searchStrategy'
import type { SearchStrategy } from '../src/shared/validation'

describe('local search strategy fallback', () => {
  it('extracts Chinese and English keywords from a mixed question', () => {
    const strategy = buildLocalSearchStrategy('现代人工智能是“效率外挂”还是“思维代偿”？AI and cognitive offloading')
    expect(strategy).not.toBeNull()
    expect(strategy?.concepts.length).toBeGreaterThan(0)
    expect(strategy?.booleanQuery).toContain('ai')
    expect(strategy?.chineseQuery).toContain('人工智能')
    expect(strategy?.warnings[0]).toContain('本地规则')
  })

  it('drops empty queries instead of inventing terms', () => {
    expect(buildLocalSearchStrategy('   ')).toBeNull()
    expect(buildLocalSearchStrategy('的 还是 和')).toBeNull()
  })

  it('quotes English terms with AND semantics', () => {
    const strategy = buildLocalSearchStrategy('sleep restriction inhibitory control')
    expect(strategy?.booleanQuery).toBe('"sleep" AND "restriction" AND "inhibitory" AND "control"')
  })
})

describe('controlled vocabulary pass', () => {
  const strategy: SearchStrategy = {
    concepts: [
      {
        label: '睡眠限制',
        terms: ['sleep restriction'],
        mesh: ['Sleep Deprivation'],
        lcsh: ['Sleep deprivation'],
        fast: ['Sleep deprivation']
      }
    ],
    booleanQuery: '"sleep restriction"',
    chineseQuery: '睡眠限制',
    inclusion: [],
    exclusion: [],
    sourceSuggestions: [],
    warnings: []
  }

  it('collects MeSH, LCSH and FAST terms in order and deduplicates by scheme', () => {
    expect(collectThesaurusTerms(strategy)).toEqual([
      { scheme: 'MeSH', term: 'Sleep Deprivation' },
      { scheme: 'LCSH', term: 'Sleep deprivation' },
      { scheme: 'FAST', term: 'Sleep deprivation' }
    ])
    expect(collectThesaurusTerms(null)).toEqual([])
  })

  it('builds a MeSH-qualified thesaurus query that keeps the base query', () => {
    const query = buildThesaurusQuery(strategy, '"sleep restriction"')
    expect(query).toContain('"sleep restriction"')
    expect(query).toContain('"Sleep Deprivation"[MeSH Terms]')
    expect(query).toContain('"Sleep deprivation"')
    expect(query?.startsWith('("sleep restriction") AND (')).toBe(true)
  })

  it('returns null without terms or base query', () => {
    expect(buildThesaurusQuery(null, 'sleep')).toBeNull()
    expect(buildThesaurusQuery(strategy, '   ')).toBeNull()
    expect(buildThesaurusQuery({ ...strategy, concepts: [] }, 'sleep')).toBeNull()
  })
})
