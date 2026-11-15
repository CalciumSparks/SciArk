import { describe, expect, it } from 'vitest'
import {
  CAMPUS_DATABASES,
  CAMPUS_LITERATURE_SOURCES,
  LITERATURE_SOURCES,
  SOURCE_BY_ID,
  campusDatabaseSourceId
} from '../src/shared/sources'
import { CAMPUS_SEARCH_LABELS, buildCampusSearchUrl, campusSearchLabel } from '../src/shared/campusSearch'

describe('campus literature sources', () => {
  it('creates one selectable source for each school database', () => {
    expect(CAMPUS_LITERATURE_SOURCES).toHaveLength(CAMPUS_DATABASES.length)
    expect(CAMPUS_DATABASES.length).toBeGreaterThanOrEqual(30)
    for (const [index, source] of CAMPUS_LITERATURE_SOURCES.entries()) {
      expect(source.id).toBe(campusDatabaseSourceId(index))
      expect(source.campus).toBe(true)
      expect(source.defaultEnabled).toBe(false)
      expect(SOURCE_BY_ID[source.id]).toBeTruthy()
    }
  })

  it('includes Google Scholar/Research and the 30 campus sources in the catalog', () => {
    const ids = new Set(LITERATURE_SOURCES.map((source) => source.id))
    expect(ids.has('google-scholar')).toBe(true)
    expect(ids.has('google-research')).toBe(true)
    for (const source of CAMPUS_LITERATURE_SOURCES) expect(ids.has(source.id)).toBe(true)
  })

  it('labels generic campus sources for warnings and UI', () => {
    for (const source of CAMPUS_LITERATURE_SOURCES) {
      expect(campusSearchLabel(source.id)).toBe(CAMPUS_SEARCH_LABELS[source.id])
      expect(campusSearchLabel(source.id).length).toBeGreaterThan(1)
    }
  })

  it('treats all 30 subscriptions and the three campus channels as peers', () => {
    const campus = LITERATURE_SOURCES.filter((source) => source.campus)
    expect(campus).toHaveLength(33)
    expect(new Set(LITERATURE_SOURCES.map((source) => source.id)).size).toBe(LITERATURE_SOURCES.length)
    for (const source of campus) expect(SOURCE_BY_ID[source.id]).toBe(source)
  })

  it('routes known subscription libraries through their public search URL', () => {
    expect(buildCampusSearchUrl('campus-db-2', 'hard carbon anode')).toBe(
      'https://www.sciencedirect.com/search?qs=hard%20carbon%20anode'
    )
    expect(buildCampusSearchUrl('campus-db-13', '硬碳')).toContain('kns.cnki.net')
    expect(buildCampusSearchUrl('campus-db-18', '钠离子')).toContain('wanfangdata.com.cn')
    expect(buildCampusSearchUrl('campus-db-1', 'anything')).toBe('')
  })
})
