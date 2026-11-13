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

/** Pick a readable title from the first pages when the PDF has no metadata. */
export function guessPdfTitle(extraction: PdfExtraction, fileName: string): string {
  const metaTitle = extraction.title.replace(/\s+/g, ' ').trim()
  if (metaTitle.length >= 8) return metaTitle.slice(0, 240)
  const firstLines = extraction.text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line.length >= 8 && line.length <= 240)
    .slice(0, 6)
  const candidate = firstLines.find((line) => /[A-Za-z\u4e00-\u9fff]/.test(line) && !/^(abstract|摘要|doi|keywords|关键词)/i.test(line))
  return (candidate ?? fileName.replace(/\.pdf$/i, '')).slice(0, 240)
}
