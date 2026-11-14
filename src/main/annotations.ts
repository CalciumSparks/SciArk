import { existsSync, readFileSync } from 'node:fs'
import { isAbsolute, relative, resolve } from 'node:path'
import type { SciArkDB } from './db'
import type { ProjectStore } from './projectStore'
import type { AIService } from './ai'
import { extractPdfPages } from './pdf'
import type {
  AnnotationInput,
  PaperAskRequest,
  PaperAskResult,
  PaperCitation,
  PaperText,
  PdfAnnotation
} from '../shared/annotations'

const MAX_ASK_CHARS = 60_000

export class AnnotationsService {
  private db: SciArkDB
  private projects: ProjectStore
  private ai: AIService

  constructor(db: SciArkDB, projects: ProjectStore, ai: AIService) {
    this.db = db
    this.projects = projects
    this.ai = ai
  }

  list(projectId: string, paperId?: string): PdfAnnotation[] {
    return this.db.listAnnotations(projectId, paperId)
  }

  save(projectId: string, paperId: string, input: AnnotationInput): PdfAnnotation {
    if (!this.db.getPaper(projectId, paperId)) throw new Error('文献不存在，无法保存批注。')
    return this.db.saveAnnotation(projectId, paperId, input)
  }

  remove(projectId: string, id: string): void {
    this.db.removeAnnotation(projectId, id)
  }

  private pdfPath(projectId: string, paperId: string): string | null {
    const paper = this.db.getPaper(projectId, paperId)
    if (!paper) throw new Error('文献不存在。')
    const stored = paper.metadata?.pdfFile
    if (typeof stored !== 'string' || !stored) return null
    const folder = this.projects.folderOf(projectId)
    if (!folder) return null
    const absolute = isAbsolute(stored) ? stored : resolve(folder, stored)
    const rel = relative(folder, absolute)
    if (rel.startsWith('..') || isAbsolute(rel)) return null
    return existsSync(absolute) ? absolute : null
  }

  readPdf(projectId: string, paperId: string): Uint8Array {
    const file = this.pdfPath(projectId, paperId)
    if (!file) {
      throw new Error('这篇文献还没有绑定 PDF 文件。请在文献详情里点「绑定 PDF」，或在导入时选择 PDF。')
    }
    return readFileSync(file)
  }

  async paperText(projectId: string, paperId: string): Promise<PaperText> {
    const paper = this.db.getPaper(projectId, paperId)
    if (!paper) throw new Error('文献不存在。')
    const file = this.pdfPath(projectId, paperId)
    if (file) {
      const extracted = await extractPdfPages(new Uint8Array(readFileSync(file)))
      return {
        paperId,
        totalPages: extracted.totalPages,
        pages: extracted.pages.map((text, index) => ({ page: index + 1, text })),
        source: 'pdf',
        hasPdfFile: true,
        pdfUrl: paper.pdfUrl
      }
    }
    const fullText = paper.fullText?.trim() ?? ''
    if (fullText) {
      return {
        paperId,
        totalPages: 1,
        pages: [{ page: 1, text: fullText }],
        source: 'fulltext',
        hasPdfFile: false,
        pdfUrl: paper.pdfUrl
      }
    }
    const abstract = paper.abstract?.trim() ?? ''
    return {
      paperId,
      totalPages: abstract ? 1 : 0,
      pages: abstract ? [{ page: 1, text: abstract }] : [],
      source: abstract ? 'abstract' : 'none',
      hasPdfFile: false,
      pdfUrl: paper.pdfUrl
    }
  }

  async ask(projectId: string, paperId: string, request: PaperAskRequest): Promise<PaperAskResult> {
    const question = request.question.trim()
    if (!question) throw new Error('请输入问题。')
    const selectedText = (request.contextText ?? '').replace(/\s+/g, ' ').trim().slice(0, 12_000)
    const paper = this.db.getPaper(projectId, paperId)
    if (!paper) throw new Error('文献不存在。')
    const text = await this.paperText(projectId, paperId)
    if (text.pages.length === 0) throw new Error('这篇文献没有可用的全文。先绑定 PDF 或补充摘要后再提问。')

    const current = Math.min(text.totalPages, Math.max(1, Math.round(request.page ?? 1)))
    const ordered = [
      ...text.pages.filter((page) => Math.abs(page.page - current) <= 2),
      ...text.pages.filter((page) => page.page < current - 2),
      ...text.pages.filter((page) => page.page > current + 2)
    ]
    let context = ''
    const usedPages: number[] = []
    for (const page of ordered) {
      const block = `\n\n[第 ${page.page} 页]\n${page.text.slice(0, 20_000)}`
      if (context.length + block.length > MAX_ASK_CHARS) break
      context += block
      usedPages.push(page.page)
    }
    if (!context.trim()) throw new Error('可用全文为空，无法回答。')

    const result = await this.ai.complete({
      messages: [
        {
          role: 'system',
          content:
            '你是严谨的科研文献阅读助手。只依据给出的论文页面回答，不得编造页码或数据。每个事实后标注来源页码，格式为 [p.页码]。如果材料不足以回答，直接说明缺少什么。'
        },
        {
          role: 'user',
          content: `论文：${paper.title}\n作者：${paper.authors.join(', ') || '未知'}\n\n问题：${question}${
            selectedText
              ? `\n\n读者圈选/选中的原文（优先依据；若与问题相关请围绕它回答，并在引用中标注所在页）：\n${selectedText}`
              : ''
          }\n\n以下按页码排序的论文原文（可能不连续）：${context}`
        }
      ],
      temperature: 0.2,
      maxTokens: 4096,
      metadata: { feature: 'paper-ask', projectId }
    })

    const cited = new Set<number>()
    for (const match of result.content.matchAll(/\[p\.?\s*(\d+)\]/gi)) {
      const page = Number(match[1])
      if (Number.isFinite(page) && page >= 1 && page <= text.totalPages) cited.add(page)
    }
    if (cited.size === 0) {
      for (const match of result.content.matchAll(/第\s*(\d+)\s*页/g)) {
        const page = Number(match[1])
        if (Number.isFinite(page) && page >= 1 && page <= text.totalPages) cited.add(page)
      }
    }
    if (cited.size === 0) cited.add(usedPages[0] ?? current)
    const citations: PaperCitation[] = [...cited].slice(0, 8).map((page) => {
      const source = text.pages.find((item) => item.page === page)
      const quote = (source?.text ?? '').replace(/\s+/g, ' ').slice(0, 240)
      return { page, quote }
    })

    return { answer: result.content, citations, model: result.model }
  }
}
