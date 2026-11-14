import type { SciArkDB } from './db'

function clip(text: string, max: number): string {
  const value = (text ?? '').replace(/\s+/g, ' ').trim()
  return value.length > max ? `${value.slice(0, max)}…` : value
}

function jsonBrief(value: unknown, max = 320): string {
  try {
    return clip(JSON.stringify(value), max)
  } catch {
    return ''
  }
}

export interface EvidenceOptions {
  paperLimit?: number
  noteLimit?: number
  analysisLimit?: number
  chartLimit?: number
  draftLimit?: number
  maxChars?: number
}

/** Compact, citation-friendly project evidence used by cluster / manuscript services. */
export function buildProjectEvidence(
  db: SciArkDB,
  projectId: string,
  options: EvidenceOptions = {}
): string {
  const project = db.getProject(projectId)
  if (!project) throw new Error('当前没有打开的课题。')
  const paperLimit = options.paperLimit ?? 14
  const noteLimit = options.noteLimit ?? 8
  const analysisLimit = options.analysisLimit ?? 6
  const chartLimit = options.chartLimit ?? 6
  const draftLimit = options.draftLimit ?? 2
  const maxChars = options.maxChars ?? 26_000
  const parts: string[] = []
  parts.push(`# 课题\n标题：${project.title}\n研究问题：${project.question || '未填写'}\n领域：${project.field || '未填写'}\n类型：${project.researchType || '未设置'}\n阶段：${project.stage || '未设置'}`)

  const papers = db.listPapers(projectId).slice(0, paperLimit)
  if (papers.length) {
    parts.push(
      `# 文献（共 ${papers.length} 篇列入证据包）\n` +
        papers
          .map(
            (paper, index) =>
              `[P${index + 1}] ${paper.title}${paper.year ? ` (${paper.year})` : ''}${paper.venue ? ` · ${paper.venue}` : ''}\n${clip(paper.abstract || paper.notes || '（无摘要）', 620)}`
          )
          .join('\n\n')
    )
  }

  const notes = db.listNotes(projectId).slice(0, noteLimit)
  if (notes.length) {
    parts.push(
      `# 知识库笔记\n` +
        notes.map((note) => `- ${note.title}：${clip(note.content, 520)}`).join('\n')
    )
  }

  const analyses = db.listAnalyses(projectId).slice(0, analysisLimit)
  if (analyses.length) {
    parts.push(
      `# 数据分析\n` +
        analyses
          .map((item) => `- ${item.title}（${item.kind}）：${jsonBrief(item.results, 360)}`)
          .join('\n')
    )
  }

  const charts = db.listCharts(projectId).slice(0, chartLimit)
  if (charts.length) {
    parts.push(
      `# 图表\n` + charts.map((chart) => `- ${chart.title}：${clip(chart.caption ?? '', 220)}`).join('\n')
    )
  }

  const drafts = db.listDrafts(projectId).slice(0, draftLimit)
  if (drafts.length) {
    parts.push(
      `# 已有文稿\n` +
        drafts
          .map(
            (draft) =>
              `## ${draft.title}\n` +
              draft.sections
                .filter((section) => section.content?.trim())
                .map((section) => `### ${section.title}\n${clip(section.content, 900)}`)
                .join('\n')
          )
          .join('\n')
    )
  }

  const text = parts.join('\n\n')
  return text.length > maxChars ? `${text.slice(0, maxChars)}\n\n（证据包已按上限截断）` : text
}
