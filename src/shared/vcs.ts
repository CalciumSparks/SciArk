/** Shared contract and defaults for the per-project Git baseline. */

export interface VcsRepoInfo {
  initialized: boolean
  branch: string | null
  lastCommitAt: string | null
}

export interface VcsChange {
  /** Two-character `git status --porcelain=v1` code, for example " M" or "??". */
  status: string
  path: string
}

export interface VcsStatus extends VcsRepoInfo {
  clean: boolean
  staged: VcsChange[]
  modified: VcsChange[]
  untracked: VcsChange[]
}

export interface VcsCommitSummary {
  hash: string
  shortHash: string
  author: string
  at: string
  subject: string
}

export interface VcsCommitResult {
  created: boolean
  commit: VcsCommitSummary | null
  status: VcsStatus
  reason?: string
}

export interface VcsDiff {
  hash: string | null
  stat: string
  patch: string
  truncated: boolean
}

export interface VcsRestoreResult {
  restoredFrom: VcsCommitSummary
  safetyCommit: VcsCommitSummary | null
  status: VcsStatus
}

export interface VcsHooks {
  repoRoot(projectId: string): string
  exportState(projectId: string): Promise<unknown | null>
  restoreState(projectId: string, state: unknown): Promise<void>
}

export type VcsErrorCode = 'not_initialized' | 'git_missing' | 'not_found' | 'conflict' | 'restore_failed'

export const VCS_DEFAULT_BRANCH = 'main'
export const VCS_STATE_DIR = '.sciark'
export const VCS_STATE_FILE = 'state.json'
export const VCS_STATE_PATH = `${VCS_STATE_DIR}/${VCS_STATE_FILE}`
export const VCS_INIT_COMMIT_MESSAGE = '初始化版本库'
export const VCS_SAFETY_COMMIT_MESSAGE = '恢复前自动提交'
export const VCS_DEFAULT_COMMIT_MESSAGE = '版本快照'
export const VCS_DEFAULT_AUTHOR = '研究者'
export const VCS_MESSAGE_MAX_LENGTH = 300
export const VCS_DIFF_MAX_CHARS = 20_000
export const VCS_LOG_DEFAULT_LIMIT = 30
export const VCS_LOG_MAX_LIMIT = 200
export const VCS_COMMITTER_NAME = 'SciArk'
export const VCS_COMMITTER_EMAIL = 'sciark@local'

export const VCS_DEFAULT_GITIGNORE = [
  'sciark.db',
  'sciark.db-*',
  'attachments/',
  'snapshots/',
  '*.log',
  '.sciark/tmp/',
  '.DS_Store',
  'keys/'
].join('\n') + '\n'

/** One audited version action, mirrored from the local database. */
export interface VcsEventSummary {
  id: string
  kind: string
  hash: string | null
  message: string
  createdAt: string
}
