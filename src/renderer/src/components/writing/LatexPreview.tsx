import { useEffect, useRef, useState } from 'react'
import { ArrowClockwise, CaretLeft, CaretRight, Minus, Plus, WarningCircle } from '@phosphor-icons/react'
import { GlobalWorkerOptions, getDocument } from 'pdfjs-dist'
import type { PDFDocumentProxy, RenderTask } from 'pdfjs-dist'

import { IconButton } from '@/components/ui/Button'
import { Spinner } from '@/components/ui/Field'
import { getAPI, readableError } from '@/lib/api'
import type { LatexCompileError } from '@shared/latexPreview'
import '@/styles/latex-preview.css'

GlobalWorkerOptions.workerSrc = new URL(
  'pdfjs-dist/build/pdf.worker.min.mjs',
  import.meta.url
).toString()

interface LatexPreviewProps {
  projectId?: string
  documentId?: string
  source: string
  bibtex?: string
}

function decodeBase64(value: string): Uint8Array {
  const raw = atob(value)
  const bytes = new Uint8Array(raw.length)
  for (let index = 0; index < raw.length; index += 1) bytes[index] = raw.charCodeAt(index)
  return bytes
}

export function LatexPreview({ projectId, documentId, source, bibtex }: LatexPreviewProps): React.JSX.Element {
  const [pdfBase64, setPdfBase64] = useState('')
  const [compiling, setCompiling] = useState(false)
  const [errors, setErrors] = useState<LatexCompileError[]>([])
  const [warnings, setWarnings] = useState<string[]>([])
  const [duration, setDuration] = useState<number | null>(null)
  const [log, setLog] = useState('')
  const [doc, setDoc] = useState<PDFDocumentProxy | null>(null)
  const [pageNumber, setPageNumber] = useState(1)
  const [pageCount, setPageCount] = useState(0)
  const [scale, setScale] = useState(1.15)
  const [rendering, setRendering] = useState(false)
  const [renderError, setRenderError] = useState('')
  const canvasRef = useRef<HTMLCanvasElement | null>(null)
  const viewportRef = useRef<HTMLDivElement | null>(null)
  const renderTaskRef = useRef<RenderTask | null>(null)
  const compileSeq = useRef(0)

  const requestCompile = (): void => {
    const seq = ++compileSeq.current
    const body = source.trim()
    if (!body) {
      setErrors([{ message: 'LaTeX 源为空。' }])
      setPdfBase64('')
      return
    }
    setCompiling(true)
    setErrors([])
    setWarnings([])
    getAPI()
      .latex.compile({ source: body, projectId, documentId, bibtex })
      .then((result) => {
        if (seq !== compileSeq.current) return
        setDuration(result.durationMs)
        setWarnings(result.warnings)
        setErrors(result.errors)
        setLog(result.log)
        if (result.ok && result.pdfBase64) setPdfBase64(result.pdfBase64)
      })
      .catch((error) => {
        if (seq !== compileSeq.current) return
        setErrors([{ message: readableError(error) }])
      })
      .finally(() => {
        if (seq === compileSeq.current) setCompiling(false)
      })
  }

  useEffect(() => {
    const timer = window.setTimeout(requestCompile, 900)
    return () => window.clearTimeout(timer)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [source, projectId, documentId])

  useEffect(() => {
    if (!pdfBase64) return
    let disposed = false
    const loading = getDocument({ data: decodeBase64(pdfBase64) })
    loading.promise
      .then((next) => {
        if (disposed) {
          void next.destroy()
          return
        }
        setDoc((previous) => {
          if (previous) void previous.destroy()
          return next
        })
        setPageCount(next.numPages)
        setPageNumber((current) => Math.min(current, next.numPages))
        setRenderError('')
      })
      .catch((error: unknown) => {
        if (!disposed) setRenderError(readableError(error))
      })
    return () => {
      disposed = true
      void loading.destroy()
    }
  }, [pdfBase64])

  useEffect(() => {
    return () => {
      renderTaskRef.current?.cancel()
      if (doc) void doc.destroy()
    }
  }, [doc])

  useEffect(() => {
    if (!doc || !canvasRef.current) return
    let disposed = false
    setRendering(true)
    setRenderError('')
    const run = async (): Promise<void> => {
      try {
        const page = await doc.getPage(pageNumber)
        if (disposed) return
        const base = page.getViewport({ scale: 1 })
        const available = Math.max(320, (viewportRef.current?.clientWidth ?? 720) - 36)
        const fit = Math.min(1.8, available / base.width)
        const viewport = page.getViewport({ scale: fit * scale })
        const canvas = canvasRef.current
        if (!canvas) return
        const context = canvas.getContext('2d')
        if (!context) return
        renderTaskRef.current?.cancel()
        const ratio = window.devicePixelRatio || 1
        canvas.width = Math.floor(viewport.width * ratio)
        canvas.height = Math.floor(viewport.height * ratio)
        canvas.style.width = `${Math.floor(viewport.width)}px`
        canvas.style.height = `${Math.floor(viewport.height)}px`
        const task = page.render({ canvas, canvasContext: context, viewport, transform: ratio === 1 ? undefined : [ratio, 0, 0, ratio, 0, 0] })
        renderTaskRef.current = task
        await task.promise
      } catch (error) {
        if (!disposed && (error as { name?: string }).name !== 'RenderingCancelledException') {
          setRenderError(readableError(error))
        }
      } finally {
        if (!disposed) setRendering(false)
      }
    }
    void run()
    return () => {
      disposed = true
      renderTaskRef.current?.cancel()
    }
  }, [doc, pageNumber, scale, pdfBase64])

  return (
    <section className="latex-preview">
      <header className="latex-preview__bar">
        <div className="latex-preview__status">
          <span className="eyebrow">LIVE TYPESET</span>
          {compiling ? <Spinner /> : null}
          <b>{compiling ? '编译中…' : errors.length ? '编译有错误' : duration !== null ? `Tectonic · ${duration} ms` : '等待编译'}</b>
          {warnings.length ? <span className="latex-preview__warn">{warnings[0]}</span> : null}
        </div>
        <div className="latex-preview__tools">
          <IconButton label="上一页" onClick={() => setPageNumber((value) => Math.max(1, value - 1))} disabled={pageNumber <= 1}>
            <CaretLeft />
          </IconButton>
          <span className="mono latex-preview__page">{pageNumber} / {pageCount || '—'}</span>
          <IconButton label="下一页" onClick={() => setPageNumber((value) => Math.min(pageCount || 1, value + 1))} disabled={!pageCount || pageNumber >= pageCount}>
            <CaretRight />
          </IconButton>
          <IconButton label="缩小" onClick={() => setScale((value) => Math.max(0.6, value - 0.1))}>
            <Minus />
          </IconButton>
          <IconButton label="放大" onClick={() => setScale((value) => Math.min(2.4, value + 0.1))}>
            <Plus />
          </IconButton>
          <IconButton label="重新编译" onClick={requestCompile}>
            <ArrowClockwise />
          </IconButton>
        </div>
      </header>

      {errors.length ? (
        <div className="latex-preview__errors" role="alert">
          <WarningCircle />
          <div>
            <b>{errors[0].line ? `第 ${errors[0].line} 行：` : ''}{errors[0].message}</b>
            {errors.length > 1 ? <span>另有 {errors.length - 1} 个错误</span> : null}
            {log ? <details><summary>编译日志</summary><pre>{log}</pre></details> : null}
          </div>
        </div>
      ) : null}

      <div className="latex-preview__viewport" ref={viewportRef}>
        {renderError ? <div className="latex-preview__empty">{renderError}</div> : null}
        {!renderError && !pdfBase64 && !compiling ? (
          <div className="latex-preview__empty">左侧编辑 LaTeX，右侧会显示排版结果。</div>
        ) : null}
        {pdfBase64 ? (
          <div className={cxPreview(rendering)}>
            <canvas ref={canvasRef} aria-label="LaTeX 排版预览" />
          </div>
        ) : null}
      </div>
      <footer className="latex-preview__foot">
        <span>预览会兼容性注入 ctex/Fandol 并省略 bibliography 编译，不会改写已保存的 LaTeX。</span>
        <span className="mono">{pdfBase64 ? 'PDF' : 'NO PDF'}</span>
      </footer>
    </section>
  )
}

function cxPreview(rendering: boolean): string {
  return `latex-preview__paper${rendering ? ' is-rendering' : ''}`
}

