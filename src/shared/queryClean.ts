import type { LiteratureSourceId } from './types'

const STOPWORDS = new Set([
  'and',
  'or',
  'not',
  'the',
  'of',
  'in',
  'on',
  'for',
  'with',
  'a',
  'an',
  'to',
  'by',
  'from',
  'as',
  'is',
  'are'
])

/**
 * Reduce a database-specific boolean query (PubMed tags, CNKI SU=(), wildcards,
 * proximity operators) to plain keyword phrases that general-purpose APIs can
 * accept. Keeps Chinese phrases and quoted English phrases intact.
 */
export function extractQueryTerms(query: string, max = 12): string[] {
  const text = (query || '').trim()
  if (!text) return []
  const phrases: string[] = []
  for (const match of text.matchAll(/"([^"]{2,80})"|'([^']{2,80})'|“([^”]{2,80})”/g)) {
    const phrase = (match[1] ?? match[2] ?? match[3] ?? '')
      .replace(/\[[a-z]+\]/gi, ' ')
      .replace(/[*?]/g, '')
      .trim()
    if (!phrase) continue
    if (/^(and|or|not)$/i.test(phrase)) continue
    phrases.push(phrase)
  }
  const rest = text
    .replace(/\[[a-z]+\]/gi, ' ')
    .replace(/["'“”]/g, ' ')
    .replace(/\b(SU|TI|AB|KW|FT|PY|SO|AU|AF|MH)\s*=\s*/gi, ' ')
    .replace(/[(){}[\]+~^]/g, ' ')
    .replace(/[*?]/g, ' ')
    .replace(/\b(AND|OR|NOT)\b/gi, ' ')
  const words = rest
    .split(/[\s,;|/]+/)
    .map((word) => word.replace(/^[-–—:]+|[-–—:]+$/g, '').trim())
    .filter((word) => word.length >= 2 && !/^[a-z]{1,3}:\/\//i.test(word))
    .filter((word) => !STOPWORDS.has(word.toLowerCase()))

  const seen = new Set<string>()
  const terms: string[] = []
  for (const item of [...phrases, ...words]) {
    const key = item.toLowerCase()
    if (seen.has(key)) continue
    seen.add(key)
    terms.push(item)
    if (terms.length >= max) break
  }
  return terms
}

function quoted(term: string): string {
  return /\s/.test(term) ? `"${term}"` : term
}

/** Build a conservative, provider-friendly query for free-text search APIs. */
export function queryForSource(source: LiteratureSourceId, query: string): string {
  const terms = extractQueryTerms(query)
  if (!terms.length) return (query || '').trim().slice(0, 200)
  switch (source) {
    case 'arxiv':
      return terms.slice(0, 8).map((term) => `all:${quoted(term)}`).join(' AND ')
    case 'openalex':
      return terms.slice(0, 10).map(quoted).join(' ')
    case 'doaj':
      return terms.slice(0, 8).map((term) => term.replace(/["']/g, '')).join(' AND ')
    case 'crossref':
    case 'semanticscholar':
      return terms.slice(0, 10).join(' ')
    default:
      return terms.slice(0, 12).join(' ')
  }
}
