import { citationsToReferenceNumbers } from './citations'
import type { Draft, DraftSection, PaperTemplate, PaperTemplateSection } from './types'

/**
 * Journal starter templates.
 *
 * These are deliberately conservative skeletons: they compile with a normal
 * TeX Live installation and carry the class, bibliography style and section
 * order most journals expect. Authors must still download the journal's
 * current official class when a publisher requires one.
 */
export interface BuiltinLatexTemplate {
  id: string
  name: string
  journal: string
  category: 'life' | 'general' | 'engineering' | 'chemistry' | 'physics' | 'math' | 'ml' | 'humanities'
  documentClass: string
  classOptions: string
  packages: string[]
  bibStyle: string
  description: string
  sections: { key: string; title: string }[]
}

const STANDARD_SECTIONS = [
  { key: 'abstract', title: 'Abstract' },
  { key: 'introduction', title: 'Introduction' },
  { key: 'methods', title: 'Methods' },
  { key: 'results', title: 'Results' },
  { key: 'discussion', title: 'Discussion' },
  { key: 'conclusion', title: 'Conclusion' }
]

function template(
  id: string,
  name: string,
  journal: string,
  category: BuiltinLatexTemplate['category'],
  documentClass: string,
  classOptions: string,
  packages: string[],
  bibStyle: string,
  description: string,
  sections = STANDARD_SECTIONS
): BuiltinLatexTemplate {
  return { id, name, journal, category, documentClass, classOptions, packages, bibStyle, description, sections }
}

const BASE_PACKAGES = ['amsmath', 'amssymb', 'graphicx', 'booktabs', 'hyperref', 'natbib']

export const LATEX_TEMPLATES: BuiltinLatexTemplate[] = [
  template(
    'nature',
    'Nature 研究论文',
    'Nature',
    'life',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'lineno'],
    'naturemag',
    'Nature 风格的单栏投稿骨架；使用 naturemag 参考文献样式，正式投稿请套用期刊当前模板。',
    [
      { key: 'abstract', title: 'Abstract' },
      { key: 'introduction', title: 'Introduction' },
      { key: 'results', title: 'Results' },
      { key: 'discussion', title: 'Discussion' },
      { key: 'methods', title: 'Methods' },
      { key: 'references', title: 'References' }
    ]
  ),
  template(
    'science',
    'Science 研究论文',
    'Science',
    'general',
    'article',
    '10pt',
    [...BASE_PACKAGES, 'geometry', 'times'],
    'science',
    'Science 风格骨架；摘要与正文分离，参考文献使用 science 样式。'
  ),
  template(
    'cell',
    'Cell 研究论文',
    'Cell',
    'life',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'setspace'],
    'cell',
    'Cell 风格骨架，含 Summary / Introduction / Results / Discussion / STAR Methods。',
    [
      { key: 'abstract', title: 'Summary' },
      { key: 'introduction', title: 'Introduction' },
      { key: 'results', title: 'Results' },
      { key: 'discussion', title: 'Discussion' },
      { key: 'methods', title: 'STAR Methods' }
    ]
  ),
  template(
    'ieee',
    'IEEE 会议 / 期刊',
    'IEEE',
    'engineering',
    'IEEEtran',
    'conference',
    [...BASE_PACKAGES, 'cite', 'amsmath'],
    'IEEEtran',
    'IEEEtran 会议骨架；正式投稿可切换 journal 选项。'
  ),
  template(
    'acm',
    'ACM 会议论文',
    'ACM',
    'engineering',
    'acmart',
    'sigconf',
    [...BASE_PACKAGES, 'balance', 'ccsdesc'],
    'ACM-Reference-Format',
    'acmart sigconf 骨架，含 CCS Concepts / Keywords 位置说明。'
  ),
  template(
    'elsevier',
    'Elsevier 期刊',
    'Elsevier',
    'general',
    'elsarticle',
    'preprint,12pt',
    [...BASE_PACKAGES, 'geometry'],
    'elsarticle-num',
    'elsarticle 骨架，适用于 Elsevier 多数期刊的初稿。'
  ),
  template(
    'springer',
    'Springer 期刊',
    'Springer',
    'general',
    'svjour3',
    'smallextended',
    [...BASE_PACKAGES, 'graphicx'],
    'spbasic',
    'Springer svjour3 骨架；不同期刊可能要求 svjour3 的具体选项。'
  ),
  template(
    'acs',
    'ACS 期刊',
    'ACS',
    'chemistry',
    'achemso',
    '',
    [...BASE_PACKAGES, 'graphicx', 'chemformula'],
    'achemso',
    'achemso 骨架，自动生成 ACS 风格标题与参考文献。'
  ),
  template(
    'rsc',
    'RSC 期刊',
    'Royal Society of Chemistry',
    'chemistry',
    'article',
    '10pt',
    [...BASE_PACKAGES, 'geometry', 'rsc'],
    'rsc',
    'RSC 风格单栏骨架；RSC 类文件需从出版社获取。'
  ),
  template(
    'wiley',
    'Wiley 期刊',
    'Wiley',
    'general',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'mathptmx'],
    'wileyNJD-v2',
    'Wiley 通用骨架；正式投稿使用 Wiley NJD 模板。'
  ),
  template(
    'mdpi',
    'MDPI 期刊',
    'MDPI',
    'general',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'mdpi'],
    'mdpi',
    'MDPI 单栏骨架，含作者信息与开放获取声明位。'
  ),
  template(
    'plos',
    'PLOS ONE',
    'PLOS',
    'life',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'plos'],
    'plos',
    'PLOS 风格骨架；使用 PLOS 官方样式文件可进一步贴合。'
  ),
  template(
    'pnas',
    'PNAS',
    'PNAS',
    'general',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'pnas'],
    'pnas',
    'PNAS 双栏风格骨架，含 Significance Statement 位。',
    [
      { key: 'abstract', title: 'Abstract' },
      { key: 'significance', title: 'Significance' },
      { key: 'introduction', title: 'Introduction' },
      { key: 'results', title: 'Results' },
      { key: 'discussion', title: 'Discussion' },
      { key: 'methods', title: 'Materials and Methods' }
    ]
  ),
  template(
    'neurips',
    'NeurIPS',
    'NeurIPS',
    'ml',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'neurips_2024'],
    'plainnat',
    'NeurIPS 投稿骨架；类文件请使用当年官方 neurips_20xx.sty。'
  ),
  template(
    'icml',
    'ICML',
    'ICML',
    'ml',
    'article',
    '10pt',
    [...BASE_PACKAGES, 'geometry', 'icml2024'],
    'plainnat',
    'ICML 双栏骨架；类文件请使用当年官方 icml_20xx.sty。'
  ),
  template(
    'cvpr',
    'CVPR',
    'CVPR',
    'ml',
    'article',
    '10pt',
    [...BASE_PACKAGES, 'geometry', 'cvpr'],
    'plainnat',
    'CVPR 双栏骨架；正式投稿使用官方 cvpr.sty。'
  ),
  template(
    'acl',
    'ACL / EMNLP',
    'ACL',
    'ml',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'acl'],
    'acl_natbib',
    'ACL 风格骨架，含 Limitations 与 Ethics Statement 位。',
    [
      { key: 'abstract', title: 'Abstract' },
      { key: 'introduction', title: 'Introduction' },
      { key: 'related', title: 'Related Work' },
      { key: 'methods', title: 'Method' },
      { key: 'experiments', title: 'Experiments' },
      { key: 'results', title: 'Results' },
      { key: 'analysis', title: 'Analysis' },
      { key: 'conclusion', title: 'Conclusion' },
      { key: 'limitations', title: 'Limitations' }
    ]
  ),
  template(
    'aps',
    'APS / REVTeX',
    'American Physical Society',
    'physics',
    'revtex4-2',
    'aps,prl,reprint,superscriptaddress',
    [...BASE_PACKAGES, 'bm'],
    'apsrev4-2',
    'REVTeX 4.2 骨架，默认 PRL 风格；可改 prb/prc 等选项。'
  ),
  template(
    'mnras',
    'MNRAS',
    'Monthly Notices of the Royal Astronomical Society',
    'physics',
    'mnras',
    '',
    [...BASE_PACKAGES, 'graphicx'],
    'mnras',
    'MNRAS 骨架；需 mnras.cls。'
  ),
  template(
    'aa',
    'Astronomy & Astrophysics',
    'A&A',
    'physics',
    'aa',
    '',
    [...BASE_PACKAGES, 'graphicx'],
    'aa',
    'A&A 骨架；需 aa.cls。'
  ),
  template(
    'frontiers',
    'Frontiers 期刊',
    'Frontiers',
    'general',
    'article',
    '12pt',
    [...BASE_PACKAGES, 'geometry', 'frontiers'],
    'frontiers',
    'Frontiers 风格骨架；类文件请从出版社获取。'
  ),
  template(
    'bmc',
    'BMC / SpringerOpen',
    'BMC',
    'life',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'bmc'],
    'bmc',
    'BMC 风格骨架，含 Declarations 与伦理声明位。'
  ),
  template(
    'jhep',
    'JHEP',
    'Journal of High Energy Physics',
    'physics',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'jhep'],
    'jhep',
    'JHEP 单栏骨架；使用 JHEP 官方类文件可贴合投稿要求。'
  ),
  template(
    'optica',
    'Optica / OSA',
    'Optica Publishing Group',
    'physics',
    'article',
    '10pt',
    [...BASE_PACKAGES, 'geometry', 'optica'],
    'optica',
    'Optica 双栏风格骨架；正式投稿使用 optica.cls。'
  ),
  template(
    'aas',
    'AAS Journals',
    'American Astronomical Society',
    'physics',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'aastex63'],
    'apj',
    'AAS 期刊骨架；使用 aastex63.cls。'
  ),
  template(
    'generic',
    '通用学术论文',
    'Generic',
    'general',
    'article',
    '11pt',
    [...BASE_PACKAGES, 'geometry', 'setspace'],
    'plainnat',
    '单栏通用骨架，适合预印本、课程论文与学位论文章节。'
  )
]

export const LATEX_TEMPLATE_BY_ID = Object.fromEntries(LATEX_TEMPLATES.map((item) => [item.id, item]))

export function latexTemplateById(id: string | undefined | null): BuiltinLatexTemplate {
  const key = (id ?? '').replace(/^builtin-latex-/, '')
  return (key && LATEX_TEMPLATE_BY_ID[key]) || LATEX_TEMPLATE_BY_ID.generic
}

function escapeLatex(value: string): string {
  return value
    .replace(/\\/g, '\\textbackslash{}')
    .replace(/([%&#_$])/g, '\\$1')
    .replace(/\{/g, '\\{')
    .replace(/\}/g, '\\}')
    .replace(/~/g, '\\textasciitilde{}')
    .replace(/\^/g, '\\textasciicircum{}')
}

/** Convert a small, predictable Markdown subset to LaTeX-safe prose. */
export function markdownToLatex(markdown: string): string {
  const lines = (markdown ?? '').replace(/\r\n/g, '\n').split('\n')
  const out: string[] = []
  let inList = false
  const flushList = () => {
    if (inList) {
      out.push('\\end{itemize}')
      inList = false
    }
  }
  for (const rawLine of lines) {
    const line = rawLine.trimEnd()
    if (/^\s*[-*]\s+/.test(line)) {
      if (!inList) {
        out.push('\\begin{itemize}')
        inList = true
      }
      out.push(`  \\item ${inlineLatex(line.replace(/^\s*[-*]\s+/, ''))}`)
      continue
    }
    flushList()
    if (!line.trim()) {
      out.push('')
      continue
    }
    if (/^#{1,6}\s+/.test(line)) {
      const depth = Math.min(3, (line.match(/^#+/)?.[0].length ?? 1) - 1)
      const command = depth === 0 ? 'section' : depth === 1 ? 'subsection' : 'subsubsection'
      out.push(`\\${command}{${inlineLatex(line.replace(/^#{1,6}\s+/, ''))}}`)
      continue
    }
    out.push(inlineLatex(line))
  }
  flushList()
  return out.join('\n').replace(/\n{3,}/g, '\n\n')
}

function inlineLatex(text: string): string {
  let result = ''
  let rest = text
  while (rest.length) {
    const bold = rest.match(/^\*\*([^*]+)\*\*/)
    if (bold) {
      result += `\\textbf{${escapeLatex(bold[1])}}`
      rest = rest.slice(bold[0].length)
      continue
    }
    const italic = rest.match(/^\*([^*]+)\*/)
    if (italic) {
      result += `\\emph{${escapeLatex(italic[1])}}`
      rest = rest.slice(italic[0].length)
      continue
    }
    const link = rest.match(/^\[([^\]]+)\]\(([^)]+)\)/)
    if (link) {
      result += `\\href{${escapeLatex(link[2])}}{${escapeLatex(link[1])}}`
      rest = rest.slice(link[0].length)
      continue
    }
    const next = rest.search(/[*[]/)
    if (next < 0) {
      result += escapeLatex(rest)
      break
    }
    if (next === 0) {
      result += escapeLatex(rest[0])
      rest = rest.slice(1)
    } else {
      result += escapeLatex(rest.slice(0, next))
      rest = rest.slice(next)
    }
  }
  return result
}

export function latexDocument(
  template: BuiltinLatexTemplate,
  input: {
    title: string
    author?: string
    sections: DraftSection[]
    abstract?: string
    paperCount?: number
  }
): string {
  const abstractSection = input.sections.find((section) =>
    /^(abstract|summary|摘要)$/i.test(section.title.trim())
  )
  const abstract = (input.abstract ?? abstractSection?.content ?? '').trim()
  const body = input.sections
    .filter((section) => section !== abstractSection && section.title.trim())
    .map((section) => {
      const title = section.title.replace(/^\d+[.、]\s*/, '').trim() || 'Section'
      const content = markdownToLatex(
        citationsToReferenceNumbers(section.content, input.paperCount ?? 0)
      ).trim()
      return `\\section{${escapeLatex(title)}}\n${content || '% TODO: write this section'}\n`
    })
    .join('\n')
  const packages = [...new Set(template.packages)].map((pkg) => `\\usepackage{${pkg}}`).join('\n')
  return `% !TEX program = pdflatex
% SciArk journal starter template: ${template.name}
% Review the publisher's current author guidelines before submission.
\\documentclass[${template.classOptions}]{${template.documentClass}}
${packages}
\\geometry{margin=2.5cm}
\\title{${escapeLatex(input.title || 'Untitled manuscript')}}
\\author{${escapeLatex(input.author || 'Author Name')}}
\\date{\\today}
\\begin{document}
\\maketitle
${abstract ? `\\begin{abstract}\n${markdownToLatex(citationsToReferenceNumbers(abstract, input.paperCount ?? 0))}\n\\end{abstract}\n` : ''}
${body}
\\bibliographystyle{${template.bibStyle}}
\\bibliography{references}
\\end{document}
`
}

export function defaultLatexSource(draft: Draft, templateId?: string, paperCount = 0): string {
  const template = latexTemplateById(templateId ?? draft.templateId)
  return latexDocument(template, {
    title: draft.title,
    sections: draft.sections,
    paperCount
  })
}

export function builtinToPaperTemplate(template: BuiltinLatexTemplate, projectId: string): PaperTemplate {
  const stamp = new Date().toISOString()
  const sections: PaperTemplateSection[] = template.sections.map((section) => ({
    key: section.key,
    title: section.title,
    level: section.key === 'abstract' ? 2 : 1,
    content: ''
  }))
  return {
    id: `builtin-latex-${template.id}`,
    projectId,
    name: `LaTeX · ${template.name}`,
    fileName: `${template.id}.tex`,
    format: 'tex',
    title: template.name,
    sections,
    createdAt: stamp,
    updatedAt: stamp
  }
}

/** Extract simple LaTeX section titles/content for the structured outline. */
export function latexToSections(source: string): DraftSection[] {
  const text = source.replace(/\r\n/g, '\n')
  const matches = [...text.matchAll(/\\section\*?\{([^}]*)\}/g)]
  if (!matches.length) return []
  return matches.map((match, index) => {
    const start = (match.index ?? 0) + match[0].length
    const end = matches[index + 1]?.index ?? text.indexOf('\\bibliographystyle', start)
    const content = text.slice(start, end > start ? end : undefined).trim()
    return {
      key: `latex-${index + 1}`,
      title: match[1].trim(),
      content,
      wordCount: content.replace(/\s+/g, '').length
    }
  })
}