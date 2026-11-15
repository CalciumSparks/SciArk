import { execFile, spawn, type ChildProcess } from 'node:child_process'
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { app, shell } from 'electron'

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
const START_TIMEOUT_MS = 45_000
const execFileAsync = promisify(execFile)

function shellQuote(value: string): string {
  return `'${value.replace(/'/g, `'\\''`)}'`
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms))
}

function appDataDir(): string {
  return process.env.APPDATA || join(homedir(), 'AppData', 'Roaming')
}

function papilotDataDir(): string {
  return process.env.PAPILOT_DATA_DIR?.trim() || join(appDataDir(), 'Papilot')
}

function papilotPort(url: string): string {
  try {
    return new URL(url).port || '7274'
  } catch {
    return '7274'
  }
}

/** 系统真实 Downloads 目录（Windows 可能被重定向到 D: 等磁盘）。 */
function downloadsDirs(): string[] {
  const dirs = new Set<string>()
  try {
    dirs.add(app.getPath('downloads'))
  } catch {
    /* app 尚未 ready 时忽略 */
  }
  for (const home of [process.env.USERPROFILE, homedir()]) {
    if (home) dirs.add(join(home, 'Downloads'))
  }
  return [...dirs].filter((dir) => existsSync(dir))
}

/** Windows 便携版/安装版 Ester 的常见位置；可用 ESTER_EXE 覆盖。 */
function esterCandidates(): string[] {
  const list = [process.env.ESTER_EXE, process.env.ESTER_PATH]
  if (process.env.LOCALAPPDATA) {
    list.push(join(process.env.LOCALAPPDATA, 'Programs', 'Ester-Studio', 'Ester-Studio.exe'))
  }
  if (process.env.PROGRAMFILES) {
    list.push(join(process.env.PROGRAMFILES, 'Ester-Studio', 'Ester-Studio.exe'))
  }
  // 便携版常见于 Downloads 下的解压目录；只在存在时加入，不创建/修改任何文件。
  // 目录按名称倒序，保证 2.1.1 优先于 2.0.3；用户仍可用 ESTER_EXE 显式覆盖。
  const portable: string[] = []
  for (const base of downloadsDirs()) {
    try {
      const dirs = readdirSync(base, { withFileTypes: true })
        .filter((name) => name.isDirectory() && /^Ester-Studio/i.test(name.name))
        .sort((a, b) => b.name.localeCompare(a.name, undefined, { numeric: true }))
      for (const name of dirs) {
        const root = join(base, name.name)
        const direct = join(root, 'Ester-Studio.exe')
        if (existsSync(direct)) portable.push(direct)
        // 便携包常见再套一层版本目录，例如 Ester-Studio-v2.1.1/Ester-Studio.exe
        try {
          const children = readdirSync(root, { withFileTypes: true })
            .filter((child) => child.isDirectory())
            .sort((a, b) => b.name.localeCompare(a.name, undefined, { numeric: true }))
          for (const child of children) {
            const nested = join(root, child.name, 'Ester-Studio.exe')
            if (existsSync(nested)) portable.push(nested)
          }
        } catch {
          /* 子目录不可读时忽略 */
        }
      }
    } catch {
      /* Downloads 不可读时忽略 */
    }
  }
  return [...list, ...portable].filter((value): value is string => Boolean(value?.trim()))
}

function desktopPortFiles(): string[] {
  const dir = papilotDataDir()
  if (!existsSync(dir)) return []
  try {
    return readdirSync(dir)
      .filter((name) => /^desktop-port.*\.json$/.test(name))
      .map((name) => join(dir, name))
      .sort((a, b) => {
        try {
          return statSync(b).mtimeMs - statSync(a).mtimeMs
        } catch {
          return 0
        }
      })
  } catch {
    return []
  }
}

function readPort(file: string): number | null {
  try {
    const value = JSON.parse(readFileSync(file, 'utf8'))
    return Number.isInteger(value) && value > 0 && value < 65536 ? value : null
  } catch {
    return null
  }
}

/**
 * 通过 Papilot 自己的本地 HTTP API 操作它：打开项目、提交任务、读取状态。
 * 桌面版 Papilot 的端口由它自己选择并写入 %APPDATA%\Papilot\desktop-port*.json，
 * 所以这里先发现端口；WSL 模式还用 environment.json 决定路径转换。
 * Ester 没有本地 API，因此通过可执行文件打开 .es 项目。
 */
export class ExternalAppsService {
  private child: ChildProcess | null = null
  private startError = ''
  private baseUrl: string | null = null
  private csrf = ''
  private wsl: { distro: string } | null | undefined

  get papilotUrl(): string {
    return (process.env.PAPILOT_URL?.trim() || this.baseUrl || DEFAULT_URL).replace(/\/+$/, '')
  }

  private get papilotRoot(): string | null {
    const root = process.env.PAPILOT_ROOT?.trim()
    if (root && existsSync(join(root, 'bin', 'papilot.mjs'))) return root
    return null
  }

  private papilotEnvironment(): { kind: 'native' | 'wsl'; distro?: string } | null {
    try {
      const raw = readFileSync(join(papilotDataDir(), 'environment.json'), 'utf8')
      const value = JSON.parse(raw) as { kind?: string; distribution?: string }
      if (value.kind === 'wsl') return { kind: 'wsl', distro: value.distribution || '' }
      if (value.kind === 'native') return { kind: 'native' }
    } catch {
      /* 桌面版尚未选择环境 */
    }
    return null
  }

  private get wslDistro(): string {
    return process.env.PAPILOT_WSL_DISTRO?.trim() || this.papilotEnvironment()?.distro || ''
  }

  private get wslRoot(): string | null {
    const explicit = process.env.PAPILOT_WSL_ROOT?.trim()
    if (explicit) return explicit
    const root = process.env.PAPILOT_ROOT?.trim()
    if (root?.startsWith('/') && this.wslDistro) return root
    return null
  }

  private get usesWsl(): boolean {
    return Boolean(this.wslDistro)
  }

  private desktopExe(): string | null {
    const configured = process.env.PAPILOT_EXE?.trim()
    if (configured && existsSync(configured)) return configured
    const candidates = [
      process.env.LOCALAPPDATA
        ? join(process.env.LOCALAPPDATA, 'Programs', 'Papilot', 'Papilot.exe')
        : '',
      process.env.PROGRAMFILES ? join(process.env.PROGRAMFILES, 'Papilot', 'Papilot.exe') : ''
    ]
    return candidates.find((candidate) => candidate && existsSync(candidate)) || null
  }

  private command(): { command: string; args: string[]; cwd?: string } | null {
    const configured = process.env.PAPILOT_COMMAND?.trim()
    if (configured) {
      if (this.usesWsl) {
        return {
          command: 'wsl.exe',
          args: ['-d', this.wslDistro, '--', 'bash', '-lc', configured]
        }
      }
      return { command: configured, args: ['--port', papilotPort(this.papilotUrl)] }
    }
    if (this.usesWsl && this.wslRoot) {
      const script = `cd ${shellQuote(this.wslRoot)} && exec node bin/papilot.mjs --port ${papilotPort(this.papilotUrl)}`
      return { command: 'wsl.exe', args: ['-d', this.wslDistro, '--', 'bash', '-lc', script] }
    }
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

  /** Papilot 运行在 WSL 时，Windows 文件夹路径要换成 /mnt/<drive>/... 供其 API 使用。 */
  private async papilotPath(folder: string): Promise<string> {
    if (!this.usesWsl || folder.startsWith('/')) return folder
    if (this.wslDistro) {
      try {
        const { stdout } = await execFileAsync(
          'wsl.exe',
          ['-d', this.wslDistro, '--', 'wslpath', '-a', '-u', folder],
          { timeout: 5_000, windowsHide: true }
        )
        const converted = stdout.trim()
        if (converted) return converted
      } catch {
        /* fall through to manual conversion */
      }
    }
    const match = /^([A-Za-z]):[\\/](.*)$/.exec(folder)
    return match ? `/mnt/${match[1].toLowerCase()}/${match[2].replace(/\\/g, '/')}` : folder
  }

  private async healthAt(base: string): Promise<boolean> {
    try {
      const response = await fetch(`${base}/api/health`, { signal: AbortSignal.timeout(2_000) })
      if (!response.ok) return false
      const body = (await response.json()) as { ok?: boolean; name?: string }
      return body.ok === true && body.name === 'Papilot'
    } catch {
      return false
    }
  }

  /** 发现桌面版 Papilot 当前监听的端口；它每次启动可能不同。 */
  private async discover(): Promise<string | null> {
    if (process.env.PAPILOT_URL?.trim()) return process.env.PAPILOT_URL.trim().replace(/\/+$/, '')
    for (const file of desktopPortFiles()) {
      const port = readPort(file)
      if (!port) continue
      const base = `http://127.0.0.1:${port}`
      if (await this.healthAt(base)) {
        this.baseUrl = base
        return base
      }
    }
    if (await this.healthAt(DEFAULT_URL)) {
      this.baseUrl = DEFAULT_URL
      return DEFAULT_URL
    }
    return null
  }

  private async currentUrl(): Promise<string> {
    if (this.baseUrl && (await this.healthAt(this.baseUrl))) return this.baseUrl
    const discovered = await this.discover()
    if (discovered) return discovered
    return this.papilotUrl
  }

  private async fetchState(base: string): Promise<Record<string, unknown>> {
    const response = await fetch(`${base}/api/state`, { signal: AbortSignal.timeout(8_000) })
    const body = (await response.json().catch(() => ({}))) as Record<string, unknown> & { error?: string }
    if (!response.ok) throw new Error(String(body.error || `Papilot 返回 HTTP ${response.status}。`))
    if (typeof body.csrf === 'string') this.csrf = body.csrf
    return body
  }

  private async request<T>(path: string, init?: RequestInit): Promise<T> {
    const base = await this.currentUrl()
    const method = (init?.method || 'GET').toUpperCase()
    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
      ...(init?.headers as Record<string, string> | undefined)
    }
    if (method !== 'GET') {
      if (!this.csrf) await this.fetchState(base)
      headers['x-papilot-token'] = this.csrf
    }
    let response = await fetch(`${base}${path}`, {
      ...init,
      signal: AbortSignal.timeout(15_000),
      headers
    })
    if (response.status === 403 && method !== 'GET') {
      this.csrf = ''
      await this.fetchState(base)
      headers['x-papilot-token'] = this.csrf
      response = await fetch(`${base}${path}`, {
        ...init,
        signal: AbortSignal.timeout(15_000),
        headers
      })
    }
    const body = (await response.json().catch(() => ({}))) as T & { error?: string; message?: string }
    if (!response.ok) throw new Error(body.error || body.message || `Papilot 返回 HTTP ${response.status}。`)
    return body
  }

  async healthy(): Promise<boolean> {
    const base = await this.currentUrl()
    return this.healthAt(base)
  }

  private async start(): Promise<boolean> {
    this.startError = ''
    const desktop = this.desktopExe()
    if (desktop) {
      const child = spawn(desktop, [], { detached: true, stdio: 'ignore', windowsHide: false })
      this.child = child
      child.on('error', (error) => {
        this.startError = error.message
      })
      child.on('exit', (code) => {
        this.startError = this.startError || `Papilot 进程已退出（code ${code ?? 'unknown'}）。`
        this.child = null
      })
      child.unref()
      return true
    }
    const command = this.command()
    if (!command) return false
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
      if (this.usesWsl && !this.wslRoot && !process.env.PAPILOT_COMMAND?.trim()) {
        throw new Error(`Papilot 未运行。已配置 WSL 发行版「${this.wslDistro}」，但未找到 Papilot 桌面版、PAPILOT_WSL_ROOT 或 PAPILOT_COMMAND。`)
      }
      throw new Error('Papilot 未运行，且没有找到可启动的 Papilot。请设置 PAPILOT_EXE（桌面版路径）或 PAPILOT_COMMAND。')
    }
    const deadline = Date.now() + START_TIMEOUT_MS
    while (Date.now() < deadline) {
      await sleep(800)
      if (await this.healthy()) return true
      if (this.startError) throw new Error(`Papilot 启动失败：${this.startError}`)
    }
    throw new Error('Papilot 启动超时。请确认 Papilot 桌面版已打开，或 Node 22.22+、latexmk 与 Papilot 依赖已安装。')
  }

  async state(): Promise<Record<string, unknown>> {
    const started = await this.ensure()
    const state = await this.fetchState(await this.currentUrl())
    return { ...state, _started: started, _url: this.papilotUrl }
  }

  async openProject(folder: string): Promise<PapilotOpenResult> {
    const started = await this.ensure()
    const path = await this.papilotPath(folder)
    const result = await this.request<{ project?: PapilotProjectSummary; candidates?: string[] }>('/api/projects/open', {
      method: 'POST',
      body: JSON.stringify({ path })
    })
    if (result.candidates?.length) {
      throw new Error(`Papilot 在文件夹中找到多个 main.tex：${result.candidates.join('、')}；请先整理为一个入口。`)
    }
    const url = await this.currentUrl()
    await shell.openExternal(url)
    return { url, project: result.project, started }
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
    const executable = esterCandidates().find((candidate) => existsSync(candidate))
    if (executable) {
      const child = spawn(executable, [path], { detached: true, stdio: 'ignore', windowsHide: false })
      child.unref()
      return { path, opened: true, message: '已启动 Ester 并传入项目路径。' }
    }
    const error = await shell.openPath(path)
    if (error) {
      throw new Error(`无法用 Ester 打开：${error}。请设置 ESTER_EXE 指向 Ester 可执行文件。`)
    }
    return { path, opened: true, message: '已交给系统默认应用打开 .es；如果未启动 Ester，请设置 ESTER_EXE。' }
  }
}
