import type { SearchStrategy } from './validation'

const CHINESE_STOPWORDS = new Set([
  '的',
  '是',
  '还是',
  '与',
  '和',
  '在',
  '中',
  '对',
  '了',
  '吗',
  '呢',
  '一个',
  '什么',
  '如何',
  '以及',
  '我们',
  '他们',
  '这个',
  '那个'
])

const ENGLISH_STOPWORDS = new Set([
  'the',
  'and',
  'for',
  'with',
  'from',
  'into',
  'than',
  'that',
  'this',
  'are',
  'was',
  'were',
  'not',
  'but',
  'how',
  'what',
  'does',
  'can',
  'may',
  'its'
])

function unique(values: string[]): string[] {
  const seen = new Set<string>()
  const result: string[] = []
  for (const value of values) {
    const key = value.toLowerCase()
    if (seen.has(key)) continue
    seen.add(key)
    result.push(value)
  }
  return result
}

/**
 * Deterministic keyword extraction used when the model output cannot be
 * parsed — keeps the literature radar usable without another AI round trip.
 */
export function buildLocalSearchStrategy(question: string): SearchStrategy | null {
  const text = (question || '').trim()
  if (!text) return null
  const chinese = unique((text.match(/[\u4e00-\u9fff]{2,8}/g) ?? []).filter((term) => !CHINESE_STOPWORDS.has(term))).slice(0, 6)
  const english = unique(
    (text.match(/[A-Za-z][A-Za-z-]{1,}/g) ?? [])
      .map((term) => term.toLowerCase())
      .filter((term) => !ENGLISH_STOPWORDS.has(term))
  ).slice(0, 8)
  if (!chinese.length && !english.length) return null

  const concepts: SearchStrategy['concepts'] = []
  if (chinese.length) concepts.push({ label: '中文关键词', terms: chinese, mesh: [] })
  if (english.length) concepts.push({ label: '英文关键词', terms: english, mesh: [] })

  const booleanQuery = english.length
    ? english.slice(0, 4).map((term) => `"${term}"`).join(' AND ')
    : chinese.map((term) => `"${term}"`).join(' AND ')
  const chineseQuery = chinese.join(' AND ')

  return {
    concepts,
    booleanQuery,
    chineseQuery,
    inclusion: [],
    exclusion: [],
    sourceSuggestions: [],
    warnings: [
      '未使用模型：这是按本地规则拆出的关键词检索式，建议人工补充同义词、缩写与 MeSH 词后再检索。'
    ]
  }
}
