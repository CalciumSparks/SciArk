import { describe, expect, it } from 'vitest'
import { buildPolishMessages, paperMethodDigest } from '../src/shared/prompts'

function contentOf(messages: ReturnType<typeof buildPolishMessages>): string {
  return messages.map((message) => message.content).join('\n')
}

describe('buildPolishMessages', () => {
  it('includes the custom instruction and source text', () => {
    const text = contentOf(
      buildPolishMessages({ text: '原始段落', mode: 'custom', instruction: '先给结论，再解释机制' })
    )
    expect(text).toContain('先给结论，再解释机制')
    expect(text).toContain('原始段落')
  })

  it('omits the variation hint on the first attempt', () => {
    const text = contentOf(buildPolishMessages({ text: 'a', mode: 'custom', variation: 1 }))
    expect(text).not.toContain('第 1 次改写')
  })

  it('passes project evidence and allows placeholder filling', () => {
    const text = contentOf(
      buildPolishMessages({
        text: '纳入标准【待补充：检索范围】',
        mode: 'custom',
        evidence: {
          review: '证据矩阵包含纳入排除标准',
          notes: '研究笔记',
          papers: [
            {
              id: 'p1',
              projectId: 'x',
              title: '示例文献',
              authors: [],
              year: 2024,
              venue: '',
              doi: null,
              abstract: '该研究采用随机对照设计，样本 120 人。',
              url: null,
              pdfUrl: null,
              source: 'manual',
              citationCount: null,
              openAccess: false,
              tags: [],
              notes: '',
              readingStatus: 'unread',
              starred: false,
              metadata: {},
              fullText: '',
              addedAt: '',
              updatedAt: ''
            }
          ]
        },
        allowPlaceholderFill: true
      })
    )
    expect(text).toContain('可用于补全的项目证据')
    expect(text).toContain('证据矩阵包含纳入排除标准')
    expect(text).toContain('示例文献')
    expect(text).toContain('【建议：…】')
    expect(text).toContain('不要保留【待补充】')
    expect(text).toContain('摘要：该研究采用随机对照设计')
    expect(text).toContain('文献摘要（研究这些文献实际怎么做）')
  })

  it('builds a method digest with abstracts', () => {
    const paper = {
      id: 'p1', projectId: 'x', title: '示例研究', authors: [], year: 2024, venue: '试验期刊',
      doi: null, abstract: '该研究采用随机对照设计，样本 120 人。', url: null, pdfUrl: null,
      source: 'manual', citationCount: null, openAccess: false, tags: [], notes: '',
      readingStatus: 'unread', starred: false, metadata: {}, fullText: '', addedAt: '', updatedAt: ''
    } as const
    const digest = paperMethodDigest([paper as never])
    expect(digest).toContain('[P1] 示例研究')
    expect(digest).toContain('该研究采用随机对照设计')
  })

  it('adds an explicit variation instruction on retries', () => {
    const text = contentOf(buildPolishMessages({ text: 'a', mode: 'custom', variation: 3 }))
    expect(text).toContain('第 3 次改写')
    expect(text).toContain('与上一版不同')
    expect(text).toContain('不得改变事实、数字、引文与结论强度')
  })
})
