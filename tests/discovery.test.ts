import { describe, expect, it, vi } from 'vitest'
import {
  ANNOUNCE_INTERVAL_MS,
  DEFAULT_TTL_MS,
  DISCOVERY_PORT,
  LanDiscovery,
  MAGIC,
  decodeAnnouncement,
  encodeAnnouncement,
  type Announcement,
  type DiscoveredPeer
} from '../src/main/discovery'

function announcement(overrides: Partial<Announcement> = {}): Announcement {
  return {
    magic: MAGIC,
    id: 'peer-1',
    name: 'Peer One',
    port: 51234,
    projectTitle: '示例项目',
    ...overrides
  }
}

describe('协议常量', () => {
  it('暴露约定的魔数、端口与默认时延', () => {
    expect(MAGIC).toBe('sciark-lan-v1')
    expect(DISCOVERY_PORT).toBe(47899)
    expect(DEFAULT_TTL_MS).toBe(6500)
    expect(ANNOUNCE_INTERVAL_MS).toBe(2000)
  })
})

describe('encodeAnnouncement / decodeAnnouncement', () => {
  it('编码后解码可往返，可选 address 也原样保留', () => {
    const withAddress = announcement({ address: '192.168.1.23:51234' })
    const payload = encodeAnnouncement(withAddress)
    expect(Buffer.isBuffer(payload)).toBe(true)
    expect(decodeAnnouncement(payload)).toEqual(withAddress)

    const minimal: Announcement = {
      magic: MAGIC,
      id: 'peer-2',
      name: '节点二',
      port: 47800,
      projectTitle: ''
    }
    expect(decodeAnnouncement(encodeAnnouncement(minimal))).toEqual(minimal)
  })

  it('解码时忽略未知字段，保持向前兼容', () => {
    const raw = Buffer.from(
      JSON.stringify({ ...announcement(), extra: { future: true } }),
      'utf8'
    )
    expect(decodeAnnouncement(raw)).toEqual(announcement())
  })

  it('magic 错误时编码抛错、解码返回 null', () => {
    expect(() => encodeAnnouncement(announcement({ magic: 'other-protocol' }))).toThrow(/magic/)
    const raw = Buffer.from(JSON.stringify({ ...announcement(), magic: 'other-protocol' }), 'utf8')
    expect(decodeAnnouncement(raw)).toBeNull()
  })

  it('字符串字段超长或含控制字符时严格拒绝', () => {
    expect(() => encodeAnnouncement(announcement({ id: 'x'.repeat(500) }))).toThrow(/id/)
    expect(() => encodeAnnouncement(announcement({ name: 'x'.repeat(500) }))).toThrow(/name/)
    expect(() => encodeAnnouncement(announcement({ projectTitle: 'x'.repeat(500) }))).toThrow(
      /projectTitle/
    )
    expect(() => encodeAnnouncement(announcement({ address: 'x'.repeat(500) }))).toThrow(/address/)
    expect(() => encodeAnnouncement(announcement({ name: 'bad\u0000name' }))).toThrow(/控制字符/)

    const overlongName = Buffer.from(
      JSON.stringify({ ...announcement(), name: 'x'.repeat(500) }),
      'utf8'
    )
    expect(decodeAnnouncement(overlongName)).toBeNull()
  })

  it('端口非法时编码抛错、解码返回 null', () => {
    for (const port of [0, 65536, 1.5, Number.NaN]) {
      expect(() => encodeAnnouncement(announcement({ port }))).toThrow()
    }
    for (const port of [0, 65536, 1.5, '51234', null]) {
      const raw = Buffer.from(JSON.stringify({ ...announcement(), port }), 'utf8')
      expect(decodeAnnouncement(raw)).toBeNull()
    }
  })

  it('空报文、非 JSON、错误结构与超大负载都返回 null', () => {
    expect(decodeAnnouncement(Buffer.alloc(0))).toBeNull()
    expect(decodeAnnouncement(Buffer.from('not json'))).toBeNull()
    expect(decodeAnnouncement(Buffer.from('[]'))).toBeNull()
    expect(decodeAnnouncement(Buffer.from(JSON.stringify({ magic: MAGIC })))).toBeNull()
    expect(decodeAnnouncement(Buffer.alloc(8000))).toBeNull()
    expect(
      decodeAnnouncement(Buffer.from(JSON.stringify({ ...announcement(), id: 42 }), 'utf8'))
    ).toBeNull()
  })
})

describe('LanDiscovery peer 表', () => {
  it('过滤自身公告，非自身公告进入 peers 并回退展示地址', () => {
    const onPeer = vi.fn()
    const discovery = new LanDiscovery({ selfId: 'self-1', now: () => 1_000, onPeer })

    discovery.ingest(encodeAnnouncement(announcement({ id: 'self-1' })), '10.0.0.1')
    expect(discovery.peers()).toEqual([])
    expect(onPeer).not.toHaveBeenCalled()

    discovery.ingest(
      encodeAnnouncement(announcement({ id: 'peer-2', address: '10.0.0.5:8080' })),
      '10.0.0.5'
    )
    expect(discovery.peers()).toHaveLength(1)
    expect(discovery.peers()[0]).toMatchObject({
      id: 'peer-2',
      host: '10.0.0.5',
      address: '10.0.0.5:8080',
      lastSeen: 1_000
    })

    discovery.ingest(encodeAnnouncement(announcement({ id: 'peer-3' })), ' 10.0.0.6 ')
    expect(discovery.peers().find((peer) => peer.id === 'peer-3')).toMatchObject({
      host: '10.0.0.6',
      address: '10.0.0.6'
    })
  })

  it('重复公告只保留一个 peer，并刷新 lastSeen 与元数据', () => {
    let clock = 1_000
    const seen: DiscoveredPeer[] = []
    const discovery = new LanDiscovery({ now: () => clock, onPeer: (peer) => seen.push(peer) })

    discovery.ingest(
      encodeAnnouncement(
        announcement({ id: 'peer-1', name: '旧名字', projectTitle: '旧项目', address: '10.0.0.1:5000' })
      ),
      '10.0.0.1'
    )
    expect(seen).toHaveLength(1)

    clock = 4_000
    discovery.ingest(
      encodeAnnouncement(announcement({ id: 'peer-1', name: '新名字', projectTitle: '新项目' })),
      '10.0.0.2'
    )

    expect(discovery.peers()).toHaveLength(1)
    expect(discovery.peers()[0]).toMatchObject({
      id: 'peer-1',
      name: '新名字',
      projectTitle: '新项目',
      host: '10.0.0.2',
      address: '10.0.0.2',
      lastSeen: 4_000
    })
    expect(seen).toHaveLength(2)
    expect(seen[1].lastSeen).toBe(4_000)
  })

  it('超过 ttlMs 才清理 peer，并在清理时触发 onExpire', () => {
    let clock = 1_000
    const expired: string[] = []
    const discovery = new LanDiscovery({
      ttlMs: 6_500,
      now: () => clock,
      onExpire: (id) => expired.push(id)
    })

    discovery.ingest(encodeAnnouncement(announcement({ id: 'p1' })), '10.0.0.1')
    clock = 5_000
    discovery.ingest(encodeAnnouncement(announcement({ id: 'p2' })), '10.0.0.2')

    clock = 7_500
    discovery.prune()
    expect(discovery.peers().map((peer) => peer.id).sort()).toEqual(['p1', 'p2'])

    clock = 7_501
    discovery.prune()
    expect(expired).toEqual(['p1'])
    expect(discovery.peers().map((peer) => peer.id)).toEqual(['p2'])

    clock = 11_501
    discovery.prune()
    expect(expired).toEqual(['p1', 'p2'])
    expect(discovery.peers()).toEqual([])
    // 再清理一次不会重复触发 onExpire。
    discovery.prune()
    expect(expired).toEqual(['p1', 'p2'])
  })

  it('peers() / scan() 返回按 lastSeen 排序的独立快照', () => {
    let clock = 1_000
    const discovery = new LanDiscovery({ now: () => clock })
    discovery.ingest(encodeAnnouncement(announcement({ id: 'p1', name: 'One' })), '10.0.0.1')
    clock = 2_000
    discovery.ingest(encodeAnnouncement(announcement({ id: 'p2', name: 'Two' })), '10.0.0.2')

    const peers = discovery.peers()
    expect(peers.map((peer) => peer.id)).toEqual(['p2', 'p1'])
    expect(discovery.scan()).toEqual(peers)

    peers[0].name = '被外部修改'
    expect(discovery.peers()[0].name).toBe('Two')
  })

  it('回调抛错时通过 onError 上报，不向调用方抛异常', () => {
    const errors: Error[] = []
    const discovery = new LanDiscovery({
      now: () => 1_000,
      onPeer: () => {
        throw new Error('onPeer 失败')
      },
      onError: (error) => errors.push(error)
    })
    expect(() =>
      discovery.ingest(encodeAnnouncement(announcement()), '10.0.0.1')
    ).not.toThrow()
    expect(errors.map((error) => error.message)).toEqual(['onPeer 失败'])

    const stubborn = new LanDiscovery({
      now: () => 1_000,
      onPeer: () => {
        throw new Error('peer')
      },
      onError: () => {
        throw new Error('error handler')
      }
    })
    expect(() => stubborn.ingest(encodeAnnouncement(announcement()), '10.0.0.1')).not.toThrow()
  })
})

describe('LanDiscovery 生命周期', () => {
  it('stop 可重复调用，未启动时也安全', () => {
    const discovery = new LanDiscovery({ now: () => 1_000 })
    expect(() => {
      discovery.stop()
      discovery.stop()
    }).not.toThrow()
    expect(discovery.peers()).toEqual([])
    expect(discovery.scan()).toEqual([])
  })

  it('start 在创建 socket 前拒绝非法公告参数', async () => {
    const discovery = new LanDiscovery()
    await expect(
      discovery.start({ id: '', name: 'A', port: 51234, projectTitle: '' })
    ).rejects.toThrow(/id/)
    await expect(
      discovery.start({ id: 'peer-1', name: 'A', port: 0, projectTitle: '' })
    ).rejects.toThrow(/port/)
    expect(() => discovery.stop()).not.toThrow()
  })

  it('构造参数非法时抛错', () => {
    expect(() => new LanDiscovery({ port: 0 })).toThrow(RangeError)
    expect(() => new LanDiscovery({ port: 70000 })).toThrow(RangeError)
    expect(() => new LanDiscovery({ ttlMs: 0 })).toThrow(RangeError)
    expect(() => new LanDiscovery({ ttlMs: Number.NaN })).toThrow(RangeError)
    expect(() => new LanDiscovery({ now: 'bad' as unknown as () => number })).toThrow(TypeError)
  })
})
