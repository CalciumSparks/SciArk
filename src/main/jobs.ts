import { spawn, spawnSync, type ChildProcessWithoutNullStreams } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { randomUUID } from 'node:crypto'
import { electronApi } from './electronFacade'
import type { SciArkDB } from './db'
import type { ProjectStore } from './projectStore'
import type { SettingsStore } from './settings'
import type { ComputeJob, JobEvent, JobInput, RuntimeInfo } from '../shared/jobs'

const MAX_STREAM_CHARS = 240_000

function commandVersion(command: string, args: string[]): string {
  try {
    const result = spawnSync(command, args, { encoding: 'utf8', timeout: 5000, windowsHide: true })
    if (result.error) return ''
    const out = `${result.stdout ?? ''}${result.stderr ?? ''}`.trim()
    return out.split(/\r?\n/)[0]?.slice(0, 120) ?? ''
  } catch {
    return ''
  }
}

export class JobService {
  private db: SciArkDB
  private projects: ProjectStore
  private settings: SettingsStore
  private emit: (event: JobEvent) => void
  private queue: { projectId: string; jobId: string }[] = []
  private running = false
  private children = new Map<string, ChildProcessWithoutNullStreams>()
  private cancelled = new Set<string>()
  private reconciled = new Set<string>()
  private runtimeCache: RuntimeInfo[] | null = null

  constructor(db: SciArkDB, projects: ProjectStore, settings: SettingsStore, emit: (event: JobEvent) => void) {
    this.db = db
    this.projects = projects
    this.settings = settings
    this.emit = emit
  }

  runtimes(force = false): RuntimeInfo[] {
    if (this.runtimeCache && !force) return this.runtimeCache
    const configured = this.settings.getAll().compute
    const python = this.resolvePython(configured.pythonPath)
    const r = this.resolveR(configured.rPath)
    this.runtimeCache = [python, r]
    return this.runtimeCache
  }

  private resolvePython(configuredPath: string): RuntimeInfo {
    const path = configuredPath.trim()
    if (path) {
      const version = commandVersion(path, ['--version'])
      return {
        kind: 'python',
        available: Boolean(version),
        command: path,
        version,
        manual: true,
        hint: version
          ? '使用手动指定的 Python；脚本在任务文件夹内运行。'
          : '手动指定的 Python 无法执行。请检查路径（应指向 python.exe，而不是所在文件夹）。'
      }
    }
    const pythonVersion = commandVersion('python', ['--version'])
    const pyVersion = pythonVersion ? '' : commandVersion('py', ['-3', '--version'])
    const pythonCommand = pythonVersion ? 'python' : pyVersion ? 'py -3' : 'python'
    return {
      kind: 'python',
      available: Boolean(pythonVersion || pyVersion),
      command: pythonCommand,
      version: pythonVersion || pyVersion,
      manual: false,
      hint: pythonVersion || pyVersion
        ? '可直接运行数据分析脚本，产物写入任务文件夹。'
        : '未检测到 Python。安装 Python 3.10+，或在设置中手动指定解释器路径。'
    }
  }

  private resolveR(configuredPath: string): RuntimeInfo {
    const path = configuredPath.trim()
    if (path) {
      const version = commandVersion(path, ['--version'])
      return {
        kind: 'r',
        available: Boolean(version),
        command: path,
        version,
        manual: true,
        hint: version
          ? '使用手动指定的 Rscript；脚本在任务文件夹内运行。'
          : '手动指定的 Rscript 无法执行。请检查路径（应指向 Rscript.exe）。'
      }
    }
    const rVersion = commandVersion('Rscript', ['--version'])
    return {
      kind: 'r',
      available: Boolean(rVersion),
      command: 'Rscript',
      version: rVersion,
      manual: false,
      hint: rVersion
        ? '可直接运行 R 脚本，适合生态学与统计建模。'
        : '未检测到 Rscript。安装 R 后把 bin 目录加入 PATH，或在设置中手动指定路径。'
    }
  }

  /** Jobs left running by a crash/quit are marked interrupted the first time we see the project. */
  reconcile(projectId: string): void {
    if (!projectId || this.reconciled.has(projectId)) return
    this.reconciled.add(projectId)
    this.db.markRunningJobsInterrupted(projectId)
  }

  list(projectId: string): ComputeJob[] {
    this.reconcile(projectId)
    return this.db.listJobs(projectId)
  }

  create(projectId: string, input: JobInput): ComputeJob {
    if (!input.code.trim()) throw new Error('脚本为空。')
    if (input.code.length > 500_000) throw new Error('脚本超过 50 万字符限制。')
    const runtime = this.runtimes().find((item) => item.kind === input.kind)
    if (!runtime?.available) throw new Error(`${input.kind === 'r' ? 'Rscript' : 'Python'} 未安装或不在 PATH 中。`)
    const job = this.db.createJob(projectId, {
      id: randomUUID(),
      kind: input.kind,
      title: input.title?.trim() || (input.kind === 'r' ? 'R 分析任务' : 'Python 分析任务'),
      code: input.code
    })
    this.queue.push({ projectId, jobId: job.id })
    this.emit({ type: 'job', projectId, job })
    void this.pump()
    return job
  }

  cancel(projectId: string, id: string): ComputeJob {
    const job = this.db.getJob(projectId, id)
    if (!job) throw new Error('任务不存在。')
    if (job.status === 'queued') {
      this.queue = this.queue.filter((item) => item.jobId !== id)
      const updated: ComputeJob = { ...job, status: 'cancelled', finishedAt: new Date().toISOString(), stderr: `${job.stderr}\n[SciArk] 已取消。\n` }
      this.db.saveJob(projectId, updated)
      this.emit({ type: 'job', projectId, job: updated })
      return updated
    }
    if (job.status === 'running') {
      this.cancelled.add(id)
      const child = this.children.get(id)
      if (child?.pid) {
        if (process.platform === 'win32') {
          spawn('taskkill', ['/pid', String(child.pid), '/T', '/F'], { windowsHide: true })
        } else {
          child.kill('SIGTERM')
          setTimeout(() => child.kill('SIGKILL'), 3000).unref()
        }
      }
      return job
    }
    return job
  }

  retry(projectId: string, id: string): ComputeJob {
    const job = this.db.getJob(projectId, id)
    if (!job) throw new Error('任务不存在。')
    return this.create(projectId, { kind: job.kind, title: job.title, code: job.code })
  }

  reveal(projectId: string, id: string): void {
    const job = this.db.getJob(projectId, id)
    const folder = this.jobFolder(projectId, id)
    if (!job || !existsSync(folder)) throw new Error('任务文件夹不存在。')
    const shell = electronApi()?.shell
    if (!shell) throw new Error('网页端无法打开本地文件夹。')
    shell.showItemInFolder(join(folder, job.kind === 'r' ? 'script.R' : 'script.py'))
  }

  private jobFolder(projectId: string, id: string): string {
    const projectFolder = this.projects.folderOf(projectId)
    if (!projectFolder) throw new Error('课题文件夹不存在。')
    return join(projectFolder, 'compute', id)
  }

  private async pump(): Promise<void> {
    if (this.running) return
    const next = this.queue.shift()
    if (!next) return
    this.running = true
    try {
      await this.execute(next.projectId, next.jobId)
    } finally {
      this.running = false
      if (this.queue.length > 0) void this.pump()
    }
  }

  private async execute(projectId: string, jobId: string): Promise<void> {
    const job = this.db.getJob(projectId, jobId)
    if (!job || job.status !== 'queued') return
    const kind = job.kind
    const folder = this.jobFolder(projectId, jobId)
    mkdirSync(folder, { recursive: true })
    const scriptName = kind === 'r' ? 'script.R' : 'script.py'
    const scriptPath = join(folder, scriptName)
    writeFileSync(scriptPath, job.code, 'utf8')

    const runtime = this.runtimes().find((item) => item.kind === kind)
    const manual = runtime?.manual === true
    const command = manual
      ? runtime.command
      : kind === 'r'
        ? 'Rscript'
        : runtime?.command.startsWith('py -3')
          ? 'py'
          : 'python'
    const args = manual
      ? [scriptName]
      : kind === 'r'
        ? [scriptName]
        : runtime?.command.startsWith('py -3')
          ? ['-3', scriptName]
          : [scriptName]
    const running = {
      ...job,
      status: 'running' as const,
      startedAt: new Date().toISOString(),
      stdout: '',
      stderr: '',
      artifacts: [] as string[]
    }
    this.db.saveJob(projectId, running)
    this.emit({ type: 'job', projectId, job: running })

    let child: ChildProcessWithoutNullStreams
    try {
      child = spawn(command, args, {
        cwd: folder,
        env: {
          ...process.env,
          MPLBACKEND: 'Agg',
          PYTHONIOENCODING: 'utf-8',
          SCIARK_PROJECT_DIR: this.projects.folderOf(projectId) ?? '',
          SCIARK_JOB_DIR: folder
        },
        windowsHide: true
      }) as ChildProcessWithoutNullStreams
    } catch (error) {
      const failed: ComputeJob = {
        ...running,
        status: 'failed',
        finishedAt: new Date().toISOString(),
        stderr: `无法启动 ${command}：${(error as Error).message}`
      }
      this.db.saveJob(projectId, failed)
      this.emit({ type: 'job', projectId, job: failed })
      return
    }
    this.children.set(jobId, child)

    let stdout = ''
    let stderr = ''
    let dirty = false
    let lastFlush = 0
    const flush = (force = false): void => {
      if (!dirty || (!force && Date.now() - lastFlush < 350)) return
      dirty = false
      lastFlush = Date.now()
      this.db.saveJob(projectId, { ...running, stdout, stderr } as ComputeJob)
    }
    const append = (stream: 'stdout' | 'stderr', text: string): void => {
      if (!text) return
      if (stream === 'stdout') stdout = (stdout + text).slice(-MAX_STREAM_CHARS)
      else stderr = (stderr + text).slice(-MAX_STREAM_CHARS)
      dirty = true
      this.emit({ type: 'delta', projectId, jobId, stream, text })
      flush()
    }

    child.stdout?.on('data', (chunk: Buffer) => append('stdout', chunk.toString('utf8')))
    child.stderr?.on('data', (chunk: Buffer) => append('stderr', chunk.toString('utf8')))

    const exitCode = await new Promise<number | null>((resolve) => {
      child.on('error', (error) => {
        append('stderr', `\n[SciArk] 进程错误：${error.message}\n`)
        resolve(null)
      })
      child.on('close', (code) => resolve(code))
    })
    this.children.delete(jobId)
    flush(true)

    const wasCancelled = this.cancelled.delete(jobId)
    const artifacts: string[] = []
    try {
      for (const name of readdirSync(folder)) {
        if (name === scriptName) continue
        artifacts.push(relative(this.projects.folderOf(projectId) ?? folder, join(folder, name)))
      }
    } catch {
      // ignore unreadable folders
    }
    const finished: ComputeJob = {
      ...running,
      stdout,
      stderr: wasCancelled ? `${stderr}\n[SciArk] 已取消。\n` : stderr,
      status: wasCancelled ? 'cancelled' : exitCode === 0 ? 'succeeded' : 'failed',
      exitCode,
      artifacts,
      finishedAt: new Date().toISOString()
    }
    this.db.saveJob(projectId, finished)
    this.emit({ type: 'job', projectId, job: finished })
  }
}


