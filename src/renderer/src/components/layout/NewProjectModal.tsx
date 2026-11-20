import { useEffect, useState } from 'react'
import { ArrowRight, Flask, Sparkle } from '@phosphor-icons/react'
import type { Project, ProjectStage, ResearchType } from '@shared/types'
import { RESEARCH_TYPES, researchTypePreset } from '@shared/researchRoute'
import { Modal } from '@/components/ui/Modal'
import { Button } from '@/components/ui/Button'
import { Field } from '@/components/ui/Field'
import { useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'

export function NewProjectModal(): React.JSX.Element {
  const open = useAppStore((s) => s.newProjectOpen)
  const setOpen = useAppStore((s) => s.setNewProjectOpen)
  const addProject = useAppStore((s) => s.addProject)
  const [title, setTitle] = useState('')
  const [field, setField] = useState('')
  const [question, setQuestion] = useState('')
  const [summary, setSummary] = useState('')
  const [stage, setStage] = useState<ProjectStage>('literature')
  const [researchType, setResearchType] = useState<ResearchType>('empirical')
  const [parentDir, setParentDir] = useState('')
  const [adoptExisting, setAdoptExisting] = useState(false)
  const [busy, setBusy] = useState(false)
  const [demoBusy, setDemoBusy] = useState(false)
  const [error, setError] = useState('')

  useEffect(() => {
    if (open) {
      setTitle('')
      setField('')
      setQuestion('')
      setSummary('')
      setStage('literature')
      setResearchType('empirical')
      setParentDir('')
      setAdoptExisting(false)
      setError('')
      setBusy(false)
      setDemoBusy(false)
    }
  }, [open])

  const create = async (): Promise<void> => {
    if (!title.trim()) {
      setError('先给这条研究航线起一个名字。')
      return
    }
    setBusy(true)
    setError('')
    try {
      let project: Project = await getAPI().projects.create({
        title,
        field,
        question,
        summary,
        researchType,
        ...(parentDir ? { parentDir, adoptExisting } : {})
      })
      if (stage !== project.stage) project = await getAPI().projects.update(project.id, { stage })
      addProject(project)
      toast.success('研究课题已建立，航图已准备好。')
      setOpen(false)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const createDemo = async (): Promise<void> => {
    setDemoBusy(true)
    setError('')
    try {
      const { project } = await getAPI().projects.createDemo()
      addProject(project)
      toast.success('演示课题已载入。所有合成数据均已在项目说明中标注。')
      setOpen(false)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setDemoBusy(false)
    }
  }

  return (
    <Modal
      open={open}
      onOpenChange={setOpen}
      title="建立一条新的研究航线"
      description="课题名称与研究问题会成为 AI 的上下文边界。之后可以随时修改。"
      footer={
        <>
          <Button
            variant="ghost"
            loading={demoBusy}
            disabled={busy}
            icon={<Sparkle size={15} />}
            onClick={() => void createDemo()}
          >
            先载入演示课题
          </Button>
          <Button variant="ghost" onClick={() => setOpen(false)}>取消</Button>
          <Button
            variant="primary"
            loading={busy}
            disabled={demoBusy || !title.trim()}
            iconRight={<ArrowRight size={15} />}
            onClick={() => void create()}
          >
            建立课题
          </Button>
        </>
      }
    >
      <div className="stack" style={{ gap: 15 }}>
        <Field label="课题名称" error={error} htmlFor="new-project-title">
          <input
            id="new-project-title"
            className="input input--lg"
            placeholder="例如：睡眠限制对大学生抑制控制的影响"
            value={title}
            maxLength={120}
            autoFocus
            onChange={(event) => setTitle(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && !event.shiftKey) void create()
            }}
          />
        </Field>
        <div className="field-row">
          <Field label="研究类型" htmlFor="new-project-type" hint={researchTypePreset(researchType).description}>
            <select
              id="new-project-type"
              className="select-native"
              value={researchType}
              onChange={(event) => setResearchType(event.currentTarget.value as ResearchType)}
            >
              {RESEARCH_TYPES.map((type) => (
                <option key={type.id} value={type.id}>{type.label} · {type.short}</option>
              ))}
            </select>
          </Field>
          <Field label="当前阶段" htmlFor="new-project-stage">
            <select
              id="new-project-stage"
              className="select-native"
              value={stage}
              onChange={(event) => setStage(event.currentTarget.value as ProjectStage)}
            >
              <option value="question">还在形成问题</option>
              <option value="literature">正在做文献</option>
              <option value="design">已有初步方案</option>
              <option value="data">已有数据</option>
              <option value="writing">正在写稿</option>
            </select>
          </Field>
        </div>
        <div className="field-row">
          <Field label="学科领域" htmlFor="new-project-field">
            <input
              id="new-project-field"
              className="input"
              placeholder="认知心理学 / 材料科学 / …"
              value={field}
              onChange={(event) => setField(event.currentTarget.value)}
            />
          </Field>
        </div>
        <Field
          label="课题文件夹（可选）"
          hint="课题以文件夹保存：不选位置时默认创建到「文档 / SciArk Projects」。若同名文件夹已存在，可勾选“使用已有文件夹”，保留其中 PDF 后再建课题。"
        >
          <div className="row" style={{ gap: 8 }}>
            <input className="input" readOnly value={parentDir} placeholder="不创建文件夹，仅保存在 SciArk 数据库" />
            <Button
              size="sm"
              onClick={() => {
                void getAPI()
                  .app.chooseDirectory()
                  .then((dir) => {
                    if (dir) setParentDir(dir)
                  })
                  .catch((error) => setError(readableError(error)))
              }}
            >
              选择位置…
            </Button>
            {parentDir ? (
              <Button size="sm" variant="ghost" onClick={() => setParentDir('')}>清除</Button>
            ) : null}
          </div>
          {parentDir ? (
            <label className="row" style={{ gap: 7, marginTop: 8, fontSize: 12, cursor: 'pointer' }}>
              <input
                type="checkbox"
                checked={adoptExisting}
                onChange={(event) => setAdoptExisting(event.currentTarget.checked)}
              />
              使用同名已有文件夹（保留里面的 PDF 和资料）
            </label>
          ) : null}
        </Field>
        <Field label="研究问题" hint="尽量写成可被证据回答的问题；不确定也没关系，可以之后在方案设计里收敛。">
          <textarea
            className="textarea"
            rows={4}
            placeholder="谁 / 在什么条件下 / 哪些变量之间 / 有什么关系？"
            value={question}
            onChange={(event) => setQuestion(event.currentTarget.value)}
          />
        </Field>
        <Field label="补充说明" hint="研究背景、限制、可用数据或导师要求。">
          <textarea
            className="textarea"
            rows={2}
            placeholder="例如：现有问卷数据 120 份；希望在 3 个月内完成初稿。"
            value={summary}
            onChange={(event) => setSummary(event.currentTarget.value)}
          />
        </Field>
        <div className="panel panel--flat" style={{ padding: 11, display: 'flex', gap: 9 }}>
          <Flask size={17} style={{ color: 'var(--pine)', flex: '0 0 auto', marginTop: 1 }} />
          <div className="hint">
            演示课题包含 10 篇真实公开题录、一份合成的 48 人数据集和一个可编辑方案，适合第一次体验完整流程。合成数据不会用于真实研究。
          </div>
        </div>
      </div>
    </Modal>
  )
}
