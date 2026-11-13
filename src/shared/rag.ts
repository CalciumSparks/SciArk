import type { AIMessage, Paper } from './types'

/**
 * 文献库 RAG 的纯检索层。
 *
 * 主进程的 RagService 负责读取项目文献、缓存索引、注入提示词；本文件只做纯函数：
 * 建索引（摘要段 + 正文分块）、BM25 检索、上下文拼装与引用转换，便于 node 与
 * renderer 两侧直接测试。
 *
 * 分词与 src/main/knowledge.ts 保持同一思路（拉丁词 + CJK 2–4 元组），但这里
 * 独立实现，避免 renderer 侧依赖主进程模块。
 */

/** 单段可检索材料：论文摘要段或正文分块。 */
export interface RagPassage {
  /** 全局唯一段落 id：paperId + 章节 + 序号。 */
  id: string
  paperId: string
  paperTitle: string
  section: 'abstract' | 'body'
  /** 同一篇论文内的段落序号，从 0 开始，摘要段排在正文段之前。 */
  index: number
  text: string
  /** 该段正文字符的分词数（不含标题加权），与 avgLength 口径一致。 */
  tokens: number
}

/** 建好的检索索引；可结构化克隆，Map 在 Electron IPC 中会被保留。 */
export interface RagIndex {
  projectId?: string
  /** 由 paper.id + updatedAt 计算的稳定签名，用于判断索引是否需要重建。 */
  signature: string
  passages: RagPassage[]
  /** BM25 的逆文档频率，以「段落」为文档统计。 */
  idf: Map<string, number>
  /** 段落平均长度（tokens 口径）。 */
  avgLength: number
  builtAt: string
}

/** 一条检索命中。 */
export interface RagHit {
  passageId: string
  paperId: string
  paperTitle: string
  section: 'abstract' | 'body'
  index: number
  /** 以命中词为中心的摘录，约 320 字符。 */
  excerpt: string
  score: number
  matchedTerms: string[]
}

/** 索引概况，供界面展示「覆盖多少篇 / 多少段 / 多少字」。 */
export interface RagStats {
  papers: number
  passages: number
  chars: number
  builtAt: string
}

/** 命中对应的引用条目，ref 与上下文里的 [R1] 一一对应（不含方括号）。 */
export interface RagCitation {
  paperId: string
  paperTitle: string
  excerpt: string
  ref: string
}

/** 分块目标长度（字符）；每段落在 [CHUNK_MIN, CHUNK_MAX] 附近。 */
const CHUNK_MIN = 900
const CHUNK_MAX = 1400
/** 相邻分块的重叠字符数，契约要求 120–200。 */
const CHUNK_OVERLAP = 160
/** 切点附近优先回退寻找段落 / 句子边界的窗口。 */
const CHUNK_SNAP = 200
/** 单篇全文参与索引的最大字符数，避免超长书籍把索引撑爆。 */
const MAX_PAPER_CHARS = 120_000
/** 标题词在 BM25 词频中的权重倍数。 */
const TITLE_WEIGHT = 3
/** 摘录长度。 */
const EXCERPT_CHARS = 320
/** 哈希向量维度与重排权重。 */
const VECTOR_DIMENSIONS = 256
const VECTOR_WEIGHT = 0.2
/** BM25 参数。 */
const BM25_K1 = 1.3
const BM25_B = 0.75

function fnv1a(value: string, seed = 0x811c9dc5): number {
  let hash = seed >>> 0
  for (let i = 0; i < value.length; i++) {
    hash ^= value.charCodeAt(i)
    hash = Math.imul(hash, 0x01000193) >>> 0
  }
  return hash >>> 0
}

/**
 * 中英文混合分词：
 * - 拉丁字母 / 数字按空白切词，忽略单字符；
 * - CJK 连续片段生成 2–4 元组（中文检索靠这些 gram 命中）。
 */
function tokenize(text: string): string[] {
  const normalized = text.toLowerCase().replace(/[^\p{L}\p{N}\s]/gu, ' ')
  const latin = normalized.split(/\s+/).filter((token) => token.length > 1)
  const cjk = Array.from(normalized.matchAll(/[\u3400-\u9fff]+/g)).flatMap((match) => {
    const run = match[0]
    const grams: string[] = []
    for (let size = 2; size <= Math.min(4, run.length); size++) {
      for (let i = 0; i <= run.length - size; i++) grams.push(run.slice(i, i + size))
    }
    return grams
  })
  return [...latin, ...cjk]
}

function termCounts(tokens: string[]): Map<string, number> {
  const counts = new Map<string, number>()
  for (const token of tokens) counts.set(token, (counts.get(token) ?? 0) + 1)
  return counts
}

function totalTerms(counts: Map<string, number>): number {
  let total = 0
  for (const count of counts.values()) total += count
  return total
}

/**
 * 把正文 / 摘要规范化为可检索文本：换行统一、连续空白压成一个空格、
 * 保留段落换行（最多一个空行）。对应契约里的「去掉重复空白」。
 */
function normalizeText(input: string): string {
  return input
    .replace(/\r\n?/g, '\n')
    .replace(/[ \t\f\v\u00a0\u3000]+/g, ' ')
    .replace(/ *\n */g, '\n')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
}

/**
 * 在 [high - CHUNK_SNAP, high] 区间内从后往前找最近的段落 / 句子边界，
 * 找不到时退回空白，再退回 high（硬切）。返回切点（不含该字符）。
 */
function snapCut(text: string, low: number, high: number): number {
  const floor = Math.max(low, high - CHUNK_SNAP)
  for (let i = high; i > floor; i--) {
    const char = text[i - 1]
    if (char === '\n' || '。！？；;!?'.includes(char)) return i
  }
  for (let i = high; i > floor; i--) {
    if (/\s/.test(text[i - 1])) return i
  }
  return high
}

/**
 * 把正文切成 900–1400 字符的材料段，相邻段共享 CHUNK_OVERLAP 个字符。
 *
 * 切点优先落在段落 / 句子边界；全文末尾若只剩很短的一截，会把最后两段
 * 均分，避免出现只有几十字的收尾段。分块长度始终不超过 CHUNK_MAX。
 */
function chunkText(text: string): string[] {
  const total = text.length
  if (total === 0) return []
  if (total <= CHUNK_MAX) return [text]

  const chunks: string[] = []
  let start = 0
  while (start < total) {
    const remaining = total - start
    if (remaining <= CHUNK_MAX) {
      chunks.push(text.slice(start, total))
      break
    }
    if (remaining <= 2 * CHUNK_MAX - CHUNK_OVERLAP) {
      // 只剩两段：均分，第一段切点夹在 [低界, 名义切点] 之间。
      const nominal = Math.min(CHUNK_MAX, Math.max(1, Math.round((remaining + CHUNK_OVERLAP) / 2)))
      const minCut = start + Math.max(1, remaining + CHUNK_OVERLAP - CHUNK_MAX)
      const snapLow = Math.max(start + 1, start + nominal - CHUNK_SNAP)
      const cut = Math.max(minCut, snapCut(text, snapLow, start + nominal))
      chunks.push(text.slice(start, cut))
      chunks.push(text.slice(cut - CHUNK_OVERLAP, total))
      break
    }
    const end = snapCut(text, start + CHUNK_MIN, start + CHUNK_MAX)
    chunks.push(text.slice(start, end))
    start = end - CHUNK_OVERLAP
  }
  return chunks
}

interface PassageEntry {
  /** 词频：正文词频 + 标题词频 × TITLE_WEIGHT。 */
  terms: Map<string, number>
  /** 正文分词数，供 BM25 长度归一化使用。 */
  length: number
  /** 256 维哈希词袋向量（IDF 加权后归一化）。 */
  vector: Float32Array
}

/**
 * 索引附带的词频缓存：RagIndex 契约里只放 idf 与 avgLength，逐段词频放进
 * WeakMap，索引对象被回收时缓存一并释放；索引经 IPC 克隆后首次检索会自动重建。
 */
const indexCache = new WeakMap<RagIndex, Map<string, PassageEntry>>()

function buildVector(counts: Map<string, number>, idf: Map<string, number>): Float32Array {
  const vector = new Float32Array(VECTOR_DIMENSIONS)
  for (const [term, count] of counts) {
    const weight = (idf.get(term) ?? 1) * (1 + Math.log(1 + count))
    const index = fnv1a(term) % VECTOR_DIMENSIONS
    const sign = fnv1a(term, 0x9e3779b1) % 2 === 0 ? 1 : -1
    vector[index] += sign * weight
  }
  let norm = 0
  for (let i = 0; i < VECTOR_DIMENSIONS; i++) norm += vector[i] * vector[i]
  norm = Math.sqrt(norm)
  if (norm > 0) for (let i = 0; i < VECTOR_DIMENSIONS; i++) vector[i] /= norm
  return vector
}

function cosine(a: Float32Array, b: Float32Array): number {
  let dot = 0
  for (let i = 0; i < VECTOR_DIMENSIONS; i++) dot += a[i] * b[i]
  return Math.max(0, Math.min(1, dot))
}

/** 以命中词为中心取约 320 字符的摘录；没有命中词时取开头。 */
function buildExcerpt(text: string, matchedTerms: string[], query: string): string {
  const clean = text.replace(/\s+/g, ' ').trim()
  if (!clean) return ''
  if (clean.length <= EXCERPT_CHARS) return clean
  const lower = clean.toLowerCase()
  let anchor = -1
  for (const candidate of [query.toLowerCase(), ...matchedTerms]) {
    if (!candidate) continue
    const at = lower.indexOf(candidate)
    if (at >= 0 && (anchor < 0 || at < anchor)) anchor = at
  }
  if (anchor < 0) return clean.slice(0, EXCERPT_CHARS)
  const start = Math.max(
    0,
    Math.min(anchor - Math.floor(EXCERPT_CHARS / 2), clean.length - EXCERPT_CHARS)
  )
  const end = start + EXCERPT_CHARS
  return `${start > 0 ? '…' : ''}${clean.slice(start, end)}${end < clean.length ? '…' : ''}`
}

/** 命中词去重，优先保留更长的词 / 词组（更具体），最多 6 个。 */
function pickMatchedTerms(terms: string[]): string[] {
  return [...new Set(terms)].sort((a, b) => b.length - a.length || (a < b ? -1 : 1)).slice(0, 6)
}

/** 稳定排序：分数降序 → 标题 → 段落号 → 章节 → 段落 id。 */
function compareHits(a: RagHit, b: RagHit): number {
  if (a.score !== b.score) return b.score - a.score
  if (a.paperTitle !== b.paperTitle) return a.paperTitle < b.paperTitle ? -1 : 1
  if (a.index !== b.index) return a.index - b.index
  if (a.section !== b.section) return a.section === 'abstract' ? -1 : 1
  if (a.passageId !== b.passageId) return a.passageId < b.passageId ? -1 : 1
  return 0
}

function roundScore(value: number): number {
  return Math.round(value * 10_000) / 10_000
}

/** paper.id + updatedAt 的稳定 FNV 哈希，输入顺序无关。 */
function ragSignature(papers: Paper[]): string {
  const parts = papers.map((paper) => `${paper.id}:${paper.updatedAt}`).sort()
  return `rag-${fnv1a(parts.join('|')).toString(16).padStart(8, '0')}`
}

/** 从索引的段落词频缓存取数据；缓存缺失（如索引经 IPC 克隆）时按同一口径重建。 */
function ensureEntries(index: RagIndex): Map<string, PassageEntry> {
  const cached = indexCache.get(index)
  if (cached) return cached
  const entries = new Map<string, PassageEntry>()
  for (const passage of index.passages) {
    const tokens = tokenize(passage.text)
    const terms = termCounts(tokens)
    const titleTerms = termCounts(tokenize(passage.paperTitle))
    for (const [term, count] of titleTerms) terms.set(term, (terms.get(term) ?? 0) + count * TITLE_WEIGHT)
    entries.set(passage.id, {
      terms,
      length: tokens.length,
      vector: buildVector(terms, index.idf)
    })
  }
  indexCache.set(index, entries)
  return entries
}

/**
 * 为项目文献建立 RAG 索引。
 *
 * - 每篇论文至少产出一个 abstract 段；摘要为空时退回标题，保证「每篇都有摘要段」；
 * - 正文按 900–1400 字符分块，相邻块重叠 160 字符，切点优先落在段落 / 句子边界；
 * - 标题词以 ×3 计入每一段的词频（长度仍按正文字符统计），标题命中更容易排前；
 * - signature 只依赖 paper.id + updatedAt，文献内容变化时（updatedAt 必变）自动失效。
 */
export function buildRagIndex(papers: Paper[], projectId?: string): RagIndex {
  const passages: RagPassage[] = []
  const entries = new Map<string, PassageEntry>()

  for (const paper of papers) {
    const title = (paper.title ?? '').trim()
    const titleTerms = termCounts(tokenize(title))
    let index = 0

    const addPassage = (section: RagPassage['section'], text: string): void => {
      const tokens = tokenize(text)
      const terms = termCounts(tokens)
      for (const [term, count] of titleTerms) {
        terms.set(term, (terms.get(term) ?? 0) + count * TITLE_WEIGHT)
      }
      const id = `${paper.id}::${section}-${index}`
      passages.push({
        id,
        paperId: paper.id,
        paperTitle: title,
        section,
        index,
        text,
        tokens: tokens.length
      })
      entries.set(id, { terms, length: tokens.length, vector: new Float32Array(0) })
      index++
    }

    const abstract = normalizeText(paper.abstract ?? '')
    const abstractChunks = abstract ? chunkText(abstract) : [title || paper.id]
    for (const chunk of abstractChunks) addPassage('abstract', chunk)

    const body = normalizeText(paper.fullText ?? '').slice(0, MAX_PAPER_CHARS)
    if (body) for (const chunk of chunkText(body)) addPassage('body', chunk)
  }

  // 以「段落」为文档统计 IDF。
  const documentFrequency = new Map<string, number>()
  for (const entry of entries.values()) {
    for (const term of entry.terms.keys()) {
      documentFrequency.set(term, (documentFrequency.get(term) ?? 0) + 1)
    }
  }
  const total = Math.max(1, passages.length)
  const idf = new Map<string, number>()
  for (const [term, frequency] of documentFrequency) {
    idf.set(term, Math.log(1 + (total - frequency + 0.5) / (frequency + 0.5)))
  }
  const avgLength =
    passages.length === 0
      ? 0
      : passages.reduce((sum, passage) => sum + passage.tokens, 0) / passages.length

  // IDF 就绪后补向量。
  for (const entry of entries.values()) entry.vector = buildVector(entry.terms, idf)

  const ragIndex: RagIndex = {
    projectId,
    signature: ragSignature(papers),
    passages,
    idf,
    avgLength,
    builtAt: new Date().toISOString()
  }
  indexCache.set(ragIndex, entries)
  return ragIndex
}

/**
 * BM25 检索（k1=1.3, b=0.75），标题词已按 ×3 计入词频；
 * 词法分数归一化后叠加 0.2 权重的 256 维哈希向量余弦做重排。
 * 同分按 paperTitle → index → section → passageId 稳定排序。
 */
export function searchRag(index: RagIndex, query: string, limit = 8): RagHit[] {
  const trimmed = (query ?? '').trim()
  const cappedLimit = Math.max(0, Math.floor(limit))
  if (!trimmed || cappedLimit === 0 || index.passages.length === 0) return []

  const queryCounts = termCounts(tokenize(trimmed))
  if (queryCounts.size === 0) return []

  const entries = ensureEntries(index)
  const queryVector = buildVector(queryCounts, index.idf)
  const avgLength = index.avgLength > 0 ? index.avgLength : 1

  const scored: { passage: RagPassage; lexical: number; vector: number; matched: string[] }[] = []
  for (const passage of index.passages) {
    const entry = entries.get(passage.id)
    if (!entry) continue
    let lexical = 0
    const matched: string[] = []
    for (const [term, queryCount] of queryCounts) {
      const tf = entry.terms.get(term)
      if (!tf) continue
      matched.push(term)
      const weight = index.idf.get(term) ?? 0
      lexical +=
        queryCount * weight * ((tf * (BM25_K1 + 1)) / (tf + BM25_K1 * (1 - BM25_B + (BM25_B * entry.length) / avgLength)))
    }
    if (lexical <= 0) continue
    scored.push({ passage, lexical, vector: cosine(queryVector, entry.vector), matched })
  }
  if (scored.length === 0) return []

  const maxLexical = scored.reduce((max, item) => Math.max(max, item.lexical), 0) || 1
  const hits: RagHit[] = scored.map(({ passage, lexical, vector, matched }) => ({
    passageId: passage.id,
    paperId: passage.paperId,
    paperTitle: passage.paperTitle,
    section: passage.section,
    index: passage.index,
    excerpt: buildExcerpt(passage.text, matched, trimmed),
    score: roundScore((1 - VECTOR_WEIGHT) * (lexical / maxLexical) + VECTOR_WEIGHT * vector),
    matchedTerms: pickMatchedTerms(matched)
  }))

  hits.sort(compareHits)
  return hits.slice(0, cappedLimit)
}

/**
 * 把命中拼成注入提示词的上下文：每条带 [R1] 编号、论文标题与段落号。
 * 超出 maxChars 时尽量多放整条，至少保留第一条（必要时截断）。
 */
export function buildRagContext(hits: RagHit[], maxChars = 40_000): string {
  const budget = Math.max(0, Math.floor(maxChars))
  if (hits.length === 0 || budget === 0) return ''
  const blocks: string[] = []
  let used = 0
  hits.forEach((hit, i) => {
    const label = hit.section === 'abstract' ? '摘要' : '正文'
    const block = `[R${i + 1}] ${hit.paperTitle} · ${label}第 ${hit.index + 1} 段\n${hit.excerpt}`.trim()
    const separator = blocks.length > 0 ? 2 : 0
    if (used + separator + block.length <= budget) {
      blocks.push(block)
      used += separator + block.length
      return
    }
    if (blocks.length === 0) {
      blocks.push(block.slice(0, budget))
      used = budget
    }
  })
  return blocks.join('\n\n')
}

/** 强约束：只能依据材料作答、句末用 [R1] 编号引用、材料不足要直说。 */
const RAG_SYSTEM_PROMPT = [
  '你是一名严谨的科研助理，只能依据【文献材料】回答用户的问题。',
  '要求：',
  '1. 不得引入材料之外的结论、数据、方法或文献；',
  '2. 引用材料时在相应句子末尾用 [R1]、[R2] 这样的编号标注来源，编号必须与材料条目一致；',
  '3. 如果材料不足以回答问题，直接说明「现有材料不足以回答」，并指出还缺少哪类证据，不要猜测或编造；',
  '4. 回答使用与问题相同的语言，必要时先给出简明结论，再分点说明依据。'
].join('\n')

/**
 * 生成 RAG 对话消息：system 说明引用与「只依据材料」的约束，
 * user 携带文献上下文与用户问题。
 */
export function buildRagMessages(question: string, hits: RagHit[]): AIMessage[] {
  const context = buildRagContext(hits)
  const material = context || '（文献库中没有检索到与问题相关的材料。）'
  const ask = (question ?? '').trim()
  return [
    { role: 'system', content: RAG_SYSTEM_PROMPT },
    { role: 'user', content: `【文献材料】\n${material}\n\n【问题】\n${ask}` }
  ]
}

/** 命中 → 结构化引用；ref 与上下文中的 [R1] 编号对应（不带方括号）。 */
export function toRagCitations(hits: RagHit[]): RagCitation[] {
  return hits.map((hit, i) => ({
    paperId: hit.paperId,
    paperTitle: hit.paperTitle,
    excerpt: hit.excerpt,
    ref: `R${i + 1}`
  }))
}

/** 索引概况，供界面展示与缓存判断。 */
export function ragStats(index: RagIndex): RagStats {
  const paperIds = new Set<string>()
  let chars = 0
  for (const passage of index.passages) {
    paperIds.add(passage.paperId)
    chars += passage.text.length
  }
  return {
    papers: paperIds.size,
    passages: index.passages.length,
    chars,
    builtAt: index.builtAt
  }
}
