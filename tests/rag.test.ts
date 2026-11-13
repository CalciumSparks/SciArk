import { describe, expect, it } from 'vitest'
import type { Paper } from '../src/shared/types'
import {
  buildRagContext,
  buildRagIndex,
  buildRagMessages,
  ragStats,
  searchRag,
  toRagCitations
} from '../src/shared/rag'

/** 构造测试用文献，未指定的字段给一份稳定的默认值。 */
function makePaper(partial: Partial<Paper> = {}): Paper {
  return {
    id: 'paper-1',
    projectId: 'proj-1',
    title: 'Untitled paper',
    authors: [],
    year: 2024,
    venue: '',
    doi: null,
    abstract: '',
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
    addedAt: '2026-01-01T00:00:00.000Z',
    updatedAt: '2026-01-02T00:00:00.000Z',
    ...partial
  }
}

describe('buildRagIndex / searchRag', () => {
  it('retrieves Chinese literature through CJK 2–4 grams', () => {
    const abstract = '钠离子电池的硬碳负极通过孔结构调控倍率性能，表面包覆可以改善界面稳定性。'
    const index = buildRagIndex([makePaper({ id: 'zh-1', title: '硬碳负极研究', abstract })])

    const hits = searchRag(index, '硬碳负极')
    expect(hits.length).toBeGreaterThan(0)
    expect(hits[0].paperId).toBe('zh-1')
    expect(hits[0].section).toBe('abstract')
    expect(hits[0].matchedTerms.length).toBeGreaterThan(0)
    expect(hits[0].excerpt).toContain('硬碳')
    expect(hits[0].score).toBeGreaterThan(0)
  })

  it('retrieves English literature by latin words', () => {
    const abstract =
      'Graphene oxide membranes show high water permeability and stable salt rejection over long operation.'
    const index = buildRagIndex([makePaper({ id: 'en-1', title: 'Membrane review', abstract })])

    const hits = searchRag(index, 'graphene oxide')
    expect(hits).toHaveLength(1)
    expect(hits[0].paperId).toBe('en-1')
    expect(hits[0].excerpt).toContain('Graphene oxide')
    expect(hits[0].matchedTerms).toEqual(expect.arrayContaining(['graphene']))
  })

  it('weights title terms three times when ranking passages', () => {
    const body = 'The graphene coating improves electrode stability over one thousand charge cycles.'
    const titleHit = makePaper({ id: 'title-hit', title: 'Graphene coating for electrodes', abstract: body })
    const bodyOnly = makePaper({ id: 'body-only', title: 'A generic review article', abstract: body })

    const hints = searchRag(buildRagIndex([titleHit, bodyOnly]), 'graphene')
    expect(hints).toHaveLength(2)
    const boosted = hints.find((hit) => hit.paperId === 'title-hit')
    const plain = hints.find((hit) => hit.paperId === 'body-only')
    expect(boosted).toBeDefined()
    expect(plain).toBeDefined()
    // 两篇正文完全相同，标题里也出现 graphene 的一篇应该排前且分数更高
    expect(hints[0].paperId).toBe('title-hit')
    expect(boosted!.score).toBeGreaterThan(plain!.score)
  })

  it('splits long full text into overlapping passages', () => {
    const paragraph = '钠离子电池硬碳负极的孔结构决定倍率性能，表面包覆可以改善界面稳定性。'
    const fullText = Array.from({ length: 80 }, (_, i) => `第${i + 1}段：${paragraph}`).join('\n\n')
    const index = buildRagIndex([
      makePaper({ id: 'long-1', title: '长文分块', abstract: '长文分块测试摘要。', fullText })
    ])

    const body = index.passages.filter((passage) => passage.section === 'body')
    expect(body.length).toBeGreaterThan(1)
    for (const passage of body) {
      expect(passage.text.length).toBeGreaterThanOrEqual(900)
      expect(passage.text.length).toBeLessThanOrEqual(1400)
    }
    // 相邻段落共享 160 字符的重叠文本
    for (let i = 1; i < body.length; i++) {
      expect(body[i].text.slice(0, 160)).toBe(body[i - 1].text.slice(-160))
    }

    const top = searchRag(index, '硬碳')[0]
    expect(top).toBeDefined()
    expect(top.excerpt).toContain('硬碳')
    expect(top.excerpt.length).toBeLessThanOrEqual(320 + 2)
  })

  it('returns nothing for empty or unmatched queries', () => {
    const index = buildRagIndex([makePaper({ abstract: '钠离子电池硬碳负极。' })])

    expect(searchRag(index, '')).toEqual([])
    expect(searchRag(index, '   ')).toEqual([])
    expect(searchRag(index, 'zzzz qqqq')).toEqual([])
    expect(searchRag(buildRagIndex([]), '硬碳')).toEqual([])
    expect(searchRag(index, '硬碳', 0)).toEqual([])
    expect(searchRag(index, '硬碳', 1)).toHaveLength(1)
  })

  it('returns hits in a deterministic order', () => {
    const shared = 'Graphite anodes store sodium ions through intercalation and nanopore filling.'
    const papers = [
      makePaper({ id: 'p-2', title: 'Zeta study', abstract: shared, updatedAt: '2026-02-02T00:00:00.000Z' }),
      makePaper({ id: 'p-1', title: 'Alpha study', abstract: shared })
    ]

    const index = buildRagIndex(papers)
    const first = searchRag(index, 'graphite')
    const second = searchRag(index, 'graphite')
    expect(second).toEqual(first)
    expect(first).toHaveLength(2)

    // 文献输入顺序变化时排序保持稳定
    const rebuilt = buildRagIndex([...papers].reverse())
    expect(searchRag(rebuilt, 'graphite').map((hit) => hit.passageId)).toEqual(
      first.map((hit) => hit.passageId)
    )

    // 完全同分的两段按稳定键（paperId/段落号）排序，与输入顺序无关
    const twin = 'Graphite anodes store sodium ions through intercalation.'
    const twins = buildRagIndex([
      makePaper({ id: 'twin-b', title: 'Twin paper', abstract: twin }),
      makePaper({ id: 'twin-a', title: 'Twin paper', abstract: twin })
    ])
    expect(searchRag(twins, 'graphite').map((hit) => hit.paperId)).toEqual(['twin-a', 'twin-b'])
  })
})

describe('buildRagIndex metadata', () => {
  it('computes a stable signature and consistent stats', () => {
    const paper = makePaper({
      id: 'sig-1',
      title: 'Signature paper',
      abstract: 'Graphene oxide membranes for desalination.',
      fullText: 'Body text '.repeat(300)
    })
    const first = buildRagIndex([paper], 'proj-1')
    const second = buildRagIndex([paper], 'proj-1')

    expect(first.signature).toBe(second.signature)
    expect(first.projectId).toBe('proj-1')
    expect(first.idf).toBeInstanceOf(Map)
    expect(first.idf.size).toBeGreaterThan(0)
    expect(first.builtAt).toBeTruthy()

    const updated = buildRagIndex([{ ...paper, updatedAt: '2030-01-01T00:00:00.000Z' }])
    expect(updated.signature).not.toBe(first.signature)

    const average = first.passages.reduce((sum, passage) => sum + passage.tokens, 0) / first.passages.length
    expect(first.avgLength).toBeCloseTo(average)

    const stats = ragStats(first)
    expect(stats.papers).toBe(1)
    expect(stats.passages).toBe(first.passages.length)
    expect(stats.chars).toBe(first.passages.reduce((sum, passage) => sum + passage.text.length, 0))
    expect(stats.builtAt).toBe(first.builtAt)
  })

  it('always produces an abstract passage, even without an abstract', () => {
    const index = buildRagIndex([
      makePaper({ id: 'no-abstract', title: '只有标题没有摘要', abstract: '' })
    ])
    expect(index.passages[0].section).toBe('abstract')
    expect(index.passages[0].text).toBe('只有标题没有摘要')
    expect(searchRag(index, '标题').length).toBeGreaterThan(0)
  })
})

describe('context, messages and citations', () => {
  const hits = searchRag(
    buildRagIndex([
      makePaper({
        id: 'ctx-1',
        title: 'Graphene membrane for water treatment',
        abstract: 'Graphene oxide membranes reject salts while letting water pass quickly.'
      }),
      makePaper({
        id: 'ctx-2',
        title: 'Graphene oxide electrode review',
        abstract: 'Graphene oxide electrodes suffer from restacking during cycling.'
      })
    ]),
    'graphene oxide'
  )

  it('numbers context entries with [R1], [R2] and paper titles', () => {
    expect(hits.length).toBeGreaterThanOrEqual(2)
    const context = buildRagContext(hits)
    expect(context).toContain('[R1]')
    expect(context).toContain('[R2]')
    expect(context).toContain(hits[0].paperTitle)
    expect(context).toContain('摘要')
    expect(context).toContain(hits[1].paperTitle)
    expect(buildRagContext([], 1000)).toBe('')
    expect(buildRagContext(hits, 0)).toBe('')

    const clipped = buildRagContext(hits, 90)
    expect(clipped.length).toBeLessThanOrEqual(90)
  })

  it('builds RAG messages constrained to the supplied material', () => {
    const messages = buildRagMessages('硬碳负极为什么影响倍率性能？', hits)
    expect(messages).toHaveLength(2)
    expect(messages[0].role).toBe('system')
    expect(messages[0].content).toContain('[R1]')
    expect(messages[0].content).toContain('材料')
    expect(messages[1].role).toBe('user')
    expect(messages[1].content).toContain('硬碳负极为什么影响倍率性能？')
    expect(messages[1].content).toContain(hits[0].paperTitle)

    // 没有命中时也要给出明确的「材料不足」提示
    const empty = buildRagMessages('问题', [])
    expect(empty[1].content).toContain('没有检索到')
  })

  it('maps hits to citations whose refs match the [R] numbering', () => {
    const citations = toRagCitations(hits)
    expect(citations).toHaveLength(hits.length)
    expect(citations[0].ref).toBe('R1')
    expect(citations[1].ref).toBe('R2')
    expect(citations[0].paperId).toBe(hits[0].paperId)
    expect(citations[0].paperTitle).toBe(hits[0].paperTitle)
    expect(citations[0].excerpt).toBe(hits[0].excerpt)
  })
})
