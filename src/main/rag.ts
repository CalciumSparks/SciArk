import type { Paper } from '../shared/types'
import type { RagHit, RagIndex, RagStats } from '../shared/rag'
import {
  buildRagIndex,
  buildRagMessages,
  ragStats,
  searchRag,
  toRagCitations
} from '../shared/rag'
import type { RagAskResult, RagSearchResult, RagStatus } from '../shared/ragApi'
import { toRagStatus } from '../shared/ragApi'
import type { SciArkDB } from './db'
import type { AIService } from './ai'

/**
 * 文献库 RAG 的主进程服务。
 *
 * 索引只存在于内存，按「论文 id + 更新时间」签名失效；项目切换或文献增删后
 * 下一次检索自动重建。回答走 AIService.complete，并带 [R1] 引用回渲染层。
 */
export class RagService {
  private readonly cache = new Map<string, { signature: string; index: RagIndex }>()

  constructor(
    private readonly db: SciArkDB,
    private readonly ai: AIService
  ) {}

  stats(projectId: string): RagStatus {
    return toRagStatus(ragStats(this.indexFor(projectId).index))
  }

  search(projectId: string, query: string, limit = 8): RagSearchResult {
    const { index } = this.indexFor(projectId)
    const trimmed = query.trim()
    const hits = trimmed ? searchRag(index, trimmed, Math.min(20, Math.max(1, limit))) : []
    return { hits, stats: toRagStatus(ragStats(index)) }
  }

  async ask(projectId: string, question: string): Promise<RagAskResult> {
    const trimmed = question.trim()
    if (!trimmed) throw new Error('请先输入要问文献库的问题。')
    const { index } = this.indexFor(projectId)
    const stats = ragStats(index)
    if (stats.passages === 0) {
      throw new Error('当前课题还没有可检索的文献。先检索或导入文献，再提问。')
    }
    const hits = searchRag(index, trimmed, 8)
    if (hits.length === 0) {
      throw new Error('没有检索到与这个问题相关的段落。可以换一个更具体的说法，或先补充文献摘要/全文。')
    }
    const completion = await this.ai.complete({
      messages: buildRagMessages(trimmed, hits),
      temperature: 0.2,
      maxTokens: 4096,
      metadata: { feature: 'rag', projectId }
    })
    return {
      answer: completion.content,
      citations: toRagCitations(hits),
      hits,
      stats: toRagStatus(stats),
      model: completion.model
    }
  }

  /** 给「回溯到原文」用的稳定片段列表，避免 UI 重新检索时顺序漂移。 */
  hitsFor(projectId: string, query: string, limit = 8): RagHit[] {
    return this.search(projectId, query, limit).hits
  }

  private indexFor(projectId: string): { signature: string; index: RagIndex } {
    const papers = this.db.listPapers(projectId)
    const signature = signatureOf(papers)
    const cached = this.cache.get(projectId)
    if (cached && cached.signature === signature) return cached
    const index = buildRagIndex(papers, projectId)
    const next = { signature, index }
    this.cache.set(projectId, next)
    return next
  }
}

/** 轻量签名：论文 id、更新时间和正文长度变化都会触发重建。 */
function signatureOf(papers: Paper[]): string {
  let hash = 0x811c9dc5
  const feed = (value: string): void => {
    for (let index = 0; index < value.length; index += 1) {
      hash ^= value.charCodeAt(index)
      hash = Math.imul(hash, 0x01000193) >>> 0
    }
  }
  for (const paper of papers) {
    feed(paper.id)
    feed(paper.updatedAt ?? paper.addedAt ?? '')
    feed(String(paper.abstract?.length ?? 0))
    feed(String(paper.fullText?.length ?? 0))
    feed('\n')
  }
  return `${papers.length}:${hash.toString(16)}`
}

export type { RagStats }
