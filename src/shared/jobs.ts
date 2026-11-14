/** Local compute jobs: Python / R scripts queued inside a project. */

export type JobKind = 'python' | 'r'

export type JobStatus = 'queued' | 'running' | 'succeeded' | 'failed' | 'cancelled' | 'interrupted'

export interface ComputeJob {
  id: string
  projectId: string
  kind: JobKind
  title: string
  status: JobStatus
  code: string
  stdout: string
  stderr: string
  exitCode: number | null
  artifacts: string[]
  createdAt: string
  startedAt: string | null
  finishedAt: string | null
}

export interface JobInput {
  kind: JobKind
  title: string
  code: string
}

export interface RuntimeInfo {
  kind: JobKind
  available: boolean
  command: string
  version: string
  hint: string
  /** True when the command comes from the user-configured absolute path. */
  manual?: boolean
}

export interface JobEvent {
  type: 'job' | 'delta' | 'runtimes'
  projectId: string
  job?: ComputeJob
  jobId?: string
  stream?: 'stdout' | 'stderr'
  text?: string
  runtimes?: RuntimeInfo[]
}
