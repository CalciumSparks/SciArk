import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  ArrowsClockwise,
  Broadcast,
  CheckCircle,
  Copy,
  Desktop,
  DoorOpen,
  LinkSimple,
  PaperPlaneTilt,
  PlugsConnected,
  QrCode,
  ShieldCheck,
  UsersThree
} from '@phosphor-icons/react'
import type { LanDiscoveredPeer, LanGroup, LanMessage, LanSessionInfo } from '@shared/types'
import { Button } from '@/components/ui/Button'
import { getAPI, readableError } from '@/lib/api'
import { useAppStore } from '@/store/app'
import { toast } from '@/store/toast'
import './lan.css'

type Tab = 'host' | 'devices' | 'discover'

function formatTime(iso: string): string {
  const date = new Date(iso)
  return Number.isNaN(date.getTime()) ? iso : date.toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })
}

function shortId(value: string): string {
  return value.slice(0, 8)
}

export function LanPage(): React.JSX.Element {
  const projects = useAppStore((s) => s.projects)
  const activeProjectId = useAppStore((s) => s.activeProjectId)
  const activeProject = projects.find((p) => p.id === activeProjectId) ?? null

  const [session, setSession] = useState<LanSessionInfo | null>(null)
  const [peers, setPeers] = useState<LanDiscoveredPeer[]>([])
  const [messages, setMessages] = useState<LanMessage[]>([])
  const [groups, setGroups] = useState<LanGroup[]>([])
  const [tab, setTab] = useState<Tab>('host')
  const [busy, setBusy] = useState('')
  const [countdown, setCountdown] = useState(0)
  const [body, setBody] = useState('')
  const [groupName, setGroupName] = useState('')
  const [joinTarget, setJoinTarget] = useState<LanDiscoveredPeer | null>(null)
  const [host, setHost] = useState('')
  const [port, setPort] = useState('47800')
  const [password, setPassword] = useState('')
  const [label, setLabel] = useState('')
  const [email, setEmail] = useState(() => localStorage.getItem('sciark.lanEmail') || '')
  const [hostEmail, setHostEmail] = useState(() => localStorage.getItem('sciark.lanEmail') || '')
  const [remoteMessages, setRemoteMessages] = useState<LanMessage[]>([])
  const [remoteBody, setRemoteBody] = useState('')
  const scroller = useRef<HTMLDivElement | null>(null)

  const load = useCallback(async (): Promise<void> => {
    try {
      const status = await getAPI().lan.status()
      setSession(status)
      setGroups(status.groups)
      if (status.projectId) {
        const local = await getAPI().lan.messages(status.projectId)
        setMessages(local)
        if (status.joined) {
          const remote = await getAPI().lan.remoteMessages(status.joined.host, status.joined.port)
          setRemoteMessages(remote)
        }
      }
    } catch (error) {
      toast.error(readableError(error))
    }
  }, [])

  useEffect(() => {
    void load()
    const timer = window.setInterval(() => {
      void load().catch(() => undefined)
      void getAPI().lan.peers().then(setPeers).catch(() => undefined)
    }, 2500)
    return () => window.clearInterval(timer)
  }, [load])

  useEffect(() => {
    setCountdown(Math.max(0, Math.ceil((session?.expiresInMs ?? 0) / 1000)))
    const timer = window.setInterval(() => setCountdown((value) => Math.max(0, value - 1)), 1000)
    return () => window.clearInterval(timer)
  }, [session?.expiresInMs, session?.dynamicPassword])

  useEffect(() => {
    scroller.current?.scrollTo({ top: scroller.current.scrollHeight })
  }, [messages.length, remoteMessages.length])

  const addresses = useMemo(() => session?.addresses?.filter(Boolean) ?? [], [session])
  const displayAddress = addresses[0] ?? '127.0.0.1'

  const startHost = async (): Promise<void> => {
    if (!activeProject) {
      toast.error('先打开一个课题，再开启协作。')
      return
    }
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(hostEmail.trim())) {
      toast.error('请先填写负责人邮箱，用于区分账号与转让协作。')
      return
    }
    setBusy('start')
    try {
      localStorage.setItem('sciark.lanEmail', hostEmail.trim().toLowerCase())
      const info = await getAPI().lan.start(activeProject.id, hostEmail.trim())
      setSession(info)
      setGroups(info.groups)
      toast.success('协作已开启，动态密码只在主持人屏幕上显示。')
      setPeers(await getAPI().lan.discover(activeProject.id).catch(() => []))
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setBusy('')
    }
  }

  const stopHost = async (): Promise<void> => {
    setBusy('stop')
    try {
      await getAPI().lan.stop()
      setSession(await getAPI().lan.status())
      toast.info('局域网协作已停止。')
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setBusy('')
    }
  }

  const scan = async (): Promise<void> => {
    setBusy('scan')
    try {
      const found = await getAPI().lan.discover(activeProject?.id)
      setPeers(found)
      if (!found.length) toast.info('还没有发现附近的主机。请确认对方已开启协作，且在同一局域网。')
      else toast.success(`发现 ${found.length} 台附近主机。`)
    } catch (error) {
      toast.error(`扫描失败：${readableError(error)}`)
    } finally {
      setBusy('')
    }
  }

  const copy = async (value: string, labelText: string): Promise<void> => {
    try {
      await navigator.clipboard.writeText(value)
      toast.success(`${labelText}已复制。`)
    } catch {
      toast.error('复制失败，请手动选择。')
    }
  }

  const join = async (targetHost: string, targetPort: number, targetPassword: string): Promise<void> => {
    if (!/^\d{6}$/.test(targetPassword.replace(/\s+/g, ''))) {
      toast.error('请输入主持人屏幕上的 6 位动态密码。')
      return
    }
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim())) {
      toast.error('请填写邮箱，用它区分账号与设备。')
      return
    }
    setBusy('join')
    try {
      localStorage.setItem('sciark.lanEmail', email.trim().toLowerCase())
      await getAPI().lan.joinRemote(targetHost, targetPort, targetPassword, label.trim() || '我的设备', email.trim())
      toast.success('已加入协作，可以收发消息和同步快照了。')
      setJoinTarget(null)
      setPassword('')
      await load()
      setTab('host')
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setBusy('')
    }
  }

  const transferOwner = async (targetEmail: string): Promise<void> => {
    if (!activeProject) return
    setBusy('transfer')
    try {
      const info = await getAPI().lan.transferOwner(activeProject.id, targetEmail)
      setSession(info)
      toast.success(`协作负责人已转让给 ${targetEmail}。`)
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setBusy('')
    }
  }

  const leave = async (): Promise<void> => {
    setBusy('leave')
    try {
      await getAPI().lan.leaveRemote()
      setRemoteMessages([])
      await load()
      toast.info('已离开这台主机的协作。')
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setBusy('')
    }
  }

  const send = async (): Promise<void> => {
    const text = body.trim()
    if (!text || !activeProject) return
    setBusy('send')
    try {
      await getAPI().lan.sendMessage(activeProject.id, text)
      setBody('')
      setMessages(await getAPI().lan.messages(activeProject.id))
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setBusy('')
    }
  }

  const sendRemote = async (): Promise<void> => {
    const joined = session?.joined
    const text = remoteBody.trim()
    if (!joined || !text) return
    setBusy('send-remote')
    try {
      await getAPI().lan.remoteSend(joined.host, joined.port, text)
      setRemoteBody('')
      setRemoteMessages(await getAPI().lan.remoteMessages(joined.host, joined.port))
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setBusy('')
    }
  }

  const syncRemote = async (): Promise<void> => {
    const joined = session?.joined
    if (!joined) return
    setBusy('sync')
    try {
      const result = await getAPI().lan.remoteSync(joined.host, joined.port)
      toast.success(`已同步快照：新增 ${result.added.papers ?? 0} 篇文献。`)
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setBusy('')
    }
  }

  const createGroup = async (): Promise<void> => {
    if (!activeProject || !groupName.trim()) return
    try {
      const group = await getAPI().lan.createGroup(activeProject.id, groupName.trim())
      setGroups((current) => [...current, group])
      setGroupName('')
      toast.success('分组已创建。')
    } catch (error) {
      toast.error(readableError(error))
    }
  }

  return (
    <div className="page lan-page">
      <header className="page-head lan-head">
        <div>
          <div className="eyebrow">COLLABORATION / 局域网协作</div>
          <h1 className="page-title">同一张桌面，不必挤在同一台电脑前。</h1>
          <p className="page-sub">
            自动发现同一局域网里的 SciArk，主持人屏幕上的 6 位动态密码就是入场券。消息、设备与快照只在局域网内流动。
          </p>
        </div>
        <div className="lan-head__status">
          <span className={`status-dot ${session?.running ? 'status-dot--live' : 'status-dot--warn'}`} />
          <span>{session?.running ? `协作中 · ${session.port}` : '未开启协作'}</span>
        </div>
      </header>

      <div className="lan-tabs" role="tablist" aria-label="局域网协作视图">
        <button type="button" role="tab" aria-selected={tab === 'host'} className={tab === 'host' ? 'is-active' : ''} onClick={() => setTab('host')}>
          <Broadcast size={14} /> 主持人
        </button>
        <button type="button" role="tab" aria-selected={tab === 'devices'} className={tab === 'devices' ? 'is-active' : ''} onClick={() => setTab('devices')}>
          <UsersThree size={14} /> 设备与分组
        </button>
        <button type="button" role="tab" aria-selected={tab === 'discover'} className={tab === 'discover' ? 'is-active' : ''} onClick={() => setTab('discover')}>
          <QrCode size={14} /> 加入附近协作
        </button>
      </div>

      {tab === 'host' ? (
        <div className="lan-grid">
          <section className="lan-card lan-card--host">
            <header>
              <div>
                <span className="eyebrow">HOST / 当前课题</span>
                <h2>{activeProject?.title ?? '尚未打开课题'}</h2>
              </div>
              <span className={`lan-pill ${session?.running ? 'is-live' : ''}`}>{session?.running ? '运行中' : '已停止'}</span>
            </header>
            {session?.running ? (
              <>
                <div className="lan-password">
                  <div>
                    <span className="eyebrow">动态密码 · {countdown}s 后刷新</span>
                    <strong className="mono">{session.dynamicPassword ?? '------'}</strong>
                  </div>
                  <button type="button" className="lan-copy" onClick={() => void copy(session.dynamicPassword ?? '', '动态密码')}>
                    <Copy size={14} /> 复制
                  </button>
                </div>
                <div className="lan-addresses">
                  {addresses.length ? addresses.map((address) => (
                    <button key={address} type="button" className="lan-address" onClick={() => void copy(`${address}:${session.port}`, '地址')}>
                      <LinkSimple size={13} />
                      <span className="mono">{address}:{session.port}</span>
                    </button>
                  )) : <span className="lan-muted">没有检测到局域网 IPv4 地址。</span>}
                </div>
                <div className="lan-meta">
                  <div><span>设备</span><strong>{session.devices.length}</strong></div>
                  <div><span>成员</span><strong>{session.members.length}</strong></div>
                  <div><span>负责人</span><strong className="mono">{session.ownerEmail ?? '—'}</strong></div>
                  <div><span>本机 ID</span><strong className="mono">{shortId(session.deviceId ?? '')}</strong></div>
                </div>
                <div className="lan-actions">
                  <Button variant="ghost" icon={<ArrowsClockwise size={14} />} onClick={() => void load()}>刷新状态</Button>
                  <Button variant="danger" icon={<DoorOpen size={14} />} loading={busy === 'stop'} onClick={() => void stopHost()}>停止协作</Button>
                </div>
              </>
            ) : (
              <div className="lan-start">
                <div className="lan-start__icon"><ShieldCheck size={26} /></div>
                <p>开启后，这台电脑会广播一个只在本局域网可见的临时协作服务。动态密码每 30 秒变化；邮箱用于区分账号和转让负责人。</p>
                <label className="lan-email">
                  负责人邮箱
                  <input
                    value={hostEmail}
                    placeholder="you@lab.edu.cn"
                    inputMode="email"
                    onChange={(event) => setHostEmail(event.target.value)}
                  />
                </label>
                <Button variant="primary" icon={<PlugsConnected size={15} />} loading={busy === 'start'} onClick={() => void startHost()} disabled={!activeProject}>
                  开启局域网协作
                </Button>
              </div>
            )}
          </section>

          <section className="lan-card">
            <header><div><span className="eyebrow">MEMBERS / 账号与负责人</span><h2>同一课题的协作成员</h2></div></header>
            <p className="lan-hint">同一邮箱的多台设备会合并为一个账号；负责人可以把协作转让给已加入的参与者。</p>
            <div className="lan-member-list">
              {session?.members?.length ? session.members.map((member) => (
                <div key={member.email} className="lan-member">
                  <div className="lan-member__body">
                    <strong>{member.email}</strong>
                    <span>
                      {member.role === 'owner' ? '负责人' : '参与者'} · {member.devices} 台设备
                      {member.online ? ' · 在线' : ' · 离线'}
                    </span>
                  </div>
                  {session.running && member.role !== 'owner' ? (
                    <Button
                      size="sm"
                      variant="ghost"
                      loading={busy === 'transfer'}
                      onClick={() => void transferOwner(member.email)}
                    >
                      转让负责人
                    </Button>
                  ) : null}
                </div>
              )) : <p className="lan-empty">还没有成员。对方用动态密码和邮箱加入后会出现在这里。</p>}
            </div>
          </section>

          <section className="lan-card">
            <header><div><span className="eyebrow">DISCOVERY / 自动发现</span><h2>附近的主机</h2></div><Button size="sm" variant="ghost" icon={<ArrowsClockwise size={13} />} loading={busy === 'scan'} onClick={() => void scan()}>扫描</Button></header>
            <p className="lan-hint">UDP 47899 广播，每 2 秒一次；只显示同一局域网、且开启了协作的 SciArk。</p>
            <div className="lan-peer-list">
              {peers.length ? peers.map((peer) => (
                <div key={peer.id} className="lan-peer">
                  <div className="lan-peer__mark"><Desktop size={16} /></div>
                  <div className="lan-peer__body">
                    <strong>{peer.name}</strong>
                    <span>{peer.projectTitle || '未命名课题'} · <span className="mono">{peer.address}:{peer.port}</span></span>
                  </div>
                  <Button size="sm" onClick={() => { setJoinTarget(peer); setHost(peer.address); setPort(String(peer.port)); setTab('discover') }}>加入</Button>
                </div>
              )) : <p className="lan-empty">还没有发现设备。让对方在「主持人」里开启协作，再点扫描。</p>}
            </div>
          </section>

          <section className="lan-card lan-card--wide">
            <header><div><span className="eyebrow">MESSAGES / 课题消息</span><h2>协作消息</h2></div><span className="lan-muted">{messages.length} 条</span></header>
            <div className="lan-chat" ref={scroller}>
              {messages.length ? messages.map((message) => (
                <div key={message.id} className="lan-message">
                  <div className="lan-message__meta"><strong>{message.author}</strong><span className="mono">{formatTime(message.createdAt)}</span></div>
                  <p>{message.body}</p>
                </div>
              )) : <p className="lan-empty">还没有消息。把下一步行动或审读意见留在这里。</p>}
            </div>
            <div className="lan-composer">
              <input value={body} placeholder="写一条协作消息…" onChange={(event) => setBody(event.target.value)} onKeyDown={(event) => { if (event.key === 'Enter' && !event.shiftKey) { event.preventDefault(); void send() } }} />
              <Button size="sm" icon={<PaperPlaneTilt size={14} />} loading={busy === 'send'} onClick={() => void send()} disabled={!body.trim()}>发送</Button>
            </div>
          </section>

          {session?.joined ? (
            <section className="lan-card lan-card--wide">
              <header>
                <div><span className="eyebrow">JOINED / 已加入</span><h2>{session.joined.projectTitle || '远端课题'}</h2></div>
                <div className="lan-actions">
                  <Button size="sm" variant="ghost" icon={<ArrowsClockwise size={13} />} loading={busy === 'sync'} onClick={() => void syncRemote()}>同步快照</Button>
                  <Button size="sm" variant="ghost" onClick={() => void leave()}>离开</Button>
                </div>
              </header>
              <div className="lan-chat lan-chat--remote">
                {remoteMessages.length ? remoteMessages.map((message) => (
                  <div key={message.id} className="lan-message">
                    <div className="lan-message__meta"><strong>{message.author}</strong><span className="mono">{formatTime(message.createdAt)}</span></div>
                    <p>{message.body}</p>
                  </div>
                )) : <p className="lan-empty">远端还没有消息。</p>}
              </div>
              <div className="lan-composer">
                <input value={remoteBody} placeholder={`发到 ${session.joined.host}:${session.joined.port}…`} onChange={(event) => setRemoteBody(event.target.value)} />
                <Button size="sm" onClick={() => void sendRemote()} loading={busy === 'send-remote'} disabled={!remoteBody.trim()}>发送</Button>
              </div>
            </section>
          ) : null}
        </div>
      ) : null}

      {tab === 'devices' ? (
        <div className="lan-grid">
          <section className="lan-card">
            <header><div><span className="eyebrow">DEVICES / 已授权设备</span><h2>谁在这张桌上</h2></div></header>
            <div className="lan-device-list">
              {session?.devices?.length ? session.devices.map((device) => (
                <div key={device.id} className="lan-device">
                  <span className={`status-dot ${device.online ? 'status-dot--live' : 'status-dot--warn'}`} />
                  <div className="lan-device__body">
                    <strong>{device.label}</strong>
                    <span>
                      {device.email} · {device.role === 'owner' ? '负责人' : '参与者'} · {device.isHost ? '主持人' : '成员'} ·{' '}
                      <span className="mono">{shortId(device.id)}</span>
                    </span>
                  </div>
                  {device.groupId ? <span className="lan-tag">{groups.find((group) => group.id === device.groupId)?.name ?? '分组'}</span> : null}
                </div>
              )) : <p className="lan-empty">还没有设备。开启协作后，成员用动态密码加入，就会出现在这里。</p>}
            </div>
          </section>
          <section className="lan-card">
            <header><div><span className="eyebrow">GROUPS / 审读分组</span><h2>把成员分到不同任务</h2></div></header>
            <div className="lan-group-create">
              <input value={groupName} placeholder="例如：方法审读 / 图表复核" onChange={(event) => setGroupName(event.target.value)} />
              <Button size="sm" onClick={() => void createGroup()} disabled={!groupName.trim()}>新建分组</Button>
            </div>
            <div className="lan-group-list">
              {groups.length ? groups.map((group) => (
                <div key={group.id} className="lan-group"><CheckCircle size={14} /><span>{group.name}</span><span className="mono">{session?.devices.filter((device) => device.groupId === group.id).length ?? 0} 人</span></div>
              )) : <p className="lan-empty">还没有分组。</p>}
            </div>
          </section>
        </div>
      ) : null}

      {tab === 'discover' ? (
        <div className="lan-grid">
          <section className="lan-card">
            <header><div><span className="eyebrow">JOIN / 加入协作</span><h2>{joinTarget ? `加入 ${joinTarget.name}` : '输入主持人地址'}</h2></div></header>
            <div className="lan-form">
              <label>主持人 IP<input value={host} placeholder="192.168.1.23" onChange={(event) => setHost(event.target.value)} /></label>
              <label>端口<input value={port} placeholder="47800" inputMode="numeric" onChange={(event) => setPort(event.target.value)} /></label>
              <label>你的称呼<input value={label} placeholder="例如：小王的笔记本" onChange={(event) => setLabel(event.target.value)} /></label>
              <label>账号邮箱<input value={email} placeholder="you@lab.edu.cn" inputMode="email" onChange={(event) => setEmail(event.target.value)} /></label>
              <label className="lan-form__password">6 位动态密码<input value={password} placeholder="主持人屏幕上的数字" inputMode="numeric" maxLength={6} onChange={(event) => setPassword(event.target.value.replace(/\D/g, '').slice(0, 6))} /></label>
              <Button variant="primary" icon={<PlugsConnected size={14} />} loading={busy === 'join'} onClick={() => void join(host.trim(), Number(port) || 0, password)} disabled={!host.trim() || !password || !email.trim()}>加入协作</Button>
            </div>
            <p className="lan-hint">动态密码每 30 秒刷新，前后 30 秒内有效。加入后只能访问主持人共享的课题快照与协作消息。</p>
          </section>
          <section className="lan-card">
            <header><div><span className="eyebrow">NEARBY / 自动发现</span><h2>附近主机</h2></div><Button size="sm" variant="ghost" icon={<ArrowsClockwise size={13} />} loading={busy === 'scan'} onClick={() => void scan()}>扫描</Button></header>
            <div className="lan-peer-list">
              {peers.length ? peers.map((peer) => (
                <div key={peer.id} className="lan-peer">
                  <div className="lan-peer__mark"><Desktop size={16} /></div>
                  <div className="lan-peer__body"><strong>{peer.name}</strong><span>{peer.projectTitle || '未命名课题'}</span><span className="mono">{peer.address}:{peer.port}</span></div>
                  <Button size="sm" onClick={() => { setJoinTarget(peer); setHost(peer.address); setPort(String(peer.port)); setPassword('') }}>选择</Button>
                </div>
              )) : <p className="lan-empty">没有发现附近主机。同一局域网内有人开启协作后，会在这里出现。</p>}
            </div>
          </section>
        </div>
      ) : null}
    </div>
  )
}
