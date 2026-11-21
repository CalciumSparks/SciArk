/** Result of a local Tectonic compile used by the writing cabin preview. */
export interface LatexCompileRequest {
  /** LaTeX source as shown in the editor. The stored draft is never mutated. */
  source: string
  projectId?: string
  documentId?: string
  /** Optional BibTeX database; omitted when the manuscript has no bibliography. */
  bibtex?: string
}

export interface LatexCompileError {
  line?: number
  message: string
}

export interface LatexCompileResult {
  ok: boolean
  /** PDF bytes encoded as base64. Kept in memory only; never persisted. */
  pdfBase64?: string
  errors: LatexCompileError[]
  log: string
  durationMs: number
  engine: 'tectonic'
  /** True when the preview adapter changed the source (CJK package, omitted bib). */
  adjusted: boolean
  warnings: string[]
}
