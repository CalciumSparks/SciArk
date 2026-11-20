import { describe, expect, it } from 'vitest'
import { guessPdfMetadata, type PdfExtraction } from '../src/main/pdf'

function extraction(overrides: Partial<PdfExtraction>): PdfExtraction {
  return {
    text: '',
    pages: 1,
    title: '',
    author: '',
    chars: 0,
    paragraphs: 0,
    ...overrides
  }
}

describe('PDF metadata inference', () => {
  it('skips competition cover labels and picks the real paper title', () => {
    const meta = guessPdfMetadata(
      extraction({
        text: [
          '第 38 届丘成桐中学科学奖',
          '参赛学生姓名: 吴致远、尤玥',
          '指导教师: 张老师',
          'Designing vertically lamellar architectures of carbon nanocages-polyaniline hybrid aerogels to achieve high-performance supercapacitors',
          '吴致远，尤玥',
          '摘要',
          '本文研究超级电容器。'
        ].join('\n')
      }),
      'supercapacitor.pdf'
    )
    expect(meta.title).toBe(
      'Designing vertically lamellar architectures of carbon nanocages-polyaniline hybrid aerogels to achieve high-performance supercapacitors'
    )
    expect(meta.authors).toEqual(['吴致远', '尤玥'])
  })

  it('keeps a usable embedded title', () => {
    const meta = guessPdfMetadata(
      extraction({
        title: 'A real embedded paper title',
        author: 'Alice Zhang*',
        text: 'A real embedded paper title\nAlice Zhang\nAbstract'
      }),
      'paper.pdf'
    )
    expect(meta.title).toBe('A real embedded paper title')
    expect(meta.authors[0]).toBe('Alice Zhang')
  })

  it('falls back to a descriptive filename instead of cover noise', () => {
    const meta = guessPdfMetadata(
      extraction({
        text: '参赛学生姓名: 张三\n指导教师: 李老师\n摘要\n正文'
      }),
      'NiFe-LDH seawater electrolysis review.pdf'
    )
    expect(meta.title).toBe('NiFe LDH seawater electrolysis review')
    expect(meta.authors).toEqual([])
  })

  it('does not return a section heading as title', () => {
    const meta = guessPdfMetadata(
      extraction({
        text: 'Abstract\nThis is a short abstract.\nIntroduction\nSome text.'
      }),
      'untitled.pdf'
    )
    expect(meta.title).toBe('untitled')
  })
})
