import type { AIService } from './ai'
import type { LiteratureService } from './literature'
import type { CampusSearchService } from './campusSearch'
import type { SettingsStore } from './settings'
import type {
  LiteratureSourceId,
  RawSearchResult,
  SmartSearchItem,
  SmartSearchQueries,
  SmartSearchResult
} from '../shared/types'
import { LITERATURE_SOURCES } from '../shared/sources'
import { dedupeRecords } from './literature'
import { extractJson } from '../shared/validation'

const FREE_SOURCES: LiteratureSourceId[] = LITERATURE_SOURCES
  .filter((source) => source.defaultEnabled && !source.id.startsWith('campus-'))
  .map((source) => source.id)

const RANK_SCHEMA = `{"items":[{"index":0,"score":0.0,"reason":"一句中文理由"}]}`

function clip(value: string, max: number): string {
  const text = (value ?? '').replace(/\s+/g, ' ').trim()
  return text.length > max ? `${text.slice(0, max - 1)}…` : text
}

function fallbackQueries(rawQuery: string): SmartSearchQueries {
  const text = rawQuery.trim()
  const hasChinese = /[\u3400-\u9fff]/.test(text)
  const english = hasChinese ? '' : text
  const chinese = hasChinese ? text : ''
  return { english, chinese, concepts: [] }
}

function tokenize(value: string): string[] {
  const lower = value.toLowerCase()
  const words = lower.match(/[a-z][a-z0-9-]{2,}/g) ?? []
  const cjk = lower.match(/[\u3400-\u9fff]{2,}/g) ?? []
  return [...words, ...cjk]
}

function lexicalScore(item: RawSearchResult, terms: string[]): number {
  if (!terms.length) return 0
  const haystack = `${item.title} ${item.abstract} ${item.venue}`.toLowerCase()
  let hits = 0
  for (const term of terms) {
    if (haystack.includes(term)) hits += 1
  }
  return Math.min(1, hits / Math.max(3, Math.ceil(terms.length * 0.45)))
}

export class LiteratureSmartService {
  constructor(
    private readonly settings: SettingsStore,
    private readonly literature: LiteratureService,
    private readonly ai: AIService,
    private readonly campusSearch: CampusSearchService | null
  ) {}

  async search(projectId: string, query: string): Promise<SmartSearchResult> {
    const rawQuery = query.trim()
    if (rawQuery.length < 2) throw new Error('请给出至少 2 个字符的检索问题。')
    const started = Date.now()
    const warnings: string[] = []
    const queries = await this.expand(rawQuery, projectId)

    const sources = [...FREE_SOURCES, 'google-scholar', 'google-research'] as LiteratureSourceId[]
    if (this.campusSearch && this.settings.getAll().campus.vpnUrl.trim()) {
      try {
        if (await this.campusSearch.hasSession()) {
          // Campus sources are opt-in one by one in the source picker, just
          // like free sources. Only enabled channels join a smart search.
          const enabled = new Set(this.settings.getAll().literature.enabledSources)
          sources.push(
            ...LITERATURE_SOURCES.filter((source) => source.campus && enabled.has(source.id)).map(
              (source) => source.id
            )
          )
        }
      } catch {
        // session inspection is best-effort
      }
    }

    const uniqueSources = [...new Set(sources)]
    const queryList = [queries.english, queries.chinese]
      .map((value) => value.trim())
      .filter((value, index, list) => value.length >= 2 && list.indexOf(value) === index)

    let merged: RawSearchResult[] = []
    for (const value of queryList) {
      const response = await this.literature.search({
        query: value,
        sources: uniqueSources,
        limit: 12
      })
      for (const report of response.reports) {
        if (report.message) warnings.push(`${report.source}: ${report.message}`)
      }
      merged = merged.concat(response.results)
    }
    merged = dedupeRecords(merged).records.slice(0, 40)
    if (!merged.length) {
      return {
        rawQuery,
        queries,
        sources: uniqueSources,
        items: [],
        warnings: [...new Set(warnings)].slice(0, 8),
        tookMs: Date.now() - started
      }
    }

    const items = await this.rank(rawQuery, merged, projectId)
    return {
      rawQuery,
      queries,
      sources: uniqueSources,
      items,
      warnings: [...new Set(warnings)].slice(0, 8),
      tookMs: Date.now() - started
    }
  }

  private async expand(rawQuery: string, projectId: string): Promise<SmartSearchQueries> {
    const fallback = fallbackQueries(rawQuery)
    try {
      const result = await this.ai.complete({
        messages: [
          {
            role: 'system',
            content:
              '你是科研检索助手。把用户的中文/英文研究问题改写为可在学术数据库检索的中英文查询式。' +
              '英文查询使用英文关键词并用 AND 连接；中文查询使用中文关键词。保留关键限定词（材料、方法、人群、时间）。' +
              '只返回 JSON：{"english":"...","chinese":"...","concepts":["..."]}。不要解释。'
          },
          { role: 'user', content: rawQuery }
        ],
        temperature: 0.1,
        maxTokens: 1200,
        json: true,
        metadata: { feature: 'literature-search', projectId }
      })
      const parsed = extractJson(result.content) as Record<string, unknown> | null
      if (!parsed) return fallback
      const english = typeof parsed.english === 'string' ? parsed.english.trim() : ''
      const chinese = typeof parsed.chinese === 'string' ? parsed.chinese.trim() : ''
      const concepts = Array.isArray(parsed.concepts)
        ? parsed.concepts.filter((value): value is string => typeof value === 'string').slice(0, 8)
        : []
      if (!english && !chinese) return fallback
      return {
        english: english || fallback.english,
        chinese: chinese || fallback.chinese,
        concepts
      }
    } catch {
      return fallback
    }
  }

  private async rank(rawQuery: string, records: RawSearchResult[], projectId: string): Promise<SmartSearchItem[]> {
    const terms = tokenize(rawQuery)
    const scored = records.map((record, index) => ({
      record,
      index,
      score: lexicalScore(record, terms),
      reason: ''
    }))

    try {
      const compact = records.slice(0, 28).map((record, index) => ({
        index,
        title: clip(record.title, 220),
        year: record.year,
        venue: clip(record.venue, 100),
        abstract: clip(record.abstract, 360)
      }))
      const result = await this.ai.complete({
        messages: [
          {
            role: 'system',
            content:
              '你是严谨的文献筛选员。根据用户研究问题，为候选文献按相关度打分（0–1），并给出一句具体中文理由。' +
              '优先考虑主题匹配、方法/材料/人群匹配、证据类型；不要因为引用高就盲目加分。只返回 JSON：' +
              RANK_SCHEMA
          },
          { role: 'user', content: `研究问题：${rawQuery}\n候选文献：${JSON.stringify(compact)}` }
        ],
        temperature: 0.1,
        maxTokens: 2400,
        json: true,
        metadata: { feature: 'literature-search', projectId }
      })
      const parsed = extractJson(result.content) as { items?: unknown } | null
      if (parsed && Array.isArray(parsed.items)) {
        for (const raw of parsed.items) {
          if (!raw || typeof raw !== 'object') continue
          const item = raw as Record<string, unknown>
          const index = typeof item.index === 'number' ? item.index : -1
          const target = scored.find((entry) => entry.index === index)
          if (!target) continue
          if (typeof item.score === 'number') {
            target.score = Math.max(0, Math.min(1, item.score))
          }
          if (typeof item.reason === 'string') target.reason = clip(item.reason, 160)
        }
      }
    } catch {
      // lexical fallback below
    }

    return scored
      .sort((a, b) => b.score - a.score || a.index - b.index)
      .slice(0, 24)
      .map((entry) => ({
        title: entry.record.title,
        authors: entry.record.authors,
        year: entry.record.year,
        venue: entry.record.venue,
        doi: entry.record.doi,
        url: entry.record.url,
        abstract: entry.record.abstract,
        source: entry.record.source,
        score: Number(entry.score.toFixed(2)),
        reason: entry.reason || (entry.score > 0.15 ? '标题/摘要与研究问题关键词匹配。' : '相关度较低，建议人工核对。')
      }))
  }
}

