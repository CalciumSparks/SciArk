import type { RagCitation, RagHit, RagStats } from './rag'

/**
 * 文献库 RAG 的跨进程契约。
 *
 * 索引本身留在主进程；渲染层只拿统计、命中片段和带引用的回答。
 */
export interface RagStatus {
  papers: number
  passages: number
  chars: number
  builtAt: string
}

export interface RagSearchResult {
  hits: RagHit[]
  stats: RagStatus
}

export interface RagAskResult {
  answer: string
  citations: RagCitation[]
  hits: RagHit[]
  stats: RagStatus
  model?: string
}

export function toRagStatus(stats: RagStats): RagStatus {
  return {
    papers: stats.papers,
    passages: stats.passages,
    chars: stats.chars,
    builtAt: stats.builtAt
  }
}
