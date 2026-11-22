/**
 * SciArk Web 控制台：无 GUI 平台（WSL/Linux 服务器）的浏览器入口。
 *
 * 与桌面版共用同一套 ProjectStore / SQLite / AIService / RunService：
 * - POST /api/invoke  → registerIpc 的 transport.handle（请求/响应）
 * - GET  /api/events  → SSE，推送 ai/jobs/agent/runs 增量事件
 * - GET  /            → 构建后的 renderer 静态资源
 *
 * 认证使用启动时生成的随机 token；默认只监听 127.0.0.1，局域网使用
 * `--host 0.0.0.0` 显式开放。
 */
import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'
import { createReadStream, existsSync, readFileSync, statSync } from 'node:fs'
import { extname, join, resolve, sep } from 'node:path'
import { randomBytes, timingSafeEqual } from 'node:crypto'
import { registerIpc, type IpcContext, type IpcTransport } from '../main/ipc'
import { ProjectStore } from '../main/projectStore'
import { SettingsStore } from '../main/settings'
import { AIService } from '../main/ai'
import { UsageLedger } from '../main/usage'
import { LiteratureService } from '../main/literature'
import { LiteratureSmartService } from '../main/literatureSmart'
import { EvolutionService } from '../main/evolution'
import { AnnotationsService } from '../main/annotations'
import { JobService } from '../main/jobs'
import { PiKernel } from '../main/piAgent'
import { RagService } from '../main/rag'
import { RunService } from '../main/runs'
import { CapabilityRegistry } from '../main/capabilities'
import { ClusterService } from '../main/cluster'
import { LongformService } from '../main/longform'
import { ManuscriptService } from '../main/manuscript'
import { ZoteroService } from '../main/zotero'
import type { CampusRegistryService } from '../main/campusRegistry'
import { resolveDocumentsDir, resolveProjectsDir, resolveUserDataDir } from '../main/paths'
import { IPC } from '../shared/ipc'

const args = process.argv.slice(2)
function option(name: string): string | undefined {
  const index = args.indexOf(`--${name}`)
  return index >= 0 ? args[index + 1] : undefined
}

const port = Number(option('port') || process.env.SCIARK_WEB_PORT || 7788)
const host = option('host') || process.env.SCIARK_WEB_HOST || '127.0.0.1'
const token = option('token') || process.env.SCIARK_WEB_TOKEN || randomBytes(12).toString('base64url')
const userData = resolveUserDataDir()
const projectsDir = resolveProjectsDir()
const rendererDir = resolve(__dirname, '..', 'renderer')
const appVersion = (() => {
  try {
    return (JSON.parse(readFileSync(join(process.cwd(), 'package.json'), 'utf8')) as { version?: string }).version || '2.0.0'
  } catch {
    return '2.0.0'
  }
})()

const projectStore = new ProjectStore({ userData, projectsDir })
const db = projectStore.db
const settings = new SettingsStore({ dataDir: userData })
const clients = new Set<ServerResponse>()

function broadcast(channel: string, payload: unknown): void {
  const body = `data: ${JSON.stringify({ channel, data: encode(payload) })}\n\n`
  for (const client of clients) {
    try {
      client.write(body)
    } catch {
      clients.delete(client)
    }
  }
}

function encode(value: unknown): unknown {
  if (value instanceof Uint8Array) {
    return { __binary: Buffer.from(value).toString('base64') }
  }
  if (Array.isArray(value)) return value.map(encode)
  if (value && typeof value === 'object') {
    const output: Record<string, unknown> = {}
    for (const [key, item] of Object.entries(value as Record<string, unknown>)) output[key] = encode(item)
    return output
  }
  return value
}

const usageLedger = new UsageLedger(db, settings)
const ai = new AIService(settings, usageLedger, () => projectStore.currentProject()?.id ?? null)
const literature = new LiteratureService(settings)
const literatureSmart = new LiteratureSmartService(settings, literature, ai, null)
const evolution = new EvolutionService(db, userData)
const rag = new RagService(db, ai)
const annotations = new AnnotationsService(db, projectStore, ai)
const jobs = new JobService(db, projectStore, settings, (event) => broadcast(IPC.jobsEvent, event))
const runs = new RunService(db, projectStore, ai, rag, (event) => broadcast(IPC.runsEvent, event))
const cluster = new ClusterService(db, ai)
const longform = new LongformService(db, ai)
const manuscript = new ManuscriptService(db, ai)
let warnedCampusRegistry = false
const campusRegistryStub = {
  stats: () => ({
    schools: 0,
    withWebvpn: 0,
    withEntries: 0,
    carsi: 0,
    entries: 0,
    platforms: 0,
    generatedAt: ''
  }),
  searchSchools: (query: string) => {
    if (!warnedCampusRegistry) {
      warnedCampusRegistry = true
      console.warn('[sciark] Web 控制台不支持全国高校入口库检索，学校列表将返回空结果。')
    }
    return {
      query,
      total: 0,
      schools: [],
      stats: { schools: 0, withWebvpn: 0, withEntries: 0, carsi: 0, entries: 0 }
    }
  },
  schoolDetail: () => {
    throw new Error('校园入口库仅在桌面版可用；Web 控制台暂不支持。')
  },
  applySchool: () => {
    throw new Error('校园入口库仅在桌面版可用；Web 控制台暂不支持。')
  },
  clearSchool: () => {
    throw new Error('校园入口库仅在桌面版可用；Web 控制台暂不支持。')
  }
}
const capabilities = new CapabilityRegistry({
  db,
  projects: projectStore,
  settings,
  ai,
  literature,
  literatureSmart,
  rag,
  usage: usageLedger,
  jobs,
  runs,
  lan: () => null,
  annotations,
  longform,
  campusRegistry: campusRegistryStub as unknown as CampusRegistryService
})
const agent = new PiKernel(db, projectStore, settings, (event) => broadcast(IPC.agentEvent, event), {
  capabilities,
  cluster,
  manuscript
})
const zotero = new ZoteroService()

const handlers = new Map<string, (event: unknown, ...params: unknown[]) => unknown>()
const transport: IpcTransport = {
  handle(channel, handler) {
    handlers.set(channel, handler)
  },
  removeHandler(channel) {
    handlers.delete(channel)
  }
}

const campusStub = {
  open: async () => undefined,
  close: async () => undefined,
  navigate: async () => undefined,
  openExternal: async () => undefined,
  getState: async () => null
}

const campusPageProbeStub = {
  setCampusBrowser: () => undefined,
  probe: async () => {
    throw new Error('Web 控制台不支持页面探测。')
  }
}

const context: IpcContext = {
  db,
  projects: projectStore,
  settings,
  ai,
  literature,
  evolution,
  usage: usageLedger,
  campus: campusStub as unknown as IpcContext['campus'],
  campusRegistry: campusRegistryStub as unknown as NonNullable<IpcContext['campusRegistry']>,
  campusPageProbe: campusPageProbeStub as unknown as NonNullable<IpcContext['campusPageProbe']>,
  getMainWindow: () => null,
  preloadPath: '',
  dataDir: userData,
  appVersion,
  annotations,
  jobs,
  agent,
  runs,
  rag,
  zotero,
  capabilities,
  cluster,
  manuscript
}
registerIpc(context, transport)

function safeEqual(left: string, right: string): boolean {
  const a = Buffer.from(left)
  const b = Buffer.from(right)
  return a.length === b.length && timingSafeEqual(a, b)
}

function authorized(request: IncomingMessage): boolean {
  const header = String(request.headers.authorization || '')
  if (header.startsWith('Bearer ') && safeEqual(header.slice(7), token)) return true
  const cookie = String(request.headers.cookie || '')
  const match = /(?:^|;\s*)sciark_web=([^;]+)/.exec(cookie)
  if (match && safeEqual(decodeURIComponent(match[1]), token)) return true
  const url = new URL(request.url || '/', 'http://localhost')
  return url.searchParams.get('token') === token
}

const MIME: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.webmanifest': 'application/manifest+json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.woff2': 'font/woff2',
  '.ttf': 'font/ttf',
  '.wasm': 'application/wasm',
  '.pdf': 'application/pdf'
}

function sendJson(response: ServerResponse, status: number, payload: unknown): void {
  response.writeHead(status, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' })
  response.end(JSON.stringify(encode(payload)))
}

async function readBody(request: IncomingMessage): Promise<string> {
  const chunks: Buffer[] = []
  let size = 0
  for await (const chunk of request) {
    const buffer = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk)
    size += buffer.byteLength
    if (size > 64 * 1024 * 1024) throw new Error('请求体超过 64 MB。')
    chunks.push(buffer)
  }
  return Buffer.concat(chunks).toString('utf8')
}

function serveStatic(response: ServerResponse, pathname: string): void {
  const relative = pathname === '/' ? 'index.html' : pathname.replace(/^\/+/, '')
  const target = resolve(rendererDir, relative)
  if (!target.startsWith(resolve(rendererDir) + sep) && target !== resolve(rendererDir, 'index.html')) {
    sendJson(response, 403, { error: '非法路径。' })
    return
  }
  if (!existsSync(target) || !statSync(target).isFile()) {
    response.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' })
    response.end('没有找到页面。请先运行 pnpm build 生成 out/renderer。')
    return
  }
  const ext = extname(target).toLowerCase()
  response.writeHead(200, {
    'content-type': MIME[ext] || 'application/octet-stream',
    'cache-control': ext === '.html' ? 'no-store' : 'public, max-age=3600'
  })
  createReadStream(target).pipe(response)
}

const server = createServer(async (request, response) => {
  const url = new URL(request.url || '/', `http://${request.headers.host || 'localhost'}`)
  try {
    if (url.pathname === '/health') {
      sendJson(response, 200, { ok: true, version: appVersion, platform: process.platform })
      return
    }
    // PWA 的 manifest / service worker / 图标必须能被浏览器匿名抓取，
    // 否则 Android 安装提示与离线外壳会因为首次请求还没有会话 cookie 而失败。
    const publicAsset =
      url.pathname === '/manifest.webmanifest' ||
      url.pathname === '/sw.js' ||
      /^\/icon-\d+\.png$/.test(url.pathname)
    if (!authorized(request) && !publicAsset) {
      response.writeHead(401, { 'content-type': 'text/html; charset=utf-8' })
      response.end('<h1>需要访问令牌</h1><p>请使用启动时终端打印的带 token 链接打开 SciArk。</p>')
      return
    }
    if (url.pathname === '/api/events') {
      response.writeHead(200, {
        'content-type': 'text/event-stream; charset=utf-8',
        'cache-control': 'no-cache, no-store',
        connection: 'keep-alive',
        'x-accel-buffering': 'no'
      })
      response.write(`retry: 2000\n\n`)
      clients.add(response)
      const timer = setInterval(() => {
        try {
          response.write(': keep-alive\n\n')
        } catch {
          clearInterval(timer)
          clients.delete(response)
        }
      }, 15000)
      request.on('close', () => {
        clearInterval(timer)
        clients.delete(response)
      })
      return
    }
    if (url.pathname === '/api/invoke') {
      if (request.method !== 'POST') {
        sendJson(response, 405, { error: '只接受 POST。' })
        return
      }
      const body = JSON.parse(await readBody(request)) as { id?: string; channel?: string; args?: unknown[] }
      const handler = body.channel ? handlers.get(body.channel) : undefined
      if (!handler || !body.channel) {
        sendJson(response, 404, { error: `没有注册的接口：${body.channel || '(empty)'}` })
        return
      }
      const sender = {
        send(channel: string, payload: unknown) {
          broadcast(channel, payload)
        },
        isDestroyed: () => false
      }
      try {
        const result = await handler({ sender }, ...(Array.isArray(body.args) ? body.args : []))
        sendJson(response, 200, { result })
      } catch (error) {
        sendJson(response, 500, { error: error instanceof Error ? error.message : String(error) })
      }
      return
    }
    if (request.method !== 'GET' && request.method !== 'HEAD') {
      sendJson(response, 405, { error: '只接受 GET。' })
      return
    }
    if (url.searchParams.get('token') === token) {
      response.setHeader(
        'set-cookie',
        `sciark_web=${encodeURIComponent(token)}; Path=/; HttpOnly; SameSite=Lax; Max-Age=604800`
      )
    }
    serveStatic(response, url.pathname)
  } catch (error) {
    sendJson(response, 500, { error: error instanceof Error ? error.message : String(error) })
  }
})

server.listen(port, host, () => {
  const displayHost = host === '0.0.0.0' ? '127.0.0.1' : host
  console.log('')
  console.log('  SciArk Web Console / 智研方舟 Web 控制台')
  console.log(`  ${'—'.repeat(46)}`)
  console.log(`  本地： http://${displayHost}:${port}/?token=${token}`)
  if (host === '0.0.0.0') console.log(`  局域网： http://<本机IP>:${port}/?token=${token}`)
  console.log(`  数据： ${userData}`)
  console.log(`  课题： ${projectsDir}`)
  console.log('  关闭终端或 Ctrl+C 结束服务；研究运行会标记为 interrupted。')
  console.log('')
})

function shutdown(): void {
  for (const client of clients) {
    try {
      client.end()
    } catch {
      // ignore
    }
  }
  server.close(() => process.exit(0))
  setTimeout(() => process.exit(0), 1500).unref()
}

process.on('SIGINT', shutdown)
process.on('SIGTERM', shutdown)

