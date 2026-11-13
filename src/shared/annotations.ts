/** PDF reading, annotations and page-grounded paper Q&A. */

export type AnnotationColor = 'amber' | 'teal' | 'rose' | 'slate'

export interface AnnotationRect {
  /** Normalized 0..1 within the rendered page. */
  x: number
  y: number
  width: number
  height: number
}

export interface PdfAnnotation {
  id: string
  projectId: string
  paperId: string
  page: number
  quote: string
  note: string
  color: AnnotationColor
  rects: AnnotationRect[]
  createdAt: string
  updatedAt: string
}

export interface AnnotationInput {
  /** Present when editing an existing annotation. */
  id?: string
  page: number
  quote: string
  note?: string
  color?: AnnotationColor
  rects: AnnotationRect[]
}

export interface PaperTextPage {
  page: number
  text: string
}

export interface PaperText {
  paperId: string
  totalPages: number
  pages: PaperTextPage[]
  source: 'pdf' | 'fulltext' | 'abstract' | 'none'
  hasPdfFile: boolean
  pdfUrl: string | null
}

export interface PaperAskRequest {
  question: string
  /** One-based page the reader is currently on, used for nearby context. */
  page?: number
}

export interface PaperCitation {
  page: number
  quote: string
}

export interface PaperAskResult {
  answer: string
  citations: PaperCitation[]
  model: string
}
