import { useEffect, useState } from 'react'
import { ArrowRight, Trash } from '@phosphor-icons/react'
import type { Project, ProjectStage, ResearchType } from '@shared/types'
import {
  RESEARCH_TYPES,
  defaultSkippedStages,
  normalizeSkippedStages,
  researchTypePreset
} from '@shared/researchRoute'
import { Modal } from '@/components/ui/Modal'
import { Button } from '@/components/ui/Button'
import { Field, Switch } from '@/components/ui/Field'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { useAppStore } from '@/store/app'

const STAGE_OPTIONS: { value: ProjectStage; label: string }[] = [
  { value: 'question', label: '选题 · 还在收束问题' },
  { value: 'literature', label: '文献 · 正在检索与综合' },
  { value: 'design', label: '方案 · 设计与预注册' },
  { value: 'data', label: '数据 · 采集、清洗与分析' },
  { value: 'writing', label: '成稿 · 写作与审读' },
  { value: 'done', label: '完成 · 交付与归档' }
]

export function ProjectEditModal({
  open,
  onOpenChange,
  project,
  onSaved
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  project: Project
  onSaved: (project: Project) => void
}): React.JSX.Element {
  const removeProject = useAppStore((s) => s.removeProject)
  const [title, setTitle] = useState(project.title)
  const [field, setField] = useState(project.field)
  const [question, setQuestion] = useState(project.question)
  const [summary, setSummary] = useState(project.summary)
  const [stage, setStage] = useState<ProjectStage>(project.stage)
  const [researchType, setResearchType] = useState<ResearchType>(project.researchType)
  const [skipped, setSkipped] = useState<ProjectStage[]>(project.skippedStages ?? [])
  const [busy, setBusy] = useState(false)
  const [deleteArmed, setDeleteArmed] = useState(false)
  const [error, setError] = useState('')

  useEffect(() => {
    if (!open) return
    setTitle(project.title)
    setField(project.field)
    setQuestion(project.question)
    setSummary(project.summary)
    setStage(project.stage)
    setResearchType(project.researchType)
    setSkipped(project.skippedStages ?? [])
    setDeleteArmed(false)
    setError('')
  }, [open, project])

  const toggleStage = (stageKey: ProjectStage, enabled: boolean): void => {
    setSkipped((current) => {
      const next = current.filter((item) => item !== stageKey)
      return enabled ? next : normalizeSkippedStages([...next, stageKey])
    })
  }

  const save = async (): Promise<void> => {
    if (!title.trim()) {
      setError('课题名称不能为空。')
      return
    }
    setBusy(true)
    try {
      const updated = await getAPI().projects.update(project.id, {
        title,
        field,
        question,
        summary,
        stage,
        researchType,
        skippedStages: skipped
      })
      onSaved(updated)
      onOpenChange(false)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const remove = async (): Promise<void> => {
    if (!deleteArmed) {
      setDeleteArmed(true)
      return
    }
    setBusy(true)
    try {
      await getAPI().projects.remove(project.id)
      removeProject(project.id)
      toast.success('课题及其物证已删除。')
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
      title="课题设置"
      description="修改研究问题会改变 AI 的上下文；已有物证不会被清除。"
      footer={
        <>
          <Button
            variant={deleteArmed ? 'danger' : 'ghost'}
            icon={<Trash size={15} />}
            disabled={busy}
            onClick={() => void remove()}
          >
            {deleteArmed ? '再次点击确认删除' : '删除课题'}
          </Button>
          <div style={{ flex: 1 }} />
          <Button variant="ghost" onClick={() => onOpenChange(false)}>取消</Button>
          <Button
            variant="primary"
            loading={busy}
            icon={<ArrowRight size={15} />}
            onClick={() => void save()}
          >
            保存课题
          </Button>
        </>
      }
    >
      <div className="stack" style={{ gap: 15 }}>
        <Field label="课题名称" error={error}>
          <input className="input input--lg" value={title} onChange={(e) => setTitle(e.currentTarget.value)} />
        </Field>
        <div className="field-row">
          <Field label="学科领域">
            <input className="input" value={field} onChange={(e) => setField(e.currentTarget.value)} />
          </Field>
          <Field label="当前阶段">
            <select className="select-native" value={stage} onChange={(e) => setStage(e.currentTarget.value as ProjectStage)}>
              {STAGE_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>{option.label}</option>
              ))}
            </select>
          </Field>
        </div>
        <Field label="研究类型" hint={researchTypePreset(researchType).description}>
          <select
            className="select-native"
            value={researchType}
            onChange={(e) => {
              const next = e.currentTarget.value as ResearchType
              setResearchType(next)
              setSkipped(defaultSkippedStages(next))
            }}
          >
            {RESEARCH_TYPES.map((type) => (
              <option key={type.id} value={type.id}>{type.label} · {type.description}</option>
            ))}
          </select>
        </Field>
        <div className="panel panel--flat" style={{ padding: 12 }}>
          <div className="row" style={{ justifyContent: 'space-between', marginBottom: 8 }}>
            <span className="eyebrow">航线步骤 / ROUTE</span>
            <button
              type="button"
              className="link-btn"
              onClick={() => setSkipped(defaultSkippedStages(researchType))}
            >
              恢复该类型默认步骤
            </button>
          </div>
          <div className="stack" style={{ gap: 8 }}>
            <label className="row" style={{ justifyContent: 'space-between', gap: 12 }}>
              <span>
                <b style={{ fontSize: 12 }}>方案设计</b>
                <span className="hint" style={{ display: 'block' }}>
                  实验/实证方案、样本量与伦理。综述、二次分析可以关闭。
                </span>
              </span>
              <Switch
                checked={!skipped.includes('design')}
                onChange={(checked) => toggleStage('design', checked)}
                label="启用方案设计"
              />
            </label>
            <label className="row" style={{ justifyContent: 'space-between', gap: 12 }}>
              <span>
                <b style={{ fontSize: 12 }}>数据工作台</b>
                <span className="hint" style={{ display: 'block' }}>
                  导入原始数据、清洗与统计。纯文献/理论研究可以关闭。
                </span>
              </span>
              <Switch
                checked={!skipped.includes('data')}
                onChange={(checked) => toggleStage('data', checked)}
                label="启用数据工作台"
              />
            </label>
          </div>
          <div className="hint" style={{ marginTop: 8 }}>
            关闭的步骤会从研究航线、今日航务和下一行动作中隐藏，但页面仍可从左侧导航打开。
          </div>
        </div>
        <Field label="研究问题" hint="尽量写成可被证据回答的问题。">
          <textarea className="textarea" rows={4} value={question} onChange={(e) => setQuestion(e.currentTarget.value)} />
        </Field>
        <Field label="补充说明">
          <textarea className="textarea" rows={2} value={summary} onChange={(e) => setSummary(e.currentTarget.value)} />
        </Field>
        {deleteArmed ? (
          <div className="ob-warning">
            删除会级联移除该课题的文献、数据集、图表、文稿和笔记，且不可撤销。再次点击底部按钮确认。
          </div>
        ) : null}
      </div>
    </Modal>
  )
}
