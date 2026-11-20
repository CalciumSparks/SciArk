import { extractText, getDocumentProxy, getMeta } from 'unpdf'

export interface PdfExtraction {
  text: string
  pages: number
  title: string
  author: string
  chars: number
  paragraphs: number
}

const MAX_BYTES = 120 * 1024 * 1024

export async function extractPdf(bytes: Uint8Array): Promise<PdfExtraction> {
  if (bytes.byteLength > MAX_BYTES) throw new Error('PDF 超过 120 MB 限制。')
  const pdf = await getDocumentProxy(bytes)
  try {
    const meta = await getMeta(pdf).catch(() => ({ info: {} as Record<string, unknown>, metadata: null }))
    const { text, totalPages } = await extractText(pdf, { mergePages: true })
    const normalized = String(text ?? '')
      .replace(/\r\n/g, '\n')
      .replace(/\u0000/g, '')
      .replace(/[ \t]+\n/g, '\n')
      .replace(/\n{3,}/g, '\n\n')
      .trim()
    const info = (meta.info ?? {}) as Record<string, unknown>
    return {
      text: normalized,
      pages: totalPages,
      title: typeof info.Title === 'string' ? info.Title.trim() : '',
      author: typeof info.Author === 'string' ? info.Author.trim() : '',
      chars: normalized.length,
      paragraphs: normalized ? normalized.split(/\n{2,}/).filter((part) => part.trim().length > 40).length : 0
    }
  } finally {
    await Promise.resolve((pdf as unknown as { cleanup?: () => Promise<void> }).cleanup?.()).catch(() => undefined)
  }
}

/** Per-page text for the reader; page numbers are one-based. */
export async function extractPdfPages(bytes: Uint8Array): Promise<{ pages: string[]; totalPages: number }> {
  if (bytes.byteLength > MAX_BYTES) throw new Error('PDF 超过 120 MB 限制。')
  const pdf = await getDocumentProxy(bytes)
  try {
    const result = await extractText(pdf, { mergePages: false })
    const raw = Array.isArray(result.text) ? result.text : [result.text]
    return {
      totalPages: result.totalPages,
      pages: raw.map((page) =>
        String(page ?? '')
          .replace(/\r\n/g, '\n')
          .replace(/\u0000/g, '')
          .replace(/[ \t]+\n/g, '\n')
          .replace(/\n{3,}/g, '\n\n')
          .trim()
      )
    }
  } finally {
    await Promise.resolve((pdf as unknown as { cleanup?: () => Promise<void> }).cleanup?.()).catch(() => undefined)
  }
}

const COVER_NOISE =
  /参赛|学生姓名|姓名[:：]|指导教师|指导老师|学校[:：]|中学|学院[:：]|班级|学号|日期[:：]|年\s*月|第\s*[一二三四五六七八九十\d]+\s*届|丘成桐|论文题目[:：]?$|摘要[:：]?$|abstract[:：]?$|关键词[:：]?$|keywords[:：]?$|doi[:：]?/i
const BAD_META_TITLE = /^(untitled|无标题|microsoft word|document\d*|pdf|paper|manuscript|unknown)$/i

function cleanLine(line: string): string {
  return line.replace(/\s+/g, ' ').replace(/^[-–—·•\d.\s]+/, '').trim()
}

function titleScore(line: string): number {
  if (line.length < 18 || line.length > 240) return -100
  if (COVER_NOISE.test(line)) return -100
  if (!/[A-Za-z\u4e00-\u9fff]/.test(line)) return -100
  let score = 0
  if (line.length >= 35) score += 3
  if (line.length >= 60) score += 2
  if (/\s/.test(line)) score += 1
  if (/[:：]/.test(line)) score += 1
  if (/[A-Za-z]{4,}/.test(line)) score += 1
  if (/^(abstract|摘要|introduction|引言|keywords|关键词)/i.test(line)) score -= 8
  if (/@|https?:\/\//i.test(line)) score -= 8
  if (/^\d+[\s.)、]/.test(line)) score -= 3
  return score
}

function cleanAuthor(value: string): string {
  return value
    .replace(/[*†‡§¶]/g, '')
    .replace(/\s+\d+(?:\s*,\s*\d+)*$/g, '')
    .replace(/\s{2,}/g, ' ')
    .trim()
}

function nameLine(line: string): boolean {
  if (line.length > 160) return false
  if (line.split(/\s+/).length > 7) return false
  if (/@|https?:\/\/|大学|学院|研究所|实验室|department|university|institute/i.test(line)) return false
  if (COVER_NOISE.test(line)) return false
  if (!/[\u4e00-\u9fff]/.test(line) && !/[A-Z][a-z]+\s+[A-Z]/.test(line)) return false
  return /[,，、;；]|\band\b|&/.test(line) || /^[A-Z][a-z]+\s+[A-Z][a-z]+/.test(line)
}

function comparable(value: string): string {
  return value
    .replace(/[‐‑‒–—―]/g, '-')
    .replace(/\s+/g, ' ')
    .trim()
    .toLowerCase()
}

/** Pick a readable title/authors from the first pages when the PDF has no usable metadata. */
export function guessPdfMetadata(extraction: PdfExtraction, fileName: string): { title: string; authors: string[] } {
  const metaTitle = extraction.title.replace(/\s+/g, ' ').trim()
  const fileTitle = fileName.replace(/\.pdf$/i, '').replace(/[_-]+/g, ' ').trim()
  const lines = extraction.text
    .split('\n')
    .map(cleanLine)
    .filter((line) => line.length > 0)
    .slice(0, 80)
  let title = metaTitle.length >= 8 && !BAD_META_TITLE.test(metaTitle) ? metaTitle : ''
  if (!title && fileTitle.length >= 18 && titleScore(fileTitle) > 0 && !COVER_NOISE.test(fileTitle)) {
    title = fileTitle
  }
  if (!title) {
    let best = ''
    let bestScore = -100
    for (const line of lines) {
      const score = titleScore(line)
      if (score > bestScore) {
        best = line
        bestScore = score
      }
    }
    title = bestScore >= 4 ? best : fileTitle
  }
  const titleComparable = comparable(title)
  const titleIndex = lines.findIndex((line) => {
    const value = comparable(line)
    return value === titleComparable || (value.length >= 24 && titleComparable.includes(value.slice(0, 24)))
  })
  const authors: string[] = []
  const metaAuthor = extraction.author.replace(/\s+/g, ' ').trim()
  if (metaAuthor && !COVER_NOISE.test(metaAuthor) && metaAuthor.length <= 120) authors.push(cleanAuthor(metaAuthor))
  if (!authors.length) {
    for (const line of lines.slice(Math.max(0, titleIndex + 1), Math.max(0, titleIndex + 8))) {
      if (comparable(line) === titleComparable) continue
      if (nameLine(line)) {
        authors.push(...line.split(/[,，、;；]|\band\b|&/).map(cleanLine).map(cleanAuthor).filter(Boolean).slice(0, 12))
        break
      }
    }
  }
  return { title: title.slice(0, 240), authors: authors.filter(Boolean).slice(0, 12) }
}

export function guessPdfTitle(extraction: PdfExtraction, fileName: string): string {
  return guessPdfMetadata(extraction, fileName).title
}
