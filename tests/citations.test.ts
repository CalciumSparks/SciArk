import { describe, expect, it } from 'vitest'
import { citationOrder, citationsToReferenceNumbers, danglingCitations, normalizeSectionCitations, stripAbstractCitations } from '../src/shared/citations'

describe('section citation normalization', () => {
  it('maps numeric citations to the project evidence namespace', () => {
    const text = '硬碳的孔结构决定倍率性能 [1][5]，而掺杂改变界面 [12]。'
    expect(normalizeSectionCitations(text, 25)).toBe('硬碳的孔结构决定倍率性能 [P1][P5]，而掺杂改变界面 [P12]。')
  })

  it('leaves out-of-range numbers and existing P citations alone', () => {
    const text = '见 [99] 与 [P3] 以及 [p7]。'
    expect(normalizeSectionCitations(text, 25)).toBe('见 [99] 与 [P3] 以及 [P7]。')
  })

  it('strips a trailing per-section reference list', () => {
    const text = `正文段落 [2]。

[2] 张三. 硬碳负极研究. 2025.
[3] 李四. 钠离子电池综述. 2024.`
    const normalized = normalizeSectionCitations(text, 20)
    expect(normalized).toBe('正文段落 [P2]。')
  })

  it('keeps a single bracketed sentence that is not a reference list', () => {
    const text = '正文 [1]。\n\n[1] 这一行看起来像题录但没有第二条，不应整块删除。'
    expect(normalizeSectionCitations(text, 10)).toContain('这一行看起来像题录')
  })

  it('drops a references heading and its body', () => {
    const text = '正文 [4]。\n\n## 参考文献\n[4] 某文献. 2026.'
    expect(normalizeSectionCitations(text, 10)).toBe('正文 [P4]。')
  })

  it('reports citation order and dangling ids', () => {
    const text = '先用 [P2]，再用 [P7]，重复 [P2]，越界 [P31]。'
    expect(citationOrder(text)).toEqual(['P2', 'P7', 'P31'])
    expect(danglingCitations(text, 25)).toEqual(['P31'])
  })

  it('strips evidence ids and the space before punctuation in abstracts', () => {
    const text = '硬碳仍是最有前景的候选 [P16][P20]，但循环性能存在短板 [P4]；成本数据不足。'
    expect(stripAbstractCitations(text)).toBe('硬碳仍是最有前景的候选，但循环性能存在短板；成本数据不足。')
  })

  it('translates internal evidence ids to reference numbers for export', () => {
    expect(citationsToReferenceNumbers('硬碳 [P16][P20] 与硬碳 [P1]。')).toBe('硬碳 [16][20] 与硬碳 [1]。')
  })

  it('leaves citations outside the current library visible during export', () => {
    expect(citationsToReferenceNumbers('有效 [P2]，越界 [P9]。', 5)).toBe('有效 [2]，越界 [P9]。')
  })
})
