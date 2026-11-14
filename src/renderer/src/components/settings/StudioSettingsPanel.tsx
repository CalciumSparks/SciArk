import { useMemo, useState } from 'react'
import {
  ArrowsInLineVertical,
  Bell,
  BellRinging,
  CheckCircle,
  LinkSimple,
  MagicWand,
  Plus,
  Sparkle,
  TextAa,
  Trash
} from '@phosphor-icons/react'
import type {
  AppSettings,
  StudioAnnotation,
  StudioNotificationScenario,
  StudioSkill
} from '@shared/types'
import { DEFAULT_STUDIO_ANNOTATIONS, DEFAULT_STUDIO_SKILLS } from '@shared/studioDefaults'
import { useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'
import { Switch } from '@/components/ui/Field'
import './studio-settings.css'

const ANNOTATION_ICONS = [MagicWand, TextAa, ArrowsInLineVertical, LinkSimple, CheckCircle]
const SCENARIOS: { id: StudioNotificationScenario; title: string; hint: string }[] = [
  { id: 'reply', title: '需要回复', hint: '智能体向我提问时通知我。' },
  { id: 'approval', title: '等待批准', hint: '智能体需要我的批准才能继续时通知我。' },
  { id: 'review', title: '审阅就绪', hint: '修改已准备好，可以开始审阅时通知我。' },
  { id: 'complete', title: '任务完成', hint: '智能体已完成，且没有待审阅的修改时通知我。' },
  { id: 'error', title: '任务出错', hint: '任务失败或意外停止时通知我。' }
]

const ALTERNATIVE_LABELS = ['关闭', '少量', '适中', '更多']

function playTone(): void {
  try {
    const AudioContextClass = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext
    if (!AudioContextClass) return
    const context = new AudioContextClass()
    const oscillator = context.createOscillator()
    const gain = context.createGain()
    oscillator.type = 'sine'
    oscillator.frequency.value = 660
    gain.gain.value = 0.05
    oscillator.connect(gain)
    gain.connect(context.destination)
    oscillator.start()
    oscillator.stop(context.currentTime + 0.12)
  } catch {
    // 提示音不是关键路径。
  }
}

function sendTestNotification(sound: boolean): void {
  if (typeof Notification === 'undefined') {
    toast.info('当前环境不支持桌面通知。')
    return
  }
  const show = (): void => {
    new Notification('SciArk · 审阅就绪', { body: '这是一条测试通知：修改已准备好，可以开始审阅。' })
    if (sound) playTone()
  }
  if (Notification.permission === 'granted') show()
  else if (Notification.permission === 'default') {
    void Notification.requestPermission().then((permission) => {
      if (permission === 'granted') show()
      else toast.info('通知权限未开启。')
    })
  } else toast.info('系统已拒绝通知权限，请在系统设置中允许 SciArk 通知。')
}

function moveAnnotation(items: StudioAnnotation[], index: number, direction: -1 | 1): StudioAnnotation[] {
  const target = index + direction
  if (target < 0 || target >= items.length) return items
  const next = items.slice()
  const [item] = next.splice(index, 1)
  next.splice(target, 0, item!)
  return next
}

export function StudioSettingsPanel(): React.JSX.Element {
  const settings = useAppStore((state) => state.settings)
  const setSettings = useAppStore((state) => state.setSettings)
  const [studio, setStudio] = useState<AppSettings['studio']>(
    () => structuredClone(settings?.studio ?? { notifications: { enabled: true, sound: true, scenarios: { reply: 'push', approval: 'push', review: 'push', complete: 'push', error: 'push' } }, review: { alternatives: 1, defaultView: 'changes', verifyReferences: true, trackIndirect: false }, annotations: DEFAULT_STUDIO_ANNOTATIONS, skills: DEFAULT_STUDIO_SKILLS })
  )
  const [busy, setBusy] = useState(false)
  const [skillTab, setSkillTab] = useState<'all' | 'global' | 'paper' | 'builtin'>('all')
  const [skillQuery, setSkillQuery] = useState('')
  const [newSkill, setNewSkill] = useState<{ name: string; description: string; prompt: string } | null>(null)

  const filteredSkills = useMemo(() => {
    const query = skillQuery.trim().toLowerCase()
    return studio.skills.filter((skill) => {
      if (skillTab === 'global' && skill.scope !== 'global') return false
      if (skillTab === 'paper' && skill.scope !== 'paper') return false
      if (skillTab === 'builtin' && !skill.builtin) return false
      if (!query) return true
      return `${skill.name} ${skill.description} ${skill.prompt}`.toLowerCase().includes(query)
    })
  }, [skillQuery, skillTab, studio.skills])

  const update = (patch: Partial<AppSettings['studio']>): void => setStudio((current) => ({ ...current, ...patch }))

  const save = async (): Promise<void> => {
    setBusy(true)
    try {
      const next = await getAPI().settings.save({ studio })
      setSettings(next)
      setStudio(structuredClone(next.studio))
      toast.success('写作舱设置已保存。')
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setBusy(false)
    }
  }

  const updateAnnotation = (id: string, patch: Partial<StudioAnnotation>): void => {
    update({ annotations: studio.annotations.map((item) => (item.id === id ? { ...item, ...patch } : item)) })
  }

  const addAnnotation = (): void => {
    update({
      annotations: [
        ...studio.annotations,
        { id: `custom-${Date.now()}`, label: '自定义', prompt: '针对选中文字执行这条要求。' }
      ]
    })
  }

  const updateSkill = (id: string, patch: Partial<StudioSkill>): void => {
    update({ skills: studio.skills.map((item) => (item.id === id ? { ...item, ...patch } : item)) })
  }

  const addSkill = (): void => {
    if (!newSkill?.name.trim() || !newSkill.prompt.trim()) {
      toast.error('技能名称和说明不能为空。')
      return
    }
    const skill: StudioSkill = {
      id: `custom-${Date.now()}`,
      name: newSkill.name.trim(),
      description: newSkill.description.trim() || '自定义写作技能',
      prompt: newSkill.prompt.trim(),
      builtin: false,
      enabled: true,
      scope: 'paper'
    }
    update({ skills: [...studio.skills, skill] })
    setNewSkill(null)
    toast.success('已添加自定义技能，记得保存。')
  }

  return (
    <section className="settings-panel studio-panel">
      <div className="settings-panel__head">
        <div>
          <div className="eyebrow">WRITING STUDIO / 写作舱</div>
          <h2>通知、审阅偏好、常用批注与技能</h2>
          <p className="settings-panel__lead">这些设置对应 Papilot 式写作流程：审阅前准备、逐条改动、批注驱动修改和技能化审稿。</p>
        </div>
        <Button variant="primary" onClick={() => void save()} disabled={busy}>{busy ? '保存中…' : '保存写作舱设置'}</Button>
      </div>

      <section className="studio-card">
        <header><Bell size={17} /><div><strong>通知</strong><span>SciArk 在后台时，显示桌面通知。</span></div></header>
        <div className="studio-row">
          <div><strong>通知</strong><span>Papilot 式审阅/任务状态变化时提醒。</span></div>
          <Switch checked={studio.notifications.enabled} label="启用通知" onChange={(enabled) => update({ notifications: { ...studio.notifications, enabled } })} />
        </div>
        <div className="studio-row">
          <div><strong>播放提示音</strong><span>播放系统通知提示音。</span></div>
          <Switch checked={studio.notifications.sound} label="播放提示音" onChange={(sound) => update({ notifications: { ...studio.notifications, sound } })} />
        </div>
        <div className="studio-subtitle">通知场景</div>
        {SCENARIOS.map((scenario) => (
          <div className="studio-row" key={scenario.id}>
            <div><strong>{scenario.title}</strong><span>{scenario.hint}</span></div>
            <select
              value={studio.notifications.scenarios[scenario.id]}
              onChange={(event) =>
                update({
                  notifications: {
                    ...studio.notifications,
                    scenarios: {
                      ...studio.notifications.scenarios,
                      [scenario.id]: event.target.value as 'push' | 'off'
                    }
                  }
                })
              }
            >
              <option value="push">推送</option>
              <option value="off">关闭</option>
            </select>
          </div>
        ))}
        <div className="studio-actions">
          <Button size="sm" icon={<BellRinging size={14} />} onClick={() => sendTestNotification(studio.notifications.sound)}>发送测试通知</Button>
        </div>
      </section>

      <section className="studio-card">
        <header><Sparkle size={17} /><div><strong>审阅偏好</strong><span>只影响之后的审阅请求。</span></div></header>
        <div className="studio-row">
          <div><strong>修改时准备备选方案</strong><span>数量不含首选方案，仅作参考。</span></div>
          <div className="studio-alternatives">
            <input
              type="range"
              min={0}
              max={3}
              step={1}
              value={studio.review.alternatives}
              onChange={(event) => update({ review: { ...studio.review, alternatives: Number(event.target.value) } })}
            />
            <span>{ALTERNATIVE_LABELS[studio.review.alternatives] ?? '关闭'}</span>
          </div>
        </div>
        <div className="studio-row">
          <div><strong>审阅默认显示</strong><span>「改动」打开最快；「PDF」在全文原位显示每处改动。</span></div>
          <div className="studio-segmented">
            <button type="button" className={studio.review.defaultView === 'pdf' ? 'is-active' : ''} onClick={() => update({ review: { ...studio.review, defaultView: 'pdf' } })}>PDF</button>
            <button type="button" className={studio.review.defaultView === 'changes' ? 'is-active' : ''} onClick={() => update({ review: { ...studio.review, defaultView: 'changes' } })}>改动</button>
          </div>
        </div>
        <div className="studio-row">
          <div><strong>联网核对参考文献</strong><span>改动新增或修改引文时，用标题/作者/年份/DOI 在 Crossref、DBLP、arXiv 核对；论文正文不会发出。</span></div>
          <Switch checked={studio.review.verifyReferences} label="联网核对参考文献" onChange={(verifyReferences) => update({ review: { ...studio.review, verifyReferences } })} />
        </div>
        <div className="studio-row">
          <div><strong>追踪间接影响</strong><span>查找并展示每处修改在别处造成的变化，例如编号引用；默认关闭。</span></div>
          <Switch checked={studio.review.trackIndirect} label="追踪间接影响" onChange={(trackIndirect) => update({ review: { ...studio.review, trackIndirect } })} />
        </div>
      </section>

      <section className="studio-card">
        <header><MagicWand size={17} /><div><strong>常用批注</strong><span>用批注笔选中文字后，圆盘从正上方顺时针列出这些批注；数字键 1–5 固定选择，0/Esc 取消。</span></div></header>
        <div className="studio-wheel-wrap">
          <div className="studio-wheel">
            {studio.annotations.slice(0, 5).map((annotation, index) => {
              const Icon = ANNOTATION_ICONS[index] ?? MagicWand
              const angle = -90 + index * (360 / Math.max(5, studio.annotations.slice(0, 5).length))
              return (
                <div className="studio-wheel__item" key={annotation.id} style={{ transform: `rotate(${angle}deg) translate(86px) rotate(${-angle}deg)` }}>
                  <Icon size={17} />
                  <span>{annotation.label}</span>
                </div>
              )
            })}
            <div className="studio-wheel__hub"><MagicWand size={20} /></div>
          </div>
          <p>选中的批注会作为对这段文字的要求发给 agent；这条列表保存在本机设置里。</p>
        </div>
        <div className="studio-list">
          {studio.annotations.map((annotation, index) => (
            <div className="studio-list__item" key={annotation.id}>
              <span className="studio-list__index">{index + 1}</span>
              <div className="studio-list__body">
                <input value={annotation.label} onChange={(event) => updateAnnotation(annotation.id, { label: event.target.value })} aria-label="批注名称" />
                <textarea value={annotation.prompt} rows={2} onChange={(event) => updateAnnotation(annotation.id, { prompt: event.target.value })} aria-label="批注提示词" />
              </div>
              <div className="studio-list__actions">
                <button type="button" onClick={() => update({ annotations: moveAnnotation(studio.annotations, index, -1) })} disabled={index === 0} aria-label="上移">↑</button>
                <button type="button" onClick={() => update({ annotations: moveAnnotation(studio.annotations, index, 1) })} disabled={index === studio.annotations.length - 1} aria-label="下移">↓</button>
                <button type="button" onClick={() => update({ annotations: studio.annotations.filter((item) => item.id !== annotation.id) })} aria-label="删除"><Trash size={13} /></button>
              </div>
            </div>
          ))}
        </div>
        <Button size="sm" icon={<Plus size={13} />} onClick={addAnnotation}>新增批注</Button>
      </section>

      <section className="studio-card">
        <header><TextAa size={17} /><div><strong>技能</strong><span>审阅时可直接调用；内置技能不可删除，可停用。</span></div></header>
        <div className="studio-skillbar">
          <input value={skillQuery} onChange={(event) => setSkillQuery(event.target.value)} placeholder="搜索技能" />
          <div className="studio-tabs">
            {([['all', '全部'], ['global', '全局'], ['paper', '本论文'], ['builtin', '内置']] as const).map(([id, label]) => (
              <button type="button" key={id} className={skillTab === id ? 'is-active' : ''} onClick={() => setSkillTab(id)}>{label}</button>
            ))}
          </div>
          <Button size="sm" icon={<Plus size={13} />} onClick={() => setNewSkill({ name: '', description: '', prompt: '' })}>新建技能</Button>
        </div>
        {newSkill ? (
          <div className="studio-new-skill">
            <input placeholder="技能名称" value={newSkill.name} onChange={(event) => setNewSkill({ ...newSkill, name: event.target.value })} />
            <input placeholder="一句话说明" value={newSkill.description} onChange={(event) => setNewSkill({ ...newSkill, description: event.target.value })} />
            <textarea placeholder="给 agent 的提示词" rows={3} value={newSkill.prompt} onChange={(event) => setNewSkill({ ...newSkill, prompt: event.target.value })} />
            <div className="studio-actions">
              <Button size="sm" variant="primary" onClick={addSkill}>添加</Button>
              <Button size="sm" onClick={() => setNewSkill(null)}>取消</Button>
            </div>
          </div>
        ) : null}
        <div className="studio-list">
          {filteredSkills.map((skill) => (
            <div className="studio-list__item" key={skill.id}>
              <Sparkle size={15} />
              <div className="studio-list__body">
                <strong>{skill.name}</strong>
                <span>{skill.description}</span>
                <small>{skill.builtin ? '内置' : '自定义'} · {skill.scope === 'global' ? '全局' : '本论文'} · {skill.enabled ? '已启用' : '已停用'}</small>
              </div>
              <div className="studio-list__actions">
                <Switch checked={skill.enabled} label={`启用 ${skill.name}`} onChange={(enabled) => updateSkill(skill.id, { enabled })} />
                {!skill.builtin ? <button type="button" onClick={() => update({ skills: studio.skills.filter((item) => item.id !== skill.id) })} aria-label="删除技能"><Trash size={13} /></button> : null}
              </div>
            </div>
          ))}
        </div>
      </section>
    </section>
  )
}

