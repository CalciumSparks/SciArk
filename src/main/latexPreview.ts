import { app } from 'electron'
import { execFile } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { promisify } from 'node:util'
import type {
  LatexCompileError,
  LatexCompileRequest,
  LatexCompileResult
} from '../shared/latexPreview'

const execFileAsync = promisify(execFile)
const MAX_SOURCE_BYTES = 1_500_000
const COMPILE_TIMEOUT_MS = 75_000

function resourcesRoot(): string {
  return app.isPackaged ? process.resourcesPath : join(app.getAppPath(), 'resources')
}

function tectonicBinary(): string {
  const configured = process.env.TECTONIC_PATH?.trim()
  if (configured) return configured
  const bundled = join(resourcesRoot(), 'tectonic', process.platform === 'win32' ? 'tectonic.exe' : 'tectonic')
  if (existsSync(bundled)) return bundled
  return process.platform === 'win32' ? 'tectonic.exe' : 'tectonic'
}

function cacheDir(): string {
  const bundled = join(resourcesRoot(), 'tectonic', 'cache')
  if (existsSync(bundled)) return bundled
  return join(app.getPath('userData'), 'tectonic-cache')
}

/**
 * Tectonic uses XeTeX, so CJK text needs a CJK-capable package. Most SciArk
 * templates inherit from `article`; inject ctex only for previews that need it.
 * The stored LaTeX source is never modified.
 */
function prepareSource(source: string): { source: string; adjusted: boolean; warnings: string[] } {
  let next = source.replace(/\r\n/g, '\n')
  const warnings: string[] = []
  let adjusted = false

  if (!/\\documentclass\b/.test(next)) {
    throw new Error('LaTeX 源缺少 \\documentclass，无法编译。')
  }
  if (!/\\begin\s*\{document\}/.test(next)) {
    throw new Error('LaTeX 源缺少 \\begin{document}，无法编译。')
  }

  const cjk = /[\u3400-\u9fff]/.test(next)
  const hasCjkPackage = /\\usepackage(?:\[[^\]]*\])?\{ctex\}|\\documentclass(?:\[[^\]]*\])?\{ctex(?:art|book|report)\}/.test(next)
  if (cjk && !hasCjkPackage) {
    next = next.replace(/(\\documentclass(?:\[[^\]]*\])?\{[^}]+\})/, '$1\n\\usepackage[UTF8,fontset=fandol]{ctex}')
    adjusted = true
    warnings.push('预览自动加载 ctex（Fandol 字体），未改动已保存的 LaTeX。')
  }

  // The references section is already part of the manuscript. A missing .bst
  // or .bib would abort the whole preview, so omit only the bibliography pass.
  const withoutBib = next.replace(/^[ \t]*\\(?:bibliographystyle|bibliography)\{[^}]*\}[ \t]*$/gm, (line) => {
    adjusted = true
    return `% SciArk preview omitted: ${line.trim()}`
  })
  if (withoutBib !== next) warnings.push('预览省略了 bibliography 编译；文末 References 仍按当前文献表显示。')
  next = withoutBib

  return { source: next, adjusted, warnings }
}

function parseErrors(log: string): LatexCompileError[] {
  const errors: LatexCompileError[] = []
  const seen = new Set<string>()
  const push = (message: string, line?: number): void => {
    const clean = message.replace(/\s+/g, ' ').trim().slice(0, 500)
    if (!clean) return
    // TeX reports missing glyphs and box warnings on the same stdout stream as
    // hard failures. They are warnings: the PDF is still produced and can be
    // previewed, so keep them out of the blocking error list.
    if (/^(Missing character|Overfull|Underfull|LaTeX Warning|Package .* Warning|Font Warning|Class .* Warning)/i.test(clean)) return
    const key = `${line ?? ''}|${clean}`
    if (seen.has(key)) return
    seen.add(key)
    errors.push({ line, message: clean })
  }

  for (const match of log.matchAll(/^.*?main\.tex:(\d+):\s*(.+)$/gm)) {
    push(match[2] ?? '', Number(match[1]))
  }
  for (const match of log.matchAll(/^! (.+)$/gm)) {
    push(match[1] ?? '')
  }
  return errors.slice(0, 12)
}

function tail(text: string, max = 30_000): string {
  return text.length > max ? text.slice(text.length - max) : text
}

export class LatexPreviewService {
  private chain: Promise<unknown> = Promise.resolve()

  compile(request: LatexCompileRequest): Promise<LatexCompileResult> {
    const run = this.chain.then(() => this.compileNow(request))
    this.chain = run.catch(() => undefined)
    return run
  }

  private async compileNow(request: LatexCompileRequest): Promise<LatexCompileResult> {
    const started = Date.now()
    const raw = String(request.source ?? '')
    if (!raw.trim()) {
      return {
        ok: false,
        errors: [{ message: 'LaTeX 源为空。' }],
        log: '',
        durationMs: 0,
        engine: 'tectonic',
        adjusted: false,
        warnings: []
      }
    }
    if (Buffer.byteLength(raw, 'utf8') > MAX_SOURCE_BYTES) {
      return {
        ok: false,
        errors: [{ message: 'LaTeX 源超过 1.5 MB，预览已跳过；请直接导出 .tex。' }],
        log: '',
        durationMs: 0,
        engine: 'tectonic',
        adjusted: false,
        warnings: []
      }
    }

    let prepared: ReturnType<typeof prepareSource>
    try {
      prepared = prepareSource(raw)
    } catch (error) {
      return {
        ok: false,
        errors: [{ message: error instanceof Error ? error.message : String(error) }],
        log: '',
        durationMs: Date.now() - started,
        engine: 'tectonic',
        adjusted: false,
        warnings: []
      }
    }

    const dir = mkdtempSync(join(tmpdir(), 'sciark-latex-'))
    const texFile = join(dir, 'main.tex')
    const pdfFile = join(dir, 'main.pdf')
    const logFile = join(dir, 'main.log')
    writeFileSync(texFile, prepared.source, 'utf8')
    if (request.bibtex?.trim()) writeFileSync(join(dir, 'references.bib'), request.bibtex, 'utf8')

    const binary = tectonicBinary()
    const args = ['--keep-logs', '--outdir', dir, texFile]
    let log = ''
    let timedOut = false
    try {
      const result = await execFileAsync(binary, args, {
        timeout: COMPILE_TIMEOUT_MS,
        windowsHide: true,
        maxBuffer: 8 * 1024 * 1024,
        env: {
          ...process.env,
          TECTONIC_CACHE_DIR: cacheDir()
        }
      })
      log = `${result.stdout ?? ''}\n${result.stderr ?? ''}`
    } catch (error) {
      const err = error as { stdout?: string; stderr?: string; message?: string; killed?: boolean }
      log = `${err.stdout ?? ''}\n${err.stderr ?? ''}\n${err.message ?? ''}`
      timedOut = Boolean(err.killed)
    }

    if (existsSync(logFile)) {
      try {
        log += `\n${readFileSync(logFile, 'utf8')}`
      } catch {
        /* log is optional */
      }
    }

    let pdfBase64: string | undefined
    if (existsSync(pdfFile)) {
      pdfBase64 = readFileSync(pdfFile).toString('base64')
    }
    const errors = parseErrors(log)
    if (!pdfBase64 && !errors.length) {
      errors.push({ message: timedOut ? '预览编译超时（75 秒）。' : 'Tectonic 未生成 PDF。' })
    }
    if (!pdfBase64 && timedOut && !errors.some((item) => item.message.includes('超时'))) {
      errors.push({ message: '预览编译超时（75 秒）。' })
    }

    try {
      rmSync(dir, { recursive: true, force: true })
    } catch {
      /* Windows may briefly hold the PDF; temp cleanup is best effort */
    }

    return {
      ok: Boolean(pdfBase64),
      pdfBase64,
      errors,
      log: tail(log),
      durationMs: Date.now() - started,
      engine: 'tectonic',
      adjusted: prepared.adjusted,
      warnings: prepared.warnings
    }
  }
}
