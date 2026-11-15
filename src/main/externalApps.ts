import { spawn, type ChildProcess } from 'node:child_process'
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { shell } from 'electron'

export interface PapilotProjectSummary {
  id: string
  name: string
  path?: string
}

export interface PapilotOpenResult {
  url: string
  project?: PapilotProjectSummary
  candidates?: string[]
  started: boolean
}

export interface PapilotTaskResult {
  url: string
  projectId: string
  taskId: string
}

export interface EsterOpenResult {
  path: string
  opened: boolean
  message: string
}

const DEFAULT_URL = 'http://127.0.0.1:7274'
const START_TIMEOUT_MS = 30_000

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms))
}

function papilotPort(url: string): string {
  try {
    return new URL(url).port || '7274'
  } catch {
    return '7274'
  }
}

/**
 * 通过 Papilot 自己的本地 HTTP API 操作它：打开项目、提交任务、读取状态。
 * Ester 没有本地 API，因此通过已配置的可执行文件打开 .es 项目；未配置时回退到系统关联。
 */
export class ExternalAppsService {
  private child: ChildProcess | null = null
  private startError = ''

  get papilotUrl(): string {
    return (process.env.PAPILOT_URL || DEFAULT_URL).replace(/\/+$/, '')
  }

  private get papilotRoot(): string | null {
    const root = process.env.PAPILOT_ROOT?.trim()
    if (root && existsSync(join(root, 'bin', 'papilot.mjs'))) return root
    return null
  }

  private command(): { command: string; args: string[]; cwd?: string } | null {
    const configured = process.env.PAPILOT_COMMAND?.trim()
    if (configured) return { command: configured, args: ['--port', papilotPort(this.papilotUrl)] }
    const root = this.papilotRoot
    if (root) {
      return {
        command: process.env.PAPILOT_NODE || 'node',
        args: [join(root, 'bin', 'papilot.mjs'), '--port', papilotPort(this.papilotUrl)],
        cwd: root
      }
    }
    return null
  }

  private async request<T>(path: string, init?: RequestInit): Promise<T> {
    const response = await fetch(`${this.papilotUrl}${path}`, {
      ...init,
      signal: AbortSignal.timeout(8_000),
      headers: { 'Content-Type': 'application/json', ...(init?.headers ?? {}) }
    })
    const body = (await response.json().catch(() => ({}))) as T & { error?: string; message?: string }
    if (!response.ok) throw new Error(body.error || body.message || `Papilot 返回 HTTP ${response.status}。`)
    return body
  }

  async healthy(): Promise<boolean> {
    try {
      const health = await this.request<{ ok?: boolean; name?: string }>('/api/health')
      return health.ok === true && health.name === 'Papilot'
    } catch {
      return false
    }
  }

  private async start(): Promise<boolean> {
    const command = this.command()
    if (!command) return false
    this.startError = ''
    const child = spawn(command.command, command.args, {
      cwd: command.cwd,
      detached: true,
      stdio: 'ignore',
      windowsHide: true,
      env: { ...process.env, PAPILOT_PORT: papilotPort(this.papilotUrl) }
    })
    this.child = child
    child.on('error', (error) => {
      this.startError = error.message
    })
    child.on('exit', (code) => {
      this.startError = this.startError || `Papilot 进程已退出（code ${code ?? 'unknown'}）。请先在 PAPILOT_ROOT 下安装依赖（npm install）。`
      this.child = null
    })
    child.unref()
    return true
  }

  async ensure(): Promise<boolean> {
    if (await this.healthy()) return false
    const started = await this.start()
    if (!started) {
      throw new Error('Papilot 未运行，且没有找到可启动的 Papilot。请设置 PAPILOT_COMMAND（或 PAPILOT_ROOT 指向 papilot 仓库）后重试。')
    }
    const deadline = Date.now() + START_TIMEOUT_MS
    while (Date.now() < deadline) {
      await sleep(800)
      if (await this.healthy()) return true
      if (this.startError) throw new Error(`Papilot 启动失败：${this.startError}`)
    }
    throw new Error('Papilot 启动超时。请确认 Node 22.22+、latexmk 与 Papilot 依赖已安装；也可先手动启动 Papilot。')
  }

  async state(): Promise<Record<string, unknown>> {
    const started = await this.ensure()
    const state = await this.request<Record<string, unknown>>('/api/state')
    return { ...state, _started: started, _url: this.papilotUrl }
  }

  async openProject(folder: string): Promise<PapilotOpenResult> {
    const started = await this.ensure()
    const result = await this.request<{ project?: PapilotProjectSummary; candidates?: string[] }>('/api/projects/open', {
      method: 'POST',
      body: JSON.stringify({ path: folder })
    })
    if (result.candidates?.length) {
      throw new Error(`Papilot 在文件夹中找到多个 main.tex：${result.candidates.join('、')}；请先整理为一个入口。`)
    }
    await shell.openExternal(this.papilotUrl)
    return { url: this.papilotUrl, project: result.project, started }
  }

  async createTask(folder: string, prompt: string, title?: string): Promise<PapilotTaskResult> {
    const opened = await this.openProject(folder)
    if (!opened.project?.id) throw new Error('Papilot 已打开文件夹，但没有返回项目 id。')
    const taskId = `sciark-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`
    await this.request('/api/tasks', {
      method: 'POST',
      body: JSON.stringify({
        id: taskId,
        projectId: opened.project.id,
        title: (title || prompt).slice(0, 120),
        instructions: prompt,
        agent: 'codex'
      })
    })
    return { url: opened.url, projectId: opened.project.id, taskId }
  }

  async openEster(projectPath: string): Promise<EsterOpenResult> {
    const path = projectPath.trim()
    if (!path) throw new Error('请提供 Ester 的 .es 项目路径。')
    const executable = process.env.ESTER_EXE?.trim() || process.env.ESTER_PATH?.trim()
    if (executable && existsSync(executable)) {
      const child = spawn(executable, [path], { detached: true, stdio: 'ignore', windowsHide: false })
      child.unref()
      return { path, opened: true, message: '已启动 Ester 并打开项目。' }
    }
    const error = await shell.openPath(path)
    if (error) {
      throw new Error(`无法用 Ester 打开：${error}。请设置 ESTER_EXE 指向 Ester 可执行文件。`)
    }
    return { path, opened: true, message: '已交给系统默认应用打开 .es；如果未启动 Ester，请设置 ESTER_EXE。' }
  }
}
