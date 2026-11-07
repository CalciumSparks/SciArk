import JSZip from 'jszip'
import type { PaperTemplateFormat } from '@shared/types'
import {
  buildTemplateFromBlocks,
  detectTemplateFormat,
  parseTemplateText,
  type ParsedTemplateFile,
  type TemplateBlock
} from '@shared/templates'
import { decodeTextBytes } from '@shared/encoding'

const MAX_TEMPLATE_BYTES = 20 * 1024 * 1024

interface StyleInfo {
  name: string
  level: number | null
  title: boolean
}

function decodeXmlEntities(value: string): string {
  return value
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&#(\d+);/g, (_match, code: string) => String.fromCharCode(Number(code)))
    .replace(/&#x([0-9a-f]+);/gi, (_match, code: string) => String.fromCharCode(parseInt(code, 16)))
    .replace(/&amp;/g, '&')
}

function paragraphText(paragraphXml: string): string {
  let text = ''
  const tokenRegex = /<w:t(?:\s[^>]*)?>([\s\S]*?)<\/w:t>|<w:tab\b[^>]*\/>|<w:br\b[^>]*\/>/g
  for (const token of paragraphXml.matchAll(tokenRegex)) {
    if (token[1] !== undefined) text += decodeXmlEntities(token[1])
    else if (token[0].startsWith('<w:tab')) text += '\t'
    else text += '\n'
  }
  return text.replace(/\u00a0/g, ' ').replace(/[ \t]+\n/g, '\n').trim()
}

function attrValue(xml: string, tag: string, attr: string): string {
  const match = new RegExp(`<${tag}\\b[^>]*\\b${attr}="([^"]*)"`, 'i').exec(xml)
  return match?.[1] ?? ''
}

function parseStyles(xml: string): Map<string, StyleInfo> {
  const styles = new Map<string, StyleInfo>()
  for (const match of xml.matchAll(/<w:style\b[\s\S]*?<\/w:style>/gi)) {
    const block = match[0]
    const id = attrValue(block, 'w:style', 'w:styleId')
    if (!id) continue
    const name = attrValue(block, 'w:name', 'w:val')
    const outline = block.match(/<w:outlineLvl\b[^>]*w:val="(\d+)"/i)?.[1]
    const headingMatch = name.match(/(?:heading|标题)\s*([1-6])/i)
    const level = outline !== undefined ? Number(outline) + 1 : headingMatch ? Number(headingMatch[1]) : null
    styles.set(id, {
      name,
      level,
      title: /^(?:title|标题)$/i.test(name.trim())
    })
  }
  return styles
}

function blocksFromDocumentXml(xml: string, styles: Map<string, StyleInfo>): { blocks: TemplateBlock[]; hasTitleStyle: boolean } {
  const blocks: TemplateBlock[] = []
  let hasTitleStyle = false
  for (const match of xml.matchAll(/<w:p\b[^>]*>([\s\S]*?)<\/w:p>/gi)) {
    const paragraph = match[0]
    const text = paragraphText(paragraph)
    if (!text) continue

    const styleId = attrValue(paragraph, 'w:pStyle', 'w:val')
    const style = styleId ? styles.get(styleId) : undefined
    const directOutline = paragraph.match(/<w:outlineLvl\b[^>]*w:val="(\d+)"/i)?.[1]
    let level = directOutline !== undefined ? Number(directOutline) + 1 : style?.level ?? null
    let titleLike = Boolean(style?.title)
    if (titleLike) {
      hasTitleStyle = true
      level = 1
    }
    if (!titleLike && level !== null && style?.name) {
      if (/^(?:title|标题)$/i.test(style.name.trim())) {
        titleLike = true
        hasTitleStyle = true
        level = 1
      }
    }
    blocks.push({ text, level: titleLike ? 1 : level, titleLike })
    if (blocks.length >= 3000) break
  }
  return { blocks, hasTitleStyle }
}

export async function parseDocxTemplate(file: File): Promise<ParsedTemplateFile> {
  if (file.size > MAX_TEMPLATE_BYTES) throw new Error('模板文件超过 20 MB。')
  const zip = await JSZip.loadAsync(await file.arrayBuffer())
  const documentFile = zip.file('word/document.xml')
  if (!documentFile) throw new Error('这个 .docx 缺少 word/document.xml，可能不是有效 Word 文档。')
  const documentXml = await documentFile.async('string')
  if (documentXml.length > 30 * 1024 * 1024) throw new Error('Word 文档解压后的正文过大（超过 30 MB）。')
  const stylesXml = await (zip.file('word/styles.xml')?.async('string').catch(() => '') ?? Promise.resolve(''))
  const styles = parseStyles(stylesXml)
  const { blocks } = blocksFromDocumentXml(documentXml, styles)
  return buildTemplateFromBlocks({
    fileName: file.name,
    format: 'docx',
    blocks,
    warnings: styles.size ? [] : ['没有读取到 Word 样式表；仅按段落文本与直接大纲级别解析。']
  })
}

export async function parseTemplateFile(file: File): Promise<ParsedTemplateFile> {
  if (file.size > MAX_TEMPLATE_BYTES) throw new Error('模板文件超过 20 MB。')
  const format = detectTemplateFormat(file.name)
  if (!format) {
    throw new Error('不支持的模板格式。请选择 .docx、.tex、.typ 或 .md 文件。')
  }
  if (format === 'docx') return parseDocxTemplate(file)
  const content = decodeTextBytes(await file.arrayBuffer())
  if (!content.trim()) throw new Error('模板文件是空的。')
  return parseTemplateText(content, format, file.name)
}

export type { PaperTemplateFormat, ParsedTemplateFile }
