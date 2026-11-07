import { useEffect, useState } from 'react'
import { Command } from 'cmdk'
import {
  ArrowRight,
  BookOpenText,
  ChartLineUp,
  Files,
  Flask,
  GearSix,
  GlobeHemisphereWest,
  GraduationCap,
  Info,
  Lifebuoy,
  MagnifyingGlass,
  NotePencil,
  Plus,
  Scroll,
  Sparkle
} from '@phosphor-icons/react'
import { useAppStore, type PageId } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { openCampus } from './Sidebar'

interface Action {
  id: string
  label: string
  hint?: string
  icon: React.ReactNode
  group: string
  run: () => void | Promise<void>
}

export function CommandPalette(): React.JSX.Element | null {
  const open = useAppStore((s) => s.commandOpen)
  const setOpen = useAppStore((s) => s.setCommandOpen)
  const setPage = useAppStore((s) => s.setPage)
  const setNewProjectOpen = useAppStore((s) => s.setNewProjectOpen)
  const setHelpOpen = useAppStore((s) => s.setHelpOpen)
  const settings = useAppStore((s) => s.settings)
  const setSettings = useAppStore((s) => s.setSettings)
  const [search, setSearch] = useState('')

  useEffect(() => {
    if (!open) {
      setSearch('')
      return
    }
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') setOpen(false)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [open, setOpen])

  if (!open) return null

  const navigate = (page: PageId): void => setPage(page)

  const pages: { id: PageId; label: string; icon: React.ReactNode }[] = [
    { id: 'dashboard', label: '研究航图', icon: <ChartLineUp size={16} /> },
    { id: 'literature', label: '文献雷达', icon: <MagnifyingGlass size={16} /> },
    { id: 'design', label: '方案设计', icon: <Flask size={16} /> },
    { id: 'data', label: '数据工作台', icon: <Files size={16} /> },
    { id: 'charts', label: '图表工坊', icon: <ChartLineUp size={16} /> },
    { id: 'writing', label: '写作舱', icon: <NotePencil size={16} /> },
    { id: 'knowledge', label: '知识库', icon: <BookOpenText size={16} /> },
    { id: 'agents', label: '协作台', icon: <Sparkle size={16} /> }
  ]

  const actions: Action[] = [
    {
      id: 'new-project',
      label: '新建研究课题',
      hint: 'Ctrl N',
      icon: <Plus size={16} />,
      group: '操作',
      run: () => setNewProjectOpen(true)
    },
    {
      id: 'import-papers',
      label: '导入文献题录（RIS / BibTeX / DOI）',
      icon: <Scroll size={16} />,
      group: '操作',
      run: () => {
        setPage('literature', { target: 'import' })
      }
    },
    {
      id: 'campus',
      label: '打开校园通道 / 知网',
      icon: <GraduationCap size={16} />,
      group: '操作',
      run: () => openCampus()
    },
    {
      id: 'sources',
      label: '查看免费文献来源',
      icon: <GlobeHemisphereWest size={16} />,
      group: '操作',
      run: () => setHelpOpen(true, 'sources')
    },
    {
      id: 'help',
      label: '帮助与使用指南',
      hint: 'F1',
      icon: <Lifebuoy size={16} />,
      group: '帮助',
      run: () => setHelpOpen(true, 'start')
    },
    {
      id: 'settings',
      label: '设置',
      icon: <GearSix size={16} />,
      group: '帮助',
      run: () => navigate('settings')
    },
    {
      id: 'about',
      label: '关于数据与隐私',
      icon: <Info size={16} />,
      group: '帮助',
      run: () => setHelpOpen(true, 'privacy')
    },
    {
      id: 'reduce-motion',
      label: settings?.ui.reduceMotion ? '恢复界面动效' : '减少界面动效',
      icon: <Sparkle size={16} />,
      group: '帮助',
      run: async () => {
        try {
          const next = await getAPI().settings.save({ ui: { reduceMotion: !settings?.ui.reduceMotion } })
          setSettings(next)
          toast.success(next.ui.reduceMotion ? '已减少界面动效。' : '已恢复界面动效。')
        } catch (error) {
          toast.error(readableError(error))
        }
      }
    }
  ]

  return (
    <div
      className="cmdk-overlay"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) setOpen(false)
      }}
    >
      <div role="dialog" aria-modal="true" aria-label="命令面板" className="cmdk">
        <Command
          label="命令面板"
          shouldFilter
          loop
          onKeyDown={(event) => {
            if (event.key === 'Escape') setOpen(false)
          }}
        >
          <div className="cmdk__input-wrap">
            <MagnifyingGlass size={18} style={{ color: 'var(--muted)' }} />
            <Command.Input
              autoFocus
              value={search}
              onValueChange={setSearch}
              className="cmdk__input"
              placeholder="输入页面、动作或课题名称…"
            />
            <span className="kbd">ESC</span>
          </div>
          <Command.List className="cmdk__list">
            <Command.Empty className="cmdk__empty">
              <div className="serif" style={{ fontSize: 21, marginBottom: 4 }}>没有找到对应入口</div>
              <div>试试“文献”“设置”或“新建”。</div>
            </Command.Empty>
            <Command.Group heading="前往" className="cmdk__group">
              {pages.map((page) => (
                <Command.Item
                  key={page.id}
                  value={`${page.label} ${page.id}`}
                  className="cmdk__item"
                  onSelect={() => {
                    navigate(page.id)
                    setOpen(false)
                  }}
                >
                  {page.icon}
                  <span>{page.label}</span>
                  <ArrowRight size={13} className="cmdk__hint" />
                </Command.Item>
              ))}
            </Command.Group>
            {['操作', '帮助'].map((group) => (
              <Command.Group key={group} heading={group}>
                {actions
                  .filter((action) => action.group === group)
                  .map((action) => (
                    <Command.Item
                      key={action.id}
                      value={action.label}
                      className="cmdk__item"
                      onSelect={async () => {
                        setOpen(false)
                        await action.run()
                      }}
                    >
                      {action.icon}
                      <span>{action.label}</span>
                      {action.hint ? <span className="cmdk__hint">{action.hint}</span> : null}
                    </Command.Item>
                  ))}
              </Command.Group>
            ))}
          </Command.List>
          <div className="cmdk__foot">
            <span><span className="kbd">↑</span><span className="kbd">↓</span> 选择</span>
            <span><span className="kbd">↵</span> 打开</span>
            <span><span className="kbd">esc</span> 关闭</span>
            <span style={{ marginLeft: 'auto' }}>SciArk · Command</span>
          </div>
        </Command>
      </div>
    </div>
  )
}
