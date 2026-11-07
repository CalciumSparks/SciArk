import { createHash, randomUUID } from 'node:crypto'
import { existsSync } from 'node:fs'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import type { ProjectCommit, ProjectSnapshotData, SnapshotImportResult } from '../shared/types'
import type { SciArkDB } from './db'

export interface SnapshotEnvelope {
  format: 'sciark-snapshot'
  schema: 1
  commit: Omit<ProjectCommit, 'snapshotBytes'>
  snapshot: ProjectSnapshotData
}

export class SnapshotStore {
  private baseDir: string

  constructor(dataDir: string) {
    this.baseDir = join(dataDir, 'commits')
  }

  private projectDir(projectId: string): string {
    return join(this.baseDir, projectId)
  }

  private indexPath(projectId: string): string {
    return join(this.projectDir(projectId), 'index.json')
  }

  async ensure(projectId: string): Promise<void> {
    await mkdir(this.projectDir(projectId), { recursive: true })
  }

  async list(projectId: string): Promise<ProjectCommit[]> {
    await this.ensure(projectId)
    const path = this.indexPath(projectId)
    if (!existsSync(path)) return []
    try {
      const raw = await readFile(path, 'utf8')
      const parsed = JSON.parse(raw) as ProjectCommit[]
      return Array.isArray(parsed) ? parsed : []
    } catch {
      return []
    }
  }

  async commit(db: SciArkDB, projectId: string, message: string, author: string): Promise<ProjectCommit> {
    const snapshot = db.snapshotData(projectId)
    if (!snapshot) throw new Error('课题不存在，无法提交。')
    const body = JSON.stringify(snapshot)
    const hash = createHash('sha256').update(body).digest('hex')
    const previous = (await this.list(projectId))[0] ?? null
    const commit: ProjectCommit = {
      id: randomUUID(),
      projectId,
      parentId: previous?.id ?? null,
      message: message.trim().slice(0, 300) || '研究快照',
      author: author.trim().slice(0, 80) || '研究者',
      hash,
      snapshotBytes: Buffer.byteLength(body, 'utf8'),
      createdAt: new Date().toISOString()
    }
    await this.ensure(projectId)
    await writeFile(join(this.projectDir(projectId), `${commit.id}.json`), JSON.stringify({ commit, snapshot }), 'utf8')
    const index = await this.list(projectId)
    index.unshift(commit)
    await writeFile(this.indexPath(projectId), JSON.stringify(index.slice(0, 200), null, 2), 'utf8')
    return commit
  }

  async envelope(projectId: string, commitId: string): Promise<SnapshotEnvelope | null> {
    const path = join(this.projectDir(projectId), `${commitId}.json`)
    if (!existsSync(path)) return null
    const raw = await readFile(path, 'utf8')
    const parsed = JSON.parse(raw) as { commit: ProjectCommit; snapshot: ProjectSnapshotData }
    const envelope: SnapshotEnvelope = {
      format: 'sciark-snapshot',
      schema: 1,
      commit: { ...parsed.commit },
      snapshot: parsed.snapshot
    }
    return envelope
  }

  async latest(projectId: string): Promise<SnapshotEnvelope | null> {
    const [head] = await this.list(projectId)
    return head ? this.envelope(projectId, head.id) : null
  }

  async importEnvelope(db: SciArkDB, envelope: SnapshotEnvelope): Promise<SnapshotImportResult> {
    if (envelope.format !== 'sciark-snapshot' || envelope.schema !== 1) throw new Error('不是 SciArk 快照文件。')
    const body = JSON.stringify(envelope.snapshot)
    const hash = createHash('sha256').update(body).digest('hex')
    if (envelope.commit?.hash && envelope.commit.hash !== hash) {
      throw new Error('快照校验失败：内容与提交哈希不一致，可能被修改或损坏。')
    }
    return db.importSnapshotData(envelope.snapshot)
  }
}
