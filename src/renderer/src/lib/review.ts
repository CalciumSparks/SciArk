import type { LiteratureMatrix } from '@shared/validation'
import type { Paper } from '@shared/types'

export function matrixToMarkdown(matrix: LiteratureMatrix, papers: Paper[]): string {
  const titleFor = (label: string): string => {
    const match = label.match(/P(\d+)/i)
    if (!match) return label
    const index = Number(match[1]) - 1
    return papers[index]?.title ?? label
  }
  const parts: string[] = []
  if (matrix.scope) {
    parts.push(`### 证据范围\n\n${matrix.scope}`)
  }
  if (matrix.themes.length) {
    parts.push('### 主题综合')
    for (const theme of matrix.themes) {
      const evidence = theme.evidence
        .map((e) => `  - ${e.paper} · ${titleFor(e.paper)}：${e.finding}`)
        .join('\n')
      parts.push(`#### ${theme.title}\n\n${theme.claim}${theme.tension ? `\n\n**冲突与边界：** ${theme.tension}` : ''}\n\n${evidence}`)
    }
  }
  if (matrix.methods.length) {
    parts.push('### 方法与样本对照')
    parts.push('| 文献 | 设计 | 样本 | 测量 | 分析 | 限制 |')
    parts.push('| --- | --- | --- | --- | --- | --- |')
    for (const m of matrix.methods) {
      parts.push(
        `| ${m.paper} | ${escapeTable(m.design)} | ${escapeTable(m.sample)} | ${escapeTable(m.measures)} | ${escapeTable(m.analysis)} | ${escapeTable(m.limitations)} |`
      )
    }
  }
  if (matrix.gaps.length) {
    parts.push('### 研究空白与机会')
    for (const gap of matrix.gaps) {
      parts.push(`- **${gap.gap}**（依据：${gap.why}）\n  - 可执行机会：${gap.opportunity}`)
    }
  }
  if (matrix.qualityNotes.length) {
    parts.push('### 证据强度提示')
    for (const note of matrix.qualityNotes) parts.push(`- ${note}`)
  }
  if (matrix.caveats.length) {
    parts.push('### 综述边界')
    for (const caveat of matrix.caveats) parts.push(`- ${caveat}`)
  }
  return parts.join('\n\n')
}

function escapeTable(value: string): string {
  return (value || '—').replace(/\|/g, '\\|').replace(/\n/g, ' ')
}

export function extractReviewReferences(text: string): string[] {
  const found = text.match(/\[P\d+\]/g) ?? []
  return Array.from(new Set(found))
}

export function buildReviewExport(input: {
  title: string
  question: string
  review: string
  matrixMarkdown: string
  critique: string
  papers: Paper[]
}): string {
  const references = input.papers
    .map((paper, index) => `[P${index + 1}] ${paper.authors.join(', ') || '佚名'}. ${paper.title}[J]. ${paper.venue || '未注明来源'}, ${paper.year ?? 'n.d.'}${paper.doi ? `. DOI: ${paper.doi}` : ''}.`)
    .join('\n')
  return `# ${input.title}

> 研究问题：${input.question}
> 生成于 ${new Date().toLocaleString('zh-CN')} · AI 辅助草稿，事实、引文与页码需研究者逐条核验。

## 文献综述

${input.review}

## 附：证据矩阵

${input.matrixMarkdown}

## 附：同行审读意见

${input.critique || '未运行审读。'}

## 本次使用的文献

${references}
`
}
