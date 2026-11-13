import { Plus, X } from '@phosphor-icons/react'
import { useAppStore } from '@/store/app'
import './project-tabs.css'

/**
 * 课题标签栏：每个打开过的课题保留一个页签，切换时重新打开该课题的
 * SQLite 数据库（项目数据始终以磁盘为准），视觉与交互接近桌面 IDE。
 */
export function ProjectTabs(): React.JSX.Element | null {
  const projects = useAppStore((s) => s.projects)
  const openProjectIds = useAppStore((s) => s.openProjectIds)
  const activeProjectId = useAppStore((s) => s.activeProjectId)
  const selectProject = useAppStore((s) => s.selectProject)
  const closeProjectTab = useAppStore((s) => s.closeProjectTab)
  const setNewProjectOpen = useAppStore((s) => s.setNewProjectOpen)

  const tabs = openProjectIds
    .map((id) => projects.find((project) => project.id === id))
    .filter((project): project is NonNullable<typeof project> => Boolean(project))

  if (tabs.length === 0) return null

  return (
    <div className="project-tabs" role="tablist" aria-label="打开的课题">
      <div className="project-tabs__scroll">
        {tabs.map((project) => {
          const active = project.id === activeProjectId
          return (
            <div
              key={project.id}
              className={`project-tab${active ? ' is-active' : ''}`}
              role="tab"
              aria-selected={active}
              tabIndex={active ? 0 : -1}
              title={project.filePath || project.title}
              onClick={() => {
                if (!active) void selectProject(project.id)
              }}
              onKeyDown={(event) => {
                if (event.key === 'Enter' || event.key === ' ') {
                  event.preventDefault()
                  if (!active) void selectProject(project.id)
                }
              }}
            >
              <span className="project-tab__dot" aria-hidden />
              <span className="project-tab__title">{project.title}</span>
              <button
                type="button"
                className="project-tab__close"
                aria-label={`关闭课题标签「${project.title}」`}
                title="关闭标签（不会删除课题）"
                onClick={(event) => {
                  event.stopPropagation()
                  void closeProjectTab(project.id)
                }}
              >
                <X size={11} />
              </button>
            </div>
          )
        })}
      </div>
      <button
        type="button"
        className="project-tabs__add"
        title="新建课题"
        aria-label="新建课题"
        onClick={() => setNewProjectOpen(true)}
      >
        <Plus size={14} />
      </button>
    </div>
  )
}
