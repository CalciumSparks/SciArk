import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { VcsService } from '../src/main/vcs'
import { VCS_STATE_PATH } from '../src/shared/vcs'
import type { VcsHooks } from '../src/shared/vcs'

vi.setConfig({ testTimeout: 20_000 })

const tempDirs: string[] = []

afterEach(() => {
  for (const dir of tempDirs.splice(0)) {
    try {
      rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 50 })
    } catch {
      // Git can briefly hold handles on Windows; temp folders are disposable.
    }
  }
})

interface Harness {
  dir: string
  service: VcsService
  restored: unknown[]
  setState(value: unknown | null): void
  getState(): unknown | null
}

function createHarness(initialState: unknown = { projectId: 'p1', note: '初始状态', count: 1 }): Harness {
  const dir = mkdtempSync(join(tmpdir(), 'sciark-vcs-'))
  tempDirs.push(dir)
  let current: unknown | null = initialState
  const restored: unknown[] = []
  const hooks: VcsHooks = {
    repoRoot: () => dir,
    exportState: async () => current,
    restoreState: async (_projectId, state) => {
      restored.push(state)
      current = state
    }
  }
  return {
    dir,
    service: new VcsService(hooks),
    restored,
    setState: (value) => {
      current = value
    },
    getState: () => current
  }
}

function readStateFile(harness: Harness): unknown {
  return JSON.parse(readFileSync(join(harness.dir, VCS_STATE_PATH), 'utf8')) as unknown
}

describe('VcsService', () => {
  it('does not initialize on status and reports an empty state', async () => {
    const harness = createHarness()
    await expect(harness.service.status('project-1')).resolves.toEqual({
      initialized: false,
      branch: null,
      lastCommitAt: null,
      clean: true,
      staged: [],
      modified: [],
      untracked: []
    })
    await expect(harness.service.log('project-1')).resolves.toEqual([])
    expect(existsSync(join(harness.dir, '.git'))).toBe(false)
    await expect(harness.service.commit('project-1', { message: 'x' })).rejects.toMatchObject({
      code: 'not_initialized'
    })
  })

  it('initializes the repo with a tracked state file and default ignore rules', async () => {
    const harness = createHarness()
    const { status, commit } = await harness.service.init('project-1')
    expect(status.initialized).toBe(true)
    expect(status.branch).toBe('main')
    expect(status.clean).toBe(true)
    expect(status.lastCommitAt).toBe(commit.at)
    expect(commit.subject).toBe('初始化版本库')
    expect(commit.author).toBe('研究者')
    const ignore = readFileSync(join(harness.dir, '.gitignore'), 'utf8')
    for (const entry of ['sciark.db', 'sciark.db-*', 'attachments/', 'snapshots/', '*.log', '.sciark/tmp/', '.DS_Store', 'keys/']) {
      expect(ignore).toContain(entry)
    }
    const raw = readFileSync(join(harness.dir, VCS_STATE_PATH), 'utf8')
    expect(raw).toContain('\n  "projectId": "p1"')
    expect(raw.endsWith('\n')).toBe(true)
    expect(readStateFile(harness)).toEqual(harness.getState())
  })

  it('keeps media attachments out of git status', async () => {
    const harness = createHarness()
    await harness.service.init('project-1')
    mkdirSync(join(harness.dir, 'attachments'), { recursive: true })
    writeFileSync(join(harness.dir, 'attachments', 'paper.pdf'), '%PDF-1.7', 'utf8')
    const status = await harness.service.status('project-1')
    expect(status.clean).toBe(true)
    expect(status.untracked).toEqual([])
  })

  it('commits a state snapshot and returns it first in the log', async () => {
    const harness = createHarness()
    const initial = (await harness.service.init('project-1')).commit
    harness.setState({ projectId: 'p1', note: '第二版', count: 2 })
    const result = await harness.service.commit('project-1', { message: '第二版快照', author: '张三' })
    expect(result.created).toBe(true)
    expect(result.reason).toBeUndefined()
    expect(result.commit?.subject).toBe('第二版快照')
    expect(result.commit?.author).toBe('张三')
    expect(result.status.clean).toBe(true)
    const entries = await harness.service.log('project-1')
    expect(entries[0]).toMatchObject({ subject: '第二版快照', author: '张三' })
    expect(entries[1]?.hash).toBe(initial.hash)
    expect(await harness.service.log('project-1', 1)).toHaveLength(1)
  })

  it('returns created false instead of making an empty commit', async () => {
    const harness = createHarness()
    await harness.service.init('project-1')
    const before = await harness.service.log('project-1')
    const result = await harness.service.commit('project-1', { message: '没有改动' })
    expect(result).toMatchObject({ created: false, commit: null, reason: '没有需要提交的改动' })
    expect(result.status.clean).toBe(true)
    expect(await harness.service.log('project-1')).toHaveLength(before.length)
  })

  it('defaults blank messages and truncates at 300 characters', async () => {
    const harness = createHarness()
    await harness.service.init('project-1')
    harness.setState({ count: 2 })
    const blank = await harness.service.commit('project-1', { message: '   ' })
    expect(blank.commit?.subject).toBe('版本快照')
    harness.setState({ count: 3 })
    const long = await harness.service.commit('project-1', { message: '长'.repeat(350) })
    expect(long.commit?.subject).toBe('长'.repeat(300))
  })

  it('shows state changes in commit and working-tree diffs', async () => {
    const harness = createHarness()
    await harness.service.init('project-1')
    harness.setState({ projectId: 'p1', note: '第二版', count: 2 })
    const second = (await harness.service.commit('project-1', { message: '第二版' })).commit!
    const committed = await harness.service.diff('project-1', second.hash)
    expect(committed.hash).toBe(second.hash)
    expect(committed.truncated).toBe(false)
    expect(committed.patch).toContain('第二版')
    expect(committed.stat).toContain('state.json')
    writeFileSync(
      join(harness.dir, VCS_STATE_PATH),
      `${JSON.stringify({ projectId: 'p1', note: '未提交', count: 3 }, null, 2)}\n`,
      'utf8'
    )
    const working = await harness.service.diff('project-1')
    expect(working.hash).toBeNull()
    expect(working.patch).toContain('未提交')
  })

  it('truncates diffs longer than 20,000 characters', async () => {
    const harness = createHarness()
    await harness.service.init('project-1')
    writeFileSync(join(harness.dir, VCS_STATE_PATH), `${JSON.stringify({ blob: 'x'.repeat(25_000) }, null, 2)}\n`, 'utf8')
    const result = await harness.service.diff('project-1')
    expect(result.truncated).toBe(true)
    expect(result.patch).toHaveLength(20_000)
  })

  it('refuses to restore without explicit confirmation', async () => {
    const harness = createHarness()
    const initial = await harness.service.init('project-1')
    await expect(
      harness.service.restore('project-1', initial.commit.hash, { confirm: false })
    ).rejects.toMatchObject({ code: 'conflict' })
    expect(harness.restored).toHaveLength(0)
    expect((await harness.service.log('project-1'))[0]?.hash).toBe(initial.commit.hash)
  })

  it('restores the snapshot through hooks and keeps a safety commit', async () => {
    const harness = createHarness()
    const initial = await harness.service.init('project-1')
    const initialState = harness.getState()
    harness.setState({ projectId: 'p1', note: '第二版', count: 2 })
    await harness.service.commit('project-1', { message: '第二版' })
    harness.setState({ projectId: 'p1', note: '未提交的第三版', count: 3 })
    const result = await harness.service.restore('project-1', initial.commit.hash, { confirm: true })
    expect(result.restoredFrom.hash).toBe(initial.commit.hash)
    expect(result.safetyCommit?.subject).toBe('恢复前自动提交')
    expect(harness.restored).toEqual([initialState])
    expect(harness.getState()).toEqual(initialState)
    expect(result.status.clean).toBe(true)
    expect(readStateFile(harness)).toEqual(initialState)
    const entries = await harness.service.log('project-1')
    expect(entries[0]?.subject).toBe(`恢复到 ${initial.commit.shortHash}`)
    expect(entries[1]?.subject).toBe('恢复前自动提交')
    expect(entries[2]?.subject).toBe('第二版')
  })

  it('rejects unknown hashes for diff and restore', async () => {
    const harness = createHarness()
    await harness.service.init('project-1')
    await expect(harness.service.diff('project-1', 'deadbeef')).rejects.toMatchObject({ code: 'not_found' })
    await expect(
      harness.service.restore('project-1', 'deadbeef', { confirm: true })
    ).rejects.toMatchObject({ code: 'not_found' })
    expect(harness.restored).toHaveLength(0)
  })

  it('does not commit unrelated working tree files in an existing repository', async () => {
    const harness = createHarness()
    const dir = harness.dir
    const git = (...args: string[]): string =>
      execFileSync('git', args, { cwd: dir, encoding: 'utf8', windowsHide: true })
    writeFileSync(join(dir, 'notes.txt'), 'user notes\n', 'utf8')
    writeFileSync(join(dir, 'other.txt'), 'untracked\n', 'utf8')
    git('init')
    git('add', '--', 'notes.txt')
    git('-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.com', 'commit', '-m', 'baseline')

    const result = await harness.service.commit('project-1', { message: '状态提交' })
    expect(result.created).toBe(true)

    const changed = git('show', '--name-only', '--pretty=format:', 'HEAD')
      .split(/\r?\n/)
      .filter(Boolean)
    expect(changed).toEqual([VCS_STATE_PATH])
    expect(git('ls-tree', '--name-only', 'HEAD')).not.toContain('other.txt')
    expect(git('status', '--porcelain=v1')).toContain('?? other.txt')
  })

  it('reports git_missing when the git executable is unavailable', async () => {
    const harness = createHarness()
    const previousPath = process.env.PATH
    const emptyPath = join(harness.dir, 'empty-path')
    mkdirSync(emptyPath)
    process.env.PATH = emptyPath
    try {
      await expect(harness.service.init('project-1')).rejects.toMatchObject({ code: 'git_missing' })
    } finally {
      if (previousPath === undefined) delete process.env.PATH
      else process.env.PATH = previousPath
    }
  })
})
