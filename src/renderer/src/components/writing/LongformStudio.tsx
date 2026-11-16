import { useEffect, useMemo, useState } from 'react'
import { createPortal } from 'react-dom'
import type { Draft } from '../../../../shared/types'
import {
  LONGFORM_KINDS,
  clampLongformChars,
  type LongformAuditResult,
  type LongformChapter,
  type LongformFinding,
  type LongformKind,
  type LongformPlan,
  type LongformProgress,
  type LongformStatus
} from '../../../../shared/longform'
import './longform-studio.css'

interface Props {
  projectId: string
  draft: Draft
  onClose: () => void
  onRefresh: () => Promise<Draft | null>
}

interface PlanForm {
  kind: LongformKind
  targetChars: number
  centersHint: string
  audience: string
  extra: string
}

const EMPTY_PROGRESS: LongformProgress = {
  totalChapters: 0,
  draftedChapters: 0,
  auditedChapters: 0,
  chars: 0,
  targetChars: 0,
  ratio: 0,
  nextChapterId: null
}

function formatChars(value: number): string {
  return `${Math.round(value).toLocaleString('zh-CN')} 字`
}

function severityLabel(severity: LongformFinding['severity']): string {
  return severity === 'error' ? '错误' : severity === 'info' ? '提示' : '提醒'
}

export function LongformStudio({ projectId, draft, onClose, onRefresh }: Props): React.JSX.Element {
  const [status, setStatus] = useState<LongformStatus>({
    plan: draft.longform ?? null,
    progress: EMPTY_PROGRESS
  })
  const [selectedId, setSelectedId] = useState<string>('')
  const [busy, setBusy] = useState<'' | 'plan' | 'chapter' | 'audit'>('')
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [audit, setAudit] = useState<LongformAuditResult | null>(null)
  const [form, setForm] = useState<PlanForm>({
    kind: 'thesis',
    targetChars: 60_000,
    centersHint: '',
    audience: '同行研究者与研究生',
    extra: ''
  })

  const plan = status.plan
  const chapters = plan?.chapters ?? []
  const selected = chapters.find((chapter) => chapter.id === selectedId) ?? null
  const selectedSection = selected
    ? draft.sections.find((section) => section.key === selected.sectionKey)
    : undefined
  const parts = useMemo(() => {
    if (!plan) return []
    return plan.parts.map((part) => ({
      ...part,
      chapters: plan.chapters.filter((chapter) => chapter.partId === part.id)
    }))
  }, [plan])

  useEffect(() => {
    let cancelled = false
    void window.sciark.longform
      .status(projectId, draft.id)
      .then((next) => {
        if (cancelled) return
        setStatus(next)
        if (!selectedId && next.plan) {
          setSelectedId(next.plan.chapters.find((chapter) => chapter.status === 'planned')?.id ?? next.plan.chapters[0]?.id ?? '')
        }
      })
      .catch((reason: Error) => {
        if (!cancelled) setError(reason.message)
      })
    return () => {
      cancelled = true
    }
    // Only re-read when the draft identity changes; local generation updates state explicitly.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [projectId, draft.id])

  const refreshStatus = async (): Promise<Draft | null> => {
    const next = await window.sciark.longform.status(projectId, draft.id)
    setStatus(next)
    return onRefresh()
  }

  const generatePlan = async (): Promise<void> => {
    setBusy('plan')
    setError('')
    setNotice('')
    try {
      const next = await window.sciark.longform.plan(projectId, draft.id, {
        kind: form.kind,
        targetChars: clampLongformChars(form.targetChars, 60_000),
        centersHint: form.centersHint.trim(),
        audience: form.audience.trim(),
        extra: form.extra.trim()
      })
      setStatus(next)
      setAudit(null)
      setNotice(`架构已生成：${next.plan?.chapters.length ?? 0} 章，目标 ${formatChars(next.progress.targetChars)}。`)
      setSelectedId(next.plan?.chapters[0]?.id ?? '')
      await onRefresh()
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason))
    } finally {
      setBusy('')
    }
  }

  const draftChapter = async (chapter: LongformChapter, force = false): Promise<void> => {
    if (busy) return
    setBusy('chapter')
    setError('')
    setNotice('')
    try {
      const result = await window.sciark.longform.draftChapter(projectId, draft.id, chapter.id, force)
      const next = await window.sciark.longform.status(projectId, draft.id)
      setStatus({ ...next, plan: result.plan })
      setNotice(`「${result.title}」已完成：${formatChars(result.chars)}，剩余 ${result.remaining} 章。`)
      const nextPlanned =
        result.plan.chapters.find((item) => item.status === 'planned') ??
        result.plan.chapters.find((item) => item.id === chapter.id) ??
        null
      setSelectedId(nextPlanned?.id ?? chapter.id)
      await onRefresh()
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason))
    } finally {
      setBusy('')
    }
  }

  const runAudit = async (): Promise<void> => {
    setBusy('audit')
    setError('')
    setNotice('')
    try {
      const result = await window.sciark.longform.audit(projectId, draft.id)
      setAudit(result)
      setNotice(result.summary)
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason))
    } finally {
      setBusy('')
    }
  }

  const nextPlanned = chapters.find((chapter) => chapter.status === 'planned') ?? null

  return createPortal(
    <div className="lf-overlay" role="dialog" aria-modal="true" aria-label="长文架构工作室">
      <section className="lf-studio">
        <header className="lf-head">
          <div>
            <span className="lf-eyebrow">LONGFORM ARCHITECT / 长文架构</span>
            <h2>{plan?.title || '为这部稿子设计一条能走到底的论证线'}</h2>
            <p>
              {plan
                ? `${plan.spec.kind} · ${plan.chapters.length} 章 · ${formatChars(status.progress.chars)} / ${formatChars(plan.spec.targetChars)} · 已起草 ${status.progress.draftedChapters}/${status.progress.totalChapters}`
                : '先定中心主题与章节合同，再按章起草；每章都会继承全书主线、前文摘要与限定证据。'}
            </p>
          </div>
          <div className="lf-head-actions">
            {plan ? (
              <>
                <button type="button" className="lf-btn" onClick={() => void runAudit()} disabled={busy !== ''}>
                  {busy === 'audit' ? '审计中…' : '主编审计'}
                </button>
                <button
                  type="button"
                  className="lf-btn lf-btn--solid"
                  onClick={() => (nextPlanned ? void draftChapter(nextPlanned) : undefined)}
                  disabled={busy !== '' || !nextPlanned}
                >
                  {busy === 'chapter' ? '起草中…' : nextPlanned ? '继续下一章' : '全部章节已完成'}
                </button>
              </>
            ) : null}
            <button type="button" className="lf-close" onClick={onClose} aria-label="关闭长文架构">
              ×
            </button>
          </div>
        </header>

        {error ? <div className="lf-alert lf-alert--error">{error}</div> : null}
        {notice ? <div className="lf-alert">{notice}</div> : null}

        {!plan ? (
          <div className="lf-setup">
            <div className="lf-setup-main">
              <h3>这不是“把一节写长”，而是先设计整本书的骨架</h3>
              <p>
                SciArk 会先确定中心主张、2–8 个中心主题和部/章结构；每章有独立论证任务、证据编号和字数预算。
                起草时只注入全书规格、本章合同、前两章摘要和本章证据，避免上下文爆掉或前后重复。
              </p>
              <p className="lf-setup-warn">
                生成架构不会改正文；开始起草长文章节后，旧扁平章节会被长文章节替换（只保留摘要与参考文献），系统会先自动建立快照。
              </p>
              <div className="lf-form-grid">
                <label className="lf-field">
                  <span>体裁</span>
                  <select value={form.kind} onChange={(event) => setForm({ ...form, kind: event.target.value as LongformKind })}>
                    {LONGFORM_KINDS.map((kind) => (
                      <option key={kind.id} value={kind.id}>
                        {kind.label} · {kind.detail}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="lf-field">
                  <span>目标总字数</span>
                  <input
                    type="number"
                    min={8_000}
                    max={500_000}
                    step={5_000}
                    value={form.targetChars}
                    onChange={(event) => setForm({ ...form, targetChars: Number(event.target.value) || 60_000 })}
                  />
                  <small>8,000–500,000；约 {Math.max(6, Math.round(form.targetChars / 5000))} 章</small>
                </label>
                <label className="lf-field lf-field--wide">
                  <span>希望覆盖的中心 / 主题（可留空，由 AI 归纳）</span>
                  <textarea
                    rows={3}
                    value={form.centersHint}
                    onChange={(event) => setForm({ ...form, centersHint: event.target.value })}
                    placeholder="例如：效率提升、认知卸载、教育公平、测量效度……"
                  />
                </label>
                <label className="lf-field">
                  <span>目标读者</span>
                  <input value={form.audience} onChange={(event) => setForm({ ...form, audience: event.target.value })} />
                </label>
                <label className="lf-field">
                  <span>额外约束</span>
                  <input
                    value={form.extra}
                    onChange={(event) => setForm({ ...form, extra: event.target.value })}
                    placeholder="例如：必须处理反向证据；不要写成文献罗列"
                  />
                </label>
              </div>
              <button type="button" className="lf-btn lf-btn--solid lf-btn--large" onClick={() => void generatePlan()} disabled={busy !== ''}>
                {busy === 'plan' ? '正在设计全书架构…' : '生成长文架构'}
              </button>
            </div>
            <aside className="lf-setup-aside">
              <h4>为什么这样能写长</h4>
              <ol>
                <li><b>主线不漂移：</b>全书中心主张和中心主题固定，每章必须说明自己推进了哪一条。</li>
                <li><b>上下文可控：</b>不把几十万字塞进一次请求，只编译当前章需要的证据与摘要。</li>
                <li><b>跨章有记忆：</b>每章生成 160–240 字 digest，后文只继承摘要，不重复全文。</li>
                <li><b>结构性审计：</b>缺章、篇幅不足、无引用、越界 P#、重复段落和中心缺口都会单独报出。</li>
              </ol>
            </aside>
          </div>
        ) : (
          <div className="lf-body">
            <aside className="lf-tree">
              <div className="lf-thesis">
                <span>中心主张</span>
                <p>{plan.spec.thesis || '（架构未给出中心主张，请重新规划）'}</p>
              </div>
              <div className="lf-centers">
                {plan.centers.map((center) => (
                  <span key={center.id} title={center.claim}>{center.title}</span>
                ))}
              </div>
              <div className="lf-progress">
                <div className="lf-progress-bar">
                  <i style={{ width: `${Math.min(100, Math.round(status.progress.ratio * 100))}%` }} />
                </div>
                <small>
                  {status.progress.draftedChapters}/{status.progress.totalChapters} 章 · {Math.round(status.progress.ratio * 100)}%
                </small>
              </div>
              <div className="lf-tree-scroll">
                {parts.map((part) => (
                  <section key={part.id} className="lf-part">
                    <h4>{part.title}</h4>
                    {part.chapters.map((chapter) => {
                      const content = draft.sections.find((section) => section.key === chapter.sectionKey)?.content ?? ''
                      const draftedChars = content.replace(/\s+/g, '').length
                      return (
                        <button
                          key={chapter.id}
                          type="button"
                          className={`lf-chapter ${chapter.id === selectedId ? 'is-active' : ''} ${draftedChars ? 'is-done' : ''}`}
                          onClick={() => setSelectedId(chapter.id)}
                        >
                          <span className="lf-chapter-mark">{draftedChars ? '●' : '○'}</span>
                          <span className="lf-chapter-title">{chapter.title}</span>
                          <small>{draftedChars ? formatChars(draftedChars) : formatChars(chapter.targetChars)}</small>
                        </button>
                      )
                    })}
                  </section>
                ))}
              </div>
              <div className="lf-warnings">
                {plan.warnings.map((warning) => (
                  <p key={warning}>！{warning}</p>
                ))}
              </div>
            </aside>

            <main className="lf-main">
              {selected ? (
                <>
                  <div className="lf-chapter-head">
                    <div>
                      <span className="lf-eyebrow">CHAPTER CONTRACT</span>
                      <h3>{selected.title}</h3>
                      <p>{selected.purpose || '本章尚未填写论证任务。'}</p>
                    </div>
                    <button
                      type="button"
                      className="lf-btn lf-btn--solid"
                      onClick={() => void draftChapter(selected, selectedSection?.content.trim().length ? true : false)}
                      disabled={busy !== ''}
                    >
                      {busy === 'chapter' ? '起草中…' : selectedSection?.content.trim() ? '重新起草本章' : '起草本章'}
                    </button>
                  </div>
                  <div className="lf-contract">
                    <div>
                      <h5>负责的中心主题</h5>
                      {selected.centerIds.map((id) => {
                        const center = plan.centers.find((item) => item.id === id)
                        return center ? <p key={id}><b>{center.title}</b>：{center.claim}</p> : null
                      })}
                    </div>
                    <div>
                      <h5>必须覆盖的要点</h5>
                      {selected.keyPoints.length ? selected.keyPoints.map((point) => <p key={point}>· {point}</p>) : <p>（未填写）</p>}
                    </div>
                    <div>
                      <h5>证据与预算</h5>
                      <p>{selected.paperIds.length ? selected.paperIds.join('、') : '未分配文献；起草时只能标注证据不足'}</p>
                      <p>目标 {formatChars(selected.targetChars)} · 当前 {formatChars(selectedSection?.content.replace(/\s+/g, '').length ?? 0)}</p>
                    </div>
                  </div>
                  {selected.digest ? (
                    <div className="lf-digest">
                      <h5>本章记忆摘要</h5>
                      <p>{selected.digest}</p>
                    </div>
                  ) : null}
                  <div className="lf-preview">
                    <h5>当前正文</h5>
                    {selectedSection?.content.trim() ? (
                      <pre>{selectedSection.content}</pre>
                    ) : (
                      <p className="lf-empty">尚未起草。点击右上角「起草本章」；完成后会自动写入本章节并更新 LaTeX 镜像。</p>
                    )}
                  </div>
                </>
              ) : (
                <p className="lf-empty">从左侧选择一章，查看论证合同并起草。</p>
              )}
            </main>

            <aside className="lf-audit">
              <div className="lf-audit-head">
                <h4>主编审计</h4>
                <button type="button" className="lf-btn" onClick={() => void runAudit()} disabled={busy !== ''}>
                  {busy === 'audit' ? '审计中…' : '重新审计'}
                </button>
              </div>
              {audit ? (
                <>
                  <p className="lf-audit-summary">{audit.summary}</p>
                  <div className="lf-findings">
                    {audit.findings.length ? (
                      audit.findings.map((finding) => (
                        <article key={finding.id} className={`lf-finding lf-finding--${finding.severity}`}>
                          <span>{severityLabel(finding.severity)}</span>
                          <h5>{finding.title}</h5>
                          <p>{finding.detail}</p>
                          {finding.fix ? <small>改法：{finding.fix}</small> : null}
                        </article>
                      ))
                    ) : (
                      <p className="lf-empty">结构检查未发现明显问题；仍建议逐章核对证据。</p>
                    )}
                  </div>
                </>
              ) : (
                <p className="lf-empty">审计会检查缺章、篇幅、引用越界、无引用、跨章重复和中心缺口，并让 AI 主编只基于各章摘要判断全局逻辑。</p>
              )}
              <div className="lf-reset">
                <button type="button" className="lf-btn lf-btn--danger" onClick={() => setStatus({ ...status, plan: null })}>
                  重新规划架构
                </button>
                <small>不会删除已有章节；重新规划后可继续起草。</small>
              </div>
            </aside>
          </div>
        )}
      </section>
    </div>,
    document.body
  )
}
