import { useEffect, useRef, useState } from 'react'
import { Check, FileArrowUp, FileText, Trash, Warning } from '@phosphor-icons/react'
import type { PaperTemplate, PaperTemplatePlan, Project } from '@shared/types'
import type { ParsedTemplateFile } from '@shared/templates'
import { detectTemplateSlots } from '@shared/templates'
import { LATEX_TEMPLATES, builtinToPaperTemplate, type BuiltinLatexTemplate } from '@shared/latexTemplates'
import {
  buildRuleTemplatePlan,
  buildTemplatePlanMessages,
  parseTemplatePlan
} from '@shared/templatePlan'
import { getAPI, readableError } from '@/lib/api'
import { startAI } from '@/lib/ai'
import { parseTemplateFile } from '@/lib/templateImport'
import { Modal } from '@/components/ui/Modal'
import { Button } from '@/components/ui/Button'
import { toast } from '@/store/toast'
import { cx, formatDate } from '@/lib/format'
import { useAppStore } from '@/store/app'

interface TemplateModalProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  project: Project
  hasDraft: boolean
  onApply: (template: PaperTemplate, includeBody: boolean, plan: PaperTemplatePlan) => Promise<void>
}

const FORMAT_LABEL: Record<string, string> = { docx: 'Word', tex: 'LaTeX', typ: 'Typst', md: 'Markdown' }

export function TemplateModal({ open, onOpenChange, project, hasDraft, onApply }: TemplateModalProps): React.JSX.Element {
  const projectId = project.id
  const hasKey = useAppStore((state) => Boolean(state.settings?.ai.hasApiKey))
  const [saved, setSaved] = useState<PaperTemplate[]>([])
  const [loading, setLoading] = useState(false)
  const [busy, setBusy] = useState(false)
  const [planning, setPlanning] = useState(false)
  const [parsed, setParsed] = useState<ParsedTemplateFile | null>(null)
  const [selectedSaved, setSelectedSaved] = useState<PaperTemplate | null>(null)
  const [selectedBuiltin, setSelectedBuiltin] = useState<BuiltinLatexTemplate | null>(null)
  const [includeBody, setIncludeBody] = useState(false)
  const [error, setError] = useState('')
  const [deleteArmed, setDeleteArmed] = useState('')
  const fileRef = useRef<HTMLInputElement | null>(null)

  useEffect(() => {
    if (!open) return
    setError('')
    setLoading(true)
    getAPI()
      .templates.list(projectId)
      .then(setSaved)
      .catch((err) => setError(readableError(err)))
      .finally(() => setLoading(false))
  }, [open, projectId])

  const chooseFile = async (file: File | null): Promise<void> => {
    if (!file) return
    setBusy(true)
    setError('')
    try {
      const result = await parseTemplateFile(file)
      if (!result.sections.length) throw new Error('没有从文件中解析出章节或正文。')
      setParsed(result)
      setSelectedSaved(null)
      setSelectedBuiltin(null)
      setIncludeBody(false)
    } catch (err) {
      setError(readableError(err))
      setParsed(null)
    } finally {
      setBusy(false)
      if (fileRef.current) fileRef.current.value = ''
    }
  }

  const builtinTemplate = selectedBuiltin ? builtinToPaperTemplate(selectedBuiltin, projectId) : null
  const activeSections = builtinTemplate?.sections ?? selectedSaved?.sections ?? parsed?.sections ?? []
  const activeTitle = builtinTemplate?.title ?? selectedSaved?.title ?? parsed?.title ?? ''
  const activeFormat = builtinTemplate?.format ?? selectedSaved?.format ?? parsed?.format ?? ''
  const activeFile = builtinTemplate?.fileName ?? selectedSaved?.fileName ?? parsed?.fileName ?? ''
  const slots = activeSections.length ? detectTemplateSlots(activeSections) : []
  const warnings = parsed?.warnings ?? []

  const saveToLibrary = async (): Promise<PaperTemplate | null> => {
    if (selectedSaved) return selectedSaved
    if (!parsed) return null
    const stamp = new Date().toISOString()
    const template: PaperTemplate = {
      id: crypto.randomUUID(),
      projectId,
      name: parsed.title.slice(0, 100) || parsed.fileName,
      fileName: parsed.fileName,
      format: parsed.format,
      title: parsed.title,
      sections: parsed.sections,
      createdAt: stamp,
      updatedAt: stamp
    }
    const stored = await getAPI().templates.save(projectId, template)
    setSaved((current) => [stored, ...current.filter((item) => item.id !== stored.id)])
    setSelectedSaved(stored)
    setParsed(null)
    toast.success('模板已保存到本课题模板库。')
    return stored
  }

  const handleApply = async (): Promise<void> => {
    if (!activeSections.length) return
    setBusy(true)
    setError('')
    try {
      let template = selectedBuiltin ? builtinToPaperTemplate(selectedBuiltin, projectId) : selectedSaved
      if (!template) template = await saveToLibrary()
      if (!template) throw new Error('模板尚未解析完成。')

      setPlanning(true)
      const [papers, datasets, charts, analyses, experiments] = await Promise.all([
        getAPI().papers.list(projectId).catch(() => []),
        getAPI().datasets.list(projectId).catch(() => []),
        getAPI().charts.list(projectId).catch(() => []),
        getAPI().analyses.list(projectId).catch(() => []),
        getAPI().experiments.list(projectId).catch(() => [])
      ])
      const rulePlan = buildRuleTemplatePlan({
        template,
        project,
        papers,
        datasets,
        charts,
        analyses,
        experiments
      })
      let plan = rulePlan
      if (hasKey) {
        try {
          const handle = startAI({
            messages: buildTemplatePlanMessages({
              template,
              project,
              papers,
              datasets,
              charts,
              analyses,
              experiments,
              slots
            }),
            agentId: 'orchestrator',
            json: true,
            temperature: 0.2,
            maxTokens: 3600
          })
          const raw = await handle.promise
          plan = parseTemplatePlan(
            raw,
            rulePlan,
            new Set(charts.map((chart) => chart.id)),
            new Set(datasets.map((dataset) => dataset.id)),
            new Map(charts.map((chart) => [chart.id, chart.title]))
          )
          if (plan.source === 'rules') toast.info('AI 规划返回无法解析，已使用规则规划。')
        } catch (err) {
          toast.info(`AI 模板规划未完成，已使用规则规划：${readableError(err)}`)
        }
      }
      setPlanning(false)
      await onApply(template, includeBody, plan)
      onOpenChange(false)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setPlanning(false)
      setBusy(false)
    }
  }

  const remove = async (template: PaperTemplate): Promise<void> => {
    if (deleteArmed !== template.id) {
      setDeleteArmed(template.id)
      return
    }
    try {
      await getAPI().templates.remove(projectId, template.id)
      setSaved((current) => current.filter((item) => item.id !== template.id))
      if (selectedSaved?.id === template.id) setSelectedSaved(null)
      setDeleteArmed('')
      toast.success('模板已从课题库移除；已有文稿不会改变。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  return (
    <Modal
      open={open}
      onOpenChange={onOpenChange}
      title="论文模板"
      description="导入 Word、LaTeX、Typst 或 Markdown 模板。SciArk 提取标题层级与章节，不保存原始排版。"
      size="wide"
      footer={
        <>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>取消</Button>
          {parsed && !selectedSaved ? (
            <Button variant="ghost" disabled={busy} onClick={() => void saveToLibrary().catch((err) => setError(readableError(err)))}>
              仅保存到模板库
            </Button>
          ) : null}
          <Button
            variant="primary"
            loading={busy || planning}
            disabled={!activeSections.length}
            icon={hasDraft ? <Check size={14} /> : <FileText size={14} />}
            onClick={() => void handleApply()}
          >
            {planning
              ? 'Agent 正在识别章节与图表位…'
              : hasDraft
                ? '识别并按此模板写作'
                : '识别模板并建立文稿'}
          </Button>
        </>
      }
    >
      <div className="template-modal">
        <div className="template-import">
          <button type="button" className="template-drop" disabled={busy} onClick={() => fileRef.current?.click()}>
            {busy ? <span className="spinner" /> : <FileArrowUp size={22} />}
            <b>{busy ? '正在解析模板…' : '选择 .docx / .tex / .typ / .md 模板'}</b>
            <span>Word 读取标题样式与段落；LaTeX 读取章节与摘要；Typst 读取 `=` 标题；Markdown 读取 `#` 层级。</span>
          </button>
          <input
            ref={fileRef}
            type="file"
            accept=".docx,.tex,.typ,.md,.markdown"
            hidden
            onChange={(event) => void chooseFile(event.currentTarget.files?.[0] ?? null)}
          />
        </div>

        {error ? <div className="inline-error"><Warning size={13} /> {error}</div> : null}
        {warnings.length ? (
          <div className="inline-callout template-warning">
            <Warning size={13} />
            <span>{warnings.join(' ')}</span>
          </div>
        ) : null}

        <div className="builtin-latex">
          <div className="template-section-label">
            <span>内置期刊 LaTeX 模板</span>
            <span className="mono">{LATEX_TEMPLATES.length}</span>
          </div>
          <p className="builtin-latex__note">非官方类文件，仅提供 documentclass、常用宏包与章节骨架；投稿前请替换为目标期刊最新模板。</p>
          <div className="builtin-latex__grid">
            {LATEX_TEMPLATES.map((item) => (
              <button
                key={item.id}
                type="button"
                className={cx('builtin-latex__card', selectedBuiltin?.id === item.id && 'is-active')}
                onClick={() => {
                  setSelectedBuiltin(item)
                  setSelectedSaved(null)
                  setParsed(null)
                  setIncludeBody(false)
                  setError('')
                }}
              >
                <b>{item.name}</b>
                <span>{item.journal}</span>
                <span className="mono">{item.documentClass}</span>
              </button>
            ))}
          </div>
        </div>

        {saved.length ? (
          <div className="saved-templates">
            <div className="template-section-label">
              <span>已保存模板</span>
              <span className="mono">{saved.length}</span>
            </div>
            <div className="saved-template-list">
              {saved.map((template) => (
                <div key={template.id} className={cx('saved-template', selectedSaved?.id === template.id && 'is-active')}>
                  <button
                    type="button"
                    className="saved-template__main"
                    onClick={() => {
                      setSelectedSaved(template)
                      setSelectedBuiltin(null)
                      setParsed(null)
                      setIncludeBody(false)
                      setError('')
                    }}
                  >
                    <span className="saved-template__format mono">{FORMAT_LABEL[template.format] ?? template.format}</span>
                    <span className="saved-template__title">{template.name}</span>
                    <span className="saved-template__meta">{template.sections.length} 节 · {formatDate(template.updatedAt)}</span>
                  </button>
                  <button type="button" className={cx('saved-template__delete', deleteArmed === template.id && 'is-armed')} onClick={() => void remove(template)}>
                    <Trash size={12} /> {deleteArmed === template.id ? '确认' : ''}
                  </button>
                </div>
              ))}
            </div>
          </div>
        ) : null}

        {loading ? (
          <div className="data-loading" style={{ minHeight: 80 }}><span className="spinner" /><span>读取模板库…</span></div>
        ) : null}

        {activeSections.length ? (
          <div className="template-preview">
            <div className="template-preview__head">
              <div>
                <span className="eyebrow">TEMPLATE PREVIEW / 模板预览</span>
                <h3>{activeTitle || '未命名模板'}</h3>
                <span>{activeFile} · {FORMAT_LABEL[activeFormat] ?? activeFormat} · 已读取 {activeSections.length} 个章节 · {slots.length} 个图表位</span>
              </div>
              <span className={cx('tag', hasDraft ? 'tag--red' : 'tag--pine')}>{hasDraft ? '将合并到当前文稿' : '将建立新文稿'}</span>
            </div>
            <div className="template-sections">
              {activeSections.map((section, index) => (
                <div key={`${section.key}-${index}`} className="template-section">
                  <span className="template-section__index mono">{String(index + 1).padStart(2, '0')}</span>
                  <div>
                    <b>{section.title}</b>
                    <span>{section.content ? `${section.content.length.toLocaleString('zh-CN')} 字符示例正文` : '空章节'}</span>
                    {section.content ? <p>{section.content.replace(/\s+/g, ' ').slice(0, 130)}…</p> : null}
                  </div>
                </div>
              ))}
            </div>
            <label className="check template-include-check">
              <input type="checkbox" checked={includeBody} onChange={(event) => setIncludeBody(event.currentTarget.checked)} />
              <span>把模板中的示例正文带入文稿（当前文稿已有正文的章节不会被覆盖）</span>
            </label>
            {hasDraft ? (
              <p className="template-warning-note">
                严格模式：确认后章节数量、顺序与标题完全取自模板，不额外追加“原稿补充”或模板外章节。
                {hasKey ? ' Agent 会识别章节用途、可用材料与图表位并生成规划。' : ' 未连接 AI 时使用规则规划。'}
                标题匹配的章节保留现有正文；未匹配的旧正文与旧参考文献保存在应用前版本快照中，可从“版本”恢复。
              </p>
            ) : null}
          </div>
        ) : !loading && !error ? (
          <div className="template-empty">
            <FileText size={20} />
            <b>还没有选择模板。</b>
            <span>导入后会先预览章节结构，再决定是否应用。Word 模板的复杂排版不会写入文稿，只提取可编辑结构。</span>
          </div>
        ) : null}
      </div>
    </Modal>
  )
}
