import { useCallback, useEffect, useState } from 'react'
import type { VcsCommitSummary, VcsEventSummary, VcsStatus } from '@shared/vcs'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'

interface Props {
  projectId: string
}

const EVENT_LABEL: Record<string, string> = {
  init: '初始化',
  commit: '提交',
  restore: '恢复'
}

function formatTime(value: string | null): string {
  if (!value) return '—'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return value
  return date.toLocaleString('zh-CN', { month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' })
}

/**
 * Per-project local Git baseline. The repository lives in the project folder and
 * only tracks the readable snapshot (.sciark/state.json); the SQLite database,
 * attachments and uploaded files stay out of version control on purpose.
 */
export function VcsPanel({ projectId }: Props): React.JSX.Element {
  const [status, setStatus] = useState<VcsStatus | null>(null)
  const [log, setLog] = useState<VcsCommitSummary[]>([])
  const [events, setEvents] = useState<VcsEventSummary[]>([])
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState('')
  const [message, setMessage] = useState('')
  const [diff, setDiff] = useState<{ hash: string | null; patch: string; truncated: boolean } | null>(null)

  const refresh = useCallback(async () => {
    const api = getAPI().vcs
    const [nextStatus, nextLog, nextEvents] = await Promise.all([
      api.status(projectId),
      api.log(projectId, 30),
      api.events(projectId, 20)
    ])
    setStatus(nextStatus)
    setLog(nextLog)
    setEvents(nextEvents)
  }, [projectId])

  useEffect(() => {
    let alive = true
    setLoading(true)
    refresh()
      .catch((error) => {
        if (alive) toast.error(readableError(error))
      })
      .finally(() => {
        if (alive) setLoading(false)
      })
    return () => {
      alive = false
    }
  }, [refresh])

  async function run(action: string, work: () => Promise<void>): Promise<void> {
    setBusy(action)
    try {
      await work()
      await refresh()
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setBusy('')
    }
  }

  function initialize(): void {
    void run('init', async () => {
      const result = await getAPI().vcs.init(projectId)
      toast.success(`版本库已初始化，首次提交 ${result.commit.shortHash}。`)
    })
  }

  function commit(): void {
    const text = message.trim() || '版本快照'
    void run('commit', async () => {
      const result = await getAPI().vcs.commit(projectId, text)
      if (result.created && result.commit) {
        toast.success(`已提交 ${result.commit.shortHash}。`)
        setMessage('')
      } else {
        toast.info('当前没有需要提交的改动。')
      }
    })
  }

  function showDiff(hash: string | null): void {
    void run(`diff:${hash ?? 'work'}`, async () => {
      const result = await getAPI().vcs.diff(projectId, hash)
      setDiff({ hash, patch: result.patch, truncated: result.truncated })
    })
  }

  function restore(hash: string, shortHash: string): void {
    const ok = window.confirm(
      `恢复 ${shortHash} 的草稿内容？\n\n` +
        '· 当前状态会先自动提交一次，恢复后仍可回到现在。\n' +
        '· 该提交里的草稿会写回课题；提交之后新增的文献、记录不会被删除。'
    )
    if (!ok) return
    void run('restore', async () => {
      const result = await getAPI().vcs.restore(projectId, hash)
      toast.success(`已恢复到 ${result.restoredFrom.shortHash}。`)
      setDiff(null)
    })
  }

  if (loading) {
    return (
      <div className="vcs-panel">
        <div className="data-loading" style={{ minHeight: 90 }}>
          <span className="spinner" />
          <span>读取版本库…</span>
        </div>
      </div>
    )
  }

  if (!status) {
    return (
      <div className="vcs-panel">
        <p className="vcs-note">暂时读不到版本库状态。稍后重试，或检查课题文件夹是否可写。</p>
      </div>
    )
  }

  return (
    <div className="vcs-panel">
      <div className="vcs-head">
        <div>
          <b>课题版本库（本地 Git）</b>
          <span className="vcs-sub">
            {status.initialized
              ? `${status.branch ?? 'main'} · ${status.clean ? '工作区干净' : `${status.modified.length + status.untracked.length} 项未提交`} · 最近提交 ${formatTime(status.lastCommitAt)}`
              : '还没有初始化。版本库建在课题文件夹里，只跟踪 .sciark/state.json。'}
          </span>
        </div>
        {status.initialized ? (
          <Button size="sm" variant="ghost" onClick={() => showDiff(null)} disabled={busy !== ''}>
            查看未提交差异
          </Button>
        ) : (
          <Button size="sm" variant="primary" onClick={initialize} disabled={busy !== ''}>
            {busy === 'init' ? '初始化中…' : '初始化版本库'}
          </Button>
        )}
      </div>

      {status.initialized ? (
        <>
          <div className="vcs-commit-row">
            <input
              className="vcs-message"
              value={message}
              maxLength={300}
              placeholder="提交说明，例如：完成结果段并重排引用"
              onChange={(event) => setMessage(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Enter') commit()
              }}
            />
            <Button size="sm" variant="primary" onClick={commit} disabled={busy !== '' || status.clean}>
              {busy === 'commit' ? '提交中…' : '提交版本'}
            </Button>
          </div>

          {diff ? (
            <div className="vcs-diff">
              <div className="vcs-diff__head">
                <span>{diff.hash ? `提交 ${diff.hash.slice(0, 8)} 的差异` : '未提交差异'}</span>
                {diff.truncated ? <em>已截断</em> : null}
                <button type="button" className="vcs-link" onClick={() => setDiff(null)}>
                  收起
                </button>
              </div>
              <pre>{diff.patch || '没有文本差异。'}</pre>
            </div>
          ) : null}

          <div className="vcs-log">
            {log.length ? (
              log.map((entry) => (
                <div key={entry.hash} className="vcs-row">
                  <span className="vcs-hash">{entry.shortHash}</span>
                  <div className="vcs-row__main">
                    <b>{entry.subject}</b>
                    <span>
                      {entry.author} · {formatTime(entry.at)}
                    </span>
                  </div>
                  <div className="vcs-row__actions">
                    <Button size="sm" variant="ghost" onClick={() => showDiff(entry.hash)} disabled={busy !== ''}>
                      差异
                    </Button>
                    <Button size="sm" variant="ghost" onClick={() => restore(entry.hash, entry.shortHash)} disabled={busy !== ''}>
                      恢复
                    </Button>
                  </div>
                </div>
              ))
            ) : (
              <p className="vcs-note">还没有提交。</p>
            )}
          </div>

          {events.length ? (
            <div className="vcs-audit">
              <span>操作记录</span>
              {events.slice(0, 6).map((event) => (
                <em key={event.id}>
                  {EVENT_LABEL[event.kind] ?? event.kind} · {event.message || event.hash?.slice(0, 8) || ''} · {formatTime(event.createdAt)}
                </em>
              ))}
            </div>
          ) : null}
        </>
      ) : null}

      <p className="vcs-note">
        只跟踪课题的结构化快照 <code>.sciark/state.json</code>；数据库、附件与导出文件不入库。提交只写到本地仓库，不会自动推送。
      </p>
    </div>
  )
}
