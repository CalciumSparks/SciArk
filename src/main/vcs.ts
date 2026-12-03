import { execFile } from 'node:child_process'
import { existsSync } from 'node:fs'
import { mkdir, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { promisify } from 'node:util'
import {
  VCS_COMMITTER_EMAIL,
  VCS_COMMITTER_NAME,
  VCS_DEFAULT_AUTHOR,
  VCS_DEFAULT_BRANCH,
  VCS_DEFAULT_COMMIT_MESSAGE,
  VCS_DEFAULT_GITIGNORE,
  VCS_DIFF_MAX_CHARS,
  VCS_INIT_COMMIT_MESSAGE,
  VCS_LOG_DEFAULT_LIMIT,
  VCS_LOG_MAX_LIMIT,
  VCS_MESSAGE_MAX_LENGTH,
  VCS_SAFETY_COMMIT_MESSAGE,
  VCS_STATE_DIR,
  VCS_STATE_PATH,
  type VcsChange,
  type VcsCommitResult,
  type VcsCommitSummary,
  type VcsDiff,
  type VcsErrorCode,
  type VcsHooks,
  type VcsRestoreResult,
  type VcsStatus
} from '../shared/vcs'

const execFileAsync = promisify(execFile)
const GIT_TIMEOUT_MS = 15_000
const GIT_MAX_BUFFER = 20 * 1024 * 1024
const LOG_FORMAT = '%H%x1f%h%x1f%an%x1f%aI%x1f%s'
const GIT_IDENTITY = ['-c', `user.name=${VCS_COMMITTER_NAME}`, '-c', `user.email=${VCS_COMMITTER_EMAIL}`]

export class VcsError extends Error {
  readonly code: VcsErrorCode

  constructor(code: VcsErrorCode, message: string) {
    super(message)
    this.name = 'VcsError'
    this.code = code
  }
}

class GitFailure extends Error {
  constructor(message: string) {
    super(message)
    this.name = 'GitFailure'
  }
}

function oneLine(value: string): string {
  return value.replace(/\s+/g, ' ').trim().slice(0, 300)
}

async function runGit(root: string, args: string[]): Promise<{ stdout: string; stderr: string }> {
  try {
    const { stdout, stderr } = await execFileAsync('git', args, {
      cwd: root,
      timeout: GIT_TIMEOUT_MS,
      windowsHide: true,
      encoding: 'utf8',
      maxBuffer: GIT_MAX_BUFFER
    })
    return { stdout, stderr }
  } catch (error) {
    const err = error as NodeJS.ErrnoException & { stdout?: string | Buffer; stderr?: string | Buffer }
    if (err.code === 'ENOENT') {
      if (!existsSync(root)) throw new GitFailure(`工作目录不存在：${root}`)
      throw new VcsError('git_missing', '未找到 Git 可执行文件，请先安装 Git 并确保它在 PATH 中。')
    }
    const stderr = String(err.stderr ?? '').trim()
    const message = stderr || String(err.message ?? '').trim() || 'Git 命令执行失败'
    throw new GitFailure(oneLine(message))
  }
}

function parseCommitLine(line: string): VcsCommitSummary | null {
  if (!line) return null
  const [hash, shortHash, author, at, subject] = line.split('\x1f')
  if (!hash || !shortHash || !author || !at) return null
  return { hash, shortHash, author, at, subject: subject ?? '' }
}

function parsePorcelain(output: string): Pick<VcsStatus, 'staged' | 'modified' | 'untracked'> {
  const staged: VcsChange[] = []
  const modified: VcsChange[] = []
  const untracked: VcsChange[] = []
  for (const line of output.split(/\r?\n/)) {
    if (line.length < 4) continue
    const status = line.slice(0, 2)
    let path = line.slice(3)
    if (status.includes('R')) {
      const arrow = path.lastIndexOf(' -> ')
      if (arrow >= 0) path = path.slice(arrow + 4)
    }
    const change: VcsChange = { status, path }
    if (status === '??') {
      untracked.push(change)
      continue
    }
    if (status[0] !== ' ') staged.push(change)
    if (status[1] !== ' ') modified.push(change)
  }
  return { staged, modified, untracked }
}

function normalizeMessage(message: string): string {
  return (message ?? '').trim().slice(0, VCS_MESSAGE_MAX_LENGTH) || VCS_DEFAULT_COMMIT_MESSAGE
}

function normalizeAuthor(author?: string): string {
  return (author ?? '').replace(/[<>\r\n]/g, '').trim() || VCS_DEFAULT_AUTHOR
}

function normalizeLimit(limit?: number): number {
  if (limit === undefined || !Number.isFinite(limit)) return VCS_LOG_DEFAULT_LIMIT
  return Math.min(Math.max(Math.trunc(limit), 1), VCS_LOG_MAX_LIMIT)
}

function toVcsError(error: unknown, code: VcsErrorCode, prefix: string): VcsError {
  if (error instanceof VcsError) return error
  const detail = error instanceof Error ? error.message : String(error)
  return new VcsError(code, `${prefix}：${oneLine(detail)}`)
}

export class VcsService {
  private readonly hooks: VcsHooks

  constructor(hooks: VcsHooks) {
    this.hooks = hooks
  }

  async status(projectId: string): Promise<VcsStatus> {
    const root = this.hooks.repoRoot(projectId)
    if (!existsSync(join(root, '.git'))) {
      return {
        initialized: false,
        branch: null,
        lastCommitAt: null,
        clean: true,
        staged: [],
        modified: [],
        untracked: []
      }
    }
    try {
      const branch = await this.branchName(root)
      const lastCommitAt = await this.lastCommitAt(root)
      const { stdout } = await runGit(root, ['-c', 'core.quotePath=false', 'status', '--porcelain=v1'])
      const changes = parsePorcelain(stdout)
      return {
        initialized: true,
        branch,
        lastCommitAt,
        ...changes,
        clean: changes.staged.length === 0 && changes.modified.length === 0 && changes.untracked.length === 0
      }
    } catch (error) {
      throw toVcsError(error, 'not_found', '读取版本库状态失败')
    }
  }

  async init(projectId: string): Promise<{ status: VcsStatus; commit: VcsCommitSummary }> {
    const root = this.hooks.repoRoot(projectId)
    if (existsSync(join(root, '.git'))) throw new VcsError('conflict', '该课题已经初始化过版本库。')
    const state = await this.hooks.exportState(projectId)
    if (state === null || state === undefined) throw new VcsError('not_found', '课题不存在，无法初始化版本库。')
    try {
      await runGit(root, ['init', '-b', VCS_DEFAULT_BRANCH])
      await writeFile(join(root, '.gitignore'), VCS_DEFAULT_GITIGNORE, 'utf8')
      await this.writeState(root, state)
      const commit = await this.stageAndCommit(root, VCS_INIT_COMMIT_MESSAGE, VCS_DEFAULT_AUTHOR)
      if (!commit) throw new VcsError('conflict', '版本库初始化后没有生成首次提交。')
      return { status: await this.status(projectId), commit }
    } catch (error) {
      throw toVcsError(error, 'conflict', '初始化版本库失败')
    }
  }

  async commit(projectId: string, input: { message: string; author?: string }): Promise<VcsCommitResult> {
    const result = await this.createCommit(projectId, input)
    return { ...result, status: await this.status(projectId) }
  }

  async log(projectId: string, limit?: number): Promise<VcsCommitSummary[]> {
    const root = this.hooks.repoRoot(projectId)
    if (!existsSync(join(root, '.git'))) return []
    try {
      const { stdout } = await runGit(root, ['log', `--pretty=format:${LOG_FORMAT}`, '-n', String(normalizeLimit(limit))])
      return stdout
        .split(/\r?\n/)
        .map(parseCommitLine)
        .filter((commit): commit is VcsCommitSummary => commit !== null)
    } catch (error) {
      if (error instanceof VcsError) throw error
      if (await this.hasHead(root)) throw toVcsError(error, 'not_found', '读取提交历史失败')
      return []
    }
  }

  async diff(projectId: string, hash?: string | null): Promise<VcsDiff> {
    const root = this.repo(projectId)
    const target = hash?.trim() ? hash.trim() : null
    try {
      if (!target) {
        const stat = await runGit(root, ['-c', 'core.quotePath=false', 'diff', '--stat'])
        const patch = await runGit(root, ['-c', 'core.quotePath=false', 'diff', '--', VCS_STATE_PATH])
        return this.diffResult(null, stat.stdout, patch.stdout)
      }
      const resolved = await this.resolveCommit(root, target)
      const stat = await runGit(root, ['-c', 'core.quotePath=false', 'show', '--stat', '--oneline', resolved])
      const patch = await runGit(root, ['-c', 'core.quotePath=false', 'show', resolved, '--', VCS_STATE_PATH])
      return this.diffResult(target, stat.stdout, patch.stdout)
    } catch (error) {
      throw toVcsError(error, 'not_found', '读取版本差异失败')
    }
  }

  async restore(
    projectId: string,
    hash: string,
    options: { confirm: boolean }
  ): Promise<VcsRestoreResult> {
    if (!options || options.confirm !== true) throw new VcsError('conflict', '恢复历史版本需要确认后才能继续。')
    const root = this.repo(projectId)
    const resolved = await this.resolveCommit(root, hash)
    const restoredFrom = await this.commitSummary(root, resolved)
    if (!restoredFrom) throw new VcsError('not_found', `未找到提交 ${hash}。`)
    const safety = await this.createCommit(projectId, { message: VCS_SAFETY_COMMIT_MESSAGE })
    try {
      const { stdout } = await runGit(root, ['show', `${resolved}:${VCS_STATE_PATH}`])
      const state = JSON.parse(stdout) as unknown
      await this.hooks.restoreState(projectId, state)
      await this.writeState(root, state)
      await this.stageAndCommit(root, `恢复到 ${restoredFrom.shortHash}`, VCS_DEFAULT_AUTHOR)
      return {
        restoredFrom,
        safetyCommit: safety.commit,
        status: await this.status(projectId)
      }
    } catch (error) {
      if (error instanceof VcsError && error.code === 'git_missing') throw error
      const detail = error instanceof Error ? error.message : String(error)
      const kept = safety.commit ? '（恢复前自动提交已保留）' : ''
      throw new VcsError('restore_failed', `恢复失败：${oneLine(detail)}${kept}`)
    }
  }

  private repo(projectId: string): string {
    const root = this.hooks.repoRoot(projectId)
    if (!existsSync(join(root, '.git'))) throw new VcsError('not_initialized', '该课题尚未初始化本地版本库。')
    return root
  }

  private async branchName(root: string): Promise<string | null> {
    try {
      const { stdout } = await runGit(root, ['symbolic-ref', '--short', 'HEAD'])
      return stdout.trim() || null
    } catch (error) {
      if (error instanceof GitFailure) return null
      throw error
    }
  }

  private async lastCommitAt(root: string): Promise<string | null> {
    try {
      const { stdout } = await runGit(root, ['log', '-1', '--pretty=format:%aI'])
      return stdout.trim() || null
    } catch (error) {
      if (error instanceof GitFailure) return null
      throw error
    }
  }

  private async hasHead(root: string): Promise<boolean> {
    try {
      await runGit(root, ['rev-parse', '--verify', '--quiet', 'HEAD'])
      return true
    } catch {
      return false
    }
  }

  private async resolveCommit(root: string, hash: string): Promise<string> {
    const target = hash.trim().toLowerCase()
    if (!/^[0-9a-f]{4,64}$/.test(target)) throw new VcsError('not_found', `未找到提交 ${hash}。`)
    try {
      const { stdout } = await runGit(root, ['rev-parse', '--verify', '--quiet', `${target}^{commit}`])
      const resolved = stdout.trim()
      if (!resolved) throw new VcsError('not_found', `未找到提交 ${hash}。`)
      return resolved
    } catch (error) {
      if (error instanceof VcsError) throw error
      throw new VcsError('not_found', `未找到提交 ${hash}。`)
    }
  }

  private async createCommit(
    projectId: string,
    input: { message: string; author?: string }
  ): Promise<Omit<VcsCommitResult, 'status'>> {
    const root = this.repo(projectId)
    const state = await this.hooks.exportState(projectId)
    if (state === null || state === undefined) throw new VcsError('not_found', '课题不存在，无法提交。')
    try {
      await this.writeState(root, state)
      const commit = await this.stageAndCommit(root, normalizeMessage(input.message), normalizeAuthor(input.author))
      if (!commit) return { created: false, commit: null, reason: '没有需要提交的改动' }
      return { created: true, commit }
    } catch (error) {
      throw toVcsError(error, 'conflict', '提交失败')
    }
  }

  private async writeState(root: string, state: unknown): Promise<void> {
    await mkdir(join(root, VCS_STATE_DIR), { recursive: true })
    await writeFile(join(root, VCS_STATE_PATH), `${JSON.stringify(state, null, 2)}\n`, 'utf8')
  }

  private async stageAndCommit(
    root: string,
    message: string,
    author: string
  ): Promise<VcsCommitSummary | null> {
    await runGit(root, ['add', '--', VCS_STATE_PATH])
    if (existsSync(join(root, '.gitignore'))) {
      const ignore = await runGit(root, ['status', '--porcelain=v1', '--', '.gitignore'])
      if (ignore.stdout.startsWith('??')) await runGit(root, ['add', '--', '.gitignore'])
    }
    const { stdout } = await runGit(root, ['-c', 'core.quotePath=false', 'diff', '--cached', '--name-only', '--', VCS_STATE_PATH])
    if (!stdout.trim()) return null
    await runGit(root, [...GIT_IDENTITY, 'commit', '-m', message, '--author', `${author} <${VCS_COMMITTER_EMAIL}>`])
    const head = await this.headSummary(root)
    if (!head) throw new VcsError('not_found', '提交后无法读取最新版本记录。')
    return head
  }

  private async headSummary(root: string): Promise<VcsCommitSummary | null> {
    return this.commitSummary(root, 'HEAD')
  }

  private async commitSummary(root: string, rev: string): Promise<VcsCommitSummary | null> {
    try {
      const { stdout } = await runGit(root, ['log', '-1', `--pretty=format:${LOG_FORMAT}`, rev])
      return parseCommitLine(stdout.trim())
    } catch (error) {
      if (error instanceof GitFailure) return null
      throw error
    }
  }

  private diffResult(hash: string | null, stat: string, patch: string): VcsDiff {
    const truncated = patch.length > VCS_DIFF_MAX_CHARS
    return {
      hash,
      stat: stat.trim(),
      patch: truncated ? patch.slice(0, VCS_DIFF_MAX_CHARS) : patch,
      truncated
    }
  }
}
