import { describe, expect, it } from 'vitest'
import { buildLocalSearchStrategy } from '../src/shared/searchStrategy'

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
