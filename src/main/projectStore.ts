import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { resolveProjectsDir, resolveUserDataDir } from './paths'
import { electronApi } from './electronFacade'
import type { Project, ProjectStage, ResearchType } from '../shared/types'
import { defaultSkippedStages } from '../shared/researchRoute'
import { SciArkDB } from './db'
import { createProjectFolder, readProjectFile, slugifyProjectTitle, writeProjectFile } from './projectFiles'

interface RecentEntry {
  id: string
  filePath: string
  title: string
  field: string
  updatedAt: string
  openedAt: string
}

function defaultProjectsDir(): string {
  return resolveProjectsDir()
}

interface RecentFile {
  version: 1
  entries: RecentEntry[]
}

export interface CreateProjectOptions {
  title: string
  field?: string
  question?: string
  summary?: string
  researchType?: ResearchType
  skippedStages?: ProjectStage[]
  parentDir?: string
  adoptExisting?: boolean
  stage?: ProjectStage
}

/**
 * Projects live in their own folder: `<folder>/<title>.sciarkproj` plus a
 * project-local sciark.db. The app database no longer stores projects — only a
 * recent-projects index and the user settings live under %APPDATA%.
 */
export class ProjectStore {
  readonly db: SciArkDB
  private userData: string
  private recentPath: string
  private entries: RecentEntry[] = []
  private activeDb: SciArkDB | null = null
  private activeProject: Project | null = null
  private activeFile: string | null = null
  private projectsDir: string

  constructor(options: { userData?: string; projectsDir?: string } = {}) {
    this.userData = options.userData ?? resolveUserDataDir()
    this.projectsDir = options.projectsDir ?? defaultProjectsDir()
    this.recentPath = join(this.userData, 'recent-projects.json')
    this.db = new Proxy({} as SciArkDB, {
      get: (_target, prop) => {
        if (!this.activeDb) throw new Error('当前没有打开的课题。请先新建或打开一个课题。')
        const value = Reflect.get(this.activeDb, prop) as unknown
        return typeof value === 'function' ? (value as (...args: unknown[]) => unknown).bind(this.activeDb) : value
      }
    })
    this.loadRecent()
    this.migrateLegacyDatabase()
    this.openLastProject()
  }

  private loadRecent(): void {
    try {
      if (!existsSync(this.recentPath)) return
      const data = JSON.parse(readFileSync(this.recentPath, 'utf8')) as RecentFile
      this.entries = Array.isArray(data.entries) ? data.entries : []
    } catch {
      this.entries = []
    }
  }

  private saveRecent(): void {
    const data: RecentFile = { version: 1, entries: this.entries.slice(0, 30) }
    try {
      writeFileSync(this.recentPath, JSON.stringify(data, null, 2), 'utf8')
    } catch {
      // recent list is a convenience; never block project operations on it
    }
  }

  private remember(project: Project, filePath: string): void {
    const entry: RecentEntry = {
      id: project.id,
      filePath,
      title: project.title,
      field: project.field,
      updatedAt: project.updatedAt,
      openedAt: new Date().toISOString()
    }
    this.entries = [entry, ...this.entries.filter((item) => item.id !== project.id)]
    this.saveRecent()
  }

  list(): Project[] {
    const projects: Project[] = []
    const kept: RecentEntry[] = []
    for (const entry of this.entries) {
      try {
        if (!existsSync(entry.filePath)) continue
        const project = readProjectFile(entry.filePath)
        projects.push({ ...project, filePath: entry.filePath })
        kept.push(entry)
      } catch {
        // drop entries whose descriptor is gone or unreadable
      }
    }
    if (kept.length !== this.entries.length) {
      this.entries = kept
      this.saveRecent()
    }
    return projects
  }

  get(id: string): Project | null {
    return this.list().find((project) => project.id === id) ?? null
  }

  currentProject(): Project | null {
    return this.activeProject
  }

  isActive(id: string): boolean {
    return this.activeProject?.id === id
  }

  create(options: CreateProjectOptions): Project {
    const stamp = new Date().toISOString()
    const researchType: ResearchType = options.researchType ?? 'empirical'
    const skippedStages = options.skippedStages ?? defaultSkippedStages(researchType)
    const project: Project = {
      id: crypto.randomUUID(),
      title: options.title.trim() || '未命名研究',
      field: options.field?.trim() ?? '',
      question: options.question?.trim() ?? '',
      summary: options.summary?.trim() ?? '',
      stage: options.stage ?? (options.question ? 'literature' : 'question'),
      researchType,
      skippedStages,
      color: '#244D40',
      createdAt: stamp,
      updatedAt: stamp,
      archived: false,
      filePath: null
    }
    const parentDir = options.parentDir?.trim() || this.projectsDir
    const filePath = createProjectFolder(parentDir, project, Boolean(options.adoptExisting))
    const db = new SciArkDB(join(dirname(filePath), 'sciark.db'))
    const stored = db.createProject({
      id: project.id,
      title: project.title,
      field: project.field,
      question: project.question,
      summary: project.summary,
      stage: project.stage,
      researchType,
      skippedStages,
      filePath,
      createdAt: project.createdAt
    })
    this.activate(stored, filePath, db)
    return stored
  }

  openById(id: string): Project | null {
    if (this.activeProject?.id === id) return this.activeProject
    const entry = this.entries.find((item) => item.id === id)
    if (!entry) return null
    return this.openFile(entry.filePath)
  }

  openFile(filePath?: string): Project | null {
    const target = filePath ?? this.entries[0]?.filePath
    if (!target || !existsSync(target)) return null
    const descriptor = readProjectFile(target)
    const db = new SciArkDB(join(dirname(target), 'sciark.db'))
    const existing = db.getProject(descriptor.id)
    const stored = existing
      ? db.updateProject(descriptor.id, { ...descriptor, filePath: target })
      : db.openProjectFromFile(descriptor, target)
    this.activate(stored, target, db)
    return stored
  }

  private activate(project: Project, filePath: string, db: SciArkDB): void {
    const previous = this.activeDb
    if (previous && previous !== db) previous.close()
    this.activeDb = db
    this.activeProject = project
    this.activeFile = filePath
    this.remember(project, filePath)
  }

  update(id: string, patch: Partial<Project>): Project {
    if (!this.activeDb || this.activeProject?.id !== id) {
      throw new Error('只能修改当前打开的课题。')
    }
    const updated = this.activeDb.updateProject(id, patch)
    if (this.activeFile) {
      writeProjectFile(this.activeFile, updated)
      this.remember(updated, this.activeFile)
    }
    this.activeProject = updated
    return updated
  }

  async remove(id: string): Promise<void> {
    const entry = this.entries.find((item) => item.id === id)
    if (!entry) throw new Error('课题不存在。')
    if (this.activeProject?.id === id) {
      this.activeDb?.close()
      this.activeDb = null
      this.activeProject = null
      this.activeFile = null
    }
    this.entries = this.entries.filter((item) => item.id !== id)
    this.saveRecent()
    const folder = dirname(entry.filePath)
    if (existsSync(folder)) {
      const shell = electronApi()?.shell
      if (shell) {
        await shell.trashItem(folder)
      } else {
        // Headless hosts have no OS trash; keep a recoverable copy instead of
        // deleting a researcher's project outright.
        const trash = join(this.userData, 'trash')
        mkdirSync(trash, { recursive: true })
        const target = join(trash, `${entry.id}-${Date.now()}`)
        try {
          renameSync(folder, target)
        } catch {
          rmSync(folder, { recursive: true, force: true })
        }
      }
    }
  }

  close(): void {
    this.activeDb?.close()
    this.activeDb = null
    this.activeProject = null
    this.activeFile = null
  }

  reveal(id: string): void {
    const entry = this.entries.find((item) => item.id === id)
    if (!entry || !existsSync(entry.filePath)) throw new Error('这个课题还没有关联课题文件夹。')
    electronApi()?.shell.showItemInFolder(entry.filePath)
  }

  exportDescriptor(id: string): string | null {
    const entry = this.entries.find((item) => item.id === id)
    if (!entry) return null
    return entry.filePath
  }

  /**
   * One-time migration from the old single-database layout: each project row
   * becomes its own folder, project file and per-project database.
   */
  private migrateLegacyDatabase(): void {
    const legacyPath = join(this.userData, 'sciark.db')
    if (this.entries.length > 0 || !existsSync(legacyPath)) return
    let legacy: SciArkDB | null = null
    try {
      legacy = new SciArkDB(legacyPath)
      const projects = legacy.listProjects(true)
      if (!projects.length) {
        legacy.close()
        return
      }
      const parentDir = this.projectsDir
      const legacySize = statSync(legacyPath).size
      if (!legacySize) {
        legacy.close()
        return
      }
      for (const project of projects) {
        const filePath = createProjectFolder(parentDir, project)
        const db = new SciArkDB(join(dirname(filePath), 'sciark.db'))
        const stored = db.openProjectFromFile(project, filePath)
        db.copyProjectRowsFrom(legacyPath, project.id)
        this.remember(stored, filePath)
        db.close()
      }
      legacy.close()
      legacy = null
      renameSync(legacyPath, join(this.userData, `sciark.legacy-${Date.now()}.db`))
      for (const suffix of ['-wal', '-shm']) {
        const file = `${legacyPath}${suffix}`
        if (existsSync(file)) rmSync(file, { force: true })
      }
    } catch {
      // Keep the legacy database untouched; the app still starts with no projects.
      legacy?.close()
    }
  }

  private openLastProject(): void {
    const last = this.entries[0]
    if (!last) return
    try {
      this.openFile(last.filePath)
    } catch {
      // ignore unreadable last project; the start screen will list the rest
    }
  }

  /** Create the demo project inside its own folder and seed its data. */
  createDemo(seed: (db: SciArkDB, project: Project) => void): Project {
    const project = this.create({
      title: '演示课题｜睡眠限制与大学生抑制控制',
      field: '睡眠科学 / 认知心理学',
      question:
        '连续 5 晚的睡眠限制如何影响大学生的抑制控制表现（Stroop 任务），基线睡眠质量是否调节这一效应？',
      summary:
        '演示课题：用于体验从文献、方案、数据到图表的完整流程。文献元数据来自真实公开题录；数据为程序生成的合成数据，不可用于真实论文。',
      stage: 'literature'
    })
    seed(this.activeDb!, project)
    const refreshed = this.activeDb!.getProject(project.id) ?? project
    if (this.activeFile) writeProjectFile(this.activeFile, refreshed)
    this.activeProject = refreshed
    return refreshed
  }

  /** Folder path of a project (for "打开课题文件夹"). */
  folderOf(id: string): string | null {
    const entry = this.entries.find((item) => item.id === id)
    return entry ? dirname(entry.filePath) : null
  }

  suggestedFileName(id: string): string {
    const project = this.get(id)
    return `${slugifyProjectTitle(project?.title ?? 'sciark-project')}`
  }
}

