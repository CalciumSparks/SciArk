import { describe, expect, it } from 'vitest'
import { CAMPUS_LITERATURE_SOURCES, LITERATURE_SOURCES, SOURCE_BY_ID } from '../src/shared/sources'

describe('literature source catalogue', () => {
  it('contains 9 free sources and 33 campus sources', () => {
    expect(LITERATURE_SOURCES).toHaveLength(42)
    expect(CAMPUS_LITERATURE_SOURCES).toHaveLength(30)
    expect(LITERATURE_SOURCES.filter((source) => source.campus)).toHaveLength(33)
    expect(LITERATURE_SOURCES.filter((source) => !source.campus)).toHaveLength(9)
  })

  it('has unique ids, labels and resolvable metadata for every source', () => {
    expect(new Set(LITERATURE_SOURCES.map((source) => source.id)).size).toBe(LITERATURE_SOURCES.length)
    for (const source of LITERATURE_SOURCES) {
      expect(source.id, source.name).toMatch(/^[a-z0-9-]+$/)
      expect(source.name.length, source.id).toBeGreaterThan(1)
      expect(source.shortName.length, source.id).toBeGreaterThan(1)
      expect(SOURCE_BY_ID[source.id], source.id).toBe(source)
    }
  })

  it('keeps the free-source ids used by the coverage walkthrough', () => {
    for (const id of [
      'crossref',
      'europepmc',
      'arxiv',
      'pubmed',
      'openalex',
      'doaj',
      'google-research',
      'semanticscholar',
      'google-scholar'
    ]) {
      expect(SOURCE_BY_ID[id], id).toBeTruthy()
    }
  })
})
