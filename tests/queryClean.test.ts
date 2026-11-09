import { describe, expect, it } from 'vitest'
import { extractQueryTerms, queryForSource } from '../src/shared/queryClean'

const strategyQuery =
  '("Artificial Intelligence"[Mesh] OR "cognitive offloading"[tiab] OR LLM* OR chatbot*) AND (efficiency OR "task performance") AND (student* OR "higher education")'

describe('extractQueryTerms', () => {
  it('removes database tags, wildcards and boolean operators', () => {
    const terms = extractQueryTerms(strategyQuery)
    expect(terms).toContain('Artificial Intelligence')
    expect(terms).toContain('cognitive offloading')
    expect(terms).toContain('efficiency')
    expect(terms.some((term) => term.includes('[Mesh]'))).toBe(false)
    expect(terms.some((term) => term.includes('*'))).toBe(false)
    expect(terms.some((term) => /^(AND|OR|NOT)$/.test(term))).toBe(false)
  })

  it('keeps Chinese keywords from CNKI SU=() syntax', () => {
    const terms = extractQueryTerms("SU=('人工智能'+'生成式人工智能'+'认知卸载') AND SU=('大学生'+'批判性思维')")
    expect(terms).toContain('人工智能')
    expect(terms).toContain('认知卸载')
    expect(terms).toContain('大学生')
  })

  it('de-duplicates case-insensitively and caps the list', () => {
    const terms = extractQueryTerms('AI ai AI artificial intelligence machine learning deep learning', 3)
    expect(terms).toHaveLength(3)
    expect(terms[0]).toBe('AI')
  })
})

describe('queryForSource', () => {
  it('builds arXiv all: fields without wildcards', () => {
    const query = queryForSource('arxiv', strategyQuery)
    expect(query).toContain('all:"Artificial Intelligence"')
    expect(query).not.toContain('*')
    expect(query).not.toContain('[tiab]')
  })

  it('builds plain AND queries for DOAJ', () => {
    const query = queryForSource('doaj', "SU=('人工智能'+'认知卸载')")
    expect(query).toBe('人工智能 AND 认知卸载')
  })

  it('returns keywords for OpenAlex without wildcard phrases', () => {
    const query = queryForSource('openalex', '("large language model*" OR AI)')
    expect(query).toContain('large language model')
    expect(query).not.toContain('*')
  })

  it('falls back to the original text when nothing can be extracted', () => {
    expect(queryForSource('crossref', '()')).toBe('()')
  })
})
