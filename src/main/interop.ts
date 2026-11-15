import { existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, realpathSync, statSync, writeFileSync } from 'node:fs'
import { dirname, extname, join, relative, resolve, sep } from 'node:path'
import type { Draft } from '../shared/types'
import {
  draftToPapilotLatex,
  papilotFolderName,
  parseEsterProject,
  parsePapilotLatex,
  type EsterImportResult,
  type PapilotExportResult,
  type PapilotImportResult
} from '../shared/interop'

const MAX_TEXT_BYTES = 8 * 1024 * 1024
const MAX_PROJECT_BYTES = 40 * 1024 * 1024
const MAX_SCAN_ENTRIES = 600

function isInside(root: string, target: string): boolean {
  const rel = relative(root, target)
  return rel === '' || (!!rel && !rel.startsWith('..') && !rel.startsWith(`..${sep}`))
}

function safeReal(path: string): string | null {
  try {
    return realpathSync(path)
  } catch {
    return null
  }
}

function readText(path: string, limit = MAX_TEXT_BYTES): string | null {
  try {
    const stat = statSync(path)
    if (!stat.isFile() || stat.size > limit) return null
    const buffer = readFileSync(path)
    if (buffer.includes(0)) return null
    return buffer.toString('utf8')
  } catch {
    return null
  }
}

/**
 * 只读 Ester 项目。manifest 中 asset 的 relativePath 必须位于项目目录内；
 * 跳过符号链接、二进制资产和超大文件，不触碰 .sy-writer.lock。
 */
export function readEsterProject(esPath: string): EsterImportResult {
  const manifestPath = resolve(esPath)
  if (extname(manifestPath).toLowerCase() !== '.es') throw new Error('请选择 Ester 的 .es 项目入口文件。')
  const manifestText = readText(manifestPath, 4 * 1024 * 1024)
  if (!manifestText) throw new Error('无法读取 .es 文件（可能过大或不是文本）。')
  let manifest: unknown
  try {
    manifest = JSON.parse(manifestText)
  } catch {
    throw new Error('无法解析 .es：文件不是有效 JSON。')
  }
  const root = dirname(manifestPath)
  const rootReal = safeReal(root)
  if (!rootReal) throw new Error('无法定位 Ester 项目目录。')
  const assets = (manifest as { assets?: unknown }).assets
  const assetTexts: Record<string, string> = {}
  let total = 0
  if (Array.isArray(assets)) {
    for (const item of assets) {
      if (!item || typeof item !== 'object') continue
      const relativePath = (item as { relativePath?: unknown }).relativePath
      if (typeof relativePath !== 'string' || !relativePath || relativePath.length > 500) continue
      const candidate = resolve(rootReal, relativePath)
      const candidateReal = safeReal(candidate)
      if (!candidateReal || !isInside(rootReal, candidateReal)) continue
      try {
        if (lstatSync(candidate).isSymbolicLink()) continue
      } catch {
        continue
      }
      const extension = extname(relativePath).toLowerCase()
      const textLike = ['.json', '.mol', '.sdf', '.xyz', '.txt', '.in', '.inp', '.gjf', '.com'].includes(extension) || extension === '.bin'
      if (!textLike || total >= MAX_PROJECT_BYTES) continue
      const content = readText(candidateReal)
      if (!content) continue
      total += Buffer.byteLength(content)
      assetTexts[relativePath] = content
    }
  }
  const result = parseEsterProject(manifestText, assetTexts)
  return { ...result, indexPath: manifestPath }
}

function uniqueFolder(parent: string, name: string): string {
  let candidate = join(parent, name)
  if (!existsSync(candidate)) return candidate
  for (let index = 2; index < 100; index += 1) {
    candidate = join(parent, `${name}-${index}`)
    if (!existsSync(candidate)) return candidate
  }
  throw new Error('目标目录中同名 Papilot 项目过多，请换一个保存位置。')
}

function readmeText(draft: Draft, folder: string): string {
  return [
    '# SciArk → Papilot',
    '',
    `- 文稿：${draft.title}`,
    `- 导出时间：${new Date().toISOString()}`,
    `- 项目目录：${folder}`,
    '',
    '在 Papilot 中选择「Open Folder」打开本目录即可。Papilot 会自动识别 paper/main.tex，',
    '初始化 Git 并编译。SciArk 不修改 Papilot 的审阅记录；在 Papilot 完成审阅后，',
    '回到 SciArk 的写作舱选择「从 Papilot 导入」即可读回 main.tex。',
    '',
    '如果 Papilot 提示缺少参考文献，请编辑 paper/references.bib。',
    ''
  ].join('\n')
}

export function exportPapilotProject(draft: Draft, parentDir: string): PapilotExportResult {
  const parent = resolve(parentDir)
  if (!existsSync(parent) || !statSync(parent).isDirectory()) throw new Error('请选择一个已存在的文件夹。')
  const folder = uniqueFolder(parent, papilotFolderName(draft.title))
  const paperDir = join(folder, 'paper')
  mkdirSync(paperDir, { recursive: true })
  const tex = draftToPapilotLatex(draft)
  const mainFile = join(paperDir, 'main.tex')
  const bibFile = join(paperDir, 'references.bib')
  writeFileSync(mainFile, tex, 'utf8')
  writeFileSync(bibFile, '% Add BibTeX entries here, or replace with your Zotero export.\n', 'utf8')
  writeFileSync(join(folder, 'README-SCIARK.md'), readmeText(draft, folder), 'utf8')
  writeFileSync(join(folder, 'sciark-export.json'), JSON.stringify({
    schema: 'sciark-papilot-export/v1',
    draftId: draft.id,
    projectId: draft.projectId,
    title: draft.title,
    exportedAt: new Date().toISOString(),
    main: 'paper/main.tex',
    sectionKeys: draft.sections.map((section) => section.key),
    sectionTitles: draft.sections.map((section) => section.title)
  }, null, 2), 'utf8')
  return {
    folder,
    mainFile,
    texFile: mainFile,
    bibFile,
    sectionCount: draft.sections.length,
    warnings: draft.latexSource?.trim() ? [] : ['文稿没有完整 LaTeX 源，已按章节生成基础 article 模板；请在 Papilot 中检查引用与排版。']
  }
}

function findTexIn(folder: string, depth = 0): string | null {
  if (depth > 4) return null
  let entries: string[]
  try {
    entries = readdirSync(folder)
  } catch {
    return null
  }
  const preferred = entries.find((entry) => /^main\.tex$/i.test(entry))
  if (preferred) return join(folder, preferred)
  let count = 0
  for (const entry of entries) {
    if (count++ > MAX_SCAN_ENTRIES) break
    if (entry === '.git' || entry === 'node_modules' || entry.startsWith('.')) continue
    const full = join(folder, entry)
    try {
      const stat = lstatSync(full)
      if (stat.isSymbolicLink()) continue
      if (stat.isDirectory()) {
        const found = findTexIn(full, depth + 1)
        if (found) return found
      } else if (/\.tex$/i.test(entry)) {
        const text = readText(full, 2 * 1024 * 1024)
        if (text && /\\documentclass/.test(text)) return full
      }
    } catch {
      continue
    }
  }
  return null
}

function papilotSettingsMain(folder: string): string | null {
  const settingsPath = join(folder, '.git', 'papilot', 'settings.json')
  const text = readText(settingsPath, 512 * 1024)
  if (!text) return null
  try {
    const value = JSON.parse(text) as { main?: unknown; source_dir?: unknown }
    if (typeof value.main !== 'string' || !value.main.trim()) return null
    const base = typeof value.source_dir === 'string' && value.source_dir.trim()
      ? join(folder, value.source_dir)
      : folder
    const candidates = [resolve(folder, value.main), resolve(base, value.main)]
    for (const candidate of candidates) {
      if (!isInside(folder, candidate) || !existsSync(candidate)) continue
      return candidate
    }
    return null
  } catch {
    return null
  }
}

/** 读取 Papilot 项目：优先 .git/papilot/settings.json 的 main，其次扫描 main.tex。 */
export function readPapilotProject(folder: string): PapilotImportResult {
  const root = resolve(folder)
  if (!existsSync(root) || !statSync(root).isDirectory()) throw new Error('请选择 Papilot 项目文件夹。')
  const configured = papilotSettingsMain(root)
  const mainFile = configured && existsSync(configured) ? configured : findTexIn(root)
  if (!mainFile) throw new Error('没有在文件夹中找到包含 \\documentclass 的 .tex；请选择 Papilot 项目根目录或 paper 目录。')
  const latexSource = readText(mainFile, 8 * 1024 * 1024)
  if (!latexSource) throw new Error('main.tex 过大或无法作为 UTF-8 文本读取。')
  const parsed = parsePapilotLatex(latexSource)
  return {
    folder: root,
    mainFile,
    title: parsed.title,
    latexSource,
    sections: parsed.sections,
    warnings: parsed.warnings
  }
}
