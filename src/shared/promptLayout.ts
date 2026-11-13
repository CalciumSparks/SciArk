import type { AIMessage, Project } from './types'

/**
 * Cache-friendly prompt layout.
 *
 * Providers cache the longest identical prefix of a conversation. SciArk keeps
 * everything that describes the project (title, field, question, research type,
 * stage) in one fixed-format system block, and puts the changing instruction at
 * the end. No timestamps, random ids, or unordered maps are allowed in the
 * stable part: one changed byte invalidates the cache for the whole prefix.
 */
export function stableProjectBrief(project: Project): string {
  const skipped = project.skippedStages.length ? project.skippedStages.join(', ') : '无'
  return [
    '你是智研方舟 SciArk 的科研协作模型。以下是当前课题的固定背景，回答时始终以此为准。',
    `课题：${project.title}`,
    `领域：${project.field || '未填写'}`,
    `研究问题：${project.question || '未填写'}`,
    `研究类型：${project.researchType}`,
    `当前阶段：${project.stage}`,
    `跳过阶段：${skipped}`,
    '规则：不编造文献、数据、统计值或伦理批号；引用项目文献时使用 [Pn] 并保持编号与项目文献列表一致；不确定时明确说明。'
  ].join('\n')
}

export function buildCachedMessages(
  stable: string,
  dynamic: string,
  history: AIMessage[] = []
): AIMessage[] {
  return [{ role: 'system', content: stable }, ...history, { role: 'user', content: dynamic }]
}

export interface EvidenceItem {
  /** Citation label such as "P1" or "note-3". */
  id: string
  title?: string
  text: string
}

export interface CompressEvidenceOptions {
  maxChars: number
  /** Query terms used for deterministic sentence scoring. */
  terms?: string[]
  /** Keep this many leading sentences from every item even without term hits. */
  leadSentences?: number
}

export interface CompressedEvidence {
  text: string
  usedItems: number
  droppedItems: number
  truncated: boolean
}

function splitSentences(text: string): string[] {
  return text
    .replace(/\s+/g, ' ')
    .split(/(?<=[。！？!?；;.])\s+|(?<=[。！？!?；;])(?=\S)/)
    .map((sentence) => sentence.trim())
    .filter(Boolean)
}

function scoreSentence(sentence: string, terms: string[], position: number): number {
  const lower = sentence.toLowerCase()
  let score = 0
  for (const term of terms) {
    if (!term) continue
    if (lower.includes(term.toLowerCase())) score += 3
  }
  // Prefer the opening sentences of an abstract/paragraph; they carry the claim.
  if (position === 0) score += 2
  else if (position === 1) score += 1
  // Long, citation-dense sentences are usually more informative than headings.
  score += Math.min(2, Math.floor(sentence.length / 220))
  return score
}

/**
 * Deterministically compress evidence (no model call).
 *
 * Each item is scored sentence by sentence against the query terms, then the
 * highest-scoring sentences are emitted in their original order. This keeps the
 * prompt stable for the same input, which matters for provider prompt caching.
 */
export function compressEvidence(
  items: EvidenceItem[],
  options: CompressEvidenceOptions
): CompressedEvidence {
  const maxChars = Math.max(200, Math.floor(options.maxChars))
  const terms = (options.terms ?? []).map((term) => term.trim()).filter((term) => term.length >= 2)
  const lead = Math.max(0, options.leadSentences ?? 1)
  const blocks: string[] = []
  let usedItems = 0
  let truncated = false

  for (const item of items) {
    if (!item.text.trim()) continue
    const sentences = splitSentences(item.text)
    if (!sentences.length) continue
    const ranked = sentences
      .map((sentence, index) => ({ sentence, index, score: scoreSentence(sentence, terms, index) }))
      .sort((a, b) => b.score - a.score || a.index - b.index)
    const keep = new Set<number>()
    for (let i = 0; i < Math.min(lead, sentences.length); i += 1) keep.add(i)
    for (const candidate of ranked) {
      if (keep.size >= Math.min(sentences.length, lead + 6)) break
      if (candidate.score > 0) keep.add(candidate.index)
    }
    const picked = sentences.filter((_, index) => keep.has(index))
    const header = item.title ? `[${item.id}] ${item.title}` : `[${item.id}]`
    let block = `${header}\n${picked.join(' ')}`
    if (block.length > maxChars) {
      block = `${block.slice(0, Math.max(0, maxChars - 1)).trimEnd()}…`
      truncated = true
    }
    blocks.push(block)
    usedItems += 1
  }

  let text = ''
  let droppedItems = 0
  for (const block of blocks) {
    const next = text ? `${text}\n\n${block}` : block
    if (next.length > maxChars && text) {
      droppedItems += 1
      truncated = true
      continue
    }
    text = next
  }

  return { text, usedItems, droppedItems, truncated }
}
