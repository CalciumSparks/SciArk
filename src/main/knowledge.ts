import type { KnowledgeHit } from '../shared/types'
import type { SciArkDB } from './db'

/**
 * Local hybrid retrieval.
 *
 * - lexical: BM25 over latin words and CJK 2–4 grams;
 * - vector: a hashed bag-of-terms embedding (256 dims) with IDF weighting,
 *   compared by cosine similarity. This is a genuine vector-space index, but it
 *   is *not* a neural embedding: it captures term co-occurrence, not learned
 *   semantics. Query expansion (optional, via the editor agent) is what brings
 *   synonyms into the vector when no local embedding model is available.
 */

interface Document {
  id: string
  type: KnowledgeHit['type']
  title: string
  content: string
  tags?: string[]
  updatedAt: string
}

const DIMENSIONS = 256
const MAX_DOC_CHARS = 120_000
const TYPE_WEIGHT: Record<string, number> = {
  paper: 1.15,
  workflow: 1.1,
  note: 1.05,
  draft: 1,
  experiment: 0.95,
  dataset: 0.9,
  chart: 0.9
}

function tokenize(text: string): string[] {
  const normalized = text.toLowerCase().replace(/[^\p{L}\p{N}\s]/gu, ' ')
  const latin = normalized.split(/\s+/).filter((token) => token.length > 1)
  const cjk = Array.from(normalized.matchAll(/[\u3400-\u9fff]+/g)).flatMap((match) => {
    const text = match[0]
    const grams: string[] = []
    for (let size = 2; size <= Math.min(4, text.length); size++) {
      for (let i = 0; i <= text.length - size; i++) grams.push(text.slice(i, i + size))
    }
    return grams
  })
  return [...latin, ...cjk].filter(Boolean)
}

function fnv1a(value: string, seed = 0x811c9dc5): number {
  let hash = seed >>> 0
  for (let i = 0; i < value.length; i++) {
    hash ^= value.charCodeAt(i)
    hash = Math.imul(hash, 0x01000193) >>> 0
  }
  return hash >>> 0
}

function termCounts(tokens: string[]): Map<string, number> {
  const counts = new Map<string, number>()
  for (const token of tokens) counts.set(token, (counts.get(token) ?? 0) + 1)
  return counts
}

function buildVector(counts: Map<string, number>, idf: Map<string, number>): Float32Array {
  const vector = new Float32Array(DIMENSIONS)
  for (const [term, count] of counts) {
    const weight = (idf.get(term) ?? 1) * (1 + Math.log(1 + count))
    const index = fnv1a(term) % DIMENSIONS
    const sign = fnv1a(term, 0x9e3779b1) % 2 === 0 ? 1 : -1
    vector[index] += sign * weight
  }
  let norm = 0
  for (let i = 0; i < DIMENSIONS; i++) norm += vector[i] * vector[i]
  norm = Math.sqrt(norm)
  if (norm > 0) for (let i = 0; i < DIMENSIONS; i++) vector[i] /= norm
  return vector
}

function cosine(a: Float32Array, b: Float32Array): number {
  let dot = 0
  for (let i = 0; i < DIMENSIONS; i++) dot += a[i] * b[i]
  return Math.max(0, Math.min(1, dot))
}

function buildExcerpt(content: string, tokens: string[], query: string): string {
  const clean = content.replace(/\s+/g, ' ').trim()
  if (!clean) return ''
  const lower = clean.toLowerCase()
  let best = -1
  for (const token of [query.toLowerCase(), ...tokens]) {
    if (!token) continue
    const idx = lower.indexOf(token)
    if (idx >= 0 && (best < 0 || idx < best)) best = idx
  }
  if (best < 0) return clean.slice(0, 320)
  const start = Math.max(0, best - 100)
  const end = Math.min(clean.length, best + 340)
  return `${start > 0 ? '…' : ''}${clean.slice(start, end)}${end < clean.length ? '…' : ''}`
}

export function searchKnowledge(
  db: SciArkDB,
  projectId: string,
  query: string,
  options: { expandedTerms?: string[]; limit?: number } = {}
): { hits: KnowledgeHit[]; tookMs: number; indexSize: number; mode: string } {
  const started = performance.now()
  const papers = db.listPapers(projectId)
  const notes = db.listNotes(projectId)
  const datasets = db.listDatasets(projectId)
  const charts = db.listCharts(projectId)
  const experiments = db.listExperiments(projectId)
  const drafts = db.listDrafts(projectId)
  const workflows = db.listWorkflows(projectId)

  const documents: Document[] = [
    ...papers.map((paper) => ({
      id: paper.id,
      type: 'paper' as const,
      title: paper.title,
      content: [paper.abstract, paper.notes, paper.tags.join(' '), paper.fullText].filter(Boolean).join('\n'),
      tags: paper.tags,
      updatedAt: paper.updatedAt
    })),
    ...notes.map((note) => ({
      id: note.id,
      type: 'note' as const,
      title: note.title,
      content: note.content,
      tags: note.tags,
      updatedAt: note.updatedAt
    })),
    ...datasets.map((dataset) => ({
      id: dataset.id,
      type: 'dataset' as const,
      title: dataset.name,
      content: `数据集 ${dataset.name}，${dataset.rowCount} 行，列：${dataset.columns.map((column) => `${column.name}(${column.type})`).join('、')}`,
      updatedAt: dataset.updatedAt
    })),
    ...charts.map((chart) => ({
      id: chart.id,
      type: 'chart' as const,
      title: chart.title,
      content: `${chart.caption}\n图表类型：${chart.chartType}`,
      updatedAt: chart.updatedAt
    })),
    ...experiments.map((experiment) => ({
      id: experiment.id,
      type: 'experiment' as const,
      title: experiment.title,
      content: [experiment.summary, experiment.hypothesis, experiment.designType, experiment.analysisPlan.join(' '), experiment.sections.map((section) => section.content).join(' ')].join('\n'),
      updatedAt: experiment.updatedAt
    })),
    ...drafts.map((draft) => ({
      id: draft.id,
      type: 'draft' as const,
      title: `文稿：${draft.title}`,
      content: draft.sections.map((section) => `${section.title}\n${section.content}`).join('\n'),
      updatedAt: draft.updatedAt
    })),
    ...workflows
      .filter((workflow) => workflow.output || workflow.steps.some((step) => step.output))
      .map((workflow) => ({
        id: workflow.id,
        type: 'workflow' as const,
        title: workflow.title,
        content: [workflow.output, ...workflow.steps.map((step) => step.output ?? '')].filter(Boolean).join('\n\n'),
        updatedAt: workflow.updatedAt
      }))
  ]

  const trimmed = query.trim()
  if (!trimmed) return { hits: [], tookMs: 0, indexSize: documents.length, mode: 'hybrid' }

  const expanded = (options.expandedTerms ?? []).map((term) => term.trim()).filter(Boolean).slice(0, 30)
  const queryTokens = [...tokenize(trimmed), ...expanded.flatMap((term) => tokenize(term))]
  const queryCounts = termCounts(queryTokens)

  const entries = documents.map((doc) => {
    const body = doc.content.slice(0, MAX_DOC_CHARS)
    const bodyCounts = termCounts(tokenize(body))
    const titleCounts = termCounts(tokenize(doc.title))
    const tagCounts = termCounts(tokenize((doc.tags ?? []).join(' ')))
    const counts = new Map(bodyCounts)
    for (const [term, count] of titleCounts) counts.set(term, (counts.get(term) ?? 0) + count * 3)
    for (const [term, count] of tagCounts) counts.set(term, (counts.get(term) ?? 0) + count * 2)
    return { doc, counts, length: [...counts.values()].reduce((sum, count) => sum + count, 0) }
  })

  const documentFrequency = new Map<string, number>()
  for (const entry of entries) {
    for (const term of entry.counts.keys()) documentFrequency.set(term, (documentFrequency.get(term) ?? 0) + 1)
  }
  const total = Math.max(1, entries.length)
  const idf = new Map<string, number>()
  for (const [term, frequency] of documentFrequency) {
    idf.set(term, Math.log(1 + (total - frequency + 0.5) / (frequency + 0.5)))
  }

  const averageLength = entries.reduce((sum, entry) => sum + entry.length, 0) / total || 1
  const queryVector = buildVector(queryCounts, idf)
  const k1 = 1.3
  const b = 0.75

  const scored: KnowledgeHit[] = []
  for (const entry of entries) {
    let lexical = 0
    let matched = 0
    for (const [term, qCount] of queryCounts) {
      const tf = entry.counts.get(term)
      if (!tf) continue
      matched++
      const weight = idf.get(term) ?? 0
      lexical += qCount * weight * ((tf * (k1 + 1)) / (tf + k1 * (1 - b + (b * entry.length) / averageLength)))
    }
    const docVector = buildVector(entry.counts, idf)
    const vector = cosine(queryVector, docVector)
    if (lexical <= 0 && vector <= 0.02) continue
    scored.push({
      id: entry.doc.id,
      type: entry.doc.type,
      title: entry.doc.title,
      excerpt: buildExcerpt(entry.doc.content, queryTokens, trimmed),
      score: 0,
      sourceId: entry.doc.id,
      lexical,
      vector,
      matchedTerms: [...queryCounts.keys()].filter((term) => entry.counts.has(term)).slice(0, 6)
    })
  }

  const maxLexical = Math.max(...scored.map((hit) => hit.lexical ?? 0), 1e-9)
  for (const hit of scored) {
    const lexicalNorm = (hit.lexical ?? 0) / maxLexical
    const hybrid = 0.6 * lexicalNorm + 0.4 * (hit.vector ?? 0)
    hit.score = Number((hybrid * (TYPE_WEIGHT[hit.type] ?? 1) * 100).toFixed(2))
  }
  scored.sort((a, b) => b.score - a.score)

  return {
    hits: scored.slice(0, options.limit ?? 8),
    tookMs: Math.round(performance.now() - started),
    indexSize: documents.length,
    mode: expanded.length ? 'hybrid+expansion' : 'hybrid'
  }
}
