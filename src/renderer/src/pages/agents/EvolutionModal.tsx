import { useEffect, useState } from 'react'
import { Brain, CheckCircle, FolderOpen, Trash, Warning } from '@phosphor-icons/react'
import type { EvolutionSnapshot, LearnedExperience } from '@shared/types'
import { getAPI, readableError } from '@/lib/api'
import { Modal } from '@/components/ui/Modal'
import { Button } from '@/components/ui/Button'
import { EmptyState } from '@/components/ui/Field'
import { toast } from '@/store/toast'
import { cx, formatDate } from '@/lib/format'

interface EvolutionModalProps {
  open: boolean
  onOpenChange: (open: boolean) => void
}

const SIGNAL_LABEL: Record<LearnedExperience['signal'], string> = {
  accepted: '已采纳',
  discarded: '未采纳'
}

export function EvolutionModal({ open, onOpenChange }: EvolutionModalProps): React.JSX.Element {
  const [snapshot, setSnapshot] = useState<EvolutionSnapshot | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')
  const [selectedAgent, setSelectedAgent] = useState<string>('')
  const [clearArmed, setClearArmed] = useState(false)

  const load = async (): Promise<void> => {
    setLoading(true)
    setError('')
    try {
      const next = await getAPI().evolution.snapshot()
      setSnapshot(next)
      setSelectedAgent((current) => current || next.documents[0]?.agentId || '')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    if (open) void load()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open])

  const document = snapshot?.documents.find((item) => item.agentId === selectedAgent) ?? snapshot?.documents[0] ?? null
  const lessons = snapshot?.experiences.filter((item) => item.agentId === (document?.agentId ?? selectedAgent)) ?? []

  const clear = async (): Promise<void> => {
    if (!clearArmed) {
      setClearArmed(true)
      return
    }
    try {
      const next = await getAPI().evolution.clear()
      setSnapshot(next)
      setSelectedAgent('')
      setClearArmed(false)
      toast.success('已清空经验记录；技能文件中你手写的补充仍保留。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const openFolder = async (): Promise<void> => {
    try {
      const message = await getAPI().evolution.openFolder()
      if (message) toast.error(message)
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  return (
    <Modal
      open={open}
      onOpenChange={onOpenChange}
      title="经验与进化"
      description="从你真正采纳的 AI 建议里沉淀可复用的写作偏好，并写入本地 SKILL.md。经验会注入下一次编辑，但从不替你做事实判断。"
      size="wide"
      footer={
        <>
          <Button variant="ghost" icon={<Trash size={13} />} onClick={() => void clear()} disabled={!snapshot?.experiences.length}>
            {clearArmed ? '确认清空全部经验' : '清空经验'}
          </Button>
          <span className="modal-footer-grow" />
          <Button variant="ghost" onClick={() => onOpenChange(false)}>关闭</Button>
          <Button variant="default" icon={<Brain size={14} />} onClick={() => void load()}>重新读取</Button>
        </>
      }
    >
      <div className="evolution-modal">
        {error ? <div className="inline-error"><Warning size={13} /> {error}</div> : null}
        {loading && !snapshot ? (
          <div className="data-loading" style={{ minHeight: 180 }}><span className="spinner" /><span>读取本地经验…</span></div>
        ) : null}
        {snapshot ? (
          <>
            <div className="evolution-stats">
              <div><small>采纳次数</small><b>{snapshot.stats.accepted}</b><span>accepted signals</span></div>
              <div><small>未采纳</small><b>{snapshot.stats.rejected}</b><span>negative signals</span></div>
              <div><small>经验条目</small><b>{snapshot.stats.lessons}</b><span>可复用规则</span></div>
              <div><small>技能文件</small><b>{snapshot.stats.agents}</b><span>local SKILL.md</span></div>
            </div>

            {!snapshot.documents.length ? (
              <EmptyState
                compact
                title="还没有沉淀经验。"
                description="在写作舱采纳一条经过 humanizer-zh 检查的 AI 建议后，这里会生成第一份本地技能文件。丢弃建议不会写入正面经验。"
              />
            ) : (
              <div className="evolution-layout">
                <aside className="evolution-docs">
                  <div className="template-section-label">
                    <span>本地技能文件</span>
                    <button type="button" className="link-btn" onClick={() => void openFolder()}>
                      <FolderOpen size={12} /> 打开目录
                    </button>
                  </div>
                  {snapshot.documents.map((item) => (
                    <button
                      type="button"
                      key={item.agentId}
                      className={cx('evolution-doc', document?.agentId === item.agentId && 'is-active')}
                      onClick={() => setSelectedAgent(item.agentId)}
                    >
                      <span className="evolution-doc__name">{item.name}</span>
                      <span className="evolution-doc__meta">{item.acceptedCount} 次采纳 · {formatDate(item.updatedAt)}</span>
                      <span className="evolution-doc__path mono">{item.path.split(/[\\/]/).slice(-3).join('/')}</span>
                    </button>
                  ))}
                  <div className="evolution-privacy">
                    <CheckCircle size={13} weight="fill" />
                    <span>经验只保存在本机；不保存论文原文、数据或引文正文。</span>
                  </div>
                </aside>
                <div className="evolution-detail">
                  <div className="evolution-detail__head">
                    <div>
                      <span className="eyebrow">EVOLVED SKILL / 本地技能</span>
                      <h3>{document?.name ?? '未选择技能'}</h3>
                    </div>
                    {document ? <span className="tag tag--pine">{document.acceptedCount} accepted</span> : null}
                  </div>
                  <pre className="evolution-skill">{document?.content ?? ''}</pre>
                  {lessons.length ? (
                    <div className="evolution-lessons">
                      <div className="template-section-label"><span>经验信号</span><span className="mono">{lessons.length}</span></div>
                      {lessons.map((lesson) => (
                        <div key={lesson.id} className={cx('evolution-lesson', lesson.signal === 'discarded' && 'is-rejected')}>
                          <span className="evolution-lesson__signal">{SIGNAL_LABEL[lesson.signal]}</span>
                          <span>{lesson.lesson}</span>
                          <span className="evolution-lesson__count mono">
                            {lesson.signal === 'accepted' ? `+${lesson.acceptedCount}` : `-${lesson.rejectedCount}`}
                          </span>
                        </div>
                      ))}
                    </div>
                  ) : null}
                </div>
              </div>
            )}
          </>
        ) : null}
      </div>
    </Modal>
  )
}
