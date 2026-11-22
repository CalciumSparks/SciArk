import { useCallback, useEffect, useState } from 'react'
import {
  ArrowClockwise,
  CheckCircle,
  GraduationCap,
  MagicWand,
  Trash,
  Warning
} from '@phosphor-icons/react'
import type { CampusPageProbeResult, CampusPageSchema } from '@shared/types'
import {
  CAMPUS_DATABASE_PLATFORMS,
  CAMPUS_PAGE_FIELDS,
  CAMPUS_PAGE_FIELD_LABEL
} from '@shared/campusRegistry'
import { CAMPUS_DATABASES } from '@shared/sources'
import { campusSearchLabel, normalizeCampusSearchSource } from '@shared/campusSearch'
import { useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'
import { LoadingRows } from '@/components/ui/Field'
import { cx, formatDate } from '@/lib/format'
import './campus-page-schemas.css'

const GENERATED_LABEL: Record<CampusPageSchema['generatedBy'], string> = {
  ai: 'AI 精炼',
  heuristic: '启发式',
  user: '手动保存'
}

function confidenceTier(confidence: number): 'high' | 'mid' | 'low' {
  if (confidence >= 0.7) return 'high'
  if (confidence >= 0.4) return 'mid'
  return 'low'
}

function confidenceLabel(confidence: number): string {
  const tier = confidenceTier(confidence)
  if (tier === 'high') return '高置信'
  if (tier === 'mid') return '中等置信'
  return '低置信'
}

function sourceLabel(value: string): string {
  if (!value) return '未识别来源'
  if (normalizeCampusSearchSource(value)) return campusSearchLabel(value)
  const index = CAMPUS_DATABASE_PLATFORMS.indexOf(value)
  if (index >= 0) return CAMPUS_DATABASES[index]?.name ?? value
  return value
}

function probeHint(message: string): string {
  if (/(未打开|没有.*(校园|窗口)|窗口.*(关闭|不存在)|not open|campus window|no window)/i.test(message)) {
    return '先点上方「打开校园通道」，在校园窗口打开数据库的检索结果页，再回到这里分析。'
  }
  if (/(api.?key|密钥|未配置|not configured|unauthorized|401)/i.test(message)) {
    return 'AI 引擎未配置或调用失败。可继续使用启发式结果；在「设置 → AI 引擎」填入 API Key 后重试可提高准确率。'
  }
  return '请确认校园窗口已打开目标数据库页面，并已完成学校统一身份认证。'
}

export function CampusPageSchemas(): React.JSX.Element {
  const settings = useAppStore((s) => s.settings)!
  const [schemas, setSchemas] = useState<CampusPageSchema[]>(settings.campus.pageSchemas ?? [])
  const [listLoading, setListLoading] = useState(true)
  const [listError, setListError] = useState('')
  const [probe, setProbe] = useState<CampusPageProbeResult | null>(null)
  const [probeError, setProbeError] = useState('')
  const [analyzing, setAnalyzing] = useState(false)
  const [saving, setSaving] = useState(false)
  const [savedId, setSavedId] = useState('')
  const [deletingId, setDeletingId] = useState('')
  const [deleteArmed, setDeleteArmed] = useState('')

  const loadSchemas = useCallback(async (): Promise<void> => {
    setListLoading(true)
    setListError('')
    try {
      setSchemas(await getAPI().campus.pageSchemas())
    } catch (error) {
      setListError(readableError(error))
    } finally {
      setListLoading(false)
    }
  }, [])

  useEffect(() => {
    void loadSchemas()
  }, [loadSchemas])

  const analyze = async (): Promise<void> => {
    setAnalyzing(true)
    setProbeError('')
    setSavedId('')
    try {
      setProbe(await getAPI().campus.probePage({ useAI: true }))
    } catch (error) {
      setProbe(null)
      setProbeError(readableError(error))
    } finally {
      setAnalyzing(false)
    }
  }

  const save = async (): Promise<void> => {
    const proposed = probe?.proposed
    if (!proposed) return
    setSaving(true)
    try {
      const payload: CampusPageSchema = {
        ...proposed,
        school: proposed.school || settings.campus.school?.name || ''
      }
      setSchemas(await getAPI().campus.savePageSchema(payload))
      setSavedId(proposed.id)
      toast.success('页面适配规则已保存，后续导入会优先使用它。')
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setSaving(false)
    }
  }

  const remove = async (id: string): Promise<void> => {
    if (deleteArmed !== id) {
      setDeleteArmed(id)
      return
    }
    setDeletingId(id)
    try {
      setSchemas(await getAPI().campus.deletePageSchema(id))
      setDeleteArmed('')
      if (savedId === id) setSavedId('')
      toast.info('已删除这条页面适配规则。')
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setDeletingId('')
    }
  }

  const proposed = probe?.proposed ?? null
  const tier = proposed ? confidenceTier(proposed.confidence) : 'low'
  const detectedSource = probe ? sourceLabel(probe.probe.source) : ''

  return (
    <details className="campus-page-schemas">
      <summary>
        <span className="campus-page-schemas__summary">
          <MagicWand size={14} />
          <b>校园页面结构适配</b>
          <span className="campus-page-schemas__tag">Gate M4</span>
        </span>
        <span className="campus-page-schemas__meta mono">
          {schemas.length > 0 ? `${schemas.length} 条规则` : '启发式 / AI'}
        </span>
      </summary>

      <div className="campus-page-schemas__body">
        <p className="campus-page-schemas__intro">
          打开校园窗口里的数据库检索结果页，SciArk 会探测页面结构并生成提取规则。保存后，Gate M4 会优先用这条规则解析检索结果；页面改版后重新分析即可。
        </p>

        <ul className="campus-page-schemas__guide">
          <li>先在校园窗口中登录学校 WebVPN，并打开数据库的检索结果页。</li>
          <li>若提示未打开校园窗口，请先点上方「打开校园通道」，并让校园窗口停留在目标页面。</li>
          <li>未配置 AI Key 时仍会生成启发式规则，但字段识别可能不完整。</li>
          <li>规则按来源匹配；学校或数据库改版后，请重新分析并保存。</li>
        </ul>

        <div className="campus-page-schemas__actions">
          <Button
            size="sm"
            variant="primary"
            loading={analyzing}
            icon={<MagicWand size={13} />}
            onClick={() => void analyze()}
          >
            {analyzing ? '正在分析…' : '分析当前校园页'}
          </Button>
          {proposed ? (
            <Button
              size="sm"
              loading={saving}
              disabled={savedId === proposed.id}
              icon={<CheckCircle size={13} />}
              onClick={() => void save()}
            >
              {savedId === proposed.id ? '已保存' : '保存为适配规则'}
            </Button>
          ) : null}
          {!settings.ai.hasApiKey ? (
            <span className="campus-page-schemas__ai-note">未配置 AI Key：本次分析会退回启发式规则</span>
          ) : null}
        </div>

        {probeError ? (
          <div className="inline-error campus-page-schemas__error">
            <span>
              <Warning size={13} /> {probeError}
            </span>
            <Button size="sm" variant="ghost" icon={<ArrowClockwise size={12} />} onClick={() => void analyze()}>
              重试
            </Button>
            <p className="campus-page-schemas__hint">{probeHint(probeError)}</p>
          </div>
        ) : null}

        {probe ? (
          <div className="campus-schema-result">
            {probe.probe.url ? (
              <>
                <div className="campus-schema-result__head">
                  <div className="campus-schema-result__page">
                    <span className="eyebrow">PAGE PROBE / 当前校园页</span>
                    <b>{probe.probe.title || '未命名页面'}</b>
                    <small className="mono" title={probe.probe.url || undefined}>
                      {probe.probe.url}
                    </small>
                  </div>
                  <div className="campus-schema-result__counts">
                    <span>
                      <b className="mono">{probe.probe.forms.length}</b> 个表单
                    </span>
                    <span>
                      <b className="mono">{probe.probe.candidates.length}</b> 个候选条目块
                    </span>
                  </div>
                </div>

                <div className="campus-schema-flags">
                  <span className={cx('campus-schema-flag', probe.probe.loginWall ? 'is-warn' : 'is-ok')}>
                    {probe.probe.loginWall ? '检测到登录墙' : '未检测到登录墙'}
                  </span>
                  <span className={cx('campus-schema-flag', probe.probe.captcha ? 'is-warn' : 'is-ok')}>
                    {probe.probe.captcha ? '页面含验证码' : '未见验证码'}
                  </span>
                  <span className="campus-schema-flag">{detectedSource}</span>
                  {settings.campus.school ? (
                    <span className="campus-schema-flag">
                      <GraduationCap size={11} /> {settings.campus.school.name}
                    </span>
                  ) : null}
                  <span className="campus-schema-flag mono">{formatDate(probe.probe.capturedAt, true)}</span>
                </div>
              </>
            ) : null}

            {probe.probe.loginWall ? (
              <div className="campus-schema-alert">
                <Warning size={13} />
                <span>页面看起来是登录页：先在校园窗口完成学校统一身份认证，再打开检索结果页并重新分析。</span>
              </div>
            ) : null}
            {probe.probe.captcha ? (
              <div className="campus-schema-alert">
                <Warning size={13} />
                <span>页面包含验证码或人机验证，自动提取可能失败；请先在校园窗口中手动完成验证再分析。</span>
              </div>
            ) : null}
            {probe.warning ? (
              <div className="campus-schema-alert">
                <Warning size={13} />
                <span>{probe.warning}</span>
              </div>
            ) : null}

            {probe.probe.candidates.length > 0 ? (
              <details className="campus-schema-candidates">
                <summary>候选结果条目结构 · {probe.probe.candidates.length}</summary>
                <ul>
                  {probe.probe.candidates.slice(0, 6).map((candidate) => (
                    <li key={candidate.selector}>
                      <code className="mono">{candidate.selector}</code>
                      <span className="mono">{candidate.count} 条</span>
                      {candidate.sampleTitles.length > 0 ? (
                        <small>{candidate.sampleTitles.slice(0, 2).join(' / ')}</small>
                      ) : null}
                    </li>
                  ))}
                </ul>
              </details>
            ) : null}

            {proposed ? (
              <div className="campus-schema-proposed">
                <div className="campus-schema-proposed__head">
                  <h5>建议的提取规则</h5>
                  <span className={cx('campus-schema-confidence', `is-${tier}`)}>
                    {confidenceLabel(proposed.confidence)} · {Math.round(proposed.confidence * 100)}%
                  </span>
                </div>
                <ul className="campus-schema-fields">
                  {CAMPUS_PAGE_FIELDS.map((field) => {
                    const value = proposed[field]
                    return (
                      <li key={field} className={cx(!value && 'is-missing')}>
                        <span className="campus-schema-fields__label">{CAMPUS_PAGE_FIELD_LABEL[field]}</span>
                        <code
                          className="mono"
                          title={value ? `整体置信度 ${Math.round(proposed.confidence * 100)}%，建议人工核对关键字段` : undefined}
                        >
                          {value || '未识别'}
                        </code>
                        <span className={cx('campus-schema-field-badge', value ? `is-${tier}` : 'is-missing')}>
                          {value ? '已推断' : '待补全'}
                        </span>
                      </li>
                    )
                  })}
                </ul>
                {proposed.generatedBy === 'heuristic' ? (
                  <p className="campus-schema-note">
                    <Warning size={12} /> 这是启发式结果（未调用 AI）：选择器仅为结构猜测，保存前请核对「检索框」「结果条目」「标题」等关键字段，或配置 AI Key 后重新分析。
                  </p>
                ) : (
                  <p className="campus-schema-note">
                    <CheckCircle size={12} /> 由 {proposed.aiModel || 'AI 引擎'} 精炼；仍建议在首次导入时抽查标题与作者字段。
                  </p>
                )}
                {proposed.notes ? <p className="campus-schema-note">{proposed.notes}</p> : null}
              </div>
            ) : (
              <p className="hint">没有生成可用的提取规则。请确认当前页面是数据库检索结果页，而不是登录页或数据库首页。</p>
            )}
          </div>
        ) : null}

        <div className="campus-schema-saved">
          <div className="campus-schema-saved__head">
            <h5>已保存的适配规则 · {schemas.length}</h5>
            <Button
              size="sm"
              variant="ghost"
              loading={listLoading}
              icon={<ArrowClockwise size={12} />}
              onClick={() => void loadSchemas()}
            >
              刷新
            </Button>
          </div>

          {listError ? (
            <div className="inline-error campus-page-schemas__error">
              <span>
                <Warning size={13} /> 适配规则读取失败：{listError}
              </span>
              <Button size="sm" variant="ghost" onClick={() => void loadSchemas()}>
                重试
              </Button>
            </div>
          ) : null}

          {listLoading && schemas.length === 0 ? (
            <LoadingRows count={2} />
          ) : schemas.length > 0 ? (
            <ul className="campus-schema-list">
              {schemas.map((schema) => (
                <li key={schema.id}>
                  <div className="campus-schema-list__main">
                    <b>
                      {schema.school || '未记录学校'} · {sourceLabel(schema.source)}
                    </b>
                    <span className="campus-schema-list__url mono" title={schema.url || undefined}>
                      {schema.url || '未记录 URL'}
                    </span>
                    <span className="campus-schema-list__meta">
                      <span className={cx('campus-schema-list__origin', schema.generatedBy === 'heuristic' && 'is-heuristic')}>
                        {GENERATED_LABEL[schema.generatedBy]}
                      </span>
                      <span>置信度 {Math.round((schema.confidence || 0) * 100)}%</span>
                      <span>{formatDate(schema.capturedAt, true)}</span>
                    </span>
                  </div>
                  <Button
                    size="sm"
                    variant={deleteArmed === schema.id ? 'danger' : 'ghost'}
                    loading={deletingId === schema.id}
                    icon={deleteArmed === schema.id ? <Warning size={12} /> : <Trash size={12} />}
                    onClick={() => void remove(schema.id)}
                  >
                    {deleteArmed === schema.id ? '确认删除' : '删除'}
                  </Button>
                </li>
              ))}
            </ul>
          ) : (
            <p className="hint">还没有保存的页面适配规则。分析当前校园页后保存，Gate M4 就能稳定提取结果条目。</p>
          )}
        </div>
      </div>
    </details>
  )
}
