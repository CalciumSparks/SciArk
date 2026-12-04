import { useCallback, useEffect, useState } from 'react'
import { ArrowClockwise, DownloadSimple, WarningCircle } from '@phosphor-icons/react'
import type { FullTextJob } from '@shared/fulltext'
import { getAPI, readableError } from '@/lib/api'
import { Button } from '@/components/ui/Button'
import { toast } from '@/store/toast'

const STATE_LABEL: Record<FullTextJob['state'], string> = {
  queued: '排队中',
  fetching: '正在下载',
  parsed: '已入库',
  needs_manual: '需要人工',
  failed: '失败',
  cancelled: '已取消'
}

interface FullTextPanelProps {
  projectId: string
  paperId: string
}

export function FullTextPanel({ projectId, paperId }: FullTextPanelProps) {
  const api = getAPI()
  const [job, setJob] = useState<FullTextJob | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  const load = useCallback(async () => {
    try {
      setJob(await api.fulltext.get(projectId, paperId))
    } catch {
      // A missing job is not an error worth showing in the panel.
    }
  }, [api, projectId, paperId])

  useEffect(() => {
    setJob(null)
    setError('')
    void load()
  }, [load])

  const acquire = async () => {
    setBusy(true)
    setError('')
    try {
      await api.fulltext.enqueue(projectId, paperId)
      const next = await api.fulltext.run(projectId, paperId)
      setJob(next)
      if (next.state === 'parsed') toast.success(`已取得全文：${next.chars.toLocaleString('zh-CN')} 字 / ${next.pages} 页`)
      else if (next.state === 'needs_manual') toast.info(next.errorMessage)
      else if (next.errorMessage) toast.error(next.errorMessage)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const retry = async () => {
    setBusy(true)
    setError('')
    try {
      await api.fulltext.retry(projectId, paperId)
      const next = await api.fulltext.run(projectId, paperId)
      setJob(next)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  if (!job) {
    return (
      <div className="fulltext-row">
        <Button size="sm" variant="default" icon={<DownloadSimple size={14} />} disabled={busy} onClick={() => void acquire()}>
          {busy ? '正在获取…' : '自动获取开放全文'}
        </Button>
        <span className="hint">只下载开放获取 PDF；付费墙与校园订阅会转人工绑定。</span>
      </div>
    )
  }

  const manual = job.state === 'needs_manual' || job.state === 'failed'
  return (
    <div className="fulltext-card">
      <div className="fulltext-row">
        <span className={`fulltext-state is-${job.state}`}>{STATE_LABEL[job.state]}</span>
        <span className="hint">
          {job.state === 'parsed'
            ? `${job.pages} 页 · ${job.chars.toLocaleString('zh-CN')} 字 · ${job.errorMessage ? '仅提取文本' : '已归档原始 PDF'}`
            : `第 ${job.attempts} 次尝试${job.url ? ` · ${shortUrl(job.url)}` : ''}`}
        </span>
        {manual && (
          <Button size="sm" variant="ghost" icon={<ArrowClockwise size={13} />} disabled={busy} onClick={() => void retry()}>
            重试
          </Button>
        )}
      </div>
      {job.errorMessage && (
        <p className="fulltext-note">
          <WarningCircle size={13} /> {job.errorMessage}
        </p>
      )}
      {error && <p className="fulltext-note">{error}</p>}
      {manual && <p className="fulltext-note">可在上方「绑定 PDF 全文」手动补齐；自动任务不会绕过订阅或验证码。</p>}
    </div>
  )
}

function shortUrl(url: string): string {
  try {
    const parsed = new URL(url)
    return `${parsed.host}/…/${parsed.pathname.split('/').filter(Boolean).pop() ?? ''}`
  } catch {
    return url.slice(0, 60)
  }
}
