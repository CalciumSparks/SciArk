import { ArrowRight, ChatCircleText, ImageSquare, Table, Warning } from '@phosphor-icons/react'
import type { PaperTemplatePlan } from '@shared/types'
import { Modal } from '@/components/ui/Modal'
import { Button } from '@/components/ui/Button'
import { cx } from '@/lib/format'
import { FIGURE_DEFAULT_COLORS, FIGURE_RULES } from '@shared/figureSkill'

interface TemplatePlanModalProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  plan: PaperTemplatePlan
  onInsertSlots: () => void
}

export function TemplatePlanModal({ open, onOpenChange, plan, onInsertSlots }: TemplatePlanModalProps): React.JSX.Element {
  return (
    <Modal
      open={open}
      onOpenChange={onOpenChange}
      title="论文结构规划"
      description="Agent 严格按模板保留章节数量、顺序与标题，并识别项目材料与图表位。逐节撰写时会自动使用这份规划。"
      size="wide"
      footer={
        <>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>关闭</Button>
          {plan.figureSlots.length ? (
            <Button
              variant="primary"
              icon={<ImageSquare size={14} />}
              onClick={() => {
                onInsertSlots()
                onOpenChange(false)
              }}
            >
              把图表位插入文稿
            </Button>
          ) : null}
        </>
      }
    >
      <div className="template-plan">
        <div className="template-plan__summary">
          <span className={cx('tag', plan.source === 'agent' ? 'tag--pine' : '')}>{plan.source === 'agent' ? 'AGENT PLAN' : 'RULE PLAN'}</span>
          <p>{plan.summary}</p>
        </div>

        <div className="template-plan__section">
          <div className="template-section-label"><span>章节与用途</span><span className="mono">{plan.sections.length}</span></div>
          <div className="template-plan-sections">
            {plan.sections.map((section, index) => {
              const slots = plan.figureSlots.filter((slot) => slot.sectionKey === section.key)
              return (
                <div key={section.key} className="template-plan-section">
                  <span className="template-plan-section__index mono">{String(index + 1).padStart(2, '0')}</span>
                  <div className="template-plan-section__body">
                    <b>{section.title}</b>
                    <p>{section.purpose}</p>
                    <span className="template-plan-section__evidence"><ChatCircleText size={11} /> 使用：{section.evidenceHint}</span>
                    {slots.length ? (
                      <div className="template-plan-slots">
                        {slots.map((slot) => (
                          <span key={slot.id} className={cx('template-plan-slot', slot.chartId ? 'is-mapped' : '')}>
                            {slot.kind === 'figure' ? <ImageSquare size={11} /> : <Table size={11} />}
                            {slot.caption || slot.marker}
                            {slot.chartTitle ? ` · ${slot.chartTitle}` : slot.chartType ? ` · ${slot.chartType}` : ''}
                          </span>
                        ))}
                      </div>
                    ) : null}
                  </div>
                </div>
              )
            })}
          </div>
        </div>

        {plan.figureSlots.length ? (
          <div className="template-plan__section">
            <div className="template-section-label"><span>图表排布</span><span className="mono">{plan.figureSlots.length}</span></div>
            <div className="template-plan-charts">
              {plan.figureSlots.map((slot) => (
                <div key={slot.id} className="template-plan-chart">
                  <div>
                    <b>{slot.caption || slot.marker}</b>
                    <span>{slot.sectionTitle} · {slot.kind === 'figure' ? '图' : '表'}</span>
                  </div>
                  <div className="template-plan-chart__mapping">
                    {slot.chartTitle ? <span className="tag tag--pine">{slot.chartTitle}</span> : <span className="tag">待补图表</span>}
                    {slot.chartType ? <span className="mono">{slot.chartType}</span> : null}
                  </div>
                  {slot.note ? <p><Warning size={11} /> {slot.note}</p> : null}
                </div>
              ))}
            </div>
          </div>
        ) : null}

        <div className="template-plan__section">
          <div className="template-section-label"><span>图表规范 · scientific-figure-making</span><span className="mono">300 dpi</span></div>
          <div className="template-plan-figure-skill">
            <div className="template-plan-figure-skill__palette">
              {FIGURE_DEFAULT_COLORS.map((color) => <span key={color} style={{ background: color }} title={color} />)}
            </div>
            <ul>
              {FIGURE_RULES.slice(0, 3).map((rule) => <li key={rule}>{rule}</li>)}
            </ul>
            <p>图表工坊已内置同款模板与 SVG / 300dpi 导出；论文模板的图表位会自动继承这些规则。</p>
          </div>
        </div>

        <div className="template-plan__section">
          <div className="template-section-label"><span>写作规则</span><span className="mono">{plan.writingRules.length}</span></div>
          <ul className="template-plan-rules">
            {plan.writingRules.map((rule) => <li key={rule}>{rule}</li>)}
          </ul>
        </div>

        <div className="template-plan__foot">
          <ArrowRight size={13} />
          <span>在写作舱选择任意章节，点击“从项目起草本节”，Agent 会带着本规划撰写并插入图表位说明。</span>
        </div>
      </div>
    </Modal>
  )
}

