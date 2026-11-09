import { describe, expect, it } from 'vitest'
import type { SearchResponse, SearchResultPaper } from '../src/shared/types'
import { combineSearchResponses } from '../src/shared/searchMerge'

function paper(partial: Partial<SearchResultPaper>): SearchResultPaper {
  return {
    title: 'Untitled',
    authors: [],
    year: 2024,
    venue: '',
    doi: null,
    abstract: '',
    url: null,
    pdfUrl: null,
    source: 'crossref',
    type: null,
    citationCount: null,
    openAccess: false,
    ...partial
  } as SearchResultPaper
}

function response(overrides: Partial<SearchResponse>): SearchResponse {
  return {
    results: [],
    reports: [],
    query: 'q',
    tookMs: 100,
    totalBeforeDedupe: 0,
    duplicatesRemoved: 0,
    ...overrides
  }
}

describe('combineSearchResponses', () => {
  it('returns a single response untouched', () => {
    const only = response({ results: [paper({ title: 'A' })] })
    expect(combineSearchResponses([only], ['q'])).toBe(only)
  })

  it('dedupes by DOI across the Chinese and English sweeps', () => {
    const zh = response({
      results: [paper({ title: '中文题目', doi: '10.1/X' })],
      totalBeforeDedupe: 1
    })
    const en = response({
      results: [
        paper({ title: 'English title', doi: '10.1/x' }),
        paper({ title: 'Another', doi: '10.1/y' })
      ],
      totalBeforeDedupe: 2
    })
    const merged = combineSearchResponses([zh, en], ['中文', 'english'])
    expect(merged.results).toHaveLength(2)
    expect(merged.totalBeforeDedupe).toBe(3)
    expect(merged.duplicatesRemoved).toBe(1)
    expect(merged.query).toContain('中文')
    expect(merged.query).toContain('english')
  })

  it('falls back to normalised title + year when DOI is missing', () => {
    const a = response({ results: [paper({ title: 'Same Title!', year: 2023, doi: null })] })
    const b = response({ results: [paper({ title: 'same title', year: 2023, doi: null })] })
    expect(combineSearchResponses([a, b], ['a', 'b']).results).toHaveLength(1)
  })

  it('merges per-source reports and keeps the slowest time', () => {
    const a = response({
      reports: [{ source: 'crossref', status: 'ok', count: 5, ms: 120 } as never],
      tookMs: 200
    })
    const b = response({
      reports: [{ source: 'crossref', status: 'ok', count: 3, ms: 80 } as never],
      tookMs: 150
    })
    const merged = combineSearchResponses([a, b], ['a', 'b'])
    expect(merged.tookMs).toBe(200)
    expect(merged.reports[0].count).toBe(8)
    expect(merged.reports[0].ms).toBe(120)
  })
})
