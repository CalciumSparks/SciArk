import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { SciArkDB } from '../src/main/db'

const dirs: string[] = []

function tempDb(): SciArkDB {
  const dir = mkdtempSync(join(tmpdir(), 'sciark-snapshot-'))
  dirs.push(dir)
  return new SciArkDB(join(dir, 'test.db'))
}

afterEach(() => {
  for (const dir of dirs.splice(0)) {
    try {
      rmSync(dir, { recursive: true, force: true, maxRetries: 3 })
    } catch {
      // Windows may still hold the SQLite handle when a test fails mid-way.
    }
  }
})

describe('project snapshot merge', () => {
  it('round-trips a project into an empty database', () => {
    const source = tempDb()
    const project = source.createProject({ title: '快照测试课题', field: '测试' })
    source.addPaperRecords(project.id, [
      {
        title: 'Hard carbon anodes for sodium-ion batteries',
        authors: ['Zhang, Ming'],
        year: 2025,
        venue: 'Test Journal',
        doi: '10.1000/test.1',
        abstract: 'A test abstract.',
        url: null,
        pdfUrl: null,
        source: 'crossref',
        citationCount: 3,
        openAccess: true
      }
    ])
    source.saveNote(project.id, {
      id: 'note-1',
      projectId: project.id,
      title: '一条笔记',
      content: '证据边界',
      tags: ['测试'],
      sourceType: 'note',
      sourceId: null,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString()
    })

    const snapshot = source.snapshotData(project.id)
    expect(snapshot).not.toBeNull()
    expect(snapshot!.papers).toHaveLength(1)

    const target = tempDb()
    const result = target.importSnapshotData(snapshot!)
    expect(result.createdProject).toBe(true)
    expect(result.added.papers).toBe(1)
    expect(target.getProject(project.id)?.title).toBe('快照测试课题')
    expect(target.listPapers(project.id)).toHaveLength(1)
    expect(target.listNotes(project.id)[0]?.content).toBe('证据边界')
    source.close()
    target.close()
  })

  it('keeps the newer copy and skips older entities', () => {
    const source = tempDb()
    const project = source.createProject({ title: '合并测试', field: '' })
    source.saveNote(project.id, {
      id: 'n1',
      projectId: project.id,
      title: '版本',
      content: '旧内容',
      tags: [],
      sourceType: 'note',
      sourceId: null,
      createdAt: '2026-01-01T00:00:00.000Z',
      updatedAt: '2026-01-01T00:00:00.000Z'
    })
    const snapshot = source.snapshotData(project.id)!
    const base = snapshot.notes[0].updatedAt
    const later = new Date(new Date(base).getTime() + 86_400_000).toISOString()
    const muchLater = new Date(new Date(base).getTime() + 172_800_000).toISOString()

    const target = tempDb()
    target.importSnapshotData({
      ...snapshot,
      notes: [{ ...snapshot.notes[0], content: '本机更新', updatedAt: later }]
    })

    const merge = target.importSnapshotData(snapshot)
    expect(merge.skipped.notes).toBe(1)
    expect(target.listNotes(project.id)[0]?.content).toBe('本机更新')

    const newer = target.importSnapshotData({
      ...snapshot,
      notes: [{ ...snapshot.notes[0], content: '外部更新', updatedAt: muchLater }]
    })
    expect(newer.updated.notes).toBe(1)
    expect(target.listNotes(project.id)[0]?.content).toBe('外部更新')
    source.close()
    target.close()
  })
})
import type { LongformPlan } from '../src/shared/longform'

function samplePlan(projectId: string, draftId: string): LongformPlan {
  const stamp = '2026-01-01T00:00:00.000Z'
  return {
    schema: 'sciark-longform/v1',
    id: 'lf-sample',
    projectId,
    draftId,
    title: '长文测试',
    subtitle: '',
    spec: { kind: 'review', language: 'zh', targetChars: 12_000, audience: '研究者', thesis: '中心主张', scope: '范围', styleRules: [] },
    centers: [],
    parts: [],
    chapters: [],
    glossary: [],
    warnings: [],
    createdAt: stamp,
    updatedAt: stamp
  }
}
  it('restores the longform plan with a draft snapshot', () => {
    const db = tempDb()
    const project = db.createProject({ title: '长文快照课题', field: '测试' })
    const draftId = 'draft-longform'
    const stamp = '2026-01-01T00:00:00.000Z'
    const plan = samplePlan(project.id, draftId)
    db.saveDraft(project.id, {
      id: draftId,
      projectId: project.id,
      title: '长文测试',
      sections: [{ key: 'abstract', title: 'Abstract', content: '摘要', wordCount: 2 }],
      longform: plan,
      createdAt: stamp,
      updatedAt: stamp
    })
    const version = db.createDraftVersion(project.id, draftId, '含长文方案')
    expect(version?.longform?.title).toBe('长文测试')

    db.saveDraft(project.id, {
      ...db.getDraft(project.id, draftId)!,
      longform: undefined
    })
    expect(db.getDraft(project.id, draftId)?.longform).toBeUndefined()

    const restored = db.restoreDraftVersion(project.id, draftId, version!.id)
    expect(restored?.longform?.title).toBe('长文测试')
    db.close()
  })
