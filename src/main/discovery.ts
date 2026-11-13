import { createSocket, type RemoteInfo, type Socket } from 'node:dgram'
import { networkInterfaces } from 'node:os'

/** 局域网发现协议魔数；不带该标记的报文一律忽略。 */
export const MAGIC = 'sciark-lan-v1'

/** UDP 自动发现默认端口。 */
export const DISCOVERY_PORT = 47899

/** peer 超过该时长没有新公告即视为离线。 */
export const DEFAULT_TTL_MS = 6500

/** 公告发送与过期清理的定时器间隔。 */
export const ANNOUNCE_INTERVAL_MS = 2000

/** 各字符串字段长度上限（按 UTF-16 码元计）。 */
const MAX_ID_LENGTH = 128
const MAX_NAME_LENGTH = 64
const MAX_PROJECT_TITLE_LENGTH = 200
const MAX_ADDRESS_LENGTH = 256

/** 单个 UDP 报文上限，避免解析异常大的负载。 */
const MAX_PACKET_BYTES = 4096

/** 字符串字段中不允许出现的控制字符。 */
const CONTROL_CHARACTERS = /[\u0000-\u001f\u007f]/

/** 一个节点对外广播的自我介绍。 */
export interface Announcement {
  magic: string
  id: string
  name: string
  /** 对端应用的服务端口（TCP/HTTP），不是发现端口。 */
  port: number
  projectTitle: string
  /** 可选展示地址；缺省时使用 UDP 报文的源地址。 */
  address?: string
}

/** 本地保存的已发现节点。 */
export interface DiscoveredPeer {
  id: string
  name: string
  /** UDP 报文源地址（真实可达 IP）。 */
  host: string
  port: number
  projectTitle: string
  /** 展示地址；优先取公告里的 address，否则回退到 host。 */
  address: string
  lastSeen: number
  self?: boolean
}

export interface LanDiscoveryOptions {
  /** 发现端口，默认 DISCOVERY_PORT。 */
  port?: number
  /** peer 过期时间，默认 6500ms。 */
  ttlMs?: number
  onPeer?: (peer: DiscoveredPeer) => void
  onExpire?: (id: string) => void
  onError?: (error: Error) => void
  /** 可注入时钟（毫秒），默认 Date.now；测试过期逻辑用。 */
  now?: () => number
  /** 预置自身 id，start() 时会用公告里的 id 覆盖；测试 self 过滤用。 */
  selfId?: string
}

/** 校验并规范化字符串字段，非法输入直接抛错（encode 与 start 共用）。 */
function normalizeString(value: unknown, field: string, maxLength: number, allowEmpty: boolean): string {
  if (typeof value !== 'string') throw new TypeError(`${field} 必须是字符串`)
  const trimmed = value.trim()
  if (!allowEmpty && trimmed.length === 0) throw new RangeError(`${field} 不能为空`)
  if (trimmed.length > maxLength) throw new RangeError(`${field} 长度不能超过 ${maxLength} 个字符`)
  if (CONTROL_CHARACTERS.test(trimmed)) throw new RangeError(`${field} 不能包含控制字符`)
  return trimmed
}

/** 校验应用端口。 */
function normalizePort(value: unknown): number {
  if (typeof value !== 'number' || !Number.isInteger(value)) throw new TypeError('port 必须是整数')
  if (value < 1 || value > 65535) throw new RangeError('port 必须在 1-65535 之间')
  return value
}

function toError(error: unknown): Error {
  if (error instanceof Error) return error
  return new Error(typeof error === 'string' ? error : String(error))
}

/** 校验 start() 传入的公告负载，并补上 magic。 */
function normalizeAnnouncement(input: Omit<Announcement, 'magic'>): Announcement {
  if (!input || typeof input !== 'object') throw new TypeError('公告必须是对象')
  const announcement: Announcement = {
    magic: MAGIC,
    id: normalizeString(input.id, 'id', MAX_ID_LENGTH, false),
    name: normalizeString(input.name, 'name', MAX_NAME_LENGTH, false),
    port: normalizePort(input.port),
    projectTitle: normalizeString(input.projectTitle, 'projectTitle', MAX_PROJECT_TITLE_LENGTH, true)
  }
  if (input.address !== undefined) {
    announcement.address = normalizeString(input.address, 'address', MAX_ADDRESS_LENGTH, false)
  }
  return announcement
}

/**
 * 编码公告为 UDP 负载。
 * 字段非法时抛 TypeError / RangeError，避免把坏数据发到局域网。
 */
export function encodeAnnouncement(announcement: Announcement): Buffer {
  if (!announcement || typeof announcement !== 'object') throw new TypeError('公告必须是对象')
  if (announcement.magic !== MAGIC) throw new RangeError(`magic 必须为 ${MAGIC}`)
  const normalized: Announcement = {
    ...normalizeAnnouncement(announcement),
    magic: MAGIC
  }
  const payload = Buffer.from(JSON.stringify(normalized), 'utf8')
  if (payload.length > MAX_PACKET_BYTES) throw new RangeError('公告报文过大')
  return payload
}

/**
 * 解码并严格校验 UDP 负载。
 * 任何字段缺失、类型不对、magic 不匹配或超出长度限制都返回 null。
 */
export function decodeAnnouncement(buffer: Buffer | Uint8Array): Announcement | null {
  if (!(buffer instanceof Uint8Array) || buffer.length === 0 || buffer.length > MAX_PACKET_BYTES) {
    return null
  }

  let raw: unknown
  try {
    raw = JSON.parse(Buffer.from(buffer).toString('utf8'))
  } catch {
    return null
  }
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) return null

  const record = raw as Record<string, unknown>
  if (record.magic !== MAGIC) return null

  try {
    const announcement: Announcement = {
      magic: MAGIC,
      id: normalizeString(record.id, 'id', MAX_ID_LENGTH, false),
      name: normalizeString(record.name, 'name', MAX_NAME_LENGTH, false),
      port: normalizePort(record.port),
      projectTitle: normalizeString(record.projectTitle, 'projectTitle', MAX_PROJECT_TITLE_LENGTH, true)
    }
    if (record.address !== undefined) {
      announcement.address = normalizeString(record.address, 'address', MAX_ADDRESS_LENGTH, false)
    }
    return announcement
  } catch {
    return null
  }
}

/** IPv4 点分字符串转 32 位整数；非法地址返回 null。 */
function ipv4ToNumber(address: string): number | null {
  const parts = address.split('.')
  if (parts.length !== 4) return null
  let value = 0
  for (const part of parts) {
    if (!/^\d{1,3}$/.test(part)) return null
    const octet = Number(part)
    if (octet > 255) return null
    value = (value << 8) | octet
  }
  return value >>> 0
}

/** 32 位整数转 IPv4 点分字符串。 */
function numberToIpv4(value: number): string {
  return [24, 16, 8, 0].map((shift) => (value >>> shift) & 0xff).join('.')
}

/** 收集广播目标：受限广播地址 + 各网卡的定向广播地址。 */
function broadcastAddresses(): string[] {
  const targets = new Set<string>(['255.255.255.255'])
  let interfaces: ReturnType<typeof networkInterfaces>
  try {
    interfaces = networkInterfaces()
  } catch {
    return [...targets]
  }
  for (const entries of Object.values(interfaces)) {
    for (const entry of entries ?? []) {
      if (entry.family !== 'IPv4' || entry.internal) continue
      const address = ipv4ToNumber(entry.address)
      const netmask = ipv4ToNumber(entry.netmask)
      if (address === null || netmask === null) continue
      targets.add(numberToIpv4((address | (~netmask >>> 0)) >>> 0))
    }
  }
  return [...targets]
}

/**
 * 局域网 UDP 自动发现。
 *
 * 生命周期：start() 绑定 UDP 端口并定时广播公告；收到的公告进入 peers 表；
 * 超过 ttlMs 没刷新的 peer 由定时器清理。stop() 关闭 socket 与定时器，可重复调用。
 * socket / 定时器 / 回调中的异常统一走 onError，不会冒泡成未处理异常。
 */
export class LanDiscovery {
  private readonly options: LanDiscoveryOptions
  private readonly port: number
  private readonly ttlMs: number
  private readonly now: () => number

  private selfId: string
  private announcement: Announcement | null = null
  private socket: Socket | null = null
  private broadcastTimer: ReturnType<typeof setInterval> | null = null
  private pruneTimer: ReturnType<typeof setInterval> | null = null
  private pendingStartReject: ((error: Error) => void) | null = null
  private readonly peersById = new Map<string, DiscoveredPeer>()

  constructor(options: LanDiscoveryOptions = {}) {
    this.options = options ?? {}
    const port = this.options.port ?? DISCOVERY_PORT
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      throw new RangeError('port 必须是 1-65535 的整数')
    }
    this.port = port

    const ttlMs = this.options.ttlMs ?? DEFAULT_TTL_MS
    if (!Number.isFinite(ttlMs) || ttlMs <= 0) throw new RangeError('ttlMs 必须为正数')
    this.ttlMs = ttlMs

    if (this.options.now !== undefined && typeof this.options.now !== 'function') {
      throw new TypeError('now 必须是函数')
    }
    this.now = this.options.now ?? Date.now

    if (this.options.selfId !== undefined && typeof this.options.selfId !== 'string') {
      throw new TypeError('selfId 必须是字符串')
    }
    this.selfId = this.options.selfId ?? ''
  }

  /**
   * 只监听、不广播的发现模式：用于尚未开启协作、但想扫描附近主机的客户端。
   * 绑定失败时 Promise 拒绝；运行期异常走 onError。
   */
  async startPassive(): Promise<void> {
    if (this.socket) return
    const socket = createSocket({ type: 'udp4', reuseAddr: true })
    this.socket = socket
    await new Promise<void>((resolve, reject) => {
      let settled = false
      const settle = (error?: Error): void => {
        if (settled) return
        settled = true
        this.pendingStartReject = null
        if (error) reject(error)
        else resolve()
      }
      this.pendingStartReject = (error) => settle(error)
      const failBeforeListening = (error: unknown): void => {
        if (settled) return
        const normalized = toError(error)
        this.notifyError(normalized)
        settle(normalized)
        this.stop()
      }
      socket.once('error', failBeforeListening)
      socket.on('message', (message: Buffer, rinfo: RemoteInfo) => {
        this.ingest(message, rinfo.address)
      })
      try {
        socket.bind(this.port, '0.0.0.0', () => {
          if (settled) return
          socket.off('error', failBeforeListening)
          socket.on('error', (error) => this.notifyError(error))
          this.startTimers()
          settle()
        })
      } catch (error) {
        failBeforeListening(error)
      }
    })
  }

  /**
   * 启动发现服务：绑定 0.0.0.0:port（默认 47899，开启 reuseAddr 与广播），
   * 立即广播一次，随后每 2 秒广播并清理过期 peer。
   * 公告参数非法或端口绑定失败时 Promise 拒绝；运行期异常走 onError。
   */
  async start(announce: Omit<Announcement, 'magic'>): Promise<void> {
    if (this.socket) return
    const self = normalizeAnnouncement(announce)
    this.selfId = self.id
    this.announcement = self

    const socket = createSocket({ type: 'udp4', reuseAddr: true })
    this.socket = socket

    await new Promise<void>((resolve, reject) => {
      let settled = false
      const settle = (error?: Error): void => {
        if (settled) return
        settled = true
        this.pendingStartReject = null
        if (error) reject(error)
        else resolve()
      }
      this.pendingStartReject = (error) => settle(error)

      const failBeforeListening = (error: unknown): void => {
        if (settled) return
        const normalized = toError(error)
        this.notifyError(normalized)
        settle(normalized)
        this.stop()
      }

      socket.once('error', failBeforeListening)
      socket.on('message', (message: Buffer, rinfo: RemoteInfo) => {
        this.ingest(message, rinfo.address)
      })

      try {
        socket.bind(this.port, '0.0.0.0', () => {
          if (settled) return
          socket.off('error', failBeforeListening)
          socket.on('error', (error) => this.notifyError(error))
          try {
            socket.setBroadcast(true)
          } catch (error) {
            this.notifyError(error)
          }
          this.startTimers()
          this.sendAnnouncement()
          settle()
        })
      } catch (error) {
        failBeforeListening(error)
      }
    })
  }

  /** 停止发现服务：关闭 socket、清理定时器与 peer 表；重复调用安全。 */
  stop(): void {
    const pending = this.pendingStartReject
    this.pendingStartReject = null
    if (pending) pending(new Error('局域网发现已停止'))

    this.clearTimers()

    const socket = this.socket
    this.socket = null
    this.announcement = null
    this.selfId = this.options.selfId ?? ''
    this.peersById.clear()

    if (socket) {
      socket.removeAllListeners('message')
      try {
        socket.close()
      } catch {
        // socket 可能尚未完成绑定，关闭失败无需上抛。
      }
    }
  }

  /** 当前已发现 peer 的快照（按 lastSeen 从新到旧排序，返回副本）。 */
  peers(): DiscoveredPeer[] {
    return [...this.peersById.values()]
      .sort((left, right) => right.lastSeen - left.lastSeen || left.id.localeCompare(right.id))
      .map((peer) => ({ ...peer }))
  }

  /** 与 peers() 等价，供扫描界面调用。 */
  scan(): DiscoveredPeer[] {
    return this.peers()
  }

  /**
   * 传输层入口：处理一个已收到的 UDP 负载。
   * socket 消息与测试共用同一条路径；非本协议、自身或非法报文会被忽略。
   */
  ingest(payload: Buffer | Uint8Array, host: string): void {
    const announcement = decodeAnnouncement(payload)
    if (!announcement) return
    if (this.selfId && announcement.id === this.selfId) return

    const sourceHost =
      typeof host === 'string' && host.trim().length > 0 ? host.trim() : '0.0.0.0'
    const peer: DiscoveredPeer = {
      id: announcement.id,
      name: announcement.name,
      host: sourceHost,
      port: announcement.port,
      projectTitle: announcement.projectTitle,
      address: announcement.address ?? sourceHost,
      lastSeen: this.now()
    }
    this.peersById.set(peer.id, peer)
    this.emitPeer(peer)
  }

  /** 立即清理超过 ttlMs 未刷新的 peer（定时器内部调用；测试可直接调用）。 */
  prune(now: number = this.now()): void {    if (!Number.isFinite(now)) return
    const expired: string[] = []
    for (const [id, peer] of this.peersById) {
      if (now - peer.lastSeen > this.ttlMs) expired.push(id)
    }
    for (const id of expired) {
      this.peersById.delete(id)
      this.emitExpire(id)
    }
  }

  private startTimers(): void {
    this.clearTimers()
    this.broadcastTimer = setInterval(() => this.sendAnnouncement(), ANNOUNCE_INTERVAL_MS)
    this.pruneTimer = setInterval(() => this.prune(), ANNOUNCE_INTERVAL_MS)
    // 定时器不阻止 Node 进程退出；Electron 由窗口生命周期保持运行。
    this.broadcastTimer.unref()
    this.pruneTimer.unref()
  }

  private clearTimers(): void {
    if (this.broadcastTimer) {
      clearInterval(this.broadcastTimer)
      this.broadcastTimer = null
    }
    if (this.pruneTimer) {
      clearInterval(this.pruneTimer)
      this.pruneTimer = null
    }
  }

  private sendAnnouncement(): void {
    const socket = this.socket
    const announcement = this.announcement
    if (!socket || !announcement) return

    let payload: Buffer
    try {
      payload = encodeAnnouncement(announcement)
    } catch (error) {
      this.notifyError(error)
      return
    }

    for (const address of broadcastAddresses()) {
      try {
        socket.send(payload, this.port, address, (error) => {
          if (error) this.notifyError(error)
        })
      } catch (error) {
        this.notifyError(error)
      }
    }
  }

  private emitPeer(peer: DiscoveredPeer): void {
    const handler = this.options.onPeer
    if (!handler) return
    try {
      handler({ ...peer })
    } catch (error) {
      this.notifyError(error)
    }
  }

  private emitExpire(id: string): void {
    const handler = this.options.onExpire
    if (!handler) return
    try {
      handler(id)
    } catch (error) {
      this.notifyError(error)
    }
  }

  private notifyError(error: unknown): void {
    const handler = this.options.onError
    if (!handler) return
    try {
      handler(toError(error))
    } catch {
      // onError 自身失败时静默，避免错误回调递归崩溃。
    }
  }
}
