import { mkdtempSync, readFileSync, rmSync, existsSync, statSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { buildProjectDescriptor, createProjectFolder, readProjectFile, serializeProjectFile, slugifyProjectTitle } from '../src/main/projectFiles'
import type { Project } from '../src/shared/types'

const baseProject: Project = {
  id: 'project-1',
  title: '现代人工智能是效率外挂还是思维代偿',
  field: '人工智能',
  question: '生成式 AI 如何影响大学生的批判性思维？',
  summary: '',
  stage: 'literature',
  researchType: 'review',
  skippedStages: ['design', 'data'],
  color: '#244D40',
  createdAt: '2026-11-01T00:00:00.000Z',
  updatedAt: '2026-11-01T00:00:00.000Z',
  archived: false,
  filePath: null
}

const tempDirs: string[] = []
afterEach(() => {
  for (const dir of tempDirs.splice(0)) rmSync(dir, { recursive: true, force: true })
})

function tempDir(): string {
  const dir = mkdtempSync(join(tmpdir(), 'sciark-project-'))
  tempDirs.push(dir)
  return dir
}

describe('project file format', () => {
  it('serializes a descriptor with format and workspace folders', () => {
    const parsed = JSON.parse(serializeProjectFile(baseProject)) as Record<string, unknown>
    expect(parsed.format).toBe('sciark-project')
    expect(parsed.version).toBe(1)
    const project = parsed.project as Record<string, unknown>
    expect(project.id).toBe('project-1')
    expect(project.researchType).toBe('review')
    expect(project.skippedStages).toEqual(['design', 'data'])
    expect((parsed.workspace as Record<string, unknown>).exports).toBe('exports')
  })

  it('reads its own output back', () => {
    const dir = tempDir()
    const folder = createProjectFolder(dir, baseProject)
    expect(existsSync(folder)).toBe(true)
    const loaded = readProjectFile(folder)
    expect(loaded.id).toBe(baseProject.id)
    expect(loaded.title).toBe(baseProject.title)
    expect(loaded.filePath).toBe(folder)
  })

  it('creates a folder with exports and attachments subfolders', () => {
    const dir = tempDir()
    const file = createProjectFolder(dir, baseProject)
    const folder = join(dir, slugifyProjectTitle(baseProject.title))
    expect(file.startsWith(folder)).toBe(true)
    expect(statSync(join(folder, 'exports')).isDirectory()).toBe(true)
    expect(statSync(join(folder, 'attachments')).isDirectory()).toBe(true)
    expect(readFileSync(file, 'utf8')).toContain('sciark-project')
  })

  it('avoids colliding with an existing folder', () => {
    const dir = tempDir()
    createProjectFolder(dir, baseProject)
    const second = createProjectFolder(dir, baseProject)
    expect(second).toContain(`${slugifyProjectTitle(baseProject.title)}-2`)
  })

  it('adopts an existing folder and keeps unrelated files', () => {
    const dir = tempDir()
    const folder = join(dir, slugifyProjectTitle(baseProject.title))
    require('node:fs').mkdirSync(folder, { recursive: true })
    require('node:fs').writeFileSync(join(folder, 'existing-paper.pdf'), 'pdf', 'utf8')
    const file = createProjectFolder(dir, baseProject, true)
    expect(file.startsWith(folder)).toBe(true)
    expect(existsSync(join(folder, 'existing-paper.pdf'))).toBe(true)
    expect(() => createProjectFolder(dir, baseProject, true)).toThrow(/已经有一个/)
  })

  it('rejects files from other applications', () => {
    const dir = tempDir()
    const bogus = join(dir, 'other.sciarkproj')
    require('node:fs').writeFileSync(bogus, JSON.stringify({ hello: 'world' }), 'utf8')
    expect(() => readProjectFile(bogus)).toThrow(/SciArk/)
    expect(buildProjectDescriptor(baseProject).project.title).toContain('人工智能')
  })
})
