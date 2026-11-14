import { describe, expect, it } from 'vitest'

import { afterSegments, beforeSegments, countChangedWords, diffWords } from '@shared/textDiff'

describe('textDiff', () => {
  it('returns a single same segment for identical text', () => {
    expect(diffWords('生成式人工智能', '生成式人工智能')).toEqual([{ text: '生成式人工智能', kind: 'same' }])
  })

  it('marks inserted and removed tokens', () => {
    const segments = diffWords('本文研究效率外挂。', '本文研究效率外挂与认知卸载。')
    expect(segments.some((segment) => segment.kind === 'removed')).toBe(false)
    expect(segments.some((segment) => segment.kind === 'added')).toBe(true)
    expect(afterSegments('本文研究效率外挂。', '本文研究效率外挂与认知卸载。').map((segment) => segment.text).join(''))
      .toBe('本文研究效率外挂与认知卸载。')
  })

  it('reconstructs before and after views', () => {
    const before = '样本量为 120 人'
    const after = '样本量为 96 人'
    expect(beforeSegments(before, after).map((segment) => segment.text).join('')).toBe(before)
    expect(afterSegments(before, after).map((segment) => segment.text).join('')).toBe(after)
  })

  it('counts changed runs rather than unchanged text', () => {
    expect(countChangedWords('甲乙丙', '甲乙丙')).toBe(0)
    expect(countChangedWords('甲乙丙', '甲乙丁')).toBeGreaterThan(0)
  })

  it('handles empty inputs', () => {
    expect(diffWords('', '新增')).toEqual([{ text: '新增', kind: 'added' }])
    expect(diffWords('删除', '')).toEqual([{ text: '删除', kind: 'removed' }])
    expect(diffWords('', '')).toEqual([])
  })
})
