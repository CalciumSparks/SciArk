/**
 * SciArk 与外部科研工具的文件桥纯函数。
 *
 * 这里只做与文件系统无关的解析/序列化：
 * - Ester-Studio 的 .es 项目是 JSON 索引 + 同目录资产；本模块从 manifest 和资产文本中
 *   递归提取可识别的分子结构，不执行 Ester 代码、不修改其项目。
 * - Papilot 项目是普通 LaTeX 文件夹；本模块把文稿转成可被 Papilot 打开的 .tex，
 *   也从 Papilot 的 main.tex 读回章节与 LaTeX 源。
 */

import {
  createMolecule,
  inferBonds,
  normalizeElementSymbol,
  parseMol,
  parseXyz,
  type BondOrder,
  type Molecule,
  type MoleculeAtomInput
} from './molecule'
import { latexToSections, defaultLatexSource } from './latexTemplates'
import type { Draft, DraftSection } from './types'

export interface EsterImportedStructure {
  name: string
  source: string
  format: 'json' | 'mol' | 'xyz'
  molecule: Molecule
}

export interface EsterImportResult {
  projectId: string
  projectName: string
  indexPath: string
  appVersion?: string
  formatVersion?: number
  savedAt?: string
  assetCount: number
  structures: EsterImportedStructure[]
  warnings: string[]
}

export interface PapilotExportResult {
  folder: string
  mainFile: string
  texFile: string
  bibFile: string
  sectionCount: number
  warnings: string[]
}

export interface PapilotImportResult {
  folder: string
  mainFile: string
  title: string
  latexSource: string
  sections: DraftSection[]
  warnings: string[]
}

const MAX_STRUCTURES = 40
const MAX_WALK_DEPTH = 12

type JsonRecord = Record<string, unknown>

function isRecord(value: unknown): value is JsonRecord {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function text(value: unknown): string | undefined {
  return typeof value === 'string' && value.trim() ? value.trim() : undefined
}

function number(value: unknown): number | undefined {
  return typeof value === 'number' && Number.isFinite(value) ? value : undefined
}

function round(value: number): number {
  return Math.round(value * 1000) / 1000
}

function coordinate(atom: JsonRecord): { x: number; y: number; z: number } | null {
  const position = atom.position
  const x = number(atom.x) ?? (Array.isArray(position) ? number(position[0]) : number((position as JsonRecord | undefined)?.x))
  const y = number(atom.y) ?? (Array.isArray(position) ? number(position[1]) : number((position as JsonRecord | undefined)?.y))
  const z = number(atom.z) ?? (Array.isArray(position) ? number(position[2]) : number((position as JsonRecord | undefined)?.z))
  if (x === undefined || y === undefined || z === undefined) return null
  return { x: round(x), y: round(y), z: round(z) }
}

function parseAtom(value: unknown): { atom: MoleculeAtomInput; id?: string } | null {
  if (!isRecord(value)) return null
  const element = normalizeElementSymbol(text(value.element) ?? text(value.symbol) ?? text(value.atom))
  if (!element) return null
  const xyz = coordinate(value)
  if (!xyz) return null
  const charge = number(value.formalCharge) ?? number(value.charge)
  return {
    atom: {
      element,
      ...xyz,
      ...(charge === undefined ? {} : { charge })
    },
    id: text(value.id) ?? text(value.atomId)
  }
}

function normalizeBonds(value: unknown, ids: Array<string | undefined>, atomCount: number): { bonds: Array<{ a: number; b: number; order: number }>; warnings: string[] } {
  const warnings: string[] = []
  if (!Array.isArray(value)) return { bonds: [], warnings }
  const idIndex = new Map<string, number>()
  ids.forEach((id, index) => {
    if (id) idIndex.set(id, index)
  })
  const numericBonds = value.filter(isRecord).map((bond) => {
    const rawA = bond.a ?? bond.from ?? bond.begin
    const rawB = bond.b ?? bond.to ?? bond.end
    const index = (raw: unknown): number | null => {
      if (typeof raw === 'number' && Number.isInteger(raw)) return raw
      if (typeof raw === 'string') {
        if (/^\d+$/.test(raw)) return Number(raw)
        const found = idIndex.get(raw)
        return found === undefined ? null : found
      }
      return null
    }
    const a = index(rawA)
    const b = index(rawB)
    if (a === null || b === null) return null
    return { a, b, order: number(bond.order) ?? (bond.aromatic === true ? 1 : 1) }
  }).filter((bond): bond is { a: number; b: number; order: number } => bond !== null)

  const max = numericBonds.reduce((value, bond) => Math.max(value, bond.a, bond.b), -1)
  const oneBased = numericBonds.length > 0 && max >= atomCount && numericBonds.every((bond) => bond.a >= 1 && bond.b >= 1)
  const bonds: Array<{ a: number; b: number; order: number }> = []
  for (const bond of numericBonds) {
    const a = oneBased ? bond.a - 1 : bond.a
    const b = oneBased ? bond.b - 1 : bond.b
    if (a < 0 || b < 0 || a >= atomCount || b >= atomCount || a === b) {
      warnings.push(`跳过越界键 ${bond.a}–${bond.b}`)
      continue
    }
    bonds.push({ a, b, order: Math.min(3, Math.max(1, Math.round(bond.order))) })
  }
  return { bonds, warnings }
}

function structureFromRecord(
  value: JsonRecord,
  path: string,
  source: string,
  seen: Set<string>,
  warnings: string[]
): EsterImportedStructure | null {
  if (!Array.isArray(value.atoms) || value.atoms.length === 0) return null
  const parsed = value.atoms.map(parseAtom).filter((row): row is NonNullable<typeof row> => row !== null)
  if (parsed.length === 0) {
    warnings.push(`${path}: 原子缺少元素或坐标，已跳过`)
    return null
  }
  const atoms = parsed.map((row) => row.atom)
  const bondInfo = normalizeBonds(value.bonds, parsed.map((row) => row.id), atoms.length)
  warnings.push(...bondInfo.warnings.map((warning) => `${path}: ${warning}`))
  const name = text(value.name) ?? text(value.title) ?? text(value.id) ?? text(value.label) ?? path.split('.').pop() ?? 'Ester structure'
  const charge = number(value.charge) ?? atoms.reduce((sum, atom) => sum + (atom.charge ?? 0), 0)
  const molecule = createMolecule({
    name,
    atoms,
    charge,
    multiplicity: Math.max(1, Math.round(number(value.multiplicity) ?? 1)),
    metadata: { interop: 'ester', source, path }
  })
  if (bondInfo.bonds.length) {
    molecule.bonds = bondInfo.bonds.map((bond) => ({
      a: molecule.atoms[bond.a]!.id,
      b: molecule.atoms[bond.b]!.id,
      order: bond.order as BondOrder
    }))
  }
  if (!molecule.bonds.length) molecule.bonds = inferBonds(molecule)
  const signature = molecule.atoms
    .map((atom) => `${atom.element}:${atom.x.toFixed(2)},${atom.y.toFixed(2)},${atom.z.toFixed(2)}`)
    .join('|')
  if (seen.has(signature)) return null
  seen.add(signature)
  return {
    name: molecule.name,
    source,
    format: 'json',
    molecule
  }
}

function structureFromText(value: string, name: string, source: string, format: 'mol' | 'xyz', seen: Set<string>, warnings: string[]): EsterImportedStructure | null {
  const trimmed = value.trim()
  if (trimmed.length < 20) return null
  const molecule = format === 'mol' ? parseMol(trimmed, name) : parseXyz(trimmed, name)
  if (molecule.atoms.length === 0) {
    if (trimmed.includes('V2000') || /^\s*\d+\s*$/m.test(trimmed)) warnings.push(`${source}: 无法解析 ${format.toUpperCase()} 文本`)
    return null
  }
  if (!molecule.bonds.length) molecule.bonds = inferBonds(molecule)
  const signature = molecule.atoms.map((atom) => `${atom.element}:${atom.x.toFixed(2)},${atom.y.toFixed(2)},${atom.z.toFixed(2)}`).join('|')
  if (seen.has(signature)) return null
  seen.add(signature)
  return { name: molecule.name || name, source, format, molecule }
}

function walk(
  value: unknown,
  path: string,
  assetName: string,
  seen: Set<string>,
  out: EsterImportedStructure[],
  warnings: string[],
  depth = 0
): void {
  if (out.length >= MAX_STRUCTURES || depth > MAX_WALK_DEPTH) return
  if (Array.isArray(value)) {
    value.slice(0, 4000).forEach((row, index) => walk(row, `${path}[${index}]`, assetName, seen, out, warnings, depth + 1))
    return
  }
  if (!isRecord(value)) return

  const structure = structureFromRecord(value, path, assetName, seen, warnings)
  if (structure) {
    out.push(structure)
    return
  }

  const molfile = text(value.molfile)
  if (molfile) {
    const parsed = structureFromText(molfile, text(value.name) ?? 'Ester MOL', assetName, 'mol', seen, warnings)
    if (parsed) out.push(parsed)
  }
  const xyz = text(value.xyz)
  if (xyz) {
    const parsed = structureFromText(xyz, text(value.name) ?? 'Ester XYZ', assetName, 'xyz', seen, warnings)
    if (parsed) out.push(parsed)
  }

  for (const [key, child] of Object.entries(value)) {
    if (key === 'atoms' || key === 'bonds' || key === 'molfile' || key === 'xyz' || key === 'manifest') continue
    walk(child, `${path}.${key}`, assetName, seen, out, warnings, depth + 1)
  }
}

/**
 * 从 .es manifest 文本与资产文本提取结构。assetTexts 的键是 manifest 里的 relativePath。
 * 只读：不依赖 Node，也不写回 Ester 项目。
 */
export function parseEsterProject(manifestText: string, assetTexts: Record<string, string> = {}): EsterImportResult {
  const warnings: string[] = []
  let manifest: unknown
  try {
    manifest = JSON.parse(manifestText)
  } catch {
    throw new Error('无法读取 .es：文件不是有效的 JSON。')
  }
  if (!isRecord(manifest)) throw new Error('无法读取 .es：manifest 不是对象。')
  if (manifest.schema !== 'sciyue-project/v1') warnings.push(`未识别的 Ester schema：${String(manifest.schema ?? '缺失')}`)
  const projectId = text(manifest.projectId) ?? ''
  const assets = Array.isArray(manifest.assets) ? manifest.assets.filter(isRecord) : []
  const seen = new Set<string>()
  const structures: EsterImportedStructure[] = []
  walk(manifest.state, 'state', `${projectId || 'Ester'} / manifest`, seen, structures, warnings)

  for (const [relativePath, content] of Object.entries(assetTexts)) {
    if (structures.length >= MAX_STRUCTURES) break
    const name = relativePath.split(/[\\/]/).pop() ?? relativePath
    let parsedJson: unknown
    try {
      parsedJson = JSON.parse(content)
    } catch {
      parsedJson = null
    }
    if (parsedJson !== null) {
      walk(parsedJson, name, relativePath, seen, structures, warnings)
      continue
    }
    const looksMol = /V2000|V3000/.test(content)
    const looksXyz = /^\s*\d+\s*\n\s*[^\n]+/m.test(content)
    if (looksMol || looksXyz) {
      const parsed = structureFromText(content, name.replace(/\.[^.]+$/, ''), relativePath, looksMol ? 'mol' : 'xyz', seen, warnings)
      if (parsed) structures.push(parsed)
    }
  }

  if (structures.length === 0) {
    warnings.push('没有从 Ester 项目中找到可导入的分子结构；请确认项目包含结构文档或 XYZ/MOL 来源。')
  }
  return {
    projectId,
    projectName: text(manifest.projectName) ?? text(manifest.kind) ?? 'Ester 项目',
    indexPath: '',
    appVersion: text(manifest.appVersion),
    formatVersion: number(manifest.formatVersion),
    savedAt: text(manifest.savedAt),
    assetCount: assets.length,
    structures: structures.slice(0, MAX_STRUCTURES),
    warnings: [...new Set(warnings)].slice(0, 30)
  }
}

export function papilotFolderName(title: string): string {
  const slug = title
    .toLowerCase()
    .replace(/[^a-z0-9\u4e00-\u9fa5]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 60)
  return `papilot-${slug || 'sciark-paper'}`
}

/** 把 Draft 转成 Papilot 可打开的 LaTeX；已有完整 LaTeX 源时原样保留。 */
export function draftToPapilotLatex(draft: Draft): string {
  const existing = draft.latexSource?.trim()
  if (existing && /\\documentclass/.test(existing)) return existing
  const source = defaultLatexSource(draft)
  const header = `% Generated by SciArk ${new Date().toISOString()} — edit in Papilot, then import back.\n`
  return `${header}${source}`
}

function latexFragmentToMarkdown(text: string): string {
  return text
    .replace(/\\textbf\s*\{([^{}]*)\}/g, '**$1**')
    .replace(/\\textit\s*\{([^{}]*)\}/g, '*$1*')
    .replace(/\\emph\s*\{([^{}]*)\}/g, '*$1*')
    .replace(/\\underline\s*\{([^{}]*)\}/g, '$1')
    .replace(/\\noindent\b/g, '')
    .replace(/\\label\s*\{[^{}]*\}/g, '')
    .replace(/\\%|\\_|\\&|\\#/g, (escape) => escape[1] ?? '')
    .replace(/\\cite\s*\{([^{}]+)\}/g, '[$1]')
    .replace(/~+/g, ' ')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
}

function papilotSectionKey(title: string, index: number): string {
  const normalized = title.toLowerCase().replace(/^\d+[.、]\s*/, '').trim()
  if (/^(abstract|摘要)$/.test(normalized)) return 'abstract'
  if (/^(introduction|引言|绪论)$/.test(normalized)) return 'introduction'
  if (/^(results|结果|结果与分析)$/.test(normalized)) return 'results'
  if (/^(discussion|讨论)$/.test(normalized)) return 'discussion'
  if (/^(methods|method|方法|研究方法)$/.test(normalized)) return 'methods'
  if (/^(references|bibliography|参考文献)$/.test(normalized)) return 'references'
  return `latex-${index + 1}`
}

export function parsePapilotLatex(latexSource: string): { title: string; sections: DraftSection[]; warnings: string[] } {
  const warnings: string[] = []
  const titleMatch = /\\title\s*\{([^{}]*)\}/.exec(latexSource)
  const title = titleMatch?.[1]?.trim() || 'Papilot 文稿'
  let sections = latexToSections(latexSource).map((section, index) => {
    const content = latexFragmentToMarkdown(
      section.content.replace(/\\end\{document\}[\s\S]*$/, '').trim()
    )
    return {
      ...section,
      key: papilotSectionKey(section.title, index),
      content,
      wordCount: content.replace(/\s+/g, '').length
    }
  })
  const abstractMatch = /\\begin\{abstract\}([\s\S]*?)\\end\{abstract\}/.exec(latexSource)
  if (abstractMatch && !sections.some((section) => /^(abstract|摘要)$/i.test(section.title.trim()))) {
    const content = latexFragmentToMarkdown(abstractMatch[1]!.trim())
    sections = [{
      key: 'abstract',
      title: '摘要',
      content,
      wordCount: content.replace(/\s+/g, '').length
    }, ...sections]
  }
  if (!sections.length) {
    const bodyMatch = /\\begin\{document\}([\s\S]*?)\\end\{document\}/.exec(latexSource)
    const body = (bodyMatch?.[1] ?? latexSource).trim()
    if (body) {
      sections = [{
        key: 'manuscript',
        title,
        content: body,
        wordCount: body.replace(/\s+/g, '').length
      }]
      warnings.push('没有识别到 \\section，已把全文作为单节导入。')
    }
  }
  return { title, sections, warnings }
}
