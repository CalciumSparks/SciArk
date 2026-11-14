import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  ArrowClockwise,
  CaretLeft,
  CaretRight,
  ChatCircleText,
  Check,
  FileArrowUp,
  HighlighterCircle,
  Minus,
  PaperPlaneRight,
  PencilSimple,
  Plus,
  Quotes,
  SidebarSimple,
  Trash,
  WarningCircle,
  X
} from '@phosphor-icons/react'
import {
  GlobalWorkerOptions,
  InvalidPDFException,
  PDFWorker,
  TextLayer,
  getDocument
} from 'pdfjs-dist'
import type { PDFDocumentLoadingTask, PDFDocumentProxy, RenderTask } from 'pdfjs-dist'

import { Button, IconButton } from '@/components/ui/Button'
import { Spinner } from '@/components/ui/Field'
import { Markdown } from '@/components/ui/Markdown'
import { getAPI, readableError } from '@/lib/api'
import { clamp, cx, formatDate, splitAuthors } from '@/lib/format'
import '@/styles/paper-reader.css'
import type {
  AnnotationColor,
  AnnotationInput,
  AnnotationRect,
  InkPoint,
  InkStroke,
  PdfAnnotation,
  PaperAskRequest,
  PaperAskResult
} from '@shared/annotations'
import type { Paper } from '@shared/types'

const MIN_SCALE = 0.8
const MAX_SCALE = 2
const MAX_SELECTION_RECTS = 8
const PAGE_GUTTER = 96
const COMPOSER_WIDTH = 300

const ANNOTATION_COLORS: Array<{ value: AnnotationColor; label: string }> = [
  { value: 'amber', label: '琥珀' },
  { value: 'teal', label: '青绿' },
  { value: 'rose', label: '绯红' },
  { value: 'slate', label: '石板' }
]

const ASK_SUGGESTIONS = [
  '这一页的核心论点是什么？',
  '用通俗的话解释这段方法的直觉。',
  '这一节有哪些可能的局限性？',
  '把当前页的论证步骤整理成 3 条。'
]

GlobalWorkerOptions.workerSrc = new URL(
  'pdfjs-dist/build/pdf.worker.min.mjs',
  import.meta.url
).toString()

let workerModule: Promise<unknown> | null = null

/**
 * Load the worker module on the main thread and let its side effect install
 * `globalThis.pdfjsWorker`. PDF.js then uses its loopback "fake worker"
 * instead of a module worker, which is the reliable path under file://.
 */
function loadMainThreadWorker(): Promise<unknown> {
  if (!workerModule) {
    workerModule = import('pdfjs-dist/build/pdf.worker.min.mjs').catch((error: unknown) => {
      workerModule = null
      throw error
    })
  }
  return workerModule
}

/**
 * PDF.js caches the fake-worker loader promise permanently, so a failed
 * module-worker attempt poisons future retries. Deleting the shadowed getter
 * lets the next attempt rebuild it.
 */
function resetFakeWorkerCache(): void {
  delete (PDFWorker as unknown as { _setupFakeWorkerGlobal?: unknown })._setupFakeWorkerGlobal
}

function isRenderingCancelled(error: unknown): boolean {
  return (error as { name?: string } | null)?.name === 'RenderingCancelledException'
}

function compareAnnotations(left: PdfAnnotation, right: PdfAnnotation): number {
  return left.page - right.page || left.createdAt.localeCompare(right.createdAt)
}

function pdfLoadMessage(error: unknown): string {
  const message = readableError(error)
  if (/InvalidPDF|Invalid PDF|structure of the PDF/i.test(message)) {
    return '这份 PDF 无法解析，可能已损坏或格式不受支持。'
  }
  if (/PasswordException|password/i.test(message)) {
    return '这份 PDF 受密码保护，阅读器暂时无法打开。'
  }
  if (/worker/i.test(message)) {
    return 'PDF 渲染组件初始化失败。请重试；如果仍然失败，可以重新绑定这份 PDF。'
  }
  return message || 'PDF 打开失败，请重试。'
}

function unionRect(left: AnnotationRect, right: AnnotationRect): AnnotationRect {
  const x = Math.min(left.x, right.x)
  const y = Math.min(left.y, right.y)
  const rightEdge = Math.max(left.x + left.width, right.x + right.width)
  const bottom = Math.max(left.y + left.height, right.y + right.height)
  return { x, y, width: rightEdge - x, height: bottom - y }
}

function rectArea(rect: AnnotationRect): number {
  return rect.width * rect.height
}

function shouldMergeRects(left: AnnotationRect, right: AnnotationRect): boolean {
  const overlap = Math.min(left.y + left.height, right.y + right.height) - Math.max(left.y, right.y)
  if (overlap <= Math.min(left.height, right.height) * 0.5) return false
  const gap = Math.max(left.x, right.x) - Math.min(left.x + left.width, right.x + right.width)
  return gap <= 0.012
}

function mergeSelectionRects(input: AnnotationRect[]): AnnotationRect[] {
  const rects = input
    .map((rect) => {
      const x = clamp(rect.x, 0, 1)
      const y = clamp(rect.y, 0, 1)
      return {
        x,
        y,
        width: clamp(rect.width, 0, 1 - x),
        height: clamp(rect.height, 0, 1 - y)
      }
    })
    .filter((rect) => rect.width > 0.0006 && rect.height > 0.0004)
    .sort((left, right) => left.y - right.y || left.x - right.x)

  const merged: AnnotationRect[] = []
  for (const rect of rects) {
    const current = merged.find((candidate) => shouldMergeRects(candidate, rect))
    if (current) {
      const union = unionRect(current, rect)
      current.x = union.x
      current.y = union.y
      current.width = union.width
      current.height = union.height
    } else {
      merged.push({ ...rect })
    }
  }

  while (merged.length > MAX_SELECTION_RECTS) {
    let bestLeft = 0
    let bestRight = 1
    let bestCost = Number.POSITIVE_INFINITY
    for (let left = 0; left < merged.length; left += 1) {
      for (let right = left + 1; right < merged.length; right += 1) {
        const union = unionRect(merged[left], merged[right])
        const cost = rectArea(union) - rectArea(merged[left]) - rectArea(merged[right])
        if (cost < bestCost) {
          bestCost = cost
          bestLeft = left
          bestRight = right
        }
      }
    }
    const union = unionRect(merged[bestLeft], merged[bestRight])
    merged[bestLeft] = union
    merged.splice(bestRight, 1)
  }

  return merged
}

function pointInPage(event: React.PointerEvent<SVGSVGElement>): InkPoint | null {
  const page = event.currentTarget.closest('.paper-reader-page')
  if (!page) return null
  const bounds = page.getBoundingClientRect()
  if (!bounds.width || !bounds.height) return null
  return {
    x: Math.min(1, Math.max(0, (event.clientX - bounds.left) / bounds.width)),
    y: Math.min(1, Math.max(0, (event.clientY - bounds.top) / bounds.height))
  }
}

function strokeBounds(stroke: InkStroke, pad = 0.012): AnnotationRect {
  const xs = stroke.points.map((point) => point.x)
  const ys = stroke.points.map((point) => point.y)
  const x = Math.min(...xs)
  const y = Math.min(...ys)
  return {
    x: Math.max(0, x - pad),
    y: Math.max(0, y - pad),
    width: Math.min(1, Math.max(...xs) + pad) - Math.max(0, x - pad),
    height: Math.min(1, Math.max(...ys) + pad) - Math.max(0, y - pad)
  }
}

/** Text inside the drawn region, read from the rendered pdf.js text layer. */
function regionText(page: Element | null, region: AnnotationRect): string {
  const layer = page?.querySelector('.paper-reader-text-layer')
  if (!layer || !page) return ''
  const pageBounds = page.getBoundingClientRect()
  const left = pageBounds.left + region.x * pageBounds.width
  const top = pageBounds.top + region.y * pageBounds.height
  const right = left + region.width * pageBounds.width
  const bottom = top + region.height * pageBounds.height
  const parts: string[] = []
  for (const span of layer.querySelectorAll('span')) {
    const bounds = span.getBoundingClientRect()
    const width = Math.max(1, bounds.width)
    const height = Math.max(1, bounds.height)
    const overlapX = Math.max(0, Math.min(right, bounds.right) - Math.max(left, bounds.left))
    const overlapY = Math.max(0, Math.min(bottom, bounds.bottom) - Math.max(top, bounds.top))
    if ((overlapX * overlapY) / (width * height) < 0.28) continue
    const value = (span.textContent ?? '').replace(/\s+/g, ' ').trim()
    if (value) parts.push(value)
  }
  return parts.join(' ').replace(/\s+/g, ' ').trim().slice(0, 12_000)
}

interface PendingSelection {
  page: number
  quote: string
  rects: AnnotationRect[]
  note: string
  color: AnnotationColor
}

export interface PaperReaderProps {
  projectId: string
  paper: Paper
  onClose: () => void
}

interface PageSize {
  width: number
  height: number
}

export default function PaperReader({ projectId, paper, onClose }: PaperReaderProps): React.JSX.Element {
  const [status, setStatus] = useState<'loading' | 'ready' | 'no-pdf' | 'error'>('loading')
  const [loadError, setLoadError] = useState('')
  const [reloadToken, setReloadToken] = useState(0)
  const [pdfDoc, setPdfDoc] = useState<PDFDocumentProxy | null>(null)
  const [pageCount, setPageCount] = useState(0)
  const [pageNumber, setPageNumber] = useState(1)
  const [pageInput, setPageInput] = useState('1')
  const [scale, setScale] = useState(1)
  const [autoFit, setAutoFit] = useState(true)
  const [rawPageSize, setRawPageSize] = useState<PageSize>({ width: 612, height: 792 })
  const [pageSize, setPageSize] = useState<PageSize>({ width: 612, height: 792 })
  const [rendering, setRendering] = useState(false)
  const [pageReady, setPageReady] = useState(false)
  const [pageError, setPageError] = useState('')
  const [pageRetryToken, setPageRetryToken] = useState(0)

  const [annotations, setAnnotations] = useState<PdfAnnotation[]>([])
  const [annotationsLoading, setAnnotationsLoading] = useState(true)
  const [annotationsError, setAnnotationsError] = useState('')
  const [selectedAnnotationId, setSelectedAnnotationId] = useState<string | null>(null)
  const [deleteTarget, setDeleteTarget] = useState<string | null>(null)
  const [deletingId, setDeletingId] = useState<string | null>(null)
  const [focusAnnotationId, setFocusAnnotationId] = useState<string | null>(null)

  const [pendingSelection, setPendingSelection] = useState<PendingSelection | null>(null)
  const [savingAnnotation, setSavingAnnotation] = useState(false)
  const [saveError, setSaveError] = useState('')
  const [penMode, setPenMode] = useState(false)
  const [penColor, setPenColor] = useState<AnnotationColor>('rose')
  const [inkDraft, setInkDraft] = useState<InkStroke | null>(null)
  const [inkRegion, setInkRegion] = useState<{
    rect: AnnotationRect
    text: string
    stroke: InkStroke
  } | null>(null)
  const [inkAnnotationId, setInkAnnotationId] = useState<string | null>(null)
  const [inkNote, setInkNote] = useState('')

  const [railTab, setRailTab] = useState<'annotations' | 'ask'>('annotations')
  const [railOpen, setRailOpen] = useState(
    () => typeof window === 'undefined' || window.innerWidth > 1180
  )

  const [question, setQuestion] = useState('')
  const [askedQuestion, setAskedQuestion] = useState('')
  const [askPage, setAskPage] = useState<number | null>(null)
  const [askResult, setAskResult] = useState<PaperAskResult | null>(null)
  const [askError, setAskError] = useState('')
  const [asking, setAsking] = useState(false)

  const rootRef = useRef<HTMLDivElement | null>(null)
  const stageRef = useRef<HTMLDivElement | null>(null)
  const pageRef = useRef<HTMLDivElement | null>(null)
  const canvasRef = useRef<HTMLCanvasElement | null>(null)
  const textLayerRef = useRef<HTMLDivElement | null>(null)
  const selectionTimerRef = useRef<number | null>(null)
  const composerOpenRef = useRef(false)

  const pageAnnotations = useMemo(
    () => annotations.filter((annotation) => annotation.page === pageNumber),
    [annotations, pageNumber]
  )

  useEffect(() => {
    setInkDraft(null)
    setInkRegion(null)
    setPenMode(false)
  }, [pageNumber])

  const annotationGroups = useMemo(() => {
    const groups = new Map<number, PdfAnnotation[]>()
    for (const annotation of annotations) {
      const rows = groups.get(annotation.page)
      if (rows) rows.push(annotation)
      else groups.set(annotation.page, [annotation])
    }
    return Array.from(groups.entries()).sort((left, right) => left[0] - right[0])
  }, [annotations])

  const askScope =
    status === 'ready' ? `第 ${pageNumber} 页 · 前后各 2 页` : '文献摘要与已有全文'

  const goToPage = useCallback(
    (target: number) => {
      const next = clamp(Math.round(target), 1, Math.max(pageCount, 1))
      setPageNumber(next)
      setPageInput(String(next))
      setSelectedAnnotationId(null)
      setDeleteTarget(null)
      setPendingSelection(null)
      setSaveError('')
      composerOpenRef.current = false
      window.getSelection()?.removeAllRanges()
      if (stageRef.current) stageRef.current.scrollTop = 0
    },
    [pageCount]
  )

  const applyScale = useCallback((next: number) => {
    setAutoFit(false)
    setScale(Number(clamp(next, MIN_SCALE, MAX_SCALE).toFixed(3)))
  }, [])

  const fitWidth = useCallback(() => {
    const stage = stageRef.current
    if (!stage) return
    const next = clamp((stage.clientWidth - PAGE_GUTTER) / rawPageSize.width, MIN_SCALE, MAX_SCALE)
    setAutoFit(true)
    setScale(Number(next.toFixed(3)))
  }, [rawPageSize.width])

  const openAnnotation = useCallback(
    (annotation: PdfAnnotation) => {
      setRailTab('annotations')
      goToPage(annotation.page)
      setSelectedAnnotationId(annotation.id)
      setFocusAnnotationId(annotation.id)
    },
    [goToPage]
  )

  useEffect(() => {
    rootRef.current?.focus({ preventScroll: true })
  }, [])

  useEffect(() => {
    let disposed = false
    let activeTask: PDFDocumentLoadingTask | null = null

    setStatus('loading')
    setLoadError('')
    setPdfDoc(null)
    setPageCount(0)
    setPageNumber(1)
    setPageInput('1')
    setPageReady(false)
    setPageError('')
    setRendering(false)
    setSelectedAnnotationId(null)
    setDeleteTarget(null)
    setFocusAnnotationId(null)
    setPendingSelection(null)
    setSaveError('')
    setAskResult(null)
    setAskError('')
    setAskedQuestion('')
    setAskPage(null)
    composerOpenRef.current = false
    window.getSelection()?.removeAllRanges()

    const openDocument = async (bytes: Uint8Array): Promise<PDFDocumentProxy> => {
      const task = getDocument({ data: bytes })
      activeTask = task
      try {
        return await task.promise
      } catch (error) {
        activeTask = null
        await task.destroy().catch(() => undefined)
        throw error
      }
    }

    const run = async (): Promise<void> => {
      try {
        let bytes: Uint8Array
        try {
          bytes = await getAPI().papers.pdfData(projectId, paper.id)
        } catch (error) {
          if (disposed) return
          if (readableError(error).includes('还没有绑定')) {
            setStatus('no-pdf')
            return
          }
          throw error
        }
        if (disposed) return
        if (!bytes || bytes.byteLength === 0) {
          setStatus('no-pdf')
          return
        }

        if (window.location.protocol === 'file:') {
          try {
            await loadMainThreadWorker()
          } catch {
            // Fall through and let PDF.js try its regular worker.
          }
          if (disposed) return
        }

        let document: PDFDocumentProxy
        try {
          document = await openDocument(bytes)
        } catch (error) {
          if (disposed) return
          if (
            error instanceof InvalidPDFException ||
            (error as { name?: string }).name === 'PasswordException'
          ) {
            throw error
          }
          try {
            await loadMainThreadWorker()
          } catch {
            // Ignore: the readable error below is still useful.
          }
          resetFakeWorkerCache()
          if (disposed) return
          if (bytes.byteLength === 0) {
            bytes = await getAPI().papers.pdfData(projectId, paper.id)
          }
          document = await openDocument(bytes)
        }
        if (disposed) return

        const firstPage = await document.getPage(1)
        if (disposed) return
        const baseViewport = firstPage.getViewport({ scale: 1 })
        setRawPageSize({ width: baseViewport.width, height: baseViewport.height })
        const stageWidth = stageRef.current?.clientWidth ?? 0
        const fit = stageWidth > 0
          ? (stageWidth - PAGE_GUTTER) / baseViewport.width
          : 1
        const nextScale = Number(clamp(fit, MIN_SCALE, MAX_SCALE).toFixed(3))
        setScale(nextScale)
        setAutoFit(true)
        setPageSize({
          width: baseViewport.width * nextScale,
          height: baseViewport.height * nextScale
        })
        setPdfDoc(document)
        setPageCount(document.numPages)
        setStatus('ready')
      } catch (error) {
        if (disposed) return
        if (activeTask) {
          void activeTask.destroy().catch(() => undefined)
          activeTask = null
        }
        setLoadError(pdfLoadMessage(error))
        setStatus('error')
      }
    }

    void run()

    return () => {
      disposed = true
      if (activeTask) void activeTask.destroy().catch(() => undefined)
    }
  }, [projectId, paper.id, reloadToken])

  useEffect(() => {
    let disposed = false
    setAnnotationsLoading(true)
    setAnnotationsError('')

    getAPI()
      .annotations.list(projectId, paper.id)
      .then((rows) => {
        if (!disposed) setAnnotations(rows)
      })
      .catch((error: unknown) => {
        if (!disposed) setAnnotationsError(readableError(error))
      })
      .finally(() => {
        if (!disposed) setAnnotationsLoading(false)
      })

    return () => {
      disposed = true
    }
  }, [projectId, paper.id])

  useEffect(() => {
    if (!pdfDoc || status !== 'ready') return
    let disposed = false
    let renderTask: RenderTask | null = null
    let textLayer: TextLayer | null = null
    const canvas = canvasRef.current
    const textLayerContainer = textLayerRef.current
    if (!canvas || !textLayerContainer) return

    setRendering(true)
    setPageReady(false)
    setPageError('')
    const dpr = Math.min(window.devicePixelRatio || 1, 2)

    const renderPage = async (): Promise<void> => {
      try {
        const page = await pdfDoc.getPage(pageNumber)
        if (disposed) return
        const viewport = page.getViewport({ scale })
        setPageSize({ width: viewport.width, height: viewport.height })

        canvas.width = Math.max(1, Math.floor(viewport.width * dpr))
        canvas.height = Math.max(1, Math.floor(viewport.height * dpr))
        canvas.style.width = `${viewport.width}px`
        canvas.style.height = `${viewport.height}px`

        renderTask = page.render({
          canvas,
          viewport,
          transform: dpr === 1 ? undefined : [dpr, 0, 0, dpr, 0, 0]
        })
        await renderTask.promise
        if (disposed) return

        const textContent = await page.getTextContent()
        if (disposed) return
        textLayerContainer.replaceChildren()
        textLayer = new TextLayer({
          textContentSource: textContent,
          container: textLayerContainer,
          viewport
        })
        await textLayer.render()
        if (disposed) return
        setPageReady(true)
      } catch (error) {
        if (disposed || isRenderingCancelled(error)) return
        setPageError(readableError(error) || '这一页渲染失败，请重试。')
      } finally {
        if (!disposed) setRendering(false)
      }
    }

    void renderPage()

    return () => {
      disposed = true
      renderTask?.cancel()
      textLayer?.cancel()
    }
  }, [pdfDoc, pageNumber, scale, status, pageRetryToken])

  useEffect(() => {
    if (!autoFit || !rawPageSize.width) return
    const stage = stageRef.current
    if (!stage) return

    const resize = (width: number): void => {
      if (width <= 0) return
      const next = clamp((width - PAGE_GUTTER) / rawPageSize.width, MIN_SCALE, MAX_SCALE)
      setScale(Number(next.toFixed(3)))
    }

    resize(stage.clientWidth)
    const observer = new ResizeObserver((entries) => {
      const entry = entries[0]
      if (entry) resize(entry.contentRect.width)
    })
    observer.observe(stage)
    return () => observer.disconnect()
  }, [autoFit, rawPageSize.width])

  useEffect(() => {
    const handleSelectionChange = (): void => {
      if (composerOpenRef.current) return
      const selection = window.getSelection()
      if (!selection || selection.isCollapsed || selection.rangeCount === 0) {
        setPendingSelection(null)
        return
      }
      const page = pageRef.current
      if (!page) return
      const range = selection.getRangeAt(0)
      if (!page.contains(range.commonAncestorContainer)) {
        setPendingSelection(null)
        return
      }
      const pageBounds = page.getBoundingClientRect()
      if (pageBounds.width <= 0 || pageBounds.height <= 0) return
      const clientRects = Array.from(range.getClientRects()).filter(
        (rect) => rect.width > 2 && rect.height > 2
      )
      if (clientRects.length === 0) {
        setPendingSelection(null)
        return
      }
      const rects = mergeSelectionRects(
        clientRects.map((rect) => ({
          x: (rect.left - pageBounds.left) / pageBounds.width,
          y: (rect.top - pageBounds.top) / pageBounds.height,
          width: rect.width / pageBounds.width,
          height: rect.height / pageBounds.height
        }))
      )
      const quote = selection.toString().replace(/\s+/g, ' ').trim().slice(0, 2000)
      if (!quote || rects.length === 0) {
        setPendingSelection(null)
        return
      }
      composerOpenRef.current = true
      setSaveError('')
      setPendingSelection({
        page: pageNumber,
        quote,
        rects,
        note: '',
        color: 'amber'
      })
    }

    const scheduleCapture = (): void => {
      if (selectionTimerRef.current !== null) window.clearTimeout(selectionTimerRef.current)
      selectionTimerRef.current = window.setTimeout(() => {
        selectionTimerRef.current = null
        handleSelectionChange()
      }, 30)
    }

    const handlePointerDown = (event: MouseEvent): void => {
      const target = event.target as Element | null
      if (target?.closest('.paper-reader-composer')) return
      if (composerOpenRef.current) {
        composerOpenRef.current = false
        setPendingSelection(null)
        setSaveError('')
      }
    }

    document.addEventListener('mouseup', scheduleCapture)
    document.addEventListener('keyup', scheduleCapture)
    document.addEventListener('mousedown', handlePointerDown)
    return () => {
      document.removeEventListener('mouseup', scheduleCapture)
      document.removeEventListener('keyup', scheduleCapture)
      document.removeEventListener('mousedown', handlePointerDown)
      if (selectionTimerRef.current !== null) {
        window.clearTimeout(selectionTimerRef.current)
        selectionTimerRef.current = null
      }
    }
  }, [pageNumber])

  useEffect(() => {
    if (!pageReady || !focusAnnotationId) return
    const annotation = annotations.find((item) => item.id === focusAnnotationId)
    if (!annotation || annotation.page !== pageNumber) return
    const page = pageRef.current
    const stage = stageRef.current
    const firstRect = annotation.rects[0]
    if (page && stage && firstRect) {
      const pageBounds = page.getBoundingClientRect()
      const stageBounds = stage.getBoundingClientRect()
      const top = pageBounds.top - stageBounds.top + stage.scrollTop + firstRect.y * pageBounds.height - 96
      stage.scrollTo({ top: Math.max(0, top), behavior: 'smooth' })
    }
    setFocusAnnotationId(null)
  }, [pageReady, focusAnnotationId, annotations, pageNumber])

  useEffect(() => {
    const closeOnEscape = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape') return
      if (composerOpenRef.current) {
        composerOpenRef.current = false
        setPendingSelection(null)
        setSaveError('')
        window.getSelection()?.removeAllRanges()
        return
      }
      if (deleteTarget) {
        setDeleteTarget(null)
        return
      }
      onClose()
    }
    document.addEventListener('keydown', closeOnEscape)
    return () => document.removeEventListener('keydown', closeOnEscape)
  }, [deleteTarget, onClose])

  useEffect(() => {
    const turnPage = (event: KeyboardEvent): void => {
      if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return
      if (event.altKey || event.ctrlKey || event.metaKey) return
      const target = event.target as HTMLElement | null
      if (target?.closest('input, textarea, select, [contenteditable="true"]')) return
      if (composerOpenRef.current) return
      event.preventDefault()
      goToPage(event.key === 'ArrowLeft' ? pageNumber - 1 : pageNumber + 1)
    }
    document.addEventListener('keydown', turnPage)
    return () => document.removeEventListener('keydown', turnPage)
  }, [goToPage, pageNumber])

  const commitPageInput = (): void => {
    const value = Number.parseInt(pageInput, 10)
    if (!Number.isFinite(value)) {
      setPageInput(String(pageNumber))
      return
    }
    const next = clamp(value, 1, Math.max(pageCount, 1))
    if (next === pageNumber) setPageInput(String(pageNumber))
    else goToPage(next)
  }

  const saveAnnotation = async (): Promise<void> => {
    if (!pendingSelection || savingAnnotation) return
    setSavingAnnotation(true)
    setSaveError('')
    try {
      const input: AnnotationInput = {
        page: pendingSelection.page,
        quote: pendingSelection.quote,
        note: pendingSelection.note.trim() || undefined,
        color: pendingSelection.color,
        rects: pendingSelection.rects
      }
      const saved = await getAPI().annotations.save(projectId, paper.id, input)
      setAnnotations((current) =>
        [...current.filter((item) => item.id !== saved.id), saved].sort(compareAnnotations)
      )
      setSelectedAnnotationId(saved.id)
      setPendingSelection(null)
      composerOpenRef.current = false
      window.getSelection()?.removeAllRanges()
    } catch (error) {
      setSaveError(readableError(error))
    } finally {
      setSavingAnnotation(false)
    }
  }

  const removeAnnotation = async (id: string): Promise<void> => {
    if (deletingId) return
    setDeletingId(id)
    try {
      await getAPI().annotations.remove(projectId, id)
      setAnnotations((current) => current.filter((item) => item.id !== id))
      if (selectedAnnotationId === id) setSelectedAnnotationId(null)
      setDeleteTarget(null)
    } catch (error) {
      setAnnotationsError(readableError(error))
    } finally {
      setDeletingId(null)
    }
  }

  const inkPointsRef = useRef<InkPoint[]>([])
  const inkDrawingRef = useRef(false)

  const saveInk = async (stroke: InkStroke): Promise<void> => {
    const pageElement = pageRef.current
    const rect = strokeBounds(stroke)
    const selected = regionText(pageElement, rect)
    setInkRegion({ rect, text: selected, stroke })
    setInkAnnotationId(null)
    setInkNote('')
    try {
      const saved = await getAPI().annotations.save(projectId, paper.id, {
        page: pageNumber,
        quote: selected || `第 ${pageNumber} 页手写圈注`,
        color: penColor,
        rects: [rect],
        strokes: [stroke]
      })
      setInkAnnotationId(saved.id)
      setAnnotations((current) =>
        [...current.filter((item) => item.id !== saved.id), saved].sort(compareAnnotations)
      )
      setSelectedAnnotationId(saved.id)
    } catch (error) {
      setAnnotationsError(readableError(error))
    }
  }

  const saveInkNote = async (): Promise<void> => {
    if (!inkRegion || !inkAnnotationId || !inkNote.trim()) return
    try {
      const saved = await getAPI().annotations.save(projectId, paper.id, {
        id: inkAnnotationId,
        page: pageNumber,
        quote: inkRegion.text || `第 ${pageNumber} 页手写圈注`,
        note: inkNote.trim(),
        color: penColor,
        rects: [inkRegion.rect],
        strokes: [inkRegion.stroke]
      })
      setAnnotations((current) =>
        [...current.filter((item) => item.id !== saved.id), saved].sort(compareAnnotations)
      )
      setInkNote('')
    } catch (error) {
      setAnnotationsError(readableError(error))
    }
  }

  const beginInk = (event: React.PointerEvent<SVGSVGElement>): void => {
    if (!penMode || status !== 'ready') return
    const point = pointInPage(event)
    if (!point) return
    event.preventDefault()
    event.currentTarget.setPointerCapture(event.pointerId)
    inkDrawingRef.current = true
    inkPointsRef.current = [point]
    setInkRegion(null)
    setInkDraft({ points: [point], width: 2.2 })
  }

  const moveInk = (event: React.PointerEvent<SVGSVGElement>): void => {
    if (!inkDrawingRef.current) return
    const point = pointInPage(event)
    if (!point) return
    const points = inkPointsRef.current
    const last = points[points.length - 1]
    if (last && Math.hypot(point.x - last.x, point.y - last.y) < 0.0012) return
    const next = [...points, point].slice(-600)
    inkPointsRef.current = next
    setInkDraft({ points: next, width: 2.2 })
  }

  const endInk = (event: React.PointerEvent<SVGSVGElement>): void => {
    if (!inkDrawingRef.current) return
    inkDrawingRef.current = false
    try {
      event.currentTarget.releasePointerCapture(event.pointerId)
    } catch {
      // pointer capture can already be gone after a cancel
    }
    const points = inkPointsRef.current
    inkPointsRef.current = []
    setInkDraft(null)
    if (points.length < 2) return
    void saveInk({ points, width: 2.2 })
  }

  const askPaper = async (preset?: string, contextText?: string): Promise<void> => {
    const text = (preset ?? question).trim()
    if (!text || asking) return
    const request: PaperAskRequest = {
      question: text,
      page: pageNumber,
      ...(contextText?.trim() ? { contextText: contextText.trim() } : {})
    }
    setAsking(true)
    setAskError('')
    setQuestion(text)
    setAskResult(null)
    try {
      const result = await getAPI().annotations.ask(projectId, paper.id, request)
      setAskResult(result)
      setAskedQuestion(text)
      setAskPage(pageNumber)
    } catch (error) {
      setAskError(readableError(error))
    } finally {
      setAsking(false)
    }
  }

  const askAboutInk = async (): Promise<void> => {
    if (!inkRegion) return
    const selected = inkRegion.text
    setInkRegion(null)
    setRailTab('ask')
    setRailOpen(true)
    await askPaper('请解释我圈出的这段内容，并说明它在论文论证中的作用。', selected)
  }

  const composerStyle = ((): React.CSSProperties | undefined => {
    if (!pendingSelection) return undefined
    const first = pendingSelection.rects[0]
    if (!first) return undefined
    const anchorTop = first.y * pageSize.height
    const anchorBottom = (first.y + first.height) * pageSize.height
    const composerWidth = Math.min(COMPOSER_WIDTH, Math.max(220, pageSize.width - 16))
    const left = clamp(
      first.x * pageSize.width - 14,
      8,
      Math.max(8, pageSize.width - composerWidth - 8)
    )
    if (anchorTop >= pageSize.height * 0.55) {
      return {
        left,
        maxWidth: composerWidth,
        top: Math.max(8, anchorTop - 10),
        transform: 'translateY(-100%)'
      }
    }
    return {
      left,
      maxWidth: composerWidth,
      bottom: Math.max(8, pageSize.height - anchorBottom + 12)
    }
  })()

  const inkAskStyle = ((): React.CSSProperties | undefined => {
    if (!inkRegion) return undefined
    const width = Math.min(292, Math.max(220, pageSize.width - 16))
    const left = clamp(inkRegion.rect.x * pageSize.width - 8, 8, Math.max(8, pageSize.width - width - 8))
    const anchor = (inkRegion.rect.y + inkRegion.rect.height) * pageSize.height
    if (anchor >= pageSize.height * 0.68) {
      return { left, width, top: Math.max(8, inkRegion.rect.y * pageSize.height - 10), transform: 'translateY(-100%)' }
    }
    return { left, width, top: Math.min(pageSize.height - 140, anchor + 10) }
  })()

  return (
    <div
      ref={rootRef}
      className={cx('paper-reader', !railOpen && 'paper-reader--rail-closed')}
      role="dialog"
      aria-modal="true"
      aria-label={`阅读文献：${paper.title}`}
      tabIndex={-1}
    >
      <header className="paper-reader-bar">
        <div className="paper-reader-bar__identity">
          <span className="paper-reader-bar__eyebrow mono">
            PDF READER · {String(pageNumber).padStart(2, '0')}
          </span>
          <h1 className="paper-reader-bar__title" title={paper.title}>
            {paper.title}
          </h1>
          <span className="paper-reader-bar__meta">
            {paper.authors.length > 0 ? splitAuthors(paper.authors) : '作者未注明'}
            {paper.year ? ` · ${paper.year}` : ''}
            {paper.venue ? ` · ${paper.venue}` : ''}
          </span>
        </div>

        <div className="paper-reader-bar__tools">
          <div className="paper-reader-pager">
            <IconButton
              label="上一页"
              className="paper-reader-tool"
              disabled={status !== 'ready' || pageNumber <= 1}
              onClick={() => goToPage(pageNumber - 1)}
            >
              <CaretLeft size={15} />
            </IconButton>
            <label className="paper-reader-pagebox">
              <input
                value={pageInput}
                inputMode="numeric"
                aria-label="页码"
                disabled={status !== 'ready'}
                onChange={(event) => setPageInput(event.currentTarget.value.replace(/[^\d]/g, ''))}
                onBlur={commitPageInput}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    event.preventDefault()
                    event.currentTarget.blur()
                  }
                }}
              />
              <span>/ {pageCount || '—'}</span>
            </label>
            <IconButton
              label="下一页"
              className="paper-reader-tool"
              disabled={status !== 'ready' || pageNumber >= pageCount}
              onClick={() => goToPage(pageNumber + 1)}
            >
              <CaretRight size={15} />
            </IconButton>
          </div>

          <div className="paper-reader-zoom">
            <IconButton
              label="缩小"
              className="paper-reader-tool"
              disabled={status !== 'ready' || scale <= MIN_SCALE}
              onClick={() => applyScale(scale - 0.1)}
            >
              <Minus size={13} />
            </IconButton>
            <span className="paper-reader-zoom__value mono">{Math.round(scale * 100)}%</span>
            <IconButton
              label="放大"
              className="paper-reader-tool"
              disabled={status !== 'ready' || scale >= MAX_SCALE}
              onClick={() => applyScale(scale + 0.1)}
            >
              <Plus size={13} />
            </IconButton>
            <button
              type="button"
              className={cx('paper-reader-fit', autoFit && 'is-active')}
              aria-pressed={autoFit}
              disabled={status !== 'ready'}
              onClick={fitWidth}
              title="按阅读区宽度显示"
            >
              适宽
            </button>
          </div>

          <div className={cx('paper-reader-pen', penMode && 'is-active')}>
            <IconButton
              label={penMode ? '退出触控笔圈画' : '触控笔圈画'}
              className={cx('paper-reader-tool', penMode && 'is-active')}
              aria-pressed={penMode}
              disabled={status !== 'ready'}
              onClick={() => {
                setPenMode((value) => !value)
                setInkRegion(null)
                setInkDraft(null)
              }}
            >
              <PencilSimple size={16} weight={penMode ? 'fill' : 'regular'} />
            </IconButton>
            {penMode ? (
              <div className="paper-reader-pen__colors" role="group" aria-label="手写颜色">
                {ANNOTATION_COLORS.map((color) => (
                  <button
                    key={color.value}
                    type="button"
                    className={cx(
                      'paper-reader-pen__swatch',
                      `paper-reader-pen__swatch--${color.value}`,
                      penColor === color.value && 'is-active'
                    )}
                    aria-label={`手写颜色：${color.label}`}
                    aria-pressed={penColor === color.value}
                    onClick={() => setPenColor(color.value)}
                  />
                ))}
              </div>
            ) : null}
          </div>
          <IconButton
            label={railOpen ? '收起侧栏' : '展开侧栏'}
            className={cx('paper-reader-tool', railOpen && 'is-active')}
            aria-pressed={railOpen}
            onClick={() => setRailOpen((open) => !open)}
          >
            <SidebarSimple size={16} weight={railOpen ? 'fill' : 'regular'} />
          </IconButton>
          <IconButton label="关闭阅读器" className="paper-reader-tool" onClick={onClose}>
            <X size={15} />
          </IconButton>
        </div>
      </header>

      <div className="paper-reader-body">
        <div ref={stageRef} className="paper-reader-stage">
          {status === 'loading' ? (
            <ReaderState
              variant="loading"
              title="正在装订 PDF…"
              description="正在读取文件并准备文本层，较大的文献可能需要几秒。"
            />
          ) : null}

          {status === 'no-pdf' ? (
            <ReaderState
              variant="no-pdf"
              title="这篇文献还没有绑定 PDF 文件"
              description="请到文献详情里点「绑定 PDF」，或在导入时选择 PDF 文件。绑定后回到这里点「重新检查」，批注与 AI 问答就会跟随新文件。"
              actions={
                <>
                  <button type="button" className="paper-reader-state__btn" onClick={onClose}>
                    返回文献
                  </button>
                  <button
                    type="button"
                    className="paper-reader-state__btn paper-reader-state__btn--ghost"
                    onClick={() => setReloadToken((token) => token + 1)}
                  >
                    重新检查
                  </button>
                </>
              }
            />
          ) : null}

          {status === 'error' ? (
            <ReaderState
              variant="error"
              title="这份 PDF 没能打开"
              description={loadError}
              actions={
                <>
                  <button
                    type="button"
                    className="paper-reader-state__btn"
                    onClick={() => setReloadToken((token) => token + 1)}
                  >
                    重试
                  </button>
                  <button
                    type="button"
                    className="paper-reader-state__btn paper-reader-state__btn--ghost"
                    onClick={onClose}
                  >
                    关闭阅读器
                  </button>
                </>
              }
            />
          ) : null}

          {status === 'ready' ? (
            <div className="paper-reader-page-wrap">
              <div
                ref={pageRef}
                className={cx('paper-reader-page', penMode && 'is-pen-mode')}
                style={
                  {
                    width: pageSize.width,
                    height: pageSize.height,
                    '--total-scale-factor': String(scale),
                    '--scale-round-x': '1px',
                    '--scale-round-y': '1px'
                  } as React.CSSProperties
                }
              >
                <canvas ref={canvasRef} className="paper-reader-canvas" />
                <div ref={textLayerRef} className="paper-reader-text-layer" />

                <svg
                  className="paper-reader-ink-layer"
                  viewBox="0 0 1000 1000"
                  preserveAspectRatio="none"
                  aria-hidden={!penMode}
                  onPointerDown={beginInk}
                  onPointerMove={moveInk}
                  onPointerUp={endInk}
                  onPointerCancel={endInk}
                >
                  {pageAnnotations.flatMap((annotation) =>
                    annotation.strokes.map((stroke, index) => (
                      <polyline
                        key={`${annotation.id}-ink-${index}`}
                        className={cx(
                          'paper-reader-ink',
                          `paper-reader-ink--${annotation.color}`,
                          selectedAnnotationId === annotation.id && 'is-active'
                        )}
                        points={stroke.points.map((point) => `${point.x * 1000},${point.y * 1000}`).join(' ')}
                        strokeWidth={stroke.width ?? 2.2}
                        vectorEffect="non-scaling-stroke"
                      />
                    ))
                  )}
                  {inkDraft ? (
                    <polyline
                      className={cx('paper-reader-ink', 'is-draft', `paper-reader-ink--${penColor}`)}
                      points={inkDraft.points
                        .map((point) => `${point.x * 1000},${point.y * 1000}`)
                        .join(' ')}
                      strokeWidth={inkDraft.width ?? 2.2}
                      vectorEffect="non-scaling-stroke"
                    />
                  ) : null}
                </svg>

                {pageAnnotations
                  .filter((annotation) => annotation.strokes.length === 0)
                  .map((annotation) =>
                  annotation.rects.map((rect, index) => (
                    <span
                      key={`${annotation.id}-${index}`}
                      className={cx(
                        'paper-reader-highlight',
                        `paper-reader-highlight--${annotation.color}`,
                        selectedAnnotationId === annotation.id && 'is-active'
                      )}
                      style={{
                        left: `${rect.x * 100}%`,
                        top: `${rect.y * 100}%`,
                        width: `${rect.width * 100}%`,
                        height: `${rect.height * 100}%`
                      }}
                    />
                  ))
                )}

                {pendingSelection
                  ? pendingSelection.rects.map((rect, index) => (
                      <span
                        key={`pending-${index}`}
                        className="paper-reader-pending"
                        style={{
                          left: `${rect.x * 100}%`,
                          top: `${rect.y * 100}%`,
                          width: `${rect.width * 100}%`,
                          height: `${rect.height * 100}%`
                        }}
                      />
                    ))
                  : null}

                {!pageReady && !pageError ? (
                  <div className="paper-reader-page-status" aria-live="polite">
                    <Spinner size={16} />
                    <span>正在渲染第 {pageNumber} 页…</span>
                  </div>
                ) : null}

                {pageError ? (
                  <div className="paper-reader-page-error" role="alert">
                    <WarningCircle size={22} weight="duotone" />
                    <p>{pageError}</p>
                    <Button
                      size="sm"
                      icon={<ArrowClockwise size={14} />}
                      onClick={() => setPageRetryToken((token) => token + 1)}
                    >
                      重试这一页
                    </Button>
                  </div>
                ) : null}

                {pendingSelection && composerStyle ? (
                  <SelectionComposer
                    selection={pendingSelection}
                    style={composerStyle}
                    saving={savingAnnotation}
                    error={saveError}
                    onColorChange={(color) => {
                      setPendingSelection((current) => (current ? { ...current, color } : current))
                    }}
                    onNoteChange={(note) => {
                      setPendingSelection((current) => (current ? { ...current, note } : current))
                    }}
                    onCancel={() => {
                      composerOpenRef.current = false
                      setPendingSelection(null)
                      setSaveError('')
                      window.getSelection()?.removeAllRanges()
                    }}
                    onSave={() => void saveAnnotation()}
                  />
                ) : null}

                {inkRegion && inkAskStyle ? (
                  <div
                    className="paper-reader-ink-ask"
                    style={inkAskStyle}
                    onPointerDown={(event) => event.stopPropagation()}
                  >
                    <span className="paper-reader-eyebrow">PEN NOTE · P.{pageNumber}</span>
                    <p>
                      {inkRegion.text
                        ? `识别到 ${inkRegion.text.length} 字圈选内容。墨迹已保存，可以就这块内容向 AI 提问。`
                        : '墨迹已保存。这一圈没有识别到文字，可继续用文本选择批注。'}
                    </p>
                    <input
                      className="input"
                      value={inkNote}
                      onChange={(event) => setInkNote(event.currentTarget.value)}
                      placeholder="给这条手写圈注加一句备注（可选）"
                      maxLength={400}
                    />
                    <div className="paper-reader-ink-ask__actions">
                      {inkNote.trim() ? (
                        <Button size="sm" variant="ghost" onClick={() => void saveInkNote()}>
                          保存备注
                        </Button>
                      ) : null}
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => setInkRegion(null)}
                      >
                        关闭
                      </Button>
                      <Button
                        size="sm"
                        icon={<ChatCircleText size={13} />}
                        disabled={!inkRegion.text || asking}
                        onClick={() => void askAboutInk()}
                      >
                        就圈选提问
                      </Button>
                    </div>
                  </div>
                ) : null}
              </div>

              <div className="paper-reader-pagefoot">
                <span className="paper-reader-pagefoot__page mono">
                  P.{pageNumber} / {pageCount}
                </span>
                <span className="paper-reader-pagefoot__hint">
                  ← → 翻页 · 选中文字添加批注 · Esc 退出
                </span>
                <span className="paper-reader-pagefoot__zoom mono">
                  {rendering ? '渲染中' : `${Math.round(scale * 100)}%`}
                </span>
              </div>
            </div>
          ) : null}
        </div>

        {railOpen ? (
          <aside className="paper-reader-rail" aria-label="批注与 AI 问答">
            <div className="paper-reader-rail__tabs" role="tablist" aria-label="阅读侧栏">
              <button
                type="button"
                role="tab"
                aria-selected={railTab === 'annotations'}
                className={cx('paper-reader-rail__tab', railTab === 'annotations' && 'is-active')}
                onClick={() => setRailTab('annotations')}
              >
                <HighlighterCircle
                  size={14}
                  weight={railTab === 'annotations' ? 'fill' : 'regular'}
                />
                批注
                <span className="paper-reader-rail__count">{annotations.length}</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={railTab === 'ask'}
                className={cx('paper-reader-rail__tab', railTab === 'ask' && 'is-active')}
                onClick={() => setRailTab('ask')}
              >
                <ChatCircleText size={14} weight={railTab === 'ask' ? 'fill' : 'regular'} />
                AI 问答
                {askResult ? <span className="paper-reader-rail__dot" aria-hidden /> : null}
              </button>
            </div>

            {railTab === 'annotations' ? (
              <div className="paper-reader-panel">
                <div className="paper-reader-panel__head">
                  <span className="paper-reader-eyebrow">阅读批注</span>
                  <span className="paper-reader-panel__hint">
                    {annotations.length > 0 ? `${annotations.length} 条` : '选中文字即可标记'}
                  </span>
                </div>

                {annotationsError ? (
                  <div className="paper-reader-rail-error" role="alert">
                    <WarningCircle size={14} />
                    <span>{annotationsError}</span>
                  </div>
                ) : null}

                {annotationsLoading ? (
                  <div className="paper-reader-rail-loading">
                    <Spinner size={15} />
                    <span>正在读取批注…</span>
                  </div>
                ) : annotationGroups.length === 0 && !annotationsError ? (
                  <div className="paper-reader-ann-empty">
                    <Quotes size={22} weight="duotone" />
                    {status === 'ready' || status === 'loading' ? (
                      <>
                        <p>还没有批注。在 PDF 里选中一段文字，就可以用四种颜色标记，并写下你的想法。</p>
                        <span>批注会按页码归在这里，点击可回到原文。</span>
                      </>
                    ) : (
                      <>
                        <p>还没有批注。绑定 PDF 并重新打开后，标记会按页码归在这里。</p>
                        <span>当前文献没有可渲染的 PDF 文件。</span>
                      </>
                    )}
                  </div>
                ) : (
                  <div className="paper-reader-ann-groups">
                    {annotationGroups.map(([groupPage, rows]) => (
                      <section key={groupPage} className="paper-reader-ann-group">
                        <header className="paper-reader-ann-group__head">
                          <span className="paper-reader-page-badge mono">
                            P.{String(groupPage).padStart(2, '0')}
                          </span>
                          <span className="paper-reader-ann-group__rule" aria-hidden />
                          <span className="paper-reader-ann-group__count mono">{rows.length}</span>
                        </header>
                        {rows.map((annotation) => (
                          <div
                            key={annotation.id}
                            className={cx(
                              'paper-reader-ann',
                              selectedAnnotationId === annotation.id && 'is-active'
                            )}
                          >
                            <button
                              type="button"
                              className="paper-reader-ann__main"
                              onClick={() => openAnnotation(annotation)}
                            >
                              <span
                                className={cx(
                                  'paper-reader-ann__bar',
                                  `paper-reader-ann__bar--${annotation.color}`
                                )}
                                aria-hidden
                              />
                              <span className="paper-reader-ann__content">
                                <span className="paper-reader-ann__quote">“{annotation.quote}”</span>
                                {annotation.note ? (
                                  <span className="paper-reader-ann__note">{annotation.note}</span>
                                ) : null}
                              </span>
                            </button>
                            <div className="paper-reader-ann__foot">
                              <span
                                className={cx(
                                  'paper-reader-dot',
                                  `paper-reader-dot--${annotation.color}`
                                )}
                              />
                              <span className="paper-reader-ann__time mono">
                                {formatDate(annotation.createdAt, true)}
                              </span>
                              <button
                                type="button"
                                className="paper-reader-ann__remove"
                                aria-label="删除这条批注"
                                title="删除"
                                onClick={() => setDeleteTarget(annotation.id)}
                              >
                                <Trash size={13} />
                              </button>
                            </div>
                            {deleteTarget === annotation.id ? (
                              <div
                                className="paper-reader-ann__confirm"
                                role="alertdialog"
                                aria-label="确认删除批注"
                              >
                                <span>删除这条批注？</span>
                                <span className="paper-reader-ann__confirm-actions">
                                  <button type="button" onClick={() => setDeleteTarget(null)}>
                                    取消
                                  </button>
                                  <button
                                    type="button"
                                    className="paper-reader-ann__confirm-danger"
                                    disabled={deletingId === annotation.id}
                                    onClick={() => void removeAnnotation(annotation.id)}
                                  >
                                    {deletingId === annotation.id ? '删除中…' : '确认删除'}
                                  </button>
                                </span>
                              </div>
                            ) : null}
                          </div>
                        ))}
                      </section>
                    ))}
                  </div>
                )}
              </div>
            ) : (
              <div className="paper-reader-ask">
                <div className="paper-reader-ask__scroll">
                  <div className="paper-reader-panel__head">
                    <span className="paper-reader-eyebrow">AI 问答</span>
                    <span className="paper-reader-panel__hint">
                      {status === 'ready' ? `当前第 ${pageNumber} 页` : '未绑定 PDF'}
                    </span>
                  </div>
                  <p className="paper-reader-ask__lede">
                    基于这篇文献的正文回答，并用 [p.N] 标注出处。回答仅供阅读辅助，请回到原文核对。
                  </p>

                  {askError ? (
                    <div className="paper-reader-ask__error" role="alert">
                      <WarningCircle size={15} />
                      <div>
                        <strong>这次没有问成</strong>
                        <span>{askError}</span>
                      </div>
                    </div>
                  ) : null}

                  {asking ? (
                    <div className="paper-reader-ask__loading" aria-live="polite">
                      <Spinner size={16} />
                      <div>
                        <strong>正在读这一页…</strong>
                        <span>检索上下文并组织引用，通常需要几秒。</span>
                      </div>
                    </div>
                  ) : null}

                  {askResult ? (
                    <div className="paper-reader-answer">
                      <div className="paper-reader-answer__q">
                        <span className="paper-reader-eyebrow">
                          提问{askPage !== null ? ` · 第 ${askPage} 页` : ''}
                        </span>
                        <p>{askedQuestion}</p>
                      </div>
                      <div className="paper-reader-answer__body">
                        <Markdown>{askResult.answer}</Markdown>
                      </div>
                      {askResult.citations.length > 0 ? (
                        <div className="paper-reader-cites">
                          <span className="paper-reader-eyebrow">引用</span>
                          {askResult.citations.map((citation, index) => (
                            <button
                              key={`${citation.page}-${index}`}
                              type="button"
                              className="paper-reader-cite"
                              onClick={() => goToPage(citation.page)}
                            >
                              <span className="paper-reader-cite__page mono">[p.{citation.page}]</span>
                              <span className="paper-reader-cite__quote">{citation.quote}</span>
                            </button>
                          ))}
                        </div>
                      ) : null}
                      {askResult.model ? (
                        <p className="paper-reader-answer__model mono">{askResult.model}</p>
                      ) : null}
                    </div>
                  ) : null}

                  {!askResult && !asking ? (
                    <div className="paper-reader-ask__suggest">
                      <span className="paper-reader-eyebrow">可以这样问</span>
                      {ASK_SUGGESTIONS.map((suggestion) => (
                        <button
                          key={suggestion}
                          type="button"
                          className="paper-reader-chip"
                          onClick={() => void askPaper(suggestion)}
                        >
                          {suggestion}
                        </button>
                      ))}
                    </div>
                  ) : null}
                </div>

                <div className="paper-reader-ask__composer">
                  <textarea
                    className="paper-reader-ask__input"
                    value={question}
                    rows={3}
                    placeholder={`针对第 ${pageNumber} 页提问…`}
                    onChange={(event) => setQuestion(event.currentTarget.value)}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
                        event.preventDefault()
                        void askPaper()
                      }
                    }}
                  />
                  <div className="paper-reader-ask__composer-foot">
                    <span className="paper-reader-ask__target">{askScope}</span>
                    <Button
                      variant="primary"
                      size="sm"
                      icon={<PaperPlaneRight size={13} />}
                      loading={asking}
                      disabled={!question.trim()}
                      onClick={() => void askPaper()}
                    >
                      提问
                    </Button>
                  </div>
                </div>
              </div>
            )}
          </aside>
        ) : null}
      </div>
    </div>
  )
}

function ReaderState({
  variant,
  title,
  description,
  actions
}: {
  variant: 'loading' | 'no-pdf' | 'error'
  title: string
  description: string
  actions?: React.ReactNode
}): React.JSX.Element {
  return (
    <div
      className={cx('paper-reader-state', `paper-reader-state--${variant}`)}
      role={variant === 'error' ? 'alert' : 'status'}
    >
      <span className="paper-reader-state__icon">
        {variant === 'loading' ? (
          <Spinner light size={20} />
        ) : variant === 'no-pdf' ? (
          <FileArrowUp size={23} weight="duotone" />
        ) : (
          <WarningCircle size={23} weight="duotone" />
        )}
      </span>
      <span className="paper-reader-state__index mono">SCIARK · PDF READER</span>
      <h2 className="paper-reader-state__title">{title}</h2>
      <p className="paper-reader-state__hint">{description}</p>
      {actions ? <div className="paper-reader-state__actions">{actions}</div> : null}
    </div>
  )
}

function SelectionComposer({
  selection,
  style,
  saving,
  error,
  onColorChange,
  onNoteChange,
  onCancel,
  onSave
}: {
  selection: PendingSelection
  style: React.CSSProperties
  saving: boolean
  error: string
  onColorChange: (color: AnnotationColor) => void
  onNoteChange: (note: string) => void
  onCancel: () => void
  onSave: () => void
}): React.JSX.Element {
  return (
    <div
      className="paper-reader-composer"
      style={style}
      role="dialog"
      aria-label="新建批注"
      onMouseDown={(event) => event.stopPropagation()}
    >
      <div className="paper-reader-composer__head">
        <span className="paper-reader-eyebrow">
          批注 · P.{String(selection.page).padStart(2, '0')}
        </span>
        <button
          type="button"
          className="paper-reader-composer__close"
          aria-label="取消这条批注"
          onClick={onCancel}
        >
          <X size={11} />
        </button>
      </div>
      <p className="paper-reader-composer__quote">
        “{selection.quote.length > 150 ? `${selection.quote.slice(0, 150)}…` : selection.quote}”
      </p>
      <div className="paper-reader-composer__colors" role="radiogroup" aria-label="批注颜色">
        {ANNOTATION_COLORS.map((color) => (
          <button
            key={color.value}
            type="button"
            role="radio"
            aria-checked={selection.color === color.value}
            aria-label={color.label}
            title={color.label}
            className={cx(
              'paper-reader-swatch',
              `paper-reader-swatch--${color.value}`,
              selection.color === color.value && 'is-active'
            )}
            onClick={() => onColorChange(color.value)}
          >
            {selection.color === color.value ? <Check size={10} weight="bold" /> : null}
          </button>
        ))}
        <span className="paper-reader-composer__color-name">
          {ANNOTATION_COLORS.find((color) => color.value === selection.color)?.label}
        </span>
      </div>
      <textarea
        className="paper-reader-composer__note"
        value={selection.note}
        rows={3}
        placeholder="写点笔记（可选）…"
        onChange={(event) => onNoteChange(event.currentTarget.value)}
      />
      {error ? <p className="paper-reader-composer__error">{error}</p> : null}
      <div className="paper-reader-composer__actions">
        <Button size="sm" variant="ghost" onClick={onCancel}>
          取消
        </Button>
        <Button size="sm" variant="primary" loading={saving} onClick={onSave}>
          保存批注
        </Button>
      </div>
    </div>
  )
}
