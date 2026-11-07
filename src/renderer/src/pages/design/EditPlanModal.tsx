import { useEffect, useState } from 'react'
import { ArrowRight } from '@phosphor-icons/react'
import type { ExperimentPlan } from '@shared/types'
import { Modal } from '@/components/ui/Modal'
import { Button } from '@/components/ui/Button'
import { Field } from '@/components/ui/Field'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'

export function EditPlanModal({
  open,
  onOpenChange,
  plan,
  onSaved
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  plan: ExperimentPlan
  onSaved: (plan: ExperimentPlan) => void
}): React.JSX.Element {
  const [title, setTitle] = useState(plan.title)
  const [status, setStatus] = useState(plan.status)
  const [summary, setSummary] = useState(plan.summary)
  const [hypothesis, setHypothesis] = useState(plan.hypothesis)
  const [designType, setDesignType] = useState(plan.designType)
  const [analysisPlan, setAnalysisPlan] = useState(plan.analysisPlan.join('\n'))
  const [checklist, setChecklist] = useState(plan.checklist.join('\n'))
  const [sections, setSections] = useState(plan.sections)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  useEffect(() => {
    if (!open) return
    setTitle(plan.title)
    setStatus(plan.status)
    setSummary(plan.summary)
    setHypothesis(plan.hypothesis)
    setDesignType(plan.designType)
    setAnalysisPlan(plan.analysisPlan.join('\n'))
    setChecklist(plan.checklist.join('\n'))
    setSections(plan.sections.map((section) => ({ ...section })))
    setError('')
  }, [open, plan])

  const save = async (): Promise<void> => {
    if (!title.trim()) {
      setError('方案标题不能为空。')
      return
    }
    setBusy(true)
    try {
      const next: ExperimentPlan = {
        ...plan,
        title: title.trim(),
        status,
        summary,
        hypothesis,
        designType,
        analysisPlan: analysisPlan.split('\n').map((line) => line.trim()).filter(Boolean),
        checklist: checklist.split('\n').map((line) => line.trim()).filter(Boolean),
        sections,
        updatedAt: new Date().toISOString()
      }
      const saved = await getAPI().experiments.save(plan.projectId, next)
      onSaved(saved)
      toast.success('方案已更新。')
      onOpenChange(false)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Modal
      open={open}
      onOpenChange={onOpenChange}
      title="编辑实验方案"
      description="修改会直接写入本地方案。变量、组别与流程如需重构，建议重新生成后再精修。"
      size="wide"
      footer={
        <>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>取消</Button>
          <Button variant="primary" loading={busy} icon={<ArrowRight size={15} />} onClick={() => void save()}>
            保存方案
          </Button>
        </>
      }
    >
      <div className="stack" style={{ gap: 14 }}>
        <div className="field-row">
          <Field label="标题" error={error}>
            <input className="input" value={title} onChange={(e) => setTitle(e.currentTarget.value)} />
          </Field>
          <Field label="状态">
            <select className="select-native" value={status} onChange={(e) => setStatus(e.currentTarget.value as ExperimentPlan['status'])}>
              <option value="draft">草稿</option>
              <option value="reviewed">已审读</option>
              <option value="final">定稿</option>
            </select>
          </Field>
        </div>
        <Field label="设计类型">
          <input className="input" value={designType} onChange={(e) => setDesignType(e.currentTarget.value)} />
        </Field>
        <Field label="方案摘要">
          <textarea className="textarea" rows={3} value={summary} onChange={(e) => setSummary(e.currentTarget.value)} />
        </Field>
        <Field label="可检验假设">
          <textarea className="textarea" rows={3} value={hypothesis} onChange={(e) => setHypothesis(e.currentTarget.value)} />
        </Field>
        <div className="field-row">
          <Field label="分析计划" hint="每行一条。">
            <textarea className="textarea" rows={5} value={analysisPlan} onChange={(e) => setAnalysisPlan(e.currentTarget.value)} />
          </Field>
          <Field label="执行前核对清单" hint="每行一条。">
            <textarea className="textarea" rows={5} value={checklist} onChange={(e) => setChecklist(e.currentTarget.value)} />
          </Field>
        </div>
        <div className="rule-label">方案正文</div>
        {sections.map((section, index) => (
          <Field key={section.key || index} label={section.title || `章节 ${index + 1}`}>
            <textarea
              className="textarea"
              rows={4}
              value={section.content}
              onChange={(event) => {
                const next = [...sections]
                next[index] = { ...section, content: event.currentTarget.value }
                setSections(next)
              }}
            />
          </Field>
        ))}
      </div>
    </Modal>
  )
}
