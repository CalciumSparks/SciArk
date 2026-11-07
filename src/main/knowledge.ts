import type { KnowledgeHit } from '../shared/types'
import type { SciArkDB } from './db'

interface Document {
  id: string
  type: KnowledgeHit['type']
  title: string
  content: string
  tags?: string[]
  updatedAt: string
}

function tokenize(query: string): string[] {
  const normalized = query.toLowerCase().replace(/[^\p{L}\p{N}\s]/gu, ' ')
  const latin = normalized.split(/\s+/).filter((t) => t.length > 1)
  const cjk = Array.from(normalized.matchAll(/[\u3400-\u9fff]+/g)).flatMap((match) => {
    const text = match[0]
    const grams: string[] = []
    for (let size = 2; size <= Math.min(4, text.length); size++) {
      for (let i = 0; i <= text.length - size; i++) grams.push(text.slice(i, i + size))
    }
    return grams
  })
  return Array.from(new Set([...latin, ...cjk])).filter(Boolean).slice(0, 80)
}

function countOccurrences(text: string, token: string): number {
  if (!token) return 0
  let count = 0
  let index = 0
  while ((index = text.indexOf(token, index)) !== -1) {
    count++
    index += token.length
    if (count > 50) break
  }
  return count
}

function buildExcerpt(content: string, tokens: string[], query: string): string {
  const clean = content.replace(/\s+/g, ' ').trim()
  if (!clean) return ''
  const lower = clean.toLowerCase()
  let best = -1
  for (const token of [query.toLowerCase(), ...tokens]) {
    const idx = lower.indexOf(token)
    if (idx >= 0 && (best < 0 || idx < best)) best = idx
  }
  if (best < 0) return clean.slice(0, 320)
  const start = Math.max(0, best - 100)
  const end = Math.min(clean.length, best + 340)
  return `${start > 0 ? '…' : ''}${clean.slice(start, end)}${end < clean.length ? '…' : ''}`
}

export function searchKnowledge(db: SciArkDB, projectId: string, query: string): { hits: KnowledgeHit[]; tookMs: number; indexSize: number } {
  const started = performance.now()
  const papers = db.listPapers(projectId)
  const notes = db.listNotes(projectId)
  const datasets = db.listDatasets(projectId)
  const charts = db.listCharts(projectId)
  const experiments = db.listExperiments(projectId)
  const drafts = db.listDrafts(projectId)
  const workflows = db.listWorkflows(projectId)

  const documents: Document[] = [
    ...papers.map((p) => ({
      id: p.id,
      type: 'paper' as const,
      title: p.title,
      content: [p.abstract, p.notes, p.tags.join(' '), p.fullText].filter(Boolean).join('\n'),
      tags: p.tags,
      updatedAt: p.updatedAt
    })),
    ...notes.map((n) => ({
      id: n.id,
      type: 'note' as const,
      title: n.title,
      content: n.content,
      tags: n.tags,
      updatedAt: n.updatedAt
    })),
    ...datasets.map((d) => ({
      id: d.id,
      type: 'dataset' as const,
      title: d.name,
      content: `数据集 ${d.name}，${d.rowCount} 行，列：${d.columns.map((c) => `${c.name}(${c.type})`).join('、')}`,
      updatedAt: d.updatedAt
    })),
    ...charts.map((c) => ({
      id: c.id,
      type: 'chart' as const,
      title: c.title,
      content: `${c.caption}\n图表类型：${c.chartType}`,
      updatedAt: c.updatedAt
    })),
    ...experiments.map((e) => ({
      id: e.id,
      type: 'experiment' as const,
      title: e.title,
      content: [e.summary, e.hypothesis, e.designType, e.analysisPlan.join(' '), e.sections.map((s) => s.content).join(' ')].join('\n'),
      updatedAt: e.updatedAt
    })),
    ...drafts.map((d) => ({
      id: d.id,
      type: 'draft' as const,
      title: `文稿：${d.title}`,
      content: d.sections.map((s) => `${s.title}\n${s.content}`).join('\n'),
      updatedAt: d.updatedAt
    })),
    ...workflows
      .filter((workflow) => workflow.output || workflow.steps.some((step) => step.output))
      .map((workflow) => ({
        id: workflow.id,
        type: 'workflow' as const,
        title: workflow.title,
        content: [
          workflow.output,
          ...workflow.steps.map((step) => step.output ?? '')
        ]
          .filter(Boolean)
          .join('\n\n'),
        updatedAt: workflow.updatedAt
      }))
  ]

  const trimmed = query.trim()
  if (!trimmed) return { hits: [], tookMs: 0, indexSize: documents.length }
  const tokens = tokenize(trimmed)
  const lowerQuery = trimmed.toLowerCase()
  const scored: KnowledgeHit[] = []
  const typeWeight: Record<string, number> = {
    paper: 4,
    workflow: 4,
    note: 3,
    draft: 2,
    experiment: 1,
    dataset: 0,
    chart: 0
  }
  for (const doc of documents) {
    const title = doc.title.toLowerCase()
    const content = doc.content.toLowerCase()
    const tags = (doc.tags ?? []).join(' ').toLowerCase()
    let score = typeWeight[doc.type] ?? 0
    for (const token of tokens) {
      score += countOccurrences(title, token) * 5
      score += countOccurrences(tags, token) * 3
      score += Math.min(12, countOccurrences(content, token)) * 1
    }
    if (lowerQuery.length > 2 && content.includes(lowerQuery)) score += 8
    if (score > 0) {
      scored.push({
        id: doc.id,
        type: doc.type,
        title: doc.title,
        excerpt: buildExcerpt(doc.content, tokens, trimmed),
        score,
        sourceId: doc.id
      })
    }
  }
  scored.sort((a, b) => b.score - a.score)
  return {
    hits: scored.slice(0, 8),
    tookMs: Math.round(performance.now() - started),
    indexSize: documents.length
  }
}
