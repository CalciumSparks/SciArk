import { useEffect, useState } from 'react'
import { ArrowDown, ArrowUp, GitCommit, UploadSimple } from '@phosphor-icons/react'
import type { ProjectCommit, SnapshotImportResult } from '@shared/types'
import { getAPI, readableError } from '@/lib/api'
import { Button } from '@/components/ui/Button'
import { Field } from '@/components/ui/Field'
import { cx, formatDate } from '@/lib/format'
import { toast } from '@/store/toast'

export function SyncPanel({ projectId }: { projectId: string }): React.JSX.Element {
  const [commits, setCommits] = useState<ProjectCommit[]>([])
  const [message, setMessage] = useState('')
  const [busy, setBusy] = useState(false)
  const [report, setReport] = useState<SnapshotImportResult | null>(null)
  const [error, setError] = useState('')

  const load = async (): Promise<void> => {
    try {
      setCommits(await getAPI().commits.list(projectId))
    } catch (err) {
      setError(readableError(err))
    }
  }

  useEffect(() => {
    void load()
  }, [projectId]) // eslint-disable-line react-hooks/exhaustive-deps

  const commit = async (): Promise<void> => {
    setBusy(true)
    setError('')
    try {
      const created = await getAPI().commits.create(projectId, message)
      setMessage('')
      await load()
      toast.success(`已提交快照 ${created.hash.slice(0, 8)}（${(created.snapshotBytes / 1024).toFixed(0)} KB）。`)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const exportCommit = async (item: ProjectCommit): Promise<void> => {
    try {
      const result = await getAPI().commits.exportFile(projectId, item.id)
      if (result && !result.canceled) toast.success(`快照已导出：${result.path}`)
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const importSnapshot = async (): Promise<void> => {
    setBusy(true)
    setError('')
    try {
      const result = await getAPI().commits.importFile()
      if (!result) return
      setReport(result)
      await load()
      toast.success('快照已合并。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="sync-panel">
      <div className="agents-section-head">
        <div>
          <span className="eyebrow">SYNC &amp; COMMIT / 同步与提交</span>
          <h2 className="section-title">把研究进度变成可交换的快照。</h2>
        </div>
        <span className="hint">快照是全项目 JSON，带 SHA-256 哈希；导入时按 id 与更新时间合并。</span>
      </div>

      <div className="sync-commit">
        <Field label="提交说明">
          <input
            className="input"
            value={message}
            maxLength={300}
            placeholder="例如：完成中文综述初稿，补入知网 5 篇题录"
            onChange={(event) => setMessage(event.currentTarget.value)}
          />
        </Field>
        <div className="row" style={{ gap: 8 }}>
          <Button variant="primary" loading={busy} icon={<GitCommit size={15} />} onClick={() => void commit()}>
            提交快照
          </Button>
          <Button variant="ghost" icon={<UploadSimple size={15} />} onClick={() => void importSnapshot()}>
            导入快照
          </Button>
        </div>
      </div>

      {error ? <div className="inline-error">{error}</div> : null}

      {report ? (
        <div className="sync-report">
          <b>合并结果：{report.createdProject ? '新建课题' : '并入现有课题'}</b>
          <span>
            新增 {sum(report.added)} · 更新 {sum(report.updated)} · 跳过 {sum(report.skipped)}
          </span>
          <span className="hint">
            {Object.entries(report.added).filter(([, count]) => count > 0).map(([key, count]) => `${key} +${count}`).join(' · ') || '没有新增实体'}
          </span>
        </div>
      ) : null}

      <div className="sync-list">
        {commits.length ? (
          commits.map((item, index) => (
            <div key={item.id} className={cx('sync-row', index === 0 && 'is-head')}>
              <div className="sync-row__main">
                <span className="sync-hash mono">{item.hash.slice(0, 8)}</span>
                <div>
                  <b>{item.message}</b>
                  <span className="hint">
                    {item.author} · {formatDate(item.createdAt, true)} · {(item.snapshotBytes / 1024).toFixed(0)} KB
                    {index === 0 ? ' · HEAD' : ''}
                  </span>
                </div>
              </div>
              <div className="row" style={{ gap: 6 }}>
                <Button size="sm" variant="ghost" icon={<ArrowDown size={13} />} onClick={() => void exportCommit(item)}>
                  导出
                </Button>
              </div>
            </div>
          ))
        ) : (
          <p className="hint">还没有提交。先提交一次，之后就可以导出快照或从局域网同步。</p>
        )}
      </div>
      <div className="hint" style={{ display: 'flex', gap: 6, alignItems: 'center', marginTop: 6 }}>
        <ArrowUp size={12} />
        快照只包含项目数据（题录、数据行、文稿、笔记、图表定义），不包含 AI Key、校园会话或缓存文件。
      </div>
    </section>
  )
}

function sum(counts: Record<string, number>): number {
  return Object.values(counts ?? {}).reduce((total, count) => total + count, 0)
}
