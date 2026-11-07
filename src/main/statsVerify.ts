import { execFile } from 'node:child_process'
import { existsSync } from 'node:fs'
import { mkdtemp, writeFile } from 'node:fs/promises'
import { tmpdir, homedir } from 'node:os'
import { join } from 'node:path'
import type { DataRow, DatasetColumn, StatsExpected, StatsRunResult, StatsSpec, StatsVerification } from '../shared/types'
import { generatePythonScript, generateRScript, generateSpssSyntax, resolveStatsSpec } from '../shared/statsCodegen'

const PYTHON_TIMEOUT = 90_000
const R_TIMEOUT = 90_000
const MAX_ROWS = 50_000

let cachedPython: string | null | undefined
let cachedR: string | null | undefined

function profileCandidates(file: string): string[] {
  const roots = [process.env.USERPROFILE, homedir(), process.env.LOCALAPPDATA].filter(Boolean) as string[]
  const out: string[] = []
  for (const root of roots) {
    out.push(join(root, 'anaconda3', file), join(root, 'miniconda3', file), join(root, 'Programs', 'Python', file))
  }
  for (const version of ['311', '312', '313', '314']) {
    for (const root of roots) out.push(join(root, 'Programs', 'Python', `Python${version}`, file))
  }
  return out
}

function discoverOnPath(executable: string): Promise<string[]> {
  return new Promise((resolve) => {
    execFile('where.exe', [executable], { timeout: 10_000, windowsHide: true }, (error, stdout) => {
      if (error) return resolve([])
      resolve(
        String(stdout)
          .split(/\r?\n/)
          .map((line) => line.trim())
          .filter((line) => line.toLowerCase().endsWith('.exe'))
      )
    })
  })
}

function pythonCandidates(): { command: string; args: string[] }[] {
  const list: { command: string; args: string[] }[] = []
  if (process.env.SCIARK_PYTHON) list.push({ command: process.env.SCIARK_PYTHON, args: [] })
  for (const candidate of profileCandidates('python.exe')) {
    if (existsSync(candidate)) list.push({ command: candidate, args: [] })
  }
  for (const candidate of ['C:\\Python313\\python.exe', 'C:\\Python312\\python.exe']) {
    if (existsSync(candidate)) list.push({ command: candidate, args: [] })
  }
  list.push({ command: 'python', args: [] })
  list.push({ command: 'python3', args: [] })
  list.push({ command: 'py', args: ['-3'] })
  return list
}

function rCandidates(): { command: string; args: string[] }[] {
  const list: { command: string; args: string[] }[] = []
  if (process.env.SCIARK_RSCRIPT) list.push({ command: process.env.SCIARK_RSCRIPT, args: [] })
  list.push({ command: 'Rscript', args: [] })
  for (const candidate of ['C:\\Program Files\\R\\R-4.4.2\\bin\\Rscript.exe', 'C:\\Program Files\\R\\R-4.3.3\\bin\\Rscript.exe']) {
    if (existsSync(candidate)) list.push({ command: candidate, args: [] })
  }
  return list
}

function probe(candidate: { command: string; args: string[] }, versionArgs: string[]): Promise<string | null> {
  return new Promise((resolve) => {
    execFile(candidate.command, [...candidate.args, ...versionArgs], { timeout: 15_000, windowsHide: true }, (error, stdout) => {
      if (error) return resolve(null)
      const line = String(stdout).trim().split('\n')[0] ?? ''
      resolve(line || candidate.command)
    })
  })
}

async function detectPython(): Promise<{ command: string; args: string[]; version: string } | null> {
  if (cachedPython === null) return null
  if (cachedPython) {
    const candidate = pythonCandidates().find((item) => item.command === cachedPython)
    if (candidate) return { ...candidate, version: cachedPython }
  }
  const onPath = (await discoverOnPath('python')).map((command) => ({ command, args: [] as string[] }))
  const onPathPy = (await discoverOnPath('py')).map((command) => ({ command, args: ['-3'] }))
  for (const candidate of [...pythonCandidates(), ...onPath, ...onPathPy]) {
    const version = await probe(candidate, ['-c', 'import sys;print(sys.version.split()[0])'])
    if (version) {
      cachedPython = candidate.command
      return { ...candidate, version }
    }
  }
  cachedPython = null
  return null
}

async function detectR(): Promise<string | null> {
  if (cachedR === null) return null
  if (cachedR) return cachedR
  const onPath = await discoverOnPath('Rscript')
  for (const candidate of [...rCandidates(), ...onPath.map((command) => ({ command, args: [] as string[] }))]) {
    const version = await probe(candidate, ['--version'])
    if (version) {
      cachedR = `${candidate.command}`
      return cachedR
    }
  }
  cachedR = null
  return null
}

function csvCell(value: unknown): string {
  if (value === null || value === undefined) return ''
  const text = typeof value === 'number' ? (Number.isFinite(value) ? String(value) : '') : String(value)
  if (/[",\n\r]/.test(text)) return `"${text.replace(/"/g, '""')}"`
  return text
}

function buildCsv(columns: DatasetColumn[], rows: DataRow[]): string {
  const header = columns.map((column) => csvCell(column.name)).join(',')
  const body = rows.slice(0, MAX_ROWS).map((row) => columns.map((column) => csvCell(row[column.key])).join(','))
  return `\uFEFF${[header, ...body].join('\r\n')}`
}

function runProcess(command: string, args: string[], timeout: number): Promise<{ stdout: string; stderr: string; error?: string }> {
  return new Promise((resolve) => {
    execFile(
      command,
      args,
      { timeout, windowsHide: true, maxBuffer: 8 * 1024 * 1024, encoding: 'utf8' },
      (error, stdout, stderr) => {
        resolve({ stdout: String(stdout ?? ''), stderr: String(stderr ?? ''), error: error ? String(error.message) : undefined })
      }
    )
  })
}

function parsePythonOutput(stdout: string): Record<string, unknown> | null {
  const lines = stdout.trim().split(/\r?\n/).reverse()
  for (const line of lines) {
    const trimmed = line.trim()
    if (!trimmed.startsWith('{')) continue
    try {
      return JSON.parse(trimmed) as Record<string, unknown>
    } catch {
      continue
    }
  }
  return null
}

function parseROutput(stdout: string): Record<string, unknown> | null {
  const result: Record<string, unknown> = {}
  let found = false
  for (const line of stdout.split(/\r?\n/)) {
    const match = line.match(/^SARK_([A-Z_]+)=(.*)$/)
    if (!match) continue
    found = true
    const key = match[1].toLowerCase()
    const raw = match[2].trim()
    result[key] = raw === 'NA' || raw === '' ? null : Number.isFinite(Number(raw)) ? Number(raw) : raw
  }
  return found ? result : null
}

function toNumber(value: unknown): number | null {
  if (typeof value === 'number' && Number.isFinite(value)) return value
  if (typeof value === 'string' && value !== 'NA') {
    const parsed = Number(value)
    if (Number.isFinite(parsed)) return parsed
  }
  return null
}

function emptyRun(engine: 'python' | 'r', interpreter: string | null, error?: string): StatsRunResult {
  return {
    engine,
    available: Boolean(interpreter),
    interpreter,
    ran: false,
    statistic: null,
    p: null,
    df: null,
    extra: {},
    error
  }
}

function closeEnough(a: number | null, b: number | null, tolerance = 1e-6): boolean {
  if (a === null || b === null) return false
  return Math.abs(a - b) <= tolerance + tolerance * Math.max(Math.abs(a), Math.abs(b))
}

export async function verifyAnalysis(input: {
  columns: DatasetColumn[]
  rows: DataRow[]
  spec: StatsSpec
  expected?: StatsExpected
}): Promise<StatsVerification> {
  const resolved = resolveStatsSpec(input.columns, input.spec)
  const pythonScript = generatePythonScript(resolved)
  const rScript = generateRScript(resolved)
  const spssSyntax = generateSpssSyntax(resolved)
  const workdir = await mkdtemp(join(tmpdir(), 'sciark-verify-'))
  const csvPath = join(workdir, 'sciark_export.csv')
  const pyPath = join(workdir, 'verify.py')
  const rPath = join(workdir, 'verify.R')
  const notes: string[] = []

  try {
    await writeFile(csvPath, buildCsv(input.columns, input.rows), 'utf8')
    await writeFile(pyPath, pythonScript, 'utf8')
    await writeFile(rPath, rScript, 'utf8')
  } catch (error) {
    notes.push(`无法写入临时复核文件：${String(error)}`)
  }

  const [python, r] = await Promise.all([runPython(pyPath, csvPath), runR(rPath, csvPath)])
  notes.push(`临时复核目录：${workdir}（可自行保留或删除）`)

  let agreement: StatsVerification['agreement'] = 'unavailable'
  const reference = input.expected
  if (reference && (reference.p !== undefined || reference.statistic !== undefined)) {
    const ran = [python, r].filter((item) => item.ran)
    if (!ran.length) agreement = 'unavailable'
    else if (
      ran.every(
        (item) =>
          (reference.p === undefined || reference.p === null || closeEnough(reference.p, item.p, 1e-8)) &&
          (reference.statistic === undefined || reference.statistic === null || closeEnough(reference.statistic, item.statistic, 1e-6))
      )
    ) {
      agreement = 'match'
    } else {
      agreement = 'mismatch'
    }
  } else if (python.ran || r.ran) {
    agreement = 'no-reference'
  }

  if (!python.available && !r.available) {
    notes.push('未检测到 Python 或 R。已生成脚本与 CSV；可安装解释器后重试，或把脚本复制到 SPSS/R 中运行。')
  } else if (!r.available) {
    notes.push('未检测到 Rscript：R 语法与 Python 复核结果仍会保留，可在装有 R 的机器上复跑。')
  }
  notes.push('SPSS 无法在此自动执行；已生成 .sps 语法，导入 CSV 后可直接运行。')

  return {
    spec: input.spec,
    expected: input.expected ?? {},
    python,
    r,
    spssSyntax,
    csvName: 'sciark_export.csv',
    columns: input.columns.map((column) => column.name),
    comparedAt: new Date().toISOString(),
    agreement,
    notes
  }
}

async function runPython(scriptPath: string, csvPath: string): Promise<StatsRunResult> {
  const python = await detectPython()
  if (!python) return emptyRun('python', null, '未检测到 Python 解释器')
  const result = await runProcess(python.command, [...python.args, scriptPath, csvPath], PYTHON_TIMEOUT)
  const parsed = parsePythonOutput(result.stdout)
  if (!parsed) {
    return {
      ...emptyRun('python', python.command, result.error ?? 'Python 未输出可解析结果'),
      ran: false,
      stdout: result.stdout.slice(-4000),
      stderr: result.stderr.slice(-4000)
    }
  }
  return {
    engine: 'python',
    available: true,
    interpreter: python.command,
    ran: true,
    statistic: toNumber(parsed.statistic),
    p: toNumber(parsed.p),
    df: toNumber(parsed.df),
    extra: (parsed.extra as Record<string, unknown>) ?? {},
    stdout: result.stdout.slice(-4000),
    stderr: result.stderr.slice(-2000)
  }
}

async function runR(scriptPath: string, csvPath: string): Promise<StatsRunResult> {
  const rscript = await detectR()
  if (!rscript) return emptyRun('r', null, '未检测到 Rscript')
  const result = await runProcess(rscript, [scriptPath, csvPath], R_TIMEOUT)
  const parsed = parseROutput(result.stdout)
  if (!parsed) {
    return {
      ...emptyRun('r', rscript, result.error ?? 'R 未输出可解析结果'),
      stdout: result.stdout.slice(-4000),
      stderr: result.stderr.slice(-4000)
    }
  }
  return {
    engine: 'r',
    available: true,
    interpreter: rscript,
    ran: true,
    statistic: toNumber(parsed.stat),
    p: toNumber(parsed.p),
    df: toNumber(parsed.df),
    extra: { effect: toNumber(parsed.effect), n: toNumber(parsed.n), test: parsed.test },
    stdout: result.stdout.slice(-4000),
    stderr: result.stderr.slice(-2000)
  }
}

export async function cleanupVerifyDir(): Promise<void> {
  // Temporary verification folders are intentionally left for inspection.
}
