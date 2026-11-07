import type { PaperTemplateFormat, PaperTemplateSection, TemplateSlot } from './types'

export interface ParsedTemplateFile {
  fileName: string
  format: PaperTemplateFormat
  title: string
  sections: PaperTemplateSection[]
  slots: TemplateSlot[]
  warnings: string[]
}

export interface TemplateBlock {
  text: string
  level: number | null
  titleLike?: boolean
}

const MAX_SECTIONS = 40
const MAX_CONTENT = 60_000

const KNOWN_SECTIONS = [
  '摘要', 'abstract', '关键词', 'keywords',
  '引言', 'introduction', '背景', 'background',
  '文献综述', 'literature review', 'related work', '研究现状',
  '方法', '方法学', 'materials and methods', 'methods', 'methodology',
  '结果', 'results', '发现', 'findings',
  '讨论', 'discussion',
  '结论', 'conclusions', 'conclusion',
  '参考文献', 'references', 'bibliography',
  '附录', 'appendix', '致谢', 'acknowledgements', 'acknowledgments'
]

const KEY_MAP: { test: RegExp; key: string }[] = [
  { test: /^(?:摘\s*要|abstract)$/i, key: 'abstract' },
  { test: /^(?:关键词|keywords?)$/i, key: 'keywords' },
  { test: /^(?:引\s*言|introduction|背景|background)$/i, key: 'introduction' },
  { test: /^(?:文献综述|综述|literature review|related work|研究现状|理论基础)$/i, key: 'literature' },
  { test: /^(?:方\s*法|方法学|materials? and methods?|methods?|methodology)$/i, key: 'methods' },
  { test: /^(?:结\s*果|results?|findings?)$/i, key: 'results' },
  { test: /^(?:讨\s*论|discussion)$/i, key: 'discussion' },
  { test: /^(?:结\s*论|conclusions?)$/i, key: 'conclusion' },
  { test: /^(?:参考文献|references?|bibliography)$/i, key: 'references' },
  { test: /^(?:致\s*谢|acknowledgements?|acknowledgments?)$/i, key: 'acknowledgements' },
  { test: /^(?:附\s*录|appendix)$/i, key: 'appendix' }
]

export function cleanSectionTitle(value: string): string {
  return value
    .replace(/\s+/g, ' ')
    .replace(/^[\s"'“”‘’《》]+|[\s"'“”‘’《》]+$/g, '')
    .replace(/^(?:\d+(?:\.\d+)*[.、)）]|[一二三四五六七八九十百]+[、.．])\s*/u, '')
    .trim()
    .slice(0, 100)
}

function normalizedTitle(value: string): string {
  return cleanSectionTitle(value)
    .toLowerCase()
    .replace(/[\s:：·\-—_/\\]+/g, '')
    .replace(/[（）()【】[\]]/g, '')
}

export function sectionKeyForTitle(title: string, index: number): string {
  const cleaned = cleanSectionTitle(title)
  const known = KEY_MAP.find((entry) => entry.test.test(cleaned))
  if (known) return known.key
  const ascii = cleaned
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
  return ascii ? `tpl-${ascii}` : `tpl-${index + 1}`
}

function isKnownSection(title: string): boolean {
  const normalized = normalizedTitle(title)
  return KNOWN_SECTIONS.some((known) => normalizedTitle(known) === normalized || normalized.startsWith(normalizedTitle(known)))
}

export function templateNameFromFile(fileName: string): string {
  return fileName.replace(/\.[^.]+$/, '').replace(/[_-]+/g, ' ').trim().slice(0, 100) || '未命名模板'
}

export function detectTemplateFormat(fileName: string): PaperTemplateFormat | null {
  const extension = fileName.toLowerCase().match(/\.([a-z0-9]+)$/)?.[1]
  if (extension === 'docx') return 'docx'
  if (extension === 'tex') return 'tex'
  if (extension === 'typ') return 'typ'
  if (extension === 'md' || extension === 'markdown' || extension === 'mdown') return 'md'
  return null
}

function uniqueKey(base: string, used: Set<string>, index: number): string {
  let key = base || `tpl-${index + 1}`
  let suffix = 2
  while (used.has(key)) {
    key = `${base}-${suffix}`
    suffix += 1
  }
  used.add(key)
  return key
}

function blockContent(blocks: TemplateBlock[], format: PaperTemplateFormat): string {
  const lines: string[] = []
  for (const block of blocks) {
    if (!block.text.trim()) continue
    if (block.level) {
      if (format === 'md') lines.push(`${'#'.repeat(Math.min(6, block.level + 1))} ${block.text.trim()}`)
      else lines.push(block.text.trim())
    } else {
      lines.push(block.text.trim())
    }
  }
  return lines.join('\n\n').replace(/\n{3,}/g, '\n\n').trim().slice(0, MAX_CONTENT)
}

function slotCaption(value: string): string {
  return value.replace(/^[\s:：.、\-—|]+|[\s。；;]+$/g, '').replace(/[*_`]/g, '').trim().slice(0, 220)
}

/**
 * Detect explicit figure/table placeholders. A mere mention of “图 1” inside a
 * paragraph is not enough; we require a marker-shaped line, image syntax, an
 * environment block, or a bracketed placeholder. This keeps chart planning
 * conservative instead of inventing figure slots.
 */
export function detectTemplateSlots(sections: PaperTemplateSection[]): TemplateSlot[] {
  const slots: TemplateSlot[] = []
  const seen = new Set<string>()
  for (const [sectionIndex, section] of sections.entries()) {
    const content = section.content
    const candidates: { kind: 'figure' | 'table'; marker: string; caption: string; key: string }[] = []
    const push = (kind: 'figure' | 'table', marker: string, caption: string): void => {
      const normalized = marker.replace(/\s+/g, ' ').trim()
      const number = normalized.match(/(?:图|表|figure|fig\.?|table)\s*(\d+)/i)?.[1]
      const key = number ? `${kind}:${number}` : `${kind}:${normalized.toLowerCase()}`
      if (!normalized || seen.has(key)) return
      seen.add(key)
      candidates.push({ kind, marker: normalized.slice(0, 180), caption: slotCaption(caption), key })
    }

    for (const match of content.matchAll(/!\[([^\]]*)\]\(([^)\n]+)\)/g)) {
      push('figure', match[0], match[1] || match[2])
    }
    for (const match of content.matchAll(/\\begin\{(figure|table)\*?\}([\s\S]*?)\\end\{\1\*?\}/gi)) {
      const caption = match[2].match(/\\caption\s*\{([^{}]*(?:\{[^{}]*\}[^{}]*)*)\}/i)?.[1] ?? ''
      push(match[1].toLowerCase() === 'table' ? 'table' : 'figure', match[0].slice(0, 180), caption)
    }
    for (const match of content.matchAll(/^[>\s*_`]*((?:图|表|figure|fig\.?|table)\s*\d+)[^\n]{0,140}$/gim)) {
      const marker = match[1]
      const kind: 'figure' | 'table' = /^(?:表|table)/i.test(marker) ? 'table' : 'figure'
      const rest = match[0].replace(/^[>\s*_`]*/g, '').replace(/^(?:图|表|figure|fig\.?|table)\s*\d+/i, '')
      push(kind, marker + rest.slice(0, 80), rest)
    }
    for (const match of content.matchAll(/[\[【(（]\s*((?:图|表|figure|fig\.?|table)\s*\d+[^\]】)）]*?)[\]】)）]/gi)) {
      const marker = match[1]
      const kind: 'figure' | 'table' = /^(?:表|table)/i.test(marker) ? 'table' : 'figure'
      push(kind, match[0], marker)
    }
    for (const match of content.matchAll(/#(?:figure|table)\s*\(/g)) {
      push(match[0].includes('table') ? 'table' : 'figure', match[0], '')
    }

    for (const [slotIndex, candidate] of candidates.entries()) {
      slots.push({
        id: `slot-${sectionIndex + 1}-${slotIndex + 1}`,
        sectionKey: section.key,
        sectionTitle: section.title,
        kind: candidate.kind,
        marker: candidate.marker,
        caption: candidate.caption
      })
      if (slots.length >= 80) return slots
    }
  }
  return slots
}

/**
 * Convert a document with heading blocks into a flat set of editable sections.
 * - A Title-style block is treated as the document title.
 * - A first H1 followed by deeper headings is treated as the title.
 * - Otherwise the first H1 stays a section so templates such as `# 摘要` work.
 */
export function buildTemplateFromBlocks(input: {
  fileName: string
  format: PaperTemplateFormat
  blocks: TemplateBlock[]
  fallbackTitle?: string
  warnings?: string[]
}): ParsedTemplateFile {
  const blocks = input.blocks.filter((block) => block.text.trim()).slice(0, 3000)
  const warnings = [...(input.warnings ?? [])]
  const explicitTitle = blocks.find((block) => block.titleLike && block.level)
  const headings = blocks.filter((block) => block.level && block.level > 0 && !block.titleLike)
  let title = cleanSectionTitle(explicitTitle?.text ?? '') || cleanSectionTitle(input.fallbackTitle ?? '') || templateNameFromFile(input.fileName)
  let sectionHeadings = headings

  if (!explicitTitle && headings.length >= 2 && (headings[0].level ?? 0) === 1 && (headings[1].level ?? 0) > 1 && !isKnownSection(headings[0].text)) {
    title = cleanSectionTitle(headings[0].text) || title
    sectionHeadings = headings.slice(1)
  }

  if (!sectionHeadings.length) {
    const body = blocks
      .filter((block) => !explicitTitle || block !== explicitTitle)
      .filter((block) => !(block.level && block.level > 0 && block.text === title))
    const content = blockContent(body, input.format)
    if (!content) {
      warnings.push('没有检测到可导入的正文或标题。模板需要一个标题或至少一段正文。')
    }
    return {
      fileName: input.fileName,
      format: input.format,
      title,
      sections: content
        ? [{ key: 'main', title: '正文', level: 1, content }]
        : [],
      slots: [],
      warnings
    }
  }

  const topLevel = Math.min(...sectionHeadings.map((heading) => heading.level ?? 1))
  const topHeadings = sectionHeadings.filter((heading) => (heading.level ?? 1) === topLevel)
  const firstIndex = blocks.indexOf(topHeadings[0])
  const preamble = firstIndex > 0
    ? blocks.slice(0, firstIndex).filter((block) => !block.titleLike && block.text !== title && !block.level)
    : []

  const sections: PaperTemplateSection[] = []
  const used = new Set<string>()
  const titleIndex = new Map(topHeadings.map((heading) => [heading, sections.length + (preamble.length ? 1 : 0)]))

  if (preamble.length) {
    const content = blockContent(preamble, input.format)
    if (content) sections.push({ key: uniqueKey('preface', used, 0), title: '前置内容', level: 1, content })
  }

  for (const [index, heading] of topHeadings.entries()) {
    const headingPosition = blocks.indexOf(heading)
    const nextTop = topHeadings[index + 1]
    const nextPosition = nextTop ? blocks.indexOf(nextTop) : blocks.length
    const body = blocks.slice(headingPosition + 1, nextPosition)
    const cleaned = cleanSectionTitle(heading.text ?? '')
    if (!cleaned) continue
    sections.push({
      key: uniqueKey(sectionKeyForTitle(cleaned, titleIndex.get(heading) ?? index), used, index),
      title: cleaned,
      level: 1,
      content: blockContent(body, input.format)
    })
  }

  if (!sections.length) {
    warnings.push('标题层级无法形成章节，已退化为单节正文。')
    return {
      fileName: input.fileName,
      format: input.format,
      title,
      sections: [{ key: 'main', title: '正文', level: 1, content: blockContent(blocks, input.format) }],
      slots: [],
      warnings
    }
  }

  if (sections.length > MAX_SECTIONS) {
    warnings.push(`章节超过 ${MAX_SECTIONS} 个，已保留前 ${MAX_SECTIONS} 个。`)
  }
  const trimmedSections = sections.slice(0, MAX_SECTIONS)
  return {
    fileName: input.fileName,
    format: input.format,
    title,
    sections: trimmedSections,
    slots: detectTemplateSlots(trimmedSections),
    warnings
  }
}

function parseMarkdownBlocks(text: string): TemplateBlock[] {
  const body = text.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n/, '').replace(/\r\n/g, '\n')
  const blocks: TemplateBlock[] = []
  let buffer: string[] = []
  const flush = (): void => {
    const joined = buffer.join('\n').trim()
    if (joined) blocks.push({ text: joined, level: null })
    buffer = []
  }
  for (const line of body.split('\n')) {
    const heading = line.match(/^(#{1,6})\s+(.+?)\s*#*\s*$/)
    if (heading) {
      flush()
      blocks.push({ text: cleanSectionTitle(heading[2]), level: heading[1].length })
    } else if (!line.trim()) {
      flush()
    } else {
      buffer.push(line.replace(/\s+$/, ''))
    }
  }
  flush()
  return blocks
}

export function parseMarkdownTemplate(text: string, fileName: string): ParsedTemplateFile {
  const frontmatterTitle = text.match(/^---\r?\n[\s\S]*?^title:\s*["']?(.+?)["']?\s*$/m)?.[1]
  return buildTemplateFromBlocks({
    fileName,
    format: 'md',
    blocks: parseMarkdownBlocks(text),
    fallbackTitle: frontmatterTitle?.trim()
  })
}

function stripTexComments(text: string): string {
  return text.replace(/(^|[^\\])%.*$/gm, '$1')
}

function readBalancedBrace(text: string, openIndex: number): { value: string; end: number } | null {
  if (text[openIndex] !== '{') return null
  let depth = 0
  for (let index = openIndex; index < text.length; index += 1) {
    if (text[index] === '\\') {
      index += 1
      continue
    }
    if (text[index] === '{') depth += 1
    else if (text[index] === '}') {
      depth -= 1
      if (depth === 0) return { value: text.slice(openIndex + 1, index), end: index + 1 }
    }
  }
  return null
}

function texCommandValue(text: string, command: string): string {
  const match = new RegExp(`\\\\${command}\\*?\\s*\\{`, 'i').exec(text)
  if (!match) return ''
  const openIndex = text.indexOf('{', match.index)
  return readBalancedBrace(text, openIndex)?.value.replace(/\s+/g, ' ').trim() ?? ''
}

function stripTexMarkup(value: string): string {
  return value
    .replace(/\\(?:textbf|textit|emph|underline|mathrm|mathbf|text)\s*\{([^{}]*)\}/g, '$1')
    .replace(/\\[a-zA-Z]+\*?(?:\[[^\]]*\])?/g, '')
    .replace(/[{}]/g, '')
    .replace(/~/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
}

export function parseTexTemplate(text: string, fileName: string): ParsedTemplateFile {
  const source = stripTexComments(text)
  const title = stripTexMarkup(texCommandValue(source, 'title')) || templateNameFromFile(fileName)
  const blocks: TemplateBlock[] = []
  const abstract = source.match(/\\begin\{abstract\}([\s\S]*?)\\end\{abstract\}/i)?.[1]
  if (abstract?.trim()) {
    blocks.push({ text: '摘要', level: 1 })
    blocks.push({ text: stripTexMarkup(abstract).slice(0, MAX_CONTENT), level: null })
  }

  const headingRegex = /\\(chapter|section|subsection)\*?\s*\{/g
  const headings: { index: number; bodyStart: number; text: string; level: number }[] = []
  for (const match of source.matchAll(headingRegex)) {
    const openIndex = source.indexOf('{', match.index)
    const braced = readBalancedBrace(source, openIndex)
    if (!braced) continue
    const level = match[1] === 'chapter' ? 1 : match[1] === 'section' ? 1 : 2
    headings.push({
      index: match.index,
      bodyStart: braced.end,
      text: stripTexMarkup(braced.value),
      level
    })
  }

  // Keep only top-level commands (section/chapter), folding subsections into content.
  const top = headings.filter((heading) => heading.level === 1)
  for (const [index, heading] of top.entries()) {
    blocks.push({ text: heading.text, level: 1 })
    const end = top[index + 1]?.index ?? source.length
    const content = stripTexMarkup(source.slice(heading.bodyStart, end))
    if (content) blocks.push({ text: content, level: null })
  }

  if (!top.length) {
    const body = stripTexMarkup(source.replace(/\\begin\{document\}|\\end\{document\}/g, ''))
    if (body) blocks.push({ text: body, level: null })
  }

  return buildTemplateFromBlocks({
    fileName,
    format: 'tex',
    blocks,
    fallbackTitle: title,
    warnings: top.length ? [] : ['未找到 \\section 或 \\chapter；已把正文作为单节导入。']
  })
}

function parseTypstBlocks(text: string): TemplateBlock[] {
  const lines = text.replace(/\r\n/g, '\n').split('\n')
  const blocks: TemplateBlock[] = []
  let buffer: string[] = []
  const flush = (): void => {
    const joined = buffer.join('\n').trim()
    if (joined) blocks.push({ text: joined, level: null })
    buffer = []
  }
  for (const line of lines) {
    if (/^\s*\/\//.test(line)) continue
    const heading = line.match(/^(=+)\s+(.+?)\s*$/)
    if (heading) {
      flush()
      blocks.push({ text: cleanSectionTitle(heading[2]), level: heading[1].length })
    } else if (!line.trim()) {
      flush()
    } else if (!/^#(?:set|let|show|import|include)\b/.test(line.trim())) {
      buffer.push(line)
    }
  }
  flush()
  return blocks
}

export function parseTypstTemplate(text: string, fileName: string): ParsedTemplateFile {
  const meta = text.match(/#set\s+document\([\s\S]*?title\s*:\s*["']([^"']+)["'][\s\S]*?\)/i)?.[1]
  return buildTemplateFromBlocks({
    fileName,
    format: 'typ',
    blocks: parseTypstBlocks(text),
    fallbackTitle: meta?.trim()
  })
}

export function parseTemplateText(text: string, format: Exclude<PaperTemplateFormat, 'docx'>, fileName: string): ParsedTemplateFile {
  if (format === 'tex') return parseTexTemplate(text, fileName)
  if (format === 'typ') return parseTypstTemplate(text, fileName)
  return parseMarkdownTemplate(text, fileName)
}
