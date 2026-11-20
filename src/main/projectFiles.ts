import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import type { Project, ProjectStage, ResearchType } from '../shared/types'
import { defaultSkippedStages, normalizeResearchType, normalizeSkippedStages } from '../shared/researchRoute'

export const PROJECT_FILE_EXTENSION = '.sciarkproj'
export const PROJECT_FILE_FORMAT = 'sciark-project'

/**
 * Portable project descriptor, inspired by a VS project file: it defines the
 * project identity and research settings, while the working data stays in the
 * local SciArk database. Relative folders make the surrounding directory a
 * self-contained project folder.
 */
export interface ProjectFileDescriptor {
  format: typeof PROJECT_FILE_FORMAT
  version: 1
  savedAt: string
  project: {
    id: string
    title: string
    field: string
    question: string
    summary: string
    stage: ProjectStage
    researchType: ResearchType
    skippedStages: ProjectStage[]
    color: string
    createdAt: string
  }
  workspace: {
    folder: '.'
    exports: 'exports'
    attachments: 'attachments'
  }
}

export function slugifyProjectTitle(title: string): string {
  const slug = (title || '')
    .trim()
    .replace(/[\\/:*?"<>|]+/g, ' ')
    .replace(/\s+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 60)
  return slug || `sciark-project-${Date.now()}`
}

export function buildProjectDescriptor(project: Project): ProjectFileDescriptor {
  return {
    format: PROJECT_FILE_FORMAT,
    version: 1,
    savedAt: new Date().toISOString(),
    project: {
      id: project.id,
      title: project.title,
      field: project.field,
      question: project.question,
      summary: project.summary,
      stage: project.stage,
      researchType: project.researchType,
      skippedStages: project.skippedStages,
      color: project.color,
      createdAt: project.createdAt
    },
    workspace: { folder: '.', exports: 'exports', attachments: 'attachments' }
  }
}

export function serializeProjectFile(project: Project): string {
  return `${JSON.stringify(buildProjectDescriptor(project), null, 2)}\n`
}

export function writeProjectFile(filePath: string, project: Project): void {
  mkdirSync(dirname(filePath), { recursive: true })
  writeFileSync(filePath, serializeProjectFile(project), 'utf8')
}

export function readProjectFile(filePath: string): Project {
  const raw = readFileSync(filePath, 'utf8')
  const data = JSON.parse(raw) as Partial<ProjectFileDescriptor>
  if (data.format !== PROJECT_FILE_FORMAT) {
    throw new Error('这不是 SciArk 课题文件（缺少 sciark-project 标记）。')
  }
  const p = data.project
  if (!p || typeof p.id !== 'string' || !p.id.trim() || typeof p.title !== 'string' || !p.title.trim()) {
    throw new Error('课题文件缺少必要的 id 或标题。')
  }
  const stage: ProjectStage = (['question', 'literature', 'design', 'data', 'writing', 'done'] as ProjectStage[]).includes(
    p.stage as ProjectStage
  )
    ? (p.stage as ProjectStage)
    : 'literature'
  const researchType = normalizeResearchType(p.researchType)
  return {
    id: p.id,
    title: p.title.trim(),
    field: typeof p.field === 'string' ? p.field : '',
    question: typeof p.question === 'string' ? p.question : '',
    summary: typeof p.summary === 'string' ? p.summary : '',
    stage,
    researchType,
    skippedStages: p.skippedStages !== undefined ? normalizeSkippedStages(p.skippedStages) : defaultSkippedStages(researchType),
    color: typeof p.color === 'string' && p.color ? p.color : '#244D40',
    createdAt: typeof p.createdAt === 'string' ? p.createdAt : new Date().toISOString(),
    updatedAt: new Date().toISOString(),
    archived: false,
    filePath
  }
}

/**
 * Create `<parentDir>/<slug>/<slug>.sciarkproj` plus exports/ and attachments/
 * subfolders. Returns the project file path.
 */
export function createProjectFolder(parentDir: string, project: Project, adoptExisting = false): string {
  const base = slugifyProjectTitle(project.title)
  let folder = join(parentDir, base)
  if (existsSync(folder) && adoptExisting) {
    const existingDescriptor = join(folder, `${base}${PROJECT_FILE_EXTENSION}`)
    if (existsSync(existingDescriptor)) {
      throw new Error('同名文件夹里已经有一个 SciArk 课题文件，请直接打开它，或改名后再建。')
    }
  } else {
    let suffix = 2
    while (existsSync(folder)) {
      folder = join(parentDir, `${base}-${suffix}`)
      suffix += 1
    }
  }
  mkdirSync(folder, { recursive: true })
  mkdirSync(join(folder, 'exports'), { recursive: true })
  mkdirSync(join(folder, 'attachments'), { recursive: true })
  const filePath = join(folder, `${base}${PROJECT_FILE_EXTENSION}`)
  writeProjectFile(filePath, { ...project, filePath })
  return filePath
}
