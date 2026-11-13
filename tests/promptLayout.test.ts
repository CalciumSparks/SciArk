import { describe, expect, it } from 'vitest'
import { buildCachedMessages, compressEvidence, stableProjectBrief } from '../src/shared/promptLayout'
import type { Project } from '../src/shared/types'

const project = {
  id: 'p1',
  title: '钠离子电池硬碳负极',
  field: '材料科学',
  question: '不同前驱体如何影响硬碳的储钠容量？',
  researchType: 'review',
  stage: 'literature',
  skippedStages: ['design', 'data']
} as Project

describe('stableProjectBrief', () => {
  it('keeps a fixed format with the project facts', () => {
    const brief = stableProjectBrief(project)
    expect(brief).toContain('课题：钠离子电池硬碳负极')
    expect(brief).toContain('研究类型：review')
    expect(brief).toContain('跳过阶段：design, data')
    expect(brief).toContain('[Pn]')
  })

  it('is byte-identical for repeated calls', () => {
    expect(stableProjectBrief(project)).toBe(stableProjectBrief(project))
  })
})

describe('buildCachedMessages', () => {
  it('puts the stable brief in a system prefix and history before the dynamic ask', () => {
    const messages = buildCachedMessages('STABLE', '新问题', [
      { role: 'user', content: '旧问题' },
      { role: 'assistant', content: '旧回答' }
    ])
    expect(messages[0]).toEqual({ role: 'system', content: 'STABLE' })
    expect(messages[1].content).toBe('旧问题')
    expect(messages[messages.length - 1]).toEqual({ role: 'user', content: '新问题' })
  })
})

describe('compressEvidence', () => {
  it('keeps term-hit and leading sentences in original order', () => {
    const result = compressEvidence(
      [
        {
          id: 'P1',
          title: 'Hard carbon review',
          text: '硬碳储钠容量受前驱体影响。样本量较小。前驱体交联度改变闭孔体积。结论仍需验证。'
        }
      ],
      { maxChars: 600, terms: ['前驱体'], leadSentences: 1 }
    )
    expect(result.usedItems).toBe(1)
    expect(result.text).toContain('[P1] Hard carbon review')
    expect(result.text.indexOf('硬碳储钠容量')).toBeLessThan(result.text.indexOf('前驱体交联度'))
  })

  it('drops items beyond the character budget and reports truncation', () => {
    const items = Array.from({ length: 6 }, (_, index) => ({
      id: `P${index + 1}`,
      text: '这是一段用于测试长度预算的证据文本。'.repeat(12)
    }))
    const result = compressEvidence(items, { maxChars: 240, leadSentences: 1 })
    expect(result.text.length).toBeLessThanOrEqual(245)
    expect(result.droppedItems).toBeGreaterThan(0)
    expect(result.truncated).toBe(true)
  })

  it('skips empty evidence without counting it as used', () => {
    const result = compressEvidence([{ id: 'P1', text: '   ' }], { maxChars: 300 })
    expect(result.usedItems).toBe(0)
    expect(result.text).toBe('')
  })
})
