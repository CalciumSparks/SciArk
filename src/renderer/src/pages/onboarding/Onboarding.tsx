import { useEffect, useMemo, useState } from 'react'
import {
  ArrowLeft,
  ArrowRight,
  Check,
  CheckCircle,
  Eye,
  EyeSlash,
  GraduationCap,
  LockKey,
  Plug,
  Sparkle,
  Warning
} from '@phosphor-icons/react'
import type { AIProviderSettings, LiteratureSourceId, Project, ResearchType, UserProfile } from '@shared/types'
import { LITERATURE_SOURCES } from '@shared/sources'
import { RESEARCH_TYPES, researchTypePreset } from '@shared/researchRoute'
import { useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { TitleBar } from '@/components/layout/TitleBar'
import { Button } from '@/components/ui/Button'
import { Field, Switch } from '@/components/ui/Field'
import { LogoMark, Compass } from '@/components/brand/Logo'
import { openCampus } from '@/components/layout/Sidebar'
import { cx } from '@/lib/format'

const STEPS = [
  { index: '01', title: '研究身份', sub: '谁在使用这张航图', en: 'IDENTITY' },
  { index: '02', title: 'AI 引擎', sub: '让研究角色开始工作', en: 'ENGINE' },
  { index: '03', title: '文献通道', sub: '免费来源与校园订阅', en: 'SOURCES' },
  { index: '04', title: '第一个课题', sub: '给航行一个具体问题', en: 'PROJECT' },
  { index: '05', title: '准备启航', sub: '检查装备与数据边界', en: 'DEPARTURE' }
]

const ROLES = ['本科生', '研究生', '博士生', '青年教师', '研究员', '其他']

export function Onboarding(): React.JSX.Element {
  const settings = useAppStore((s) => s.settings)!
  const setSettings = useAppStore((s) => s.setSettings)
  const addProject = useAppStore((s) => s.addProject)
  const [step, setStep] = useState(0)
  const [profile, setProfile] = useState<UserProfile>({
    name: settings.profile.name || '',
    role: settings.profile.role || '研究生',
    field: settings.profile.field || '',
    institution: settings.profile.institution || ''
  })
  const [provider, setProvider] = useState<AIProviderSettings['provider']>(settings.ai.provider)
  const [baseUrl, setBaseUrl] = useState(settings.ai.baseUrl)
  const [model, setModel] = useState(settings.ai.model)
  const [apiKey, setApiKey] = useState('')
  const [showKey, setShowKey] = useState(false)
  const [hasSavedKey, setHasSavedKey] = useState(settings.ai.hasApiKey)
  const [sourceIds, setSourceIds] = useState<LiteratureSourceId[]>(settings.literature.enabledSources)
  const [email, setEmail] = useState(settings.literature.contactEmail)
  const [s2Key, setS2Key] = useState('')
  const [openOnly, setOpenOnly] = useState(settings.literature.defaultOpenAccessOnly)
  const [mode, setMode] = useState<'demo' | 'blank'>('demo')
  const [title, setTitle] = useState('')
  const [question, setQuestion] = useState('')
  const [field, setField] = useState('')
  const [stage, setStage] = useState<'question' | 'literature' | 'design' | 'data' | 'writing'>('literature')
  const [researchType, setResearchType] = useState<ResearchType>('empirical')
  const [aiBusy, setAiBusy] = useState(false)
  const [aiStatus, setAiStatus] = useState<{ ok: boolean; message: string } | null>(
    settings.ai.hasApiKey ? { ok: true, message: '已保存过 API Key，可重新测试。' } : null
  )
  const [finishBusy, setFinishBusy] = useState(false)
  const [error, setError] = useState('')

  useEffect(() => {
    if (step === 1 && provider === 'openai-compatible' && (!baseUrl || baseUrl.includes('deepseek'))) {
      setBaseUrl('')
      setModel('')
    }
  }, [provider, step, baseUrl, model])

  const canContinue = useMemo(() => {
    if (step === 3) {
      if (mode === 'demo') return true
      return title.trim().length > 0
    }
    if (step === 2) return sourceIds.length > 0
    return true
  }, [step, mode, title, sourceIds])

  const saveAISettings = async (): Promise<void> => {
    setAiBusy(true)
    setError('')
    setAiStatus(null)
    try {
      const next = await getAPI().settings.save({
        ai: {
          provider,
          baseUrl: baseUrl.trim(),
          model: model.trim(),
          ...(apiKey.trim() ? { apiKey: apiKey.trim() } : {})
        }
      })
      setSettings(next)
      setHasSavedKey(next.ai.hasApiKey)
      if (!next.ai.hasApiKey) {
        setAiStatus({ ok: false, message: '还没有可用的 API Key。可以先跳过，稍后在设置中连接。' })
      } else {
        const result = await getAPI().settings.testAI()
        setAiStatus({ ok: result.ok, message: result.ok ? `连接成功 · ${result.latencyMs ?? 0} ms · ${result.model ?? next.ai.model}` : result.message })
        if (result.ok) toast.success('AI 引擎已就绪。')
      }
    } catch (err) {
      setError(readableError(err))
    } finally {
      setAiBusy(false)
    }
  }

  const goNext = async (): Promise<void> => {
    setError('')
    if (step === 0) {
      try {
        const next = await getAPI().settings.save({ profile })
        setSettings(next)
      } catch (err) {
        setError(readableError(err))
        return
      }
      setStep(1)
      return
    }
    if (step === 1) {
      if (apiKey.trim() || hasSavedKey) {
        try {
          const next = await getAPI().settings.save({
            ai: {
              provider,
              baseUrl: baseUrl.trim(),
              model: model.trim(),
              ...(apiKey.trim() ? { apiKey: apiKey.trim() } : {})
            }
          })
          setSettings(next)
          setHasSavedKey(next.ai.hasApiKey)
        } catch (err) {
          setError(readableError(err))
          return
        }
      }
      setStep(2)
      return
    }
    if (step === 2) {
      if (!sourceIds.length) {
        setError('至少保留一个文献来源，才能检索题录。')
        return
      }
      try {
        const next = await getAPI().settings.save({
          literature: {
            enabledSources: sourceIds,
            contactEmail: email.trim(),
            defaultOpenAccessOnly: openOnly,
            ...(s2Key.trim() ? { semanticScholarApiKey: s2Key.trim() } : {})
          }
        })
        setSettings(next)
        setStep(3)
      } catch (err) {
        setError(readableError(err))
      }
      return
    }
    if (step === 3) {
      setStep(4)
    }
  }

  const finish = async (): Promise<void> => {
    if (finishBusy) return
    setFinishBusy(true)
    setError('')
    try {
      const nextSettings = await getAPI().settings.save({
        ai: {
          provider,
          baseUrl: baseUrl.trim(),
          model: model.trim(),
          ...(apiKey.trim() ? { apiKey: apiKey.trim() } : {})
        },
        literature: {
          enabledSources: sourceIds,
          contactEmail: email.trim(),
          defaultOpenAccessOnly: openOnly,
          ...(s2Key.trim() ? { semanticScholarApiKey: s2Key.trim() } : {})
        }
      })
      setSettings(nextSettings)
      let createdProject: Project | null = null
      if (mode === 'demo') {
        const { project } = await getAPI().projects.createDemo()
        createdProject = project
      } else {
        createdProject = await getAPI().projects.create({
          title: title.trim(),
          field: field.trim(),
          question: question.trim(),
          summary: question.trim(),
          researchType
        })
        if (stage !== createdProject.stage) {
          createdProject = await getAPI().projects.update(createdProject.id, { stage })
        }
      }
      const completed = await getAPI().settings.completeOnboarding(profile)
      if (createdProject) addProject(createdProject)
      setSettings(completed)
      toast.success('航图已就绪。先从一个真实的动作开始。')
    } catch (err) {
      setError(readableError(err))
    } finally {
      setFinishBusy(false)
    }
  }

  const skipAll = async (): Promise<void> => {
    try {
      const completed = await getAPI().settings.completeOnboarding(profile)
      setSettings(completed)
      toast.info('已跳过引导。你可以在设置里重新打开，或创建一个课题。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const toggleSource = (id: LiteratureSourceId): void => {
    setSourceIds((prev) => (prev.includes(id) ? prev.filter((s) => s !== id) : [...prev, id]))
  }

  return (
    <div className="app-shell onboarding-shell">
      <TitleBar />
      <div className="onboarding">
        <aside className="onboarding__aside">
          <div className="onboarding__grid" aria-hidden />
          <Compass size={96} darker />
          <div className="onboarding__aside-copy">
            <div className="eyebrow" style={{ color: 'rgba(242,239,230,.4)' }}>THE RESEARCH VESSEL / 2026</div>
            <h1 className="onboarding__headline">
              从问题到成稿，
              <br />
              沿着一条
              <br />
              可回看的航线。
            </h1>
            <p>
              智研方舟把文献、方案、数据、图表和文稿放进同一张研究航图。你是掌舵者，AI 是各司其职的船员。
            </p>
          </div>

          <div className="ob-progress">
            {STEPS.map((item, index) => (
              <div
                key={item.index}
                className={cx('ob-progress__item', index === step && 'is-current', index < step && 'is-done')}
              >
                <div className="ob-progress__marker">
                  <span className="ob-progress__number mono">{index < step ? <Check size={11} /> : item.index}</span>
                  {index < STEPS.length - 1 ? <span className="ob-progress__line" /> : null}
                </div>
                <div className="ob-progress__text">
                  <span className="ob-progress__title">{item.title}</span>
                  <span className="ob-progress__sub">{item.sub}</span>
                </div>
              </div>
            ))}
          </div>

          <div className="onboarding__aside-foot">
            <span className="status-dot" />
            <span>数据留在本机 · 免费来源优先 · 不绕过订阅</span>
          </div>
        </aside>

        <main className="onboarding__main">
          <div className="ob-main__top">
            <div className="eyebrow">
              STEP {String(step + 1).padStart(2, '0')} <span style={{ opacity: 0.35 }}>/ 05 ·</span> {STEPS[step].en}
            </div>
            <button type="button" className="ob-skip" onClick={() => void skipAll()}>
              跳过引导
            </button>
          </div>

          <div className="ob-content" key={step}>
            {step === 0 ? (
              <section>
                <div className="ob-step-label">身份与工作台</div>
                <h2 className="ob-title">先认识一下。</h2>
                <p className="ob-lede">
                  这些信息只用于调整语气与默认视图，不会上传到任何地方。名字可以留空。
                </p>
                <div className="ob-form">
                  <div className="field-row">
                    <Field label="怎么称呼你">
                      <input
                        className="input input--lg"
                        placeholder="例如：文宇"
                        value={profile.name}
                        maxLength={60}
                        onChange={(event) => setProfile({ ...profile, name: event.currentTarget.value })}
                      />
                    </Field>
                    <Field label="当前身份">
                      <select
                        className="select-native input--lg"
                        value={profile.role}
                        onChange={(event) => setProfile({ ...profile, role: event.currentTarget.value })}
                      >
                        {ROLES.map((role) => (
                          <option key={role} value={role}>{role}</option>
                        ))}
                      </select>
                    </Field>
                  </div>
                  <Field label="研究领域" hint="例如：认知心理学、生物医学、材料科学、计算机视觉。">
                    <input
                      className="input input--lg"
                      placeholder="你的主要研究领域"
                      value={profile.field}
                      onChange={(event) => setProfile({ ...profile, field: event.currentTarget.value })}
                    />
                  </Field>
                  <Field label="机构 / 实验室" hint="用于默认署名与校园通道语境。">
                    <input
                      className="input"
                      value={profile.institution}
                      placeholder="例如：某大学 · 某实验室"
                      onChange={(event) => setProfile({ ...profile, institution: event.currentTarget.value })}
                    />
                  </Field>
                </div>
                <div className="ob-note">
                  <LockKey size={16} />
                  <span>所有课题、文献和文稿都写入本机数据库。只有你点击运行的 AI 任务会向模型服务发送必要上下文。</span>
                </div>
              </section>
            ) : null}

            {step === 1 ? (
              <section>
                <div className="ob-step-label">AI 引擎</div>
                <h2 className="ob-title">给方舟装一台引擎。</h2>
                <p className="ob-lede">
                  连接你自己的模型 API。没有 Key 也可以继续使用文献检索、数据处理与图表，AI 角色会在配置后启用。
                </p>
                <div className="provider-choice">
                  <button
                    type="button"
                    className={cx('provider-card', provider === 'deepseek' && 'is-selected')}
                    onClick={() => {
                      setProvider('deepseek')
                      setBaseUrl('https://api.deepseek.com')
                      setModel('deepseek-chat')
                    }}
                  >
                    <span className="provider-card__mark">DS</span>
                    <span>
                      <b>DeepSeek</b>
                      <small>默认推荐 · 中文写作与推理</small>
                    </span>
                    {provider === 'deepseek' ? <CheckCircle size={17} weight="fill" /> : null}
                  </button>
                  <button
                    type="button"
                    className={cx('provider-card', provider === 'openai-compatible' && 'is-selected')}
                    onClick={() => setProvider('openai-compatible')}
                  >
                    <span className="provider-card__mark">API</span>
                    <span>
                      <b>OpenAI 兼容接口</b>
                      <small>自定义网关 / 本地模型</small>
                    </span>
                    {provider === 'openai-compatible' ? <CheckCircle size={17} weight="fill" /> : null}
                  </button>
                </div>
                <div className="ob-form">
                  <Field label="API Key" hint={hasSavedKey ? '已保存 Key。留空表示沿用现有 Key。' : '只保存在本机，由 Windows 凭据能力加密。'}>
                    <div className="input-wrap">
                      <input
                        className="input input--lg"
                        style={{ paddingRight: 44 }}
                        type={showKey ? 'text' : 'password'}
                        placeholder={hasSavedKey ? '已配置 · 输入新 Key 可覆盖' : 'sk-…'}
                        autoComplete="off"
                        value={apiKey}
                        onChange={(event) => setApiKey(event.currentTarget.value)}
                      />
                      <button
                        type="button"
                        className="input-wrap__action btn btn--ghost btn--icon"
                        onClick={() => setShowKey((v) => !v)}
                        aria-label={showKey ? '隐藏 Key' : '显示 Key'}
                      >
                        {showKey ? <EyeSlash size={16} /> : <Eye size={16} />}
                      </button>
                    </div>
                  </Field>
                  <div className="field-row">
                    <Field label="Base URL">
                      <input
                        className="input"
                        value={baseUrl}
                        placeholder="https://api.deepseek.com"
                        onChange={(event) => setBaseUrl(event.currentTarget.value)}
                      />
                    </Field>
                    <Field label="模型">
                      <input
                        className="input"
                        value={model}
                        placeholder="deepseek-chat"
                        onChange={(event) => setModel(event.currentTarget.value)}
                      />
                    </Field>
                  </div>
                </div>
                <div className="row" style={{ gap: 10, marginTop: 14 }}>
                  <Button
                    variant="default"
                    icon={<Plug size={15} />}
                    loading={aiBusy}
                    onClick={() => void saveAISettings()}
                  >
                    保存并测试连接
                  </Button>
                  {aiStatus ? (
                    <span className={cx('test-status', aiStatus.ok ? 'is-ok' : 'is-bad')}>
                      {aiStatus.ok ? <CheckCircle size={14} weight="fill" /> : <Warning size={14} />}
                      {aiStatus.message}
                    </span>
                  ) : null}
                </div>
                <p className="ob-fineprint">
                  不知道去哪里获取 Key？DeepSeek 平台注册后可在 API Keys 页面创建。也可以先跳过，进入后在设置中完成。
                </p>
              </section>
            ) : null}

            {step === 2 ? (
              <section>
                <div className="ob-step-label">文献通道</div>
                <h2 className="ob-title">选择你的观察窗口。</h2>
                <p className="ob-lede">
                  默认全部使用免费、开放的题录来源。学校订阅的知网等资源通过你自己的校园 VPN 访问，SciArk 不绕过任何权限。
                </p>
                <div className="source-grid">
                  {LITERATURE_SOURCES.map((source) => {
                    const selected = sourceIds.includes(source.id)
                    if (source.id === 'semanticscholar') return null
                    return (
                      <button
                        key={source.id}
                        type="button"
                        className={cx('source-card', selected && 'is-selected')}
                        onClick={() => toggleSource(source.id)}
                      >
                        <span className="source-card__check">{selected ? <Check size={11} /> : null}</span>
                        <span className="source-card__title">{source.name}</span>
                        <span className="source-card__desc">{source.coverage}</span>
                      </button>
                    )
                  })}
                </div>
                <div className="source-optional row--between row">
                  <div>
                    <div className="label" style={{ marginBottom: 4 }}>Semantic Scholar · 可选</div>
                    <div className="hint">共享速率限制较严；填写自己的 Key 可提升稳定性。</div>
                  </div>
                  <Switch
                    checked={sourceIds.includes('semanticscholar')}
                    label="启用 Semantic Scholar"
                    onChange={(checked) =>
                      setSourceIds((prev) =>
                        checked ? [...prev, 'semanticscholar'] : prev.filter((s) => s !== 'semanticscholar')
                      )
                    }
                  />
                </div>
                {sourceIds.includes('semanticscholar') ? (
                  <Field label="Semantic Scholar API Key" hint="可选。不填也能尝试，但可能被限流。">
                    <input
                      className="input"
                      type="password"
                      placeholder="可选"
                      value={s2Key}
                      onChange={(event) => setS2Key(event.currentTarget.value)}
                    />
                  </Field>
                ) : null}
                <div className="field-row" style={{ marginTop: 16 }}>
                  <Field label="联系邮箱" hint="部分开放 API 会在请求中识别礼貌池，可留空。">
                    <input
                      className="input"
                      type="email"
                      placeholder="name@example.com"
                      value={email}
                      onChange={(event) => setEmail(event.currentTarget.value)}
                    />
                  </Field>
                  <Field label="全文偏好">
                    <label className="check" style={{ paddingTop: 8 }}>
                      <input type="checkbox" checked={openOnly} onChange={(event) => setOpenOnly(event.currentTarget.checked)} />
                      <span>默认只看开放获取全文（会漏掉部分题录）</span>
                    </label>
                  </Field>
                </div>
                <div className="campus-callout">
                  <div className="campus-callout__mark"><GraduationCap size={22} /></div>
                  <div style={{ flex: 1 }}>
                    <b>需要知网、万方等学校订阅资源？</b>
                    <p>在独立浏览窗口登录你所在学校的 WebVPN / 校园门户，检索后导出 RIS，回到文献雷达导入。</p>
                  </div>
                  <Button size="sm" onClick={openCampus}>打开校园通道</Button>
                </div>
              </section>
            ) : null}

            {step === 3 ? (
              <section>
                <div className="ob-step-label">第一个课题</div>
                <h2 className="ob-title">给航行一个具体问题。</h2>
                <p className="ob-lede">
                  课题是项目上下文。你可以从空白开始，也可以先载入一个已备好文献与合成数据的演示课题。
                </p>
                <div className="project-choice">
                  <button
                    type="button"
                    className={cx('project-choice__card', mode === 'demo' && 'is-selected')}
                    onClick={() => setMode('demo')}
                  >
                    <span className="project-choice__badge">推荐第一次使用</span>
                    <span className="project-choice__title">载入演示课题</span>
                    <span className="project-choice__desc">10 篇真实公开文献 + 48 人合成数据 + 可编辑方案，直接体验“文献→数据→图表”。</span>
                    <span className="project-choice__note">合成数据已在项目说明中标明，不可用于真实论文。</span>
                  </button>
                  <button
                    type="button"
                    className={cx('project-choice__card', mode === 'blank' && 'is-selected')}
                    onClick={() => setMode('blank')}
                  >
                    <span className="project-choice__badge">从零开始</span>
                    <span className="project-choice__title">建立空白课题</span>
                    <span className="project-choice__desc">只写下研究问题，从文献检索开始。适合已有明确方向的研究者。</span>
                    <span className="project-choice__note">之后可随时导入文献、数据与方案。</span>
                  </button>
                </div>
                {mode === 'blank' ? (
                  <div className="ob-form" style={{ marginTop: 18 }}>
                    <Field label="课题名称" error={error && !title.trim() ? '请填写课题名称。' : undefined}>
                      <input
                        className="input input--lg"
                        placeholder="例如：睡眠限制对大学生抑制控制的影响"
                        value={title}
                        onChange={(event) => setTitle(event.currentTarget.value)}
                      />
                    </Field>
                    <Field label="研究类型" hint={researchTypePreset(researchType).description}>
                      <select
                        className="select-native"
                        value={researchType}
                        onChange={(event) => setResearchType(event.currentTarget.value as ResearchType)}
                      >
                        {RESEARCH_TYPES.map((type) => (
                          <option key={type.id} value={type.id}>{type.label} · {type.short}</option>
                        ))}
                      </select>
                    </Field>
                    <div className="field-row">
                      <Field label="学科领域">
                        <input
                          className="input"
                          placeholder="认知心理学"
                          value={field}
                          onChange={(event) => setField(event.currentTarget.value)}
                        />
                      </Field>
                      <Field label="研究阶段">
                        <select
                          className="select-native"
                          value={stage}
                          onChange={(event) => setStage(event.currentTarget.value as typeof stage)}
                        >
                          <option value="question">还在形成问题</option>
                          <option value="literature">准备做文献</option>
                          <option value="design">已有初步方案</option>
                          <option value="data">已有数据</option>
                          <option value="writing">正在写稿</option>
                        </select>
                      </Field>
                    </div>
                    <Field label="研究问题" hint="可先写一个粗略版本，之后在方案设计中收敛。">
                      <textarea
                        className="textarea"
                        rows={3}
                        placeholder="谁 / 在什么条件下 / 哪些变量之间 / 有什么关系？"
                        value={question}
                        onChange={(event) => setQuestion(event.currentTarget.value)}
                      />
                    </Field>
                  </div>
                ) : (
                  <div className="demo-preview">
                    <div className="demo-preview__head">
                      <span className="tag tag--signal">演示课题</span>
                      <span className="mono text-xs">SLEEP · STROOP · N=48</span>
                    </div>
                    <h3 className="serif">睡眠限制与大学生抑制控制</h3>
                    <p>连续 5 晚的睡眠限制如何影响抑制控制表现？基线睡眠质量是否调节这一效应？</p>
                    <div className="demo-preview__stats">
                      <span><b>10</b> 篇真实题录</span>
                      <span><b>48</b> 行合成数据</span>
                      <span><b>1</b> 份方案</span>
                    </div>
                  </div>
                )}
              </section>
            ) : null}

            {step === 4 ? (
              <section>
                <div className="ob-step-label">准备启航</div>
                <h2 className="ob-title">检查一下，然后出发。</h2>
                <p className="ob-lede">
                  你可以随时回来修改设置。先完成一个真实的小动作，比一次配置完所有选项更重要。
                </p>
                <div className="departure-list">
                  <div className="departure-row">
                    <span className="departure-row__icon"><Check size={14} /></span>
                    <div>
                      <b>{profile.name || '研究者'}</b>
                      <span>{profile.role} · {profile.institution}</span>
                    </div>
                    <button type="button" onClick={() => setStep(0)}>修改</button>
                  </div>
                  <div className="departure-row">
                    <span className={cx('departure-row__icon', !hasSavedKey && 'is-warn')}>
                      {hasSavedKey ? <Check size={14} /> : <Warning size={14} />}
                    </span>
                    <div>
                      <b>{hasSavedKey ? 'AI 引擎已配置' : 'AI 引擎尚未连接'}</b>
                      <span>{hasSavedKey ? `${provider === 'deepseek' ? 'DeepSeek' : 'OpenAI 兼容'} · ${model}` : '仍可检索文献、处理数据与制作图表'}</span>
                    </div>
                    <button type="button" onClick={() => setStep(1)}>修改</button>
                  </div>
                  <div className="departure-row">
                    <span className="departure-row__icon"><Check size={14} /></span>
                    <div>
                      <b>{sourceIds.length} 个文献来源</b>
                      <span>{sourceIds.map((id) => LITERATURE_SOURCES.find((s) => s.id === id)?.shortName).join(' · ')}</span>
                    </div>
                    <button type="button" onClick={() => setStep(2)}>修改</button>
                  </div>
                  <div className="departure-row">
                    <span className="departure-row__icon"><Check size={14} /></span>
                    <div>
                      <b>{mode === 'demo' ? '演示课题｜睡眠限制与大学生抑制控制' : title || '尚未命名课题'}</b>
                      <span>{mode === 'demo' ? '含真实题录与合成数据' : field || '空白课题'}</span>
                    </div>
                    <button type="button" onClick={() => setStep(3)}>修改</button>
                  </div>
                </div>
                {!hasSavedKey ? (
                  <div className="ob-warning">
                    <Warning size={16} />
                    <span>未连接 AI 时，文献检索、统计分析、图表和本地知识库仍可用；综述、方案、润色类功能会提示连接。之后可在设置中随时补齐。</span>
                  </div>
                ) : null}
                <div className="ob-principle">
                  <h4>开始前，记住三条边界</h4>
                  <ol>
                    <li>AI 输出是草稿，不是证据；引文、数字与统计结论都要逐条核对。</li>
                    <li>默认走开放获取；学校订阅资源必须通过你自己的校园认证访问。</li>
                    <li>重要数据另做系统备份。删除课题会同时删除其所有物证。</li>
                  </ol>
                </div>
              </section>
            ) : null}
          </div>

          <div className="ob-footer">
            <div className="ob-footer__left">
              {step > 0 ? (
                <Button variant="ghost" icon={<ArrowLeft size={15} />} onClick={() => { setError(''); setStep(step - 1) }}>
                  上一步
                </Button>
              ) : (
                <span className="ob-footer__hint">约 3 分钟 · 可随时跳过</span>
              )}
              {error ? <span className="error-text">{error}</span> : null}
            </div>
            <div className="ob-footer__right">
              {step < 4 ? (
                <Button
                  variant="primary"
                  size="lg"
                  disabled={!canContinue}
                  iconRight={<ArrowRight size={16} />}
                  onClick={() => void goNext()}
                >
                  {step === 3 ? '检查装备' : step === 1 && !hasSavedKey && !apiKey ? '稍后连接，继续' : '继续'}
                </Button>
              ) : (
                <Button
                  variant="primary"
                  size="lg"
                  loading={finishBusy}
                  icon={<Sparkle size={15} />}
                  iconRight={<ArrowRight size={16} />}
                  onClick={() => void finish()}
                >
                  完成并进入研究航图
                </Button>
              )}
            </div>
          </div>
          <div className="ob-bottom-mark">
            <LogoMark size={14} tone="ink" />
            <span>SCIARK · LOCAL-FIRST RESEARCH WORKBENCH</span>
          </div>
        </main>
      </div>
    </div>
  )
}


