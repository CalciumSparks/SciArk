/**
 * 轻量 SMILES 解析器。
 *
 * 目标不是完整实现 OpenSMILES，而是在分子工作台里把常见有机/药物 SMILES
 * 尽快变成可编辑的三维结构：支持有机子集、芳香小写原子、方括号原子、
 * 分支、环闭合、单/双/三键、点分隔片段与形式电荷。手性 @/@@、同位素和
 * 原子映射只解析不参与几何，生成的坐标用于预览，不宣称是量子化学构型。
 */
import {
  createMolecule,
  type Molecule,
  type MoleculeAtomInput,
  type MoleculeBondInput
} from './molecule'

interface ParsedAtom {
  element: string
  aromatic: boolean
  charge: number
  explicitH: number
  bracket: boolean
}

interface PendingRing {
  atom: number
  order?: number
  aromatic?: boolean
}

const ORGANIC_TWO_LETTER = new Set(['Cl', 'Br'])
const ORGANIC_ONE_LETTER = new Set(['B', 'C', 'N', 'O', 'P', 'S', 'F', 'I'])
const AROMATIC = new Set(['b', 'c', 'n', 'o', 'p', 's'])

const VALENCE: Record<string, number> = {
  H: 1, B: 3, C: 4, N: 3, O: 2, F: 1, Si: 4, P: 3, S: 2, Cl: 1, Br: 1, I: 1
}

function bondOrderFromSymbol(symbol: string | undefined): number | undefined {
  if (!symbol) return undefined
  if (symbol === '-') return 1
  if (symbol === '=') return 2
  if (symbol === '#') return 3
  if (symbol === ':' || symbol === '/' || symbol === '\\') return 1
  return undefined
}

function parseBracketAtom(raw: string): ParsedAtom | null {
  // [13CH2-]、[nH]、[O-]、[NH4+]、[C@@H]
  let text = raw
  text = text.replace(/^\d+/, '') // isotope
  const elementMatch = text.match(/^([A-Z][a-z]?|[bcnops]|\*)/)
  if (!elementMatch) return null
  const symbol = elementMatch[1]
  text = text.slice(symbol.length)
  text = text.replace(/^@@?/, '') // chirality
  const hMatch = text.match(/^H(\d*)/)
  const explicitH = hMatch ? (hMatch[1] ? Number(hMatch[1]) : 1) : 0
  if (hMatch) text = text.slice(hMatch[0].length)
  let charge = 0
  const chargeMatch = text.match(/^([+-])(\d*)/)
  if (chargeMatch) {
    const magnitude = chargeMatch[2] ? Number(chargeMatch[2]) : 1
    charge = chargeMatch[1] === '+' ? magnitude : -magnitude
  }
  if (symbol === '*') return { element: 'C', aromatic: false, charge, explicitH, bracket: true }
  const aromatic = symbol.length === 1 && AROMATIC.has(symbol)
  const element = aromatic ? symbol.toUpperCase() : symbol
  return { element, aromatic, charge, explicitH, bracket: true }
}

function parseOrganicAtom(char: string, next: string | undefined): ParsedAtom | null {
  if (char === '*') return { element: 'C', aromatic: false, charge: 0, explicitH: 0, bracket: true }
  if (AROMATIC.has(char)) {
    return { element: char.toUpperCase(), aromatic: true, charge: 0, explicitH: 0, bracket: false }
  }
  if (next && ORGANIC_TWO_LETTER.has(char + next)) {
    return { element: char + next, aromatic: false, charge: 0, explicitH: 0, bracket: false }
  }
  if (ORGANIC_ONE_LETTER.has(char)) {
    return { element: char, aromatic: false, charge: 0, explicitH: 0, bracket: false }
  }
  return null
}

function implicitHydrogens(atom: ParsedAtom, bondOrderSum: number): number {
  if (atom.aromatic) {
    if (atom.element === 'C') return Math.max(0, Math.round(3 - bondOrderSum))
    if (atom.element === 'N') return 0 // 吡啶型氮；[nH] 需显式写
    if (atom.element === 'O' || atom.element === 'S') return Math.max(0, Math.round(2 - bondOrderSum))
    return 0
  }
  const valence = VALENCE[atom.element] ?? 0
  if (!valence) return 0
  return Math.max(0, Math.round(valence - bondOrderSum - Math.abs(atom.charge)))
}

/**
 * 生成确定性的三维预览坐标：先用哈希球面撒点，再跑弹簧-斥力松弛。
 * 对 200 个原子以内足够稳定，结果不做化学精度承诺。
 */
function layoutMolecule(atoms: MoleculeAtomInput[], bonds: MoleculeBondInput[]): void {
  const n = atoms.length
  if (!n) return
  const adjacency = Array.from({ length: n }, () => [] as number[])
  for (const bond of bonds) {
    const a = atoms.findIndex((atom) => atom.id === bond.a)
    const b = atoms.findIndex((atom) => atom.id === bond.b)
    if (a >= 0 && b >= 0) {
      adjacency[a].push(b)
      adjacency[b].push(a)
    }
  }
  let seed = 0x9e3779b9
  const random = (): number => {
    seed ^= seed << 13
    seed ^= seed >>> 17
    seed ^= seed << 5
    return ((seed >>> 0) / 0xffffffff) * 2 - 1
  }
  const radius = Math.max(2.4, Math.cbrt(n) * 1.7)
  for (const atom of atoms) {
    const u = random()
    const v = random()
    const w = random()
    const length = Math.sqrt(u * u + v * v + w * w) || 1
    atom.x = (u / length) * radius
    atom.y = (v / length) * radius
    atom.z = (w / length) * radius
  }
  const target = (i: number, j: number): number =>
    atoms[i].element === 'H' || atoms[j].element === 'H' ? 1.09 : 1.5
  for (let iteration = 0; iteration < 180; iteration++) {
    const fx = new Float64Array(n)
    const fy = new Float64Array(n)
    const fz = new Float64Array(n)
    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        let dx = atoms[i].x - atoms[j].x
        let dy = atoms[i].y - atoms[j].y
        let dz = atoms[i].z - atoms[j].z
        let d2 = dx * dx + dy * dy + dz * dz
        if (d2 < 0.04) {
          dx += random() * 0.12
          dy += random() * 0.12
          dz += random() * 0.12
          d2 = dx * dx + dy * dy + dz * dz + 0.04
        }
        const force = 1.7 / d2
        const d = Math.sqrt(d2)
        fx[i] += (dx / d) * force
        fy[i] += (dy / d) * force
        fz[i] += (dz / d) * force
        fx[j] -= (dx / d) * force
        fy[j] -= (dy / d) * force
        fz[j] -= (dz / d) * force
      }
    }
    for (let i = 0; i < n; i++) {
      for (const j of adjacency[i]) {
        if (j <= i) continue
        const dx = atoms[j].x - atoms[i].x
        const dy = atoms[j].y - atoms[i].y
        const dz = atoms[j].z - atoms[i].z
        const d = Math.sqrt(dx * dx + dy * dy + dz * dz) || 0.01
        const force = (d - target(i, j)) * 0.42
        const ux = (dx / d) * force
        const uy = (dy / d) * force
        const uz = (dz / d) * force
        fx[i] += ux
        fy[i] += uy
        fz[i] += uz
        fx[j] -= ux
        fy[j] -= uy
        fz[j] -= uz
      }
    }
    const step = iteration < 80 ? 0.22 : 0.09
    for (let i = 0; i < n; i++) {
      atoms[i].x += Math.max(-0.5, Math.min(0.5, fx[i] * step))
      atoms[i].y += Math.max(-0.5, Math.min(0.5, fy[i] * step))
      atoms[i].z += Math.max(-0.5, Math.min(0.5, fz[i] * step))
    }
    // 每 20 步重新居中，避免整体漂移
    if (iteration % 20 === 19) {
      const cx = atoms.reduce((sum, atom) => sum + atom.x, 0) / n
      const cy = atoms.reduce((sum, atom) => sum + atom.y, 0) / n
      const cz = atoms.reduce((sum, atom) => sum + atom.z, 0) / n
      for (const atom of atoms) {
        atom.x -= cx
        atom.y -= cy
        atom.z -= cz
      }
    }
  }
}

export interface SmilesParseResult {
  molecule: Molecule
  error?: string
  atomCount: number
  bondCount: number
}

/**
 * 解析 SMILES。失败时返回空分子（metadata.error 说明原因），不抛异常。
 */
export function parseSmiles(input: string, name?: string): SmilesParseResult {
  const smiles = input.trim()
  const fallback = (error: string): SmilesParseResult => {
    const molecule = createMolecule({ name: name?.trim() || smiles || 'SMILES' })
    molecule.metadata = { ...(molecule.metadata ?? {}), smiles, source: 'smiles', error }
    return { molecule, error, atomCount: 0, bondCount: 0 }
  }
  if (!smiles) return fallback('请输入 SMILES 结构式。')
  if (smiles.length > 5000) return fallback('SMILES 过长（上限 5000 字符）。')

  const atoms: (MoleculeAtomInput & { id: string; x: number; y: number; z: number })[] = []
  const parsedAtoms: ParsedAtom[] = []
  const bonds: (MoleculeBondInput & { a: string; b: string; order: number })[] = []
  const pendingRings = new Map<string, PendingRing>()
  const branchStack: number[] = []
  let current: number | null = null
  let pendingBond: number | undefined
  let totalCharge = 0
  let i = 0

  const addAtom = (parsed: ParsedAtom): number => {
    const index = atoms.length
    atoms.push({
      id: `a${index + 1}`,
      element: parsed.element,
      x: 0,
      y: 0,
      z: 0,
      ...(parsed.charge ? { charge: parsed.charge } : {})
    })
    totalCharge += parsed.charge
    parsedAtoms.push(parsed)
    if (current !== null) {
      bonds.push({ a: atoms[current].id, b: atoms[index].id, order: pendingBond ?? 1 })
    }
    pendingBond = undefined
    return index
  }

  while (i < smiles.length) {
    const char = smiles[i]
    if (char === ' ') { i++; continue }
    if (char === '(') {
      if (current === null) return fallback('SMILES 括号前缺少原子。')
      branchStack.push(current)
      i++
      continue
    }
    if (char === ')') {
      if (!branchStack.length) return fallback('SMILES 括号不匹配。')
      current = branchStack.pop() ?? null
      i++
      continue
    }
    if (char === '.') {
      current = null
      pendingBond = undefined
      i++
      continue
    }
    if ('-=#:/\\'.includes(char)) {
      pendingBond = bondOrderFromSymbol(char)
      i++
      continue
    }
    if (char === '[') {
      const end = smiles.indexOf(']', i + 1)
      if (end < 0) return fallback('SMILES 方括号未闭合。')
      const parsed = parseBracketAtom(smiles.slice(i + 1, end))
      if (!parsed) return fallback(`无法识别方括号原子 [${smiles.slice(i + 1, end)}]。`)
      current = addAtom(parsed)
      i = end + 1
      continue
    }
    if (char === '%') {
      const digits = smiles.slice(i + 1, i + 3)
      if (!/^\d{2}$/.test(digits)) return fallback('SMILES 环闭合编号应为 %nn。')
      const key = `%${digits}`
      const pending = pendingRings.get(key)
      if (pending) {
        if (current === null) return fallback('SMILES 环闭合缺少原子。')
        bonds.push({ a: atoms[pending.atom].id, b: atoms[current].id, order: pending.order ?? pendingBond ?? 1 })
        pendingRings.delete(key)
      } else if (current !== null) {
        pendingRings.set(key, { atom: current, order: pendingBond })
      }
      pendingBond = undefined
      i += 3
      continue
    }
    if (char >= '0' && char <= '9') {
      const key = char
      const pending = pendingRings.get(key)
      if (pending) {
        if (current === null) return fallback('SMILES 环闭合缺少原子。')
        bonds.push({ a: atoms[pending.atom].id, b: atoms[current].id, order: pending.order ?? pendingBond ?? 1 })
        pendingRings.delete(key)
      } else if (current !== null) {
        pendingRings.set(key, { atom: current, order: pendingBond })
      }
      pendingBond = undefined
      i++
      continue
    }
    const next = smiles[i + 1]
    const parsed = parseOrganicAtom(char, next)
    if (!parsed) return fallback(`无法识别 SMILES 片段 “${char}”（位置 ${i + 1}）。`)
    current = addAtom(parsed)
    i += parsed.element.length > 1 && !parsed.aromatic ? 2 : 1
  }

  if (branchStack.length) return fallback('SMILES 分支括号未闭合。')
  if (pendingRings.size) return fallback('SMILES 存在未闭合的环编号。')
  if (!atoms.length) return fallback('SMILES 没有解析出任何原子。')

  // 隐式氢：先按重原子键级求和，再把 H 作为显式原子加入，便于三维预览与导出。
  const heavyCount = atoms.length
  for (let index = 0; index < heavyCount; index++) {
    const id = atoms[index].id
    const orderSum = bonds
      .filter((bond) => bond.a === id || bond.b === id)
      .reduce((sum, bond) => sum + bond.order, 0)
    const parsed = parsedAtoms[index]
    const hCount = parsed.bracket ? parsed.explicitH : implicitHydrogens(parsed, orderSum)
    for (let h = 0; h < hCount; h++) {
      atoms.push({ id: `h${atoms.length + 1}`, element: 'H', x: 0, y: 0, z: 0 })
      bonds.push({ a: id, b: atoms[atoms.length - 1].id, order: 1 })
    }
  }

  layoutMolecule(atoms, bonds)
  const molecule = createMolecule({
    name: name?.trim() || smiles,
    atoms,
    bonds,
    charge: totalCharge,
    metadata: { smiles, source: 'smiles' }
  })
  return { molecule, atomCount: atoms.length, bondCount: bonds.length }
}

export function smilesToMolecule(input: string, name?: string): Molecule {
  return parseSmiles(input, name).molecule
}
