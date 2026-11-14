import { createHash, createHmac, randomBytes, randomUUID, timingSafeEqual } from 'node:crypto'
import { existsSync } from 'node:fs'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { createServer, type IncomingMessage, type Server, type ServerResponse } from 'node:http'
import { hostname, networkInterfaces } from 'node:os'
import { join } from 'node:path'
import type {
  LanDevice,
  LanGroup,
  LanJoinResult,
  LanMember,
  LanMessage,
  LanPeerState,
  LanSessionInfo
} from '../shared/types'
import type { SciArkDB } from './db'
import type { SnapshotStore } from './snapshots'
import { LanDiscovery, type DiscoveredPeer } from './discovery'

interface LanStateFile {
  version: 1
  projectId: string
  devices: LanDevice[]
  groups: LanGroup[]
  sessions: { token: string; deviceId: string; createdAt: string; lastSeen: string }[]
  messages: LanMessage[]
  hostDeviceId: string | null
  /** 当前负责人邮箱；旧状态文件可缺省，按 host 设备推导。 */
  ownerEmail?: string
}

export function normalizeLanEmail(raw: unknown): string {
  return String(raw ?? '').trim().toLowerCase().slice(0, 120)
}

function validLanEmail(email: string): boolean {
  return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)
}

const WINDOW_MS = 30_000
const ONLINE_WINDOW_MS = 75_000
const MAX_BODY = 1_000_000
const MAX_MESSAGES = 600
const PORT_BASE = 47800

function normalizeMac(raw: string): string {
  const compact = raw.replace(/[^0-9a-f]/gi, '').toUpperCase()
  if (compact.length === 12) return compact.match(/.{2}/g)!.join(':')
  return raw.trim().toUpperCase()
}

export function localIdentity(): { mac: string; hostname: string } {
  const interfaces = networkInterfaces()
  let mac = ''
  const candidates: { name: string; address: string; mac: string }[] = []
  for (const [name, addresses] of Object.entries(interfaces)) {
    for (const address of addresses ?? []) {
      if (address.internal || address.family !== 'IPv4') continue
      candidates.push({ name, address: address.address, mac: normalizeMac(address.mac) })
    }
  }
  candidates.sort((a, b) => {
    const score = (value: { name: string; mac: string }): number => {
      if (value.mac && value.mac !== '00:00:00:00:00:00') return 0
      return 1
    }
    return score(a) - score(b)
  })
  mac = candidates[0]?.mac || ''
  if (!mac || mac === '00:00:00:00:00:00') {
    mac = `RANDOM:${createHash('sha1').update(hostname()).digest('hex').slice(0, 12).toUpperCase()}`
  }
  return { mac, hostname: hostname() }
}

export function deviceIdFor(mac: string): string {
  return createHash('sha256').update(mac).digest('hex').slice(0, 16)
}

function lanAddresses(): string[] {
  const out: string[] = []
  for (const addresses of Object.values(networkInterfaces())) {
    for (const address of addresses ?? []) {
      if (!address.internal && address.family === 'IPv4') out.push(address.address)
    }
  }
  return [...new Set(out)]
}

function sendJson(response: ServerResponse, status: number, payload: unknown): void {
  const body = JSON.stringify(payload)
  response.writeHead(status, {
    'Content-Type': 'application/json; charset=utf-8',
    'Access-Control-Allow-Origin': '*',
    'Access-Control-Allow-Headers': 'Content-Type, Authorization',
    'Access-Control-Allow-Methods': 'GET, POST, DELETE, OPTIONS',
    'Cache-Control': 'no-store'
  })
  response.end(body)
}

async function readBody(request: IncomingMessage): Promise<Record<string, unknown>> {
  return new Promise((resolve, reject) => {
    let size = 0
    const chunks: Buffer[] = []
    request.on('data', (chunk: Buffer) => {
      size += chunk.length
      if (size > MAX_BODY) {
        reject(new Error('请求体过大。'))
        request.destroy()
        return
      }
      chunks.push(chunk)
    })
    request.on('end', () => {
      try {
        const text = Buffer.concat(chunks).toString('utf8')
        resolve(text ? (JSON.parse(text) as Record<string, unknown>) : {})
      } catch (error) {
        reject(error)
      }
    })
    request.on('error', reject)
  })
}

function bearer(request: IncomingMessage): string {
  const header = String(request.headers.authorization ?? '')
  return header.toLowerCase().startsWith('bearer ') ? header.slice(7).trim() : ''
}

export class LanService {
  private db: SciArkDB
  private snapshots: SnapshotStore
  private dataDir: string
  private server: Server | null = null
  private port: number | null = null
  private projectId: string | null = null
  private secret = randomBytes(24).toString('hex')
  private state: LanStateFile | null = null
  private online = new Map<string, number>()
  private peers = new Map<string, LanPeerState>()
  private peerFile: string
  private hostDeviceId: string | null = null
  private discovery: LanDiscovery | null = null

  constructor(options: { db: SciArkDB; snapshots: SnapshotStore; dataDir: string }) {
    this.db = options.db
    this.snapshots = options.snapshots
    this.dataDir = join(options.dataDir, 'lan')
    this.peerFile = join(this.dataDir, 'remote-sessions.json')
  }

  private statePath(projectId: string): string {
    return join(this.dataDir, `${projectId}.json`)
  }

  private async loadState(projectId: string): Promise<LanStateFile> {
    if (this.state?.projectId === projectId) return this.state
    await mkdir(this.dataDir, { recursive: true })
    const path = this.statePath(projectId)
    if (existsSync(path)) {
      try {
        const parsed = JSON.parse(await readFile(path, 'utf8')) as LanStateFile
        if (parsed.version === 1 && parsed.projectId === projectId) {
          parsed.devices = (parsed.devices ?? []).map((device) => {
            const isHost = Boolean(device.isHost || device.id === parsed.hostDeviceId)
            return {
              ...device,
              email: normalizeLanEmail(device.email) || (isHost ? normalizeLanEmail(parsed.ownerEmail) || 'host@local' : 'unknown@local'),
              role: device.role === 'owner' || isHost ? 'owner' : 'participant'
            }
          })
          parsed.ownerEmail =
            normalizeLanEmail(parsed.ownerEmail) ||
            parsed.devices.find((device) => device.isHost)?.email ||
            'host@local'
          this.state = parsed
          this.hostDeviceId = parsed.hostDeviceId
          return parsed
        }
      } catch {
        // corrupted state falls back to a fresh one
      }
    }
    const identity = localIdentity()
    const state: LanStateFile = {
      version: 1,
      projectId,
      devices: [],
      groups: [],
      sessions: [],
      messages: [],
      hostDeviceId: deviceIdFor(identity.mac),
      ownerEmail: ''
    }
    this.state = state
    this.hostDeviceId = state.hostDeviceId
    await this.saveState()
    return state
  }

  private async saveState(): Promise<void> {
    if (!this.state) return
    await mkdir(this.dataDir, { recursive: true })
    await writeFile(this.statePath(this.state.projectId), JSON.stringify(this.state, null, 2), 'utf8')
  }

  private dynamicPasswordAt(window: number): string {
    const digest = createHmac('sha1', this.secret).update(String(window)).digest()
    const value = digest.readUInt32BE(0) % 1_000_000
    return String(value).padStart(6, '0')
  }

  private window(): number {
    return Math.floor(Date.now() / WINDOW_MS)
  }

  dynamicPassword(): string {
    return this.dynamicPasswordAt(this.window())
  }

  expiresInMs(): number {
    return WINDOW_MS - (Date.now() % WINDOW_MS)
  }

  private verifyPassword(password: string): boolean {
    const value = password.replace(/\s+/g, '')
    if (!/^\d{6}$/.test(value)) return false
    const current = this.window()
    for (const window of [current, current - 1, current + 1]) {
      const expected = this.dynamicPasswordAt(window)
      if (expected.length === value.length && timingSafeEqual(Buffer.from(expected), Buffer.from(value))) return true
    }
    return false
  }

  private markOnline(deviceId: string): void {
    this.online.set(deviceId, Date.now())
  }

  private isOnline(deviceId: string): boolean {
    const stamp = this.online.get(deviceId)
    return Boolean(stamp && Date.now() - stamp < ONLINE_WINDOW_MS)
  }

  private publicDevices(state: LanStateFile): LanDevice[] {
    return state.devices
      .map((device) => ({
        ...device,
        email: normalizeLanEmail(device.email) || 'unknown@local',
        role: (device.role === 'owner' ? 'owner' : 'participant') as LanDevice['role'],
        online: this.isOnline(device.id)
      }))
      .sort((a, b) => Number(b.isHost) - Number(a.isHost) || a.label.localeCompare(b.label))
  }

  private publicMembers(state: LanStateFile): LanMember[] {
    const members = new Map<string, LanMember>()
    for (const device of this.publicDevices(state)) {
      const email = normalizeLanEmail(device.email) || 'unknown@local'
      const current = members.get(email)
      if (current) {
        current.devices += 1
        current.online = current.online || device.online
        current.isHost = current.isHost || device.isHost
        if (device.role === 'owner') current.role = 'owner'
      } else {
        members.set(email, {
          email,
          role: device.role === 'owner' ? 'owner' : 'participant',
          devices: 1,
          online: device.online,
          isHost: device.isHost
        })
      }
    }
    return [...members.values()].sort(
      (a, b) => Number(b.role === 'owner') - Number(a.role === 'owner') || a.email.localeCompare(b.email)
    )
  }

  /** 启动 UDP 自动发现。主持人广播端口；未开协作时只监听不广播。 */
  async startDiscovery(projectId?: string): Promise<DiscoveredPeer[]> {
    this.discovery?.stop()
    const identity = localIdentity()
    const discovery = new LanDiscovery({
      selfId: deviceIdFor(identity.mac),
      onError: () => undefined
    })
    this.discovery = discovery
    if (this.server && this.port) {
      const pid = projectId ?? this.projectId
      let title = ''
      if (pid) {
        try {
          title = this.db.getProject(pid)?.title ?? ''
        } catch {
          title = ''
        }
      }
      await discovery.start({
        id: deviceIdFor(identity.mac),
        name: identity.hostname,
        port: this.port,
        projectTitle: title
      })
    } else {
      await discovery.startPassive()
    }
    return discovery.peers()
  }

  discovered(): DiscoveredPeer[] {
    return this.discovery?.peers() ?? []
  }

  stopDiscovery(): void {
    this.discovery?.stop()
    this.discovery = null
  }

  async start(projectId: string, ownerEmail = ''): Promise<LanSessionInfo> {
    if (this.server && this.projectId === projectId) return this.status()
    await this.stop()
    const state = await this.loadState(projectId)
    const requestedEmail = normalizeLanEmail(ownerEmail)
    if (requestedEmail) {
      if (!validLanEmail(requestedEmail)) throw new Error('负责人邮箱格式不正确。')
      state.ownerEmail = requestedEmail
    }
    const identity = localIdentity()
    const hostId = state.hostDeviceId ?? deviceIdFor(identity.mac)
    state.hostDeviceId = hostId
    const now = new Date().toISOString()
    const host = state.devices.find((device) => device.id === hostId)
    const hostEmail = normalizeLanEmail(state.ownerEmail) || normalizeLanEmail(host?.email) || 'host@local'
    state.ownerEmail = hostEmail
    if (host) {
      host.lastSeen = now
      host.hostname = identity.hostname
      host.mac = identity.mac
      host.label = host.label || '主持人'
      host.isHost = true
      host.revokedAt = null
      host.email = hostEmail
      host.role = 'owner'
    } else {
      state.devices.push({
        id: hostId,
        projectId,
        mac: identity.mac,
        hostname: identity.hostname,
        label: '主持人',
        email: hostEmail,
        role: 'owner',
        groupId: null,
        firstSeen: now,
        lastSeen: now,
        revokedAt: null,
        isHost: true,
        online: true
      })
    }
    this.markOnline(hostId)
    await this.saveState()

    this.server = createServer((request, response) => {
      void this.handle(request, response).catch((error) => {
        sendJson(response, 500, { error: String(error?.message ?? error) })
      })
    })
    this.server.on('error', () => undefined)
    const port = await this.listen()
    this.projectId = projectId
    this.port = port
    try {
      await this.startDiscovery(projectId)
    } catch {
      // UDP 发现失败不应阻断协作服务本身。
    }
    return this.status()
  }

  private async listen(): Promise<number> {
    for (let offset = 0; offset < 12; offset++) {
      const candidate = PORT_BASE + offset
      try {
        await new Promise<void>((resolve, reject) => {
          const onError = (error: Error): void => {
            this.server?.off('error', onError)
            reject(error)
          }
          this.server!.once('error', onError)
          this.server!.listen(candidate, '0.0.0.0', () => {
            this.server?.off('error', onError)
            resolve()
          })
        })
        return candidate
      } catch {
        continue
      }
    }
    throw new Error('没有可用的局域网端口（47800–47811）。')
  }

  async stop(): Promise<void> {
    this.stopDiscovery()
    if (this.server) {
      await new Promise<void>((resolve) => this.server!.close(() => resolve()))
      this.server = null
    }
    this.port = null
    this.projectId = null
    this.state = null
    this.online.clear()
  }

  async status(): Promise<LanSessionInfo> {
    const projectId = this.projectId
    const joined = await this.readPeer()
    if (!projectId || !this.state) {
      return {
        running: false,
        projectId,
        port: null,
        addresses: lanAddresses(),
        dynamicPassword: null,
        expiresInMs: null,
        deviceId: this.hostDeviceId,
        ownerEmail: this.state?.ownerEmail ?? null,
        members: this.state ? this.publicMembers(this.state) : [],
        devices: [],
        groups: [],
        joined
      }
    }
    return {
      running: Boolean(this.server),
      projectId,
      port: this.port,
      addresses: lanAddresses(),
      dynamicPassword: this.dynamicPassword(),
      expiresInMs: this.expiresInMs(),
      deviceId: this.hostDeviceId,
      ownerEmail: this.state.ownerEmail ?? null,
      members: this.publicMembers(this.state),
      devices: this.publicDevices(this.state),
      groups: this.state.groups,
      joined
    }
  }

  async createGroup(projectId: string, name: string): Promise<LanGroup> {
    const state = await this.loadState(projectId)
    const group: LanGroup = {
      id: randomUUID(),
      projectId,
      name: name.trim().slice(0, 40) || `小组 ${state.groups.length + 1}`,
      createdAt: new Date().toISOString()
    }
    state.groups.push(group)
    await this.saveState()
    return group
  }

  async renameGroup(projectId: string, groupId: string, name: string): Promise<void> {
    const state = await this.loadState(projectId)
    const group = state.groups.find((item) => item.id === groupId)
    if (!group) throw new Error('小组不存在。')
    group.name = name.trim().slice(0, 40) || group.name
    await this.saveState()
  }

  async assignDevice(projectId: string, deviceId: string, groupId: string | null): Promise<void> {
    const state = await this.loadState(projectId)
    const device = state.devices.find((item) => item.id === deviceId)
    if (!device) throw new Error('设备记录不存在。')
    if (groupId && !state.groups.some((group) => group.id === groupId)) throw new Error('小组不存在。')
    device.groupId = groupId
    await this.saveState()
  }

  async removeDevice(projectId: string, deviceId: string): Promise<void> {
    const state = await this.loadState(projectId)
    if (deviceId === state.hostDeviceId) throw new Error('不能删除主持人自己的记录。')
    state.devices = state.devices.filter((device) => device.id !== deviceId)
    state.sessions = state.sessions.filter((session) => session.deviceId !== deviceId)
    await this.saveState()
    this.online.delete(deviceId)
    const peer = await this.readPeer()
    if (peer?.deviceId === deviceId) await this.clearPeer()
  }

  async messages(projectId: string, since?: string): Promise<LanMessage[]> {
    const state = await this.loadState(projectId)
    const filtered = since ? state.messages.filter((message) => message.createdAt > since) : state.messages
    return filtered.slice(-120)
  }

  private async handle(request: IncomingMessage, response: ServerResponse): Promise<void> {
    if (request.method === 'OPTIONS') {
      sendJson(response, 204, {})
      return
    }
    const state = this.state
    const projectId = this.projectId
    if (!state || !projectId) {
      sendJson(response, 503, { error: '协作尚未启动。' })
      return
    }
    const url = new URL(request.url ?? '/', `http://${request.headers.host ?? 'localhost'}`)
    const path = url.pathname

    if (path === '/api/info' && request.method === 'GET') {
      const project = this.db.getProject(projectId)
      sendJson(response, 200, {
        name: 'SciArk 局域网协作',
        projectTitle: project?.title ?? '',
        groups: state.groups,
        host: localIdentity().hostname,
        needPassword: true
      })
      return
    }

    if (path === '/api/join' && request.method === 'POST') {
      const body = await readBody(request)
      const password = String(body.password ?? '')
      if (!this.verifyPassword(password)) {
        sendJson(response, 401, { error: '动态密码错误或已过期，请查看主持人屏幕上的 6 位数字。' })
        return
      }
      const mac = normalizeMac(String(body.mac ?? ''))
      if (!mac || mac.length < 8) {
        sendJson(response, 400, { error: '缺少设备 MAC 地址。' })
        return
      }
      const email = normalizeLanEmail(body.email)
      if (!validLanEmail(email)) {
        sendJson(response, 400, { error: '请填写用于区分账号的邮箱地址。' })
        return
      }
      const identity = localIdentity()
      const isHost = mac === identity.mac || deviceIdFor(mac) === state.hostDeviceId
      const deviceId = isHost ? state.hostDeviceId! : deviceIdFor(mac)
      const now = new Date().toISOString()
      let device = state.devices.find((item) => item.id === deviceId || normalizeMac(item.mac) === mac)
      if (!device) {
        device = {
          id: deviceId,
          projectId,
          mac,
          hostname: String(body.hostname ?? '').slice(0, 80) || '未命名设备',
          label: String(body.label ?? '').slice(0, 60) || String(body.hostname ?? '') || '新设备',
          email,
          role: isHost || normalizeLanEmail(state.ownerEmail) === email ? 'owner' : 'participant',
          groupId: null,
          firstSeen: now,
          lastSeen: now,
          revokedAt: null,
          isHost,
          online: true
        }
        state.devices.push(device)
      } else {
        device.lastSeen = now
        device.hostname = String(body.hostname ?? device.hostname).slice(0, 80) || device.hostname
        device.label = String(body.label ?? device.label).slice(0, 60) || device.label
        device.email = email
        device.role = isHost || normalizeLanEmail(state.ownerEmail) === email ? 'owner' : 'participant'
        device.revokedAt = null
      }
      const token = randomBytes(24).toString('hex')
      state.sessions.push({ token, deviceId: device.id, createdAt: now, lastSeen: now })
      this.markOnline(device.id)
      await this.saveState()
      const devices = this.publicDevices(state)
      const result: LanJoinResult = {
        token,
        hostDevice: devices.find((item) => item.id === state.hostDeviceId)!,
        member: this.publicMembers(state).find((item) => item.email === email)!,
        devices,
        groups: state.groups,
        projectTitle: this.db.getProject(projectId)?.title ?? ''
      }
      sendJson(response, 200, result)
      return
    }

    const device = this.authenticateBearer(request)
    if (!device) {
      sendJson(response, 401, { error: '会话已失效，请用新的动态密码重新加入。' })
      return
    }
    this.markOnline(device.id)
    device.lastSeen = new Date().toISOString()

    if (path === '/api/session' && request.method === 'GET') {
      sendJson(response, 200, {
        device,
        ownerEmail: state.ownerEmail ?? null,
        members: this.publicMembers(state),
        devices: this.publicDevices(state),
        groups: state.groups,
        projectTitle: this.db.getProject(projectId)?.title ?? ''
      })
      return
    }

    if (path === '/api/transfer-owner' && request.method === 'POST') {
      if (device.role !== 'owner') {
        sendJson(response, 403, { error: '只有当前负责人可以转让协作。' })
        return
      }
      const body = await readBody(request)
      const targetEmail = normalizeLanEmail(body.email)
      const member = this.publicMembers(state).find((item) => item.email === targetEmail)
      if (!member) {
        sendJson(response, 400, { error: '这个邮箱还没有加入协作。' })
        return
      }
      state.ownerEmail = targetEmail
      state.devices = state.devices.map((item) => ({
        ...item,
        role: normalizeLanEmail(item.email) === targetEmail ? 'owner' : 'participant'
      }))
      await this.saveState()
      sendJson(response, 200, {
        ok: true,
        ownerEmail: targetEmail,
        members: this.publicMembers(state),
        devices: this.publicDevices(state)
      })
      return
    }

    if (path === '/api/devices' && request.method === 'GET') {
      sendJson(response, 200, { devices: this.publicDevices(state), groups: state.groups })
      return
    }

    if (path === '/api/messages' && request.method === 'GET') {
      const since = url.searchParams.get('since') ?? undefined
      sendJson(response, 200, { messages: await this.messages(projectId, since) })
      return
    }

    if (path === '/api/messages' && request.method === 'POST') {
      const body = await readBody(request)
      const text = String(body.body ?? '').trim().slice(0, 4000)
      if (!text) {
        sendJson(response, 400, { error: '消息为空。' })
        return
      }
      const message: LanMessage = {
        id: randomUUID(),
        projectId,
        groupId: device.groupId,
        deviceId: device.id,
        author: device.label,
        body: text,
        createdAt: new Date().toISOString()
      }
      state.messages.push(message)
      state.messages = state.messages.slice(-MAX_MESSAGES)
      await this.saveState()
      sendJson(response, 200, { message })
      return
    }

    if (path === '/api/heartbeat' && request.method === 'POST') {
      await this.saveState()
      sendJson(response, 200, { ok: true })
      return
    }

    if (path === '/api/snapshot' && request.method === 'GET') {
      const latest = await this.snapshots.latest(projectId)
      if (!latest) {
        sendJson(response, 404, { error: '主持人尚未提交快照。' })
        return
      }
      sendJson(response, 200, latest)
      return
    }

    sendJson(response, 404, { error: '未知接口。' })
  }

  private authenticateBearer(request: IncomingMessage): LanDevice | null {
    const token = bearer(request)
    if (!token || !this.state) return null
    const session = this.state.sessions.find((item) => item.token === token)
    if (!session) return null
    const device = this.state.devices.find((item) => item.id === session.deviceId && !item.revokedAt)
    if (!device) return null
    session.lastSeen = new Date().toISOString()
    return device
  }

  async transferOwner(projectId: string, email: string): Promise<LanSessionInfo> {
    if (!this.state || this.state.projectId !== projectId) {
      throw new Error('请先开启局域网协作。')
    }
    const targetEmail = normalizeLanEmail(email)
    if (!this.publicMembers(this.state).some((member) => member.email === targetEmail)) {
      throw new Error('这个邮箱还没有加入协作。')
    }
    this.state.ownerEmail = targetEmail
    this.state.devices = this.state.devices.map((device) => ({
      ...device,
      role: normalizeLanEmail(device.email) === targetEmail ? 'owner' : 'participant'
    }))
    await this.saveState()
    return this.status()
  }

  async addLocalMessage(projectId: string, body: string): Promise<LanMessage> {
    const state = await this.loadState(projectId)
    const message: LanMessage = {
      id: randomUUID(),
      projectId,
      groupId: null,
      deviceId: state.hostDeviceId ?? 'host',
      author: '主持人',
      body: body.trim().slice(0, 4000),
      createdAt: new Date().toISOString()
    }
    state.messages.push(message)
    state.messages = state.messages.slice(-MAX_MESSAGES)
    await this.saveState()
    return message
  }

  // ---- remote client (stored peer sessions) ----

  private async readPeers(): Promise<Record<string, LanPeerState>> {
    if (!existsSync(this.peerFile)) return {}
    try {
      const parsed = JSON.parse(await readFile(this.peerFile, 'utf8')) as Record<string, LanPeerState>
      for (const [key, value] of Object.entries(parsed)) this.peers.set(key, value)
      return parsed
    } catch {
      return {}
    }
  }

  async readPeer(): Promise<LanPeerState | null> {
    const peers = await this.readPeers()
    return Object.values(peers)[0] ?? null
  }

  async clearPeer(): Promise<void> {
    this.peers.clear()
    await mkdir(this.dataDir, { recursive: true })
    await writeFile(this.peerFile, '{}', 'utf8')
  }

  private peerKey(host: string, port: number): string {
    return `${host}:${port}`
  }

  private async requestJson<T>(host: string, port: number, path: string, init: RequestInit = {}): Promise<T> {
    const controller = new AbortController()
    const timer = setTimeout(() => controller.abort(), 10_000)
    try {
      const response = await fetch(`http://${host}:${port}${path}`, {
        ...init,
        signal: controller.signal,
        headers: { 'Content-Type': 'application/json', ...(init.headers ?? {}) }
      })
      const text = await response.text()
      const payload = text ? (JSON.parse(text) as T & { error?: string }) : ({} as T)
      if (!response.ok) throw new Error((payload as { error?: string }).error ?? `请求失败（${response.status}）`)
      return payload as T
    } finally {
      clearTimeout(timer)
    }
  }

  async joinRemote(host: string, port: number, password: string, label: string, email = ''): Promise<LanPeerState> {
    const identity = localIdentity()
    const normalizedEmail = normalizeLanEmail(email)
    if (!validLanEmail(normalizedEmail)) throw new Error('请填写用于区分账号的邮箱地址。')
    const result = await this.requestJson<LanJoinResult>(host, port, '/api/join', {
      method: 'POST',
      body: JSON.stringify({ password, mac: identity.mac, hostname: identity.hostname, label, email: normalizedEmail })
    })
    const peer: LanPeerState = {
      host,
      port,
      token: result.token,
      deviceId: identity.mac,
      deviceLabel: label || identity.hostname,
      projectTitle: result.projectTitle,
      groupId: null,
      groupName: null,
      savedAt: new Date().toISOString()
    }
    const peers = await this.readPeers()
    peers[this.peerKey(host, port)] = peer
    this.peers.set(this.peerKey(host, port), peer)
    await mkdir(this.dataDir, { recursive: true })
    await writeFile(this.peerFile, JSON.stringify(peers, null, 2), 'utf8')
    return peer
  }

  async remoteSession(host: string, port: number): Promise<{ devices: LanDevice[]; groups: LanGroup[]; projectTitle: string } | null> {
    const peers = await this.readPeers()
    const peer = peers[this.peerKey(host, port)]
    if (!peer) return null
    return this.requestJson(host, port, '/api/session', { headers: { Authorization: `Bearer ${peer.token}` } })
  }

  async remoteMessages(host: string, port: number, since?: string): Promise<LanMessage[]> {
    const peer = (await this.readPeers())[this.peerKey(host, port)]
    if (!peer) return []
    const query = since ? `?since=${encodeURIComponent(since)}` : ''
    const result = await this.requestJson<{ messages: LanMessage[] }>(host, port, `/api/messages${query}`, {
      headers: { Authorization: `Bearer ${peer.token}` }
    })
    return result.messages
  }

  async sendRemote(host: string, port: number, body: string): Promise<void> {
    const peer = (await this.readPeers())[this.peerKey(host, port)]
    if (!peer) throw new Error('尚未加入该协作。')
    await this.requestJson(host, port, '/api/messages', {
      method: 'POST',
      headers: { Authorization: `Bearer ${peer.token}` },
      body: JSON.stringify({ body })
    })
  }

  async remoteSnapshot(host: string, port: number): Promise<unknown> {
    const peer = (await this.readPeers())[this.peerKey(host, port)]
    if (!peer) throw new Error('尚未加入该协作。')
    return this.requestJson(host, port, '/api/snapshot', { headers: { Authorization: `Bearer ${peer.token}` } })
  }
}
