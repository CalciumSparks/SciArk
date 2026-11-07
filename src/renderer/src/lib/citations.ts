import type { Paper } from '@shared/types'

function authorsGbt(authors: string[], limit = 3): string {
  if (!authors.length) return '佚名'
  if (authors.length <= limit) return authors.join(', ')
  return `${authors.slice(0, limit).join(', ')}, 等`
}

function clean(value: string): string {
  return value.replace(/\s+/g, ' ').trim()
}

export function formatGbtReference(paper: Paper): string {
  const authors = authorsGbt(paper.authors)
  const title = clean(paper.title)
  const venue = clean(paper.venue)
  const year = paper.year ? String(paper.year) : 'n.d.'
  const type = paper.source === 'arxiv' ? 'A' : venue ? 'J' : 'Z'
  const parts = [`${authors}. ${title}[${type}]`]
  if (venue) parts.push(venue)
  parts.push(year)
  if (paper.doi) parts.push(`DOI: ${paper.doi}`)
  else if (paper.url) parts.push(paper.url)
  return `${parts.join('. ')}.`.replace(/\.\./g, '.')
}

export function formatApaReference(paper: Paper): string {
  const authors = paper.authors.length
    ? paper.authors
        .slice(0, 20)
        .map((name) => {
          const parts = name.trim().split(/\s+/)
          if (parts.length === 1) return parts[0]
          const family = parts[parts.length - 1]
          const initials = parts
            .slice(0, -1)
            .map((p) => `${p[0] ?? ''}.`)
            .join(' ')
          return `${family}, ${initials}`
        })
        .join(', ')
    : '佚名'
  return `${authors} (${paper.year ?? 'n.d.'}). ${clean(paper.title)}. ${clean(paper.venue) || ''}${paper.doi ? ` https://doi.org/${paper.doi}` : ''}`.trim()
}

export function formatCitationList(papers: Paper[], style: 'gbt' | 'apa' = 'gbt'): string {
  return papers
    .map((paper, index) => {
      const ref = style === 'gbt' ? formatGbtReference(paper) : formatApaReference(paper)
      return `[${index + 1}] ${ref}`
    })
    .join('\n')
}

export function referenceKeys(papers: Paper[]): string {
  return papers
    .map((paper, index) => `[P${index + 1}] ${formatGbtReference(paper)}`)
    .join('\n')
}
