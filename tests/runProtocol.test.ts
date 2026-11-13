import { describe, expect, it } from 'vitest'
import {
  ack,
  applyRunFrame,
  clipPreview,
  createRunState,
  framesAfter,
  isTerminal,
  makeSnapshot,
  reduceFrames,
  snapshotFromFrames,
  MAX_PARTS,
  MAX_PART_CHARS,
  type RunFrame,
  type RunState,
  type RunStatus
} from '../src/shared/runProtocol'

/** 构造测试帧：默认属于 run-1，ts 与 seq 绑定，便于断言 lastEventAt。 */
function frame(seq: number, type: RunFrame['type'], extra: Partial<RunFrame> = {}): RunFrame {
  return { runId: 'run-1', seq, ts: 1000 + seq, type, ...extra }
}

describe('createRunState / isTerminal', () => {
  it('创建空状态：queued、seq 与 ackedSeq 归零、没有 part', () => {
    expect(createRunState('run-1')).toEqual({
      runId: 'run-1',
      status: 'queued',
      seq: 0,
      parts: [],
      lastEventAt: 0,
      ackedSeq: 0
    })
  })

  it('只有 succeeded / failed / cancelled / interrupted 是终态', () => {
    const terminal: RunStatus[] = ['succeeded', 'failed', 'cancelled', 'interrupted']
    const live: RunStatus[] = ['queued', 'running']
    for (const status of terminal) expect(isTerminal(status)).toBe(true)
    for (const status of live) expect(isTerminal(status)).toBe(false)
  })
})

describe('framesAfter / reduceFrames', () => {
  it('按 seq 升序排序、同 seq 去重（保留最后出现的帧）、只取 afterSeq 之后', () => {
    const frames = [
      frame(2, 'delta', { partId: 'p1', delta: 'B' }),
      frame(1, 'delta', { partId: 'p1', delta: 'A' }),
      frame(2, 'delta', { partId: 'p1', delta: 'B2' }),
      frame(3, 'delta', { partId: 'p1', delta: 'C' })
    ]
    const ordered = framesAfter(frames, 0)
    expect(ordered.map((item) => item.seq)).toEqual([1, 2, 3])
    expect(ordered[1].delta).toBe('B2')
    expect(framesAfter(frames, 1).map((item) => item.seq)).toEqual([2, 3])
    expect(framesAfter(frames, 99)).toEqual([])
  })

  it('reduceFrames 乱序重放并去重，不修改入参数组', () => {
    const frames = [
      frame(3, 'delta', { partId: 'p1', delta: 'C' }),
      frame(1, 'delta', { partId: 'p1', delta: 'A' }),
      frame(2, 'delta', { partId: 'p1', delta: 'B' }),
      frame(2, 'delta', { partId: 'p1', delta: 'B2' })
    ]
    const before = frames.map((item) => ({ ...item }))
    const state = reduceFrames('run-1', frames)
    expect(state.seq).toBe(3)
    expect(state.parts[0].text).toBe('AB2C')
    expect(frames).toEqual(before)
  })

  it('丢弃重复与旧帧、跨 run 帧；心跳仍推进 seq 与 lastEventAt', () => {
    const state = reduceFrames('run-1', [
      frame(1, 'status', { status: 'running' }),
      frame(2, 'delta', { partId: 'p1', delta: 'A' }),
      frame(3, 'delta', { partId: 'p1', delta: 'B' })
    ])
    expect(applyRunFrame(state, frame(2, 'delta', { partId: 'p1', delta: 'X' }))).toBe(state)
    expect(applyRunFrame(state, frame(3, 'delta', { partId: 'p1', delta: 'X' }))).toBe(state)
    expect(
      applyRunFrame(state, { ...frame(9, 'delta', { partId: 'p1', delta: 'X' }), runId: 'run-2' })
    ).toBe(state)
    expect(applyRunFrame(state, frame(Number.NaN, 'heartbeat'))).toBe(state)

    const beat = applyRunFrame(state, frame(9, 'heartbeat'))
    expect(beat).not.toBe(state)
    expect(beat.seq).toBe(9)
    expect(beat.lastEventAt).toBe(1009)
    expect(beat.status).toBe('running')
    // 心跳不碰正文，parts 引用保持不变。
    expect(beat.parts).toBe(state.parts)
  })
})

describe('applyRunFrame：part 与 delta', () => {
  it('delta 追加到已有 part，并自动创建未知 part（支持 meta.kind）', () => {
    let state = createRunState('run-1')
    state = applyRunFrame(state, frame(1, 'delta', { partId: 'p1', delta: '第一段' }))
    state = applyRunFrame(state, frame(2, 'delta', { partId: 'p1', delta: '，第二段' }))
    expect(state.parts).toHaveLength(1)
    expect(state.parts[0]).toMatchObject({
      id: 'p1',
      kind: 'text',
      text: '第一段，第二段',
      clipped: false,
      updatedAt: 1002
    })

    state = applyRunFrame(
      state,
      frame(3, 'delta', { partId: 'p2', delta: '工具结果', meta: { kind: 'tool' } })
    )
    expect(state.parts[1]).toMatchObject({ id: 'p2', kind: 'tool', text: '工具结果' })
    expect(state.seq).toBe(3)
  })

  it('part 帧新建或整体覆盖 part，可携带 clipped 与类别', () => {
    let state = createRunState('run-1')
    state = applyRunFrame(
      state,
      frame(1, 'part', { partId: 'r1', text: '思考中…', meta: { kind: 'reasoning' } })
    )
    state = applyRunFrame(
      state,
      frame(2, 'part', { partId: 'r1', text: '思考完成', meta: { kind: 'reasoning' } })
    )
    expect(state.parts).toHaveLength(1)
    expect(state.parts[0]).toMatchObject({
      id: 'r1',
      kind: 'reasoning',
      text: '思考完成',
      clipped: false,
      updatedAt: 1002
    })

    state = applyRunFrame(
      state,
      frame(3, 'part', { partId: 't1', text: '工具输出预览', clipped: true, meta: { kind: 'tool' } })
    )
    expect(state.parts[1]).toMatchObject({ id: 't1', kind: 'tool', clipped: true })
    // 缺少 partId 的 part/delta 帧只推进序号，不制造匿名 part。
    state = applyRunFrame(state, frame(4, 'delta', { delta: '无主增量' }))
    expect(state.parts).toHaveLength(2)
    expect(state.seq).toBe(4)
  })
})

describe('applyRunFrame：状态、用量、错误', () => {
  it('status / usage / error / done 更新状态，usage 增量合并', () => {
    let state = createRunState('run-1')
    state = applyRunFrame(state, frame(1, 'status', { status: 'running' }))
    expect(state).toMatchObject({ status: 'running', seq: 1, lastEventAt: 1001, ackedSeq: 0 })

    state = applyRunFrame(state, frame(2, 'usage', { usage: { inputTokens: 10 } }))
    state = applyRunFrame(state, frame(3, 'usage', { usage: { outputTokens: 20 } }))
    expect(state.usage).toEqual({ inputTokens: 10, outputTokens: 20 })

    state = applyRunFrame(
      state,
      frame(4, 'error', { error: { message: '上游连接中断', code: 'E_UPSTREAM' } })
    )
    expect(state.status).toBe('failed')
    expect(state.error).toBe('上游连接中断')
    expect(isTerminal(state.status)).toBe(true)

    state = applyRunFrame(state, frame(5, 'done', { status: 'succeeded', usage: { totalTokens: 30 } }))
    expect(state.status).toBe('succeeded')
    expect(state.usage).toEqual({ inputTokens: 10, outputTokens: 20, totalTokens: 30 })
  })

  it('done 未带 status 时默认 succeeded，error 未带 status 时默认 failed', () => {
    const done = applyRunFrame(createRunState('run-2'), {
      runId: 'run-2',
      seq: 1,
      ts: 1,
      type: 'done'
    })
    expect(done.status).toBe('succeeded')

    const failed = applyRunFrame(createRunState('run-3'), {
      runId: 'run-3',
      seq: 1,
      ts: 1,
      type: 'error',
      error: '执行失败'
    })
    expect(failed.status).toBe('failed')
    expect(failed.error).toBe('执行失败')
  })

  it('applyRunFrame 不修改入参状态', () => {
    const base = createRunState('run-1')
    const status = applyRunFrame(base, frame(1, 'status', { status: 'running' }))
    expect(base).toEqual(createRunState('run-1'))
    expect(status).not.toBe(base)
    // 与 part 无关的帧复用原 parts 数组，方便 UI 做引用比较。
    expect(status.parts).toBe(base.parts)

    const withDelta = applyRunFrame(status, frame(2, 'delta', { partId: 'p1', delta: 'A' }))
    expect(base.parts).toEqual([])
    expect(withDelta.parts).not.toBe(status.parts)
    expect(withDelta.parts[0].text).toBe('A')
  })
})

describe('snapshot 对账', () => {
  it('snapshotFromFrames 重放，之后只用新帧续算即可追平全量重放', () => {
    const frames = [
      frame(1, 'status', { status: 'running' }),
      frame(2, 'delta', { partId: 'p1', delta: '第一段' }),
      frame(3, 'heartbeat'),
      frame(4, 'delta', { partId: 'p1', delta: '，第二段' }),
      frame(5, 'done', { status: 'succeeded' })
    ]
    const snapshotAt3 = snapshotFromFrames('run-1', frames.slice(0, 3))
    expect(snapshotAt3).toMatchObject({ runId: 'run-1', status: 'running', seq: 3 })
    expect(snapshotAt3.parts).toHaveLength(1)
    expect(snapshotAt3.parts[0].text).toBe('第一段')

    const increment = framesAfter(frames, snapshotAt3.seq)
    expect(increment.map((item) => item.seq)).toEqual([4, 5])

    const resumed = reduceFrames('run-1', [...frames.slice(0, 3), ...increment])
    const full = reduceFrames('run-1', frames)
    expect(resumed).toEqual(full)
    expect(full.status).toBe('succeeded')
    expect(full.parts[0].text).toBe('第一段，第二段')
  })

  it('makeSnapshot 只保留协议字段，并对 parts 做浅拷贝', () => {
    const state = reduceFrames('run-1', [
      frame(1, 'status', { status: 'running' }),
      frame(2, 'delta', { partId: 'p1', delta: '原始正文' })
    ])
    const snapshot = makeSnapshot(state)
    expect(snapshot).not.toHaveProperty('ackedSeq')
    expect(snapshot).not.toHaveProperty('lastEventAt')
    expect(snapshot.parts[0]).not.toBe(state.parts[0])

    snapshot.parts[0].text = '被外部修改'
    expect(state.parts[0].text).toBe('原始正文')
  })

  it('ack 夹在 [0, state.seq] 之间，且不修改原状态', () => {
    const state: RunState = { ...createRunState('run-1'), seq: 10 }
    expect(ack(state, 4).ackedSeq).toBe(4)
    expect(ack(state, 99).ackedSeq).toBe(10)
    expect(ack(state, -3).ackedSeq).toBe(0)
    expect(ack(state, Number.NaN)).toBe(state)
    expect(state.ackedSeq).toBe(0)
  })
})

describe('clipPreview', () => {
  it('未超限时原样返回', () => {
    expect(clipPreview('short text')).toEqual({ text: 'short text', clipped: false })
    expect(clipPreview('', 10)).toEqual({ text: '', clipped: false })
  })

  it('英文在单词边界截断并追加省略号', () => {
    const result = clipPreview('The quick brown fox jumps over the lazy dog', 12)
    expect(result.clipped).toBe(true)
    expect(result.text).toBe('The quick…')
  })

  it('中文按字截断，超限时追加省略号', () => {
    const result = clipPreview('这是一段用于测试截断的中文文本', 6)
    expect(result.clipped).toBe(true)
    expect(result.text).toBe('这是一段用于…')
    expect(result.text.length).toBeLessThanOrEqual(7)
  })

  it('不切断 emoji 代理对；maxChars 为 0 时只返回省略号', () => {
    expect(clipPreview('😀😀😀😀', 5)).toEqual({ text: '😀😀…', clipped: true })
    expect(clipPreview('abc', 0)).toEqual({ text: '…', clipped: true })
  })
})

describe('容量上限', () => {
  it('单 part 最多 200k 字符，保留尾部并标记 clipped', () => {
    let state = createRunState('run-1')
    state = applyRunFrame(
      state,
      frame(1, 'delta', { partId: 'long', delta: 'a'.repeat(MAX_PART_CHARS - 1) })
    )
    state = applyRunFrame(state, frame(2, 'delta', { partId: 'long', delta: '尾部内容' }))
    expect(state.parts[0].text).toHaveLength(MAX_PART_CHARS)
    expect(state.parts[0].text.endsWith('尾部内容')).toBe(true)
    expect(state.parts[0].clipped).toBe(true)
  })

  it('parts 最多 200 个，超出后丢弃最早创建的 part', () => {
    let state = createRunState('run-2')
    for (let index = 1; index <= MAX_PARTS + 3; index += 1) {
      state = applyRunFrame(state, {
        runId: 'run-2',
        seq: index,
        ts: index,
        type: 'part',
        partId: `p${index}`,
        text: `${index}`
      })
    }
    expect(state.parts).toHaveLength(MAX_PARTS)
    expect(state.parts[0].id).toBe('p4')
    expect(state.parts[state.parts.length - 1].id).toBe(`p${MAX_PARTS + 3}`)
  })
})
