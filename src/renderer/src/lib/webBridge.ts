/**
 * 浏览器 / PWA 桥接：把 window.sciark 的调用转发到本机 SciArk Web 控制台
 * （src/server）的 HTTP RPC + SSE 事件流。仅在 Electron 预加载桥不存在时启用。
 *
 * 协议与 ClawsGo 的「受理与执行分离」一致：调用是短请求，事件由独立
 * SSE 长连接推送，页面刷新后用快照 / 帧序号恢复。
 */
import type { SciArkAPI } from '@shared/ipc'

type EventHandler = (payload: unknown) => void

const params = new URLSearchParams(window.location.search)
const token = params.get('token') || localStorage.getItem('sciark.webToken') || ''
if (token) localStorage.setItem('sciark.webToken', token)

const listeners = new Map<string, Set<EventHandler>>()
let events: EventSource | null = null
let sequence = 0

function decode(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(decode)
  if (value && typeof value === 'object') {
    const record = value as Record<string, unknown>
    if (typeof record.__binary === 'string') {
      const binary = atob(record.__binary)
      const bytes = new Uint8Array(binary.length)
      for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index)
      return bytes
    }
    const output: Record<string, unknown> = {}
    for (const [key, item] of Object.entries(record)) output[key] = decode(item)
    return output
  }
  return value
}

function ensureEvents(): void {
  if (events) return
  events = new EventSource(`/api/events?token=${encodeURIComponent(token)}`)
  events.onmessage = (message) => {
    try {
      const payload = JSON.parse(message.data) as { channel: string; data: unknown }
      for (const listener of listeners.get(payload.channel) ?? []) listener(decode(payload.data))
    } catch {
      // 忽略单条坏帧；下一条事件继续。
    }
  }
  events.onerror = () => {
    // EventSource 会自动重连；保留监听器。
  }
}

async function invoke(channel: string, args: unknown[]): Promise<unknown> {
  const id = `w${Date.now().toString(36)}-${(sequence += 1)}`
  const response = await fetch('/api/invoke', {
    method: 'POST',
    headers: { 'content-type': 'application/json', authorization: `Bearer ${token}` },
    body: JSON.stringify({ id, channel, args })
  })
  const payload = (await response.json()) as { result?: unknown; error?: string }
  if (!response.ok || payload.error) throw new Error(payload.error || `调用 ${channel} 失败。`)
  return decode(payload.result)
}

function kebab(method: string): string {
  return method
    .replace(/AI/g, 'Ai')
    .replace(/([a-z0-9])([A-Z])/g, '$1-$2')
    .replace(/([A-Z])([A-Z][a-z])/g, '$1-$2')
    .toLowerCase()
}

function eventChannel(namespace: string): string {
  if (namespace === 'app') return 'app:menu-event'
  if (namespace === 'campus') return 'campus:state'
  return `${namespace}:event`
}

function subscribe(channel: string, callback: EventHandler): () => void {
  ensureEvents()
  let set = listeners.get(channel)
  if (!set) {
    set = new Set()
    listeners.set(channel, set)
  }
  set.add(callback)
  return () => {
    set?.delete(callback)
    if (set && set.size === 0) listeners.delete(channel)
  }
}

const campusStub = {
  open: async () => undefined,
  close: async () => undefined,
  navigate: async () => undefined,
  openExternal: async () => undefined,
  getState: async () => null,
  onState: () => () => undefined
}

function namespace(name: string): Record<string, unknown> {
  if (name === 'campus') return campusStub
  return new Proxy(
    {},
    {
      get(_target, property) {
        if (typeof property !== 'string' || property === 'then' || property === 'toJSON') return undefined
        if (property.startsWith('on')) {
          return (callback: EventHandler) => subscribe(eventChannel(name), callback)
        }
        return (...args: unknown[]) => invoke(`${name}:${kebab(property)}`, args)
      }
    }
  )
}

export function installWebBridge(): void {
  ;(window as unknown as { __sciarkWeb?: boolean }).__sciarkWeb = true
  if (window.sciark) return
  window.sciark = new Proxy({} as SciArkAPI, {
    get(_target, property) {
      if (typeof property !== 'string' || property === 'then' || property === 'toJSON') return undefined
      return namespace(property)
    }
  })
}

