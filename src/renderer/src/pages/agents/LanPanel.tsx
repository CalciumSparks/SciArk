import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { ArrowsClockwise, Broadcast, Copy, Plugs, SignIn, Trash, Users, WifiSlash } from '@phosphor-icons/react'
import type { LanMessage, LanPeerState, LanSessionInfo, Project } from '@shared/types'
import { getAPI, readableError } from '@/lib/api'
import { Button } from '@/components/ui/Button'
import { Field } from '@/components/ui/Field'
import { cx, formatDate } from '@/lib/format'
import { toast } from '@/store/toast'

export function LanPanel({ project }: { project: Project }): React.JSX.Element {
  const [info, setInfo] = useState<LanSessionInfo | null>(null)
  const [peer, setPeer] = useState<LanPeerState | null>(null)
  const [messages, setMessages] = useState<LanMessage[]>([])
  const [text, setText] = useState('')
  const [groupName, setGroupName] = useState('')
  const [passwordLeft, setPasswordLeft] = useState(0)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  const [joinHost, setJoinHost] = useState('127.0.0.1')
  const [joinPort, setJoinPort] = useState('47800')
  const [joinPassword, setJoinPassword] = useState('')
  const [joinLabel, setJoinLabel] = useState('')

  const messagesRef = useRef<LanMessage[]>([])
  messagesRef.current = messages
  const lastStamp = useRef('')

  const hosting = Boolean(info?.running)
  const joined = Boolean(peer)

  const refreshStatus = useCallback(async (): Promise<void> => {
    try {
      const next = await getAPI().lan.status()
      setInfo(next)
      if (next.joined) setPeer(next.joined)
    } catch (err) {
      setError(readableError(err))
    }
  }, [])

  const loadMessages = useCallback(async (): Promise<void> => {
    try {
      const since = lastStamp.current || undefined
      const incoming = hosting && !joined
        ? await getAPI().lan.messages(project.id, since)
        : peer
          ? await getAPI().lan.remoteMessages(peer.host, peer.port, since)
          : []
      if (!incoming.length) return
      const known = new Set(messagesRef.current.map((message) => message.id))
      const merged = [...messagesRef.current, ...incoming.filter((message) => !known.has(message.id))].slice(-80)
      const latest = merged[merged.length - 1]
      if (latest) lastStamp.current = latest.createdAt
      setMessages(merged)
    } catch (err) {
      setError(readableError(err))
    }
  }, [hosting, joined, peer, project.id])

  useEffect(() => {
    void refreshStatus()
    void loadMessages()
  }, [refreshStatus, loadMessages])

  useEffect(() => {
    if (!hosting && !joined) return
    const timer = window.setInterval(() => {
      void refreshStatus()
      void loadMessages()
    }, 2500)
    return () => window.clearInterval(timer)
  }, [hosting, joined, refreshStatus, loadMessages])

  useEffect(() => {
    if (!hosting) return
    const timer = window.setInterval(() => {
      setPasswordLeft((value) => (value <= 1 ? 30 : value - 1))
    }, 1000)
    return () => window.clearInterval(timer)
  }, [hosting])

  useEffect(() => {
    if (info?.expiresInMs !== null && info?.expiresInMs !== undefined) {
      setPasswordLeft(Math.max(1, Math.ceil(info.expiresInMs / 1000)))
    }
  }, [info?.expiresInMs, info?.dynamicPassword])

  const startHost = async (): Promise<void> => {
    setBusy(true)
    setError('')
    try {
      const next = await getAPI().lan.start(project.id)
      setInfo(next)
      setPasswordLeft(Math.ceil((next.expiresInMs ?? 30000) / 1000))
      toast.success('局域网协作已开启，把地址和动态密码交给组员。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const stopHost = async (): Promise<void> => {
    setBusy(true)
    try {
      await getAPI().lan.stop()
      await refreshStatus()
      toast.info('局域网协作已停止；设备记录与会话仍保留，可再次开启。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const join = async (): Promise<void> => {
    setBusy(true)
    setError('')
    try {
      const port = Number(joinPort)
      if (!/^\d{2,5}$/.test(joinPort) || !port) throw new Error('端口格式不正确。')
      const saved = await getAPI().lan.joinRemote(joinHost.trim(), port, joinPassword.trim(), joinLabel.trim())
      setPeer(saved)
      lastStamp.current = ''
      setMessages([])
      await loadMessages()
      toast.success(`已加入「${saved.projectTitle || '协作'}」。`)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const leave = async (): Promise<void> => {
    await getAPI().lan.leaveRemote()
    setPeer(null)
    setMessages([])
    lastStamp.current = ''
    toast.info('已离开协作；本机会话记录已删除。')
  }

  const send = async (): Promise<void> => {
    const body = text.trim()
    if (!body) return
    setText('')
    try {
      if (peer) await getAPI().lan.remoteSend(peer.host, peer.port, body)
      else await getAPI().lan.sendMessage(project.id, body)
      await loadMessages()
    } catch (err) {
      setError(readableError(err))
    }
  }

  const sync = async (): Promise<void> => {
    if (!peer) return
    setBusy(true)
    try {
      const result = await getAPI().lan.remoteSync(peer.host, peer.port)
      const total = Object.values(result.added).reduce((sum, count) => sum + count, 0)
      toast.success(`已从主持人同步：新增 ${total} 项，更新 ${Object.values(result.updated).reduce((s, c) => s + c, 0)} 项。`)
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const createGroup = async (): Promise<void> => {
    if (!groupName.trim()) return
    try {
      await getAPI().lan.createGroup(project.id, groupName.trim())
      setGroupName('')
      await refreshStatus()
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const assignGroup = async (deviceId: string, groupId: string): Promise<void> => {
    try {
      await getAPI().lan.assignDevice(project.id, deviceId, groupId || null)
      await refreshStatus()
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const removeDevice = async (deviceId: string, label: string): Promise<void> => {
    if (!window.confirm(`删除设备「${label}」的协作记录？该设备的会话会立即失效。`)) return
    try {
      await getAPI().lan.removeDevice(project.id, deviceId)
      await refreshStatus()
      toast.info('设备记录已删除。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const copyAddress = async (value: string): Promise<void> => {
    await getAPI().app.clipboardWrite(value)
    toast.success('已复制。')
  }

  const addresses = useMemo(() => info?.addresses ?? [], [info?.addresses])

  return (
    <section className="lan-panel">
      <div className="agents-section-head">
        <div>
          <span className="eyebrow">LOCAL NETWORK / 局域网协作</span>
          <h2 className="section-title">同一间实验室，共用一套证据。</h2>
        </div>
        <span className="hint">动态密码 30 秒轮换；设备按 MAC 识别；会话可长期保持，也能手动删除。</span>
      </div>

      {error ? <div className="inline-error">{error}</div> : null}

      {!hosting && !joined ? (
        <div className="lan-lobby">
          <div className="lan-card">
            <div className="lan-card__head"><Broadcast size={17} /><b>主持协作</b></div>
            <p className="hint">在本机开启局域网服务，组员用地址 + 6 位动态密码加入。项目数据只在本机，除非组员主动同步快照。</p>
            <Button variant="primary" loading={busy} icon={<Plugs size={15} />} onClick={() => void startHost()}>
              开启协作
            </Button>
            <p className="hint mono lan-address-hint">
              {addresses.length ? addresses.map((address) => `${address}:47800`).join('  ') : '等待网络地址…'}
            </p>
          </div>
          <div className="lan-card">
            <div className="lan-card__head"><SignIn size={17} /><b>加入协作</b></div>
            <div className="field-row">
              <Field label="主机地址"><input className="input" value={joinHost} onChange={(event) => setJoinHost(event.currentTarget.value)} placeholder="192.168.1.23" /></Field>
              <Field label="端口"><input className="input" value={joinPort} onChange={(event) => setJoinPort(event.currentTarget.value.replace(/\D/g, '').slice(0, 5))} /></Field>
            </div>
            <div className="field-row">
              <Field label="动态密码"><input className="input mono" value={joinPassword} onChange={(event) => setJoinPassword(event.currentTarget.value.replace(/\D/g, '').slice(0, 6))} placeholder="6 位数字" /></Field>
              <Field label="设备名称"><input className="input" value={joinLabel} onChange={(event) => setJoinLabel(event.currentTarget.value)} placeholder="例如：实验室-2 号机" /></Field>
            </div>
            <Button loading={busy} icon={<SignIn size={15} />} onClick={() => void join()} disabled={joinPassword.length !== 6}>
              加入
            </Button>
          </div>
        </div>
      ) : null}

      {hosting ? (
        <div className="lan-console">
          <div className="lan-status">
            <div>
              <span className="eyebrow">HOST · {project.title}</span>
              <div className="lan-addresses">
                {addresses.map((address) => (
                  <button key={address} type="button" className="mono link-btn" onClick={() => void copyAddress(`${address}:${info?.port ?? ''}`)} title="复制地址">
                    {address}:{info?.port} <Copy size={11} />
                  </button>
                ))}
                {!addresses.length ? <span className="hint">未检测到局域网 IPv4 地址</span> : null}
              </div>
            </div>
            <div className="lan-password">
              <span className="eyebrow">DYNAMIC PASSWORD</span>
              <b className="lan-password__value">{info?.dynamicPassword ?? '······'}</b>
              <span className="hint">{passwordLeft}s 后轮换 · 旧密码 ±1 个窗口内仍可用</span>
            </div>
            <Button variant="ghost" icon={<WifiSlash size={15} />} onClick={() => void stopHost()}>停止</Button>
          </div>

          <div className="lan-devices">
            <div className="lan-devices__head">
              <span><Users size={14} /> 设备与小组（{info?.devices.length ?? 0}）</span>
              <div className="row" style={{ gap: 6 }}>
                <input className="input input--sm" value={groupName} onChange={(event) => setGroupName(event.currentTarget.value)} placeholder="新小组名称" maxLength={40} />
                <Button size="sm" variant="ghost" onClick={() => void createGroup()}>建组</Button>
              </div>
            </div>
            <div className="lan-table">
              <div className="lan-row lan-row--head">
                <span>设备</span><span>MAC</span><span>小组</span><span>最近在线</span><span />
              </div>
              {(info?.devices ?? []).map((device) => (
                <div key={device.id} className={cx('lan-row', device.online && 'is-online')}>
                  <span>
                    <b>{device.label}</b>
                    <span className="hint"> {device.hostname}{device.isHost ? ' · 主持人' : ''}</span>
                  </span>
                  <span className="mono">{device.mac}</span>
                  <span>
                    <select className="select-native select-native--sm" value={device.groupId ?? ''} onChange={(event) => void assignGroup(device.id, event.currentTarget.value)}>
                      <option value="">未分组</option>
                      {(info?.groups ?? []).map((group) => <option key={group.id} value={group.id}>{group.name}</option>)}
                    </select>
                  </span>
                  <span className="hint">{device.online ? '在线' : formatDate(device.lastSeen, true)}</span>
                  <span>
                    {device.isHost ? null : (
                      <button type="button" className="icon-btn" title="删除设备记录" onClick={() => void removeDevice(device.id, device.label)}>
                        <Trash size={13} />
                      </button>
                    )}
                  </span>
                </div>
              ))}
            </div>
          </div>
        </div>
      ) : null}

      {joined && peer ? (
        <div className="lan-console">
          <div className="lan-status">
            <div>
              <span className="eyebrow">JOINED · {peer.projectTitle || project.title}</span>
              <div className="lan-addresses"><span className="mono">{peer.host}:{peer.port}</span></div>
            </div>
            <div className="row" style={{ gap: 8 }}>
              <Button variant="ghost" loading={busy} icon={<ArrowsClockwise size={14} />} onClick={() => void sync()}>同步主持人快照</Button>
              <Button variant="ghost" icon={<WifiSlash size={14} />} onClick={() => void leave()}>离开</Button>
            </div>
          </div>
          <p className="hint">会话保存在本机，重开应用后仍会保持；在主持人端删除该设备记录即可让会话失效。</p>
        </div>
      ) : null}

      {(hosting || joined) ? (
        <div className="lan-chat">
          <div className="lan-chat__head">
            <span className="eyebrow">TEAM CHANNEL / 协作消息</span>
            <span className="hint">{messages.length} 条</span>
          </div>
          <div className="lan-chat__log">
            {messages.length ? messages.map((message) => (
              <div key={message.id} className="lan-message">
                <span className="lan-message__author">{message.author}</span>
                <span className="lan-message__time">{formatDate(message.createdAt, true)}</span>
                <p>{message.body}</p>
              </div>
            )) : <p className="hint">还没有消息。同步快照、分配小组或讨论分析结果都可以在这里。</p>}
          </div>
          <div className="lan-chat__compose">
            <input className="input" value={text} onChange={(event) => setText(event.currentTarget.value)} placeholder="发给协作组的消息（只走局域网）" maxLength={4000}
              onKeyDown={(event) => { if (event.key === 'Enter') void send() }} />
            <Button onClick={() => void send()} disabled={!text.trim()}>发送</Button>
          </div>
        </div>
      ) : null}
    </section>
  )
}
