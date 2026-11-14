/**
 * SciArk 3D 分子工作台的共享纯函数层。
 *
 * 这里只放与运行环境无关的 TypeScript 逻辑：类型、元素表、分子的不可变编辑、
 * XYZ/PDB 解析与序列化、共价键推断、分子式/分子量，以及 Gaussian/ORCA 输入生成
 * 与输出解析。所有解析函数都不抛异常：无法解析时返回空分子或安全默认值，并在
 * 返回值的 `metadata.error` / `errors` 中写中文说明，便于界面直接展示。
 *
 * 设计约定：
 * - 键用原子 id 引用（`a`/`b`），而不是数组下标，便于不可变编辑与 React 渲染。
 * - 解析得到的坐标单位为 Å；能量为 Hartree；HOMO/LUMO/gap 统一换算为 eV。
 * - 时间戳使用 ISO 8601 字符串。
 */

export interface Vec3 {
  x: number
  y: number
  z: number
}

export interface ElementInfo {
  symbol: string
  name: string
  nameZh: string
  atomicNumber: number
  atomicMass: number
  covalentRadius: number
  vdwRadius: number
  color: string
}

export type BondOrder = 1 | 2 | 3

export interface MoleculeAtom {
  id: string
  element: string
  x: number
  y: number
  z: number
  /** 原子电荷（可以是形式电荷，也可以保留 XYZ 里的部分电荷）。 */
  charge?: number
  /** 原子标签，例如 PDB 中的 H1/OXT。 */
  label?: string
}

/** 创建分子/原子时允许省略 id、允许宽松类型。 */
export interface MoleculeAtomInput {
  id?: string
  element: string
  x: number
  y: number
  z: number
  charge?: number
  label?: string
}

export interface MoleculeAtomPatch {
  element?: string
  x?: number
  y?: number
  z?: number
  /** 传 null 表示删除电荷。 */
  charge?: number | null
  /** 传 null 表示删除标签。 */
  label?: string | null
}

export interface MoleculeBond {
  a: string
  b: string
  order: BondOrder
}

export interface MoleculeBondInput {
  a: string
  b: string
  order?: number
}

export interface Molecule {
  version: 1
  name: string
  atoms: MoleculeAtom[]
  bonds: MoleculeBond[]
  charge: number
  multiplicity: number
  createdAt: string
  updatedAt: string
  metadata?: Record<string, unknown>
}

export interface MoleculeInit {
  name?: string
  atoms?: MoleculeAtomInput[]
  bonds?: MoleculeBondInput[]
  charge?: number
  multiplicity?: number
  createdAt?: string
  updatedAt?: string
  metadata?: Record<string, unknown>
}

// ---------------------------------------------------------------------------
// 元素表：覆盖 H..Bi（含任务要求的全部元素），数据为常用近似值。
// ---------------------------------------------------------------------------

interface ElementSeed {
  symbol: string
  name: string
  nameZh: string
  atomicNumber: number
  atomicMass: number
  covalentRadius: number
  vdwRadius: number
  color: string
}

const ELEMENT_SEEDS: ElementSeed[] = [
  { symbol: 'H', name: 'Hydrogen', nameZh: '氢', atomicNumber: 1, atomicMass: 1.008, covalentRadius: 0.31, vdwRadius: 1.2, color: '#FFFFFF' },
  { symbol: 'He', name: 'Helium', nameZh: '氦', atomicNumber: 2, atomicMass: 4.0026, covalentRadius: 0.28, vdwRadius: 1.4, color: '#D9FFFF' },
  { symbol: 'Li', name: 'Lithium', nameZh: '锂', atomicNumber: 3, atomicMass: 6.94, covalentRadius: 1.28, vdwRadius: 1.82, color: '#CC80FF' },
  { symbol: 'Be', name: 'Beryllium', nameZh: '铍', atomicNumber: 4, atomicMass: 9.0122, covalentRadius: 0.96, vdwRadius: 1.53, color: '#C2FF00' },
  { symbol: 'B', name: 'Boron', nameZh: '硼', atomicNumber: 5, atomicMass: 10.81, covalentRadius: 0.84, vdwRadius: 1.92, color: '#FFB5B5' },
  { symbol: 'C', name: 'Carbon', nameZh: '碳', atomicNumber: 6, atomicMass: 12.011, covalentRadius: 0.76, vdwRadius: 1.7, color: '#909090' },
  { symbol: 'N', name: 'Nitrogen', nameZh: '氮', atomicNumber: 7, atomicMass: 14.007, covalentRadius: 0.71, vdwRadius: 1.55, color: '#3050F8' },
  { symbol: 'O', name: 'Oxygen', nameZh: '氧', atomicNumber: 8, atomicMass: 15.999, covalentRadius: 0.66, vdwRadius: 1.52, color: '#FF0D0D' },
  { symbol: 'F', name: 'Fluorine', nameZh: '氟', atomicNumber: 9, atomicMass: 18.998, covalentRadius: 0.57, vdwRadius: 1.47, color: '#90E050' },
  { symbol: 'Ne', name: 'Neon', nameZh: '氖', atomicNumber: 10, atomicMass: 20.18, covalentRadius: 0.58, vdwRadius: 1.54, color: '#B3E3F5' },
  { symbol: 'Na', name: 'Sodium', nameZh: '钠', atomicNumber: 11, atomicMass: 22.99, covalentRadius: 1.66, vdwRadius: 2.27, color: '#AB5CF2' },
  { symbol: 'Mg', name: 'Magnesium', nameZh: '镁', atomicNumber: 12, atomicMass: 24.305, covalentRadius: 1.41, vdwRadius: 1.73, color: '#8AFF00' },
  { symbol: 'Al', name: 'Aluminium', nameZh: '铝', atomicNumber: 13, atomicMass: 26.982, covalentRadius: 1.21, vdwRadius: 1.84, color: '#BFA6A6' },
  { symbol: 'Si', name: 'Silicon', nameZh: '硅', atomicNumber: 14, atomicMass: 28.085, covalentRadius: 1.11, vdwRadius: 2.1, color: '#F0C8A0' },
  { symbol: 'P', name: 'Phosphorus', nameZh: '磷', atomicNumber: 15, atomicMass: 30.974, covalentRadius: 1.07, vdwRadius: 1.8, color: '#FF8000' },
  { symbol: 'S', name: 'Sulfur', nameZh: '硫', atomicNumber: 16, atomicMass: 32.06, covalentRadius: 1.05, vdwRadius: 1.8, color: '#FFFF30' },
  { symbol: 'Cl', name: 'Chlorine', nameZh: '氯', atomicNumber: 17, atomicMass: 35.45, covalentRadius: 1.02, vdwRadius: 1.75, color: '#1FF01F' },
  { symbol: 'Ar', name: 'Argon', nameZh: '氩', atomicNumber: 18, atomicMass: 39.948, covalentRadius: 1.06, vdwRadius: 1.88, color: '#80D1E3' },
  { symbol: 'K', name: 'Potassium', nameZh: '钾', atomicNumber: 19, atomicMass: 39.098, covalentRadius: 2.03, vdwRadius: 2.75, color: '#8F40D4' },
  { symbol: 'Ca', name: 'Calcium', nameZh: '钙', atomicNumber: 20, atomicMass: 40.078, covalentRadius: 1.76, vdwRadius: 2.31, color: '#3DFF00' },
  { symbol: 'Sc', name: 'Scandium', nameZh: '钪', atomicNumber: 21, atomicMass: 44.956, covalentRadius: 1.7, vdwRadius: 2.15, color: '#E6E6E6' },
  { symbol: 'Ti', name: 'Titanium', nameZh: '钛', atomicNumber: 22, atomicMass: 47.867, covalentRadius: 1.6, vdwRadius: 2.11, color: '#BFC2C7' },
  { symbol: 'V', name: 'Vanadium', nameZh: '钒', atomicNumber: 23, atomicMass: 50.942, covalentRadius: 1.53, vdwRadius: 2.07, color: '#A6A6AB' },
  { symbol: 'Cr', name: 'Chromium', nameZh: '铬', atomicNumber: 24, atomicMass: 51.996, covalentRadius: 1.39, vdwRadius: 2.06, color: '#8A99C7' },
  { symbol: 'Mn', name: 'Manganese', nameZh: '锰', atomicNumber: 25, atomicMass: 54.938, covalentRadius: 1.39, vdwRadius: 2.05, color: '#9C7AC7' },
  { symbol: 'Fe', name: 'Iron', nameZh: '铁', atomicNumber: 26, atomicMass: 55.845, covalentRadius: 1.32, vdwRadius: 2.04, color: '#E06633' },
  { symbol: 'Co', name: 'Cobalt', nameZh: '钴', atomicNumber: 27, atomicMass: 58.933, covalentRadius: 1.26, vdwRadius: 2.0, color: '#F090A0' },
  { symbol: 'Ni', name: 'Nickel', nameZh: '镍', atomicNumber: 28, atomicMass: 58.693, covalentRadius: 1.24, vdwRadius: 1.97, color: '#50D050' },
  { symbol: 'Cu', name: 'Copper', nameZh: '铜', atomicNumber: 29, atomicMass: 63.546, covalentRadius: 1.32, vdwRadius: 1.96, color: '#C88033' },
  { symbol: 'Zn', name: 'Zinc', nameZh: '锌', atomicNumber: 30, atomicMass: 65.38, covalentRadius: 1.22, vdwRadius: 2.01, color: '#7D80B0' },
  { symbol: 'Ga', name: 'Gallium', nameZh: '镓', atomicNumber: 31, atomicMass: 69.723, covalentRadius: 1.22, vdwRadius: 1.87, color: '#C28F8F' },
  { symbol: 'Ge', name: 'Germanium', nameZh: '锗', atomicNumber: 32, atomicMass: 72.63, covalentRadius: 1.2, vdwRadius: 2.11, color: '#668F8F' },
  { symbol: 'As', name: 'Arsenic', nameZh: '砷', atomicNumber: 33, atomicMass: 74.922, covalentRadius: 1.19, vdwRadius: 1.85, color: '#BD80E3' },
  { symbol: 'Se', name: 'Selenium', nameZh: '硒', atomicNumber: 34, atomicMass: 78.971, covalentRadius: 1.2, vdwRadius: 1.9, color: '#FFA100' },
  { symbol: 'Br', name: 'Bromine', nameZh: '溴', atomicNumber: 35, atomicMass: 79.904, covalentRadius: 1.2, vdwRadius: 1.85, color: '#A62929' },
  { symbol: 'Kr', name: 'Krypton', nameZh: '氪', atomicNumber: 36, atomicMass: 83.798, covalentRadius: 1.16, vdwRadius: 2.02, color: '#5CB8D1' },
  { symbol: 'Rb', name: 'Rubidium', nameZh: '铷', atomicNumber: 37, atomicMass: 85.468, covalentRadius: 2.2, vdwRadius: 3.03, color: '#702EB0' },
  { symbol: 'Sr', name: 'Strontium', nameZh: '锶', atomicNumber: 38, atomicMass: 87.62, covalentRadius: 1.95, vdwRadius: 2.49, color: '#00FF00' },
  { symbol: 'Y', name: 'Yttrium', nameZh: '钇', atomicNumber: 39, atomicMass: 88.906, covalentRadius: 1.9, vdwRadius: 2.32, color: '#94FFFF' },
  { symbol: 'Zr', name: 'Zirconium', nameZh: '锆', atomicNumber: 40, atomicMass: 91.224, covalentRadius: 1.75, vdwRadius: 2.23, color: '#94E0E0' },
  { symbol: 'Nb', name: 'Niobium', nameZh: '铌', atomicNumber: 41, atomicMass: 92.906, covalentRadius: 1.64, vdwRadius: 2.18, color: '#73C2C9' },
  { symbol: 'Mo', name: 'Molybdenum', nameZh: '钼', atomicNumber: 42, atomicMass: 95.95, covalentRadius: 1.54, vdwRadius: 2.17, color: '#54B5B5' },
  { symbol: 'Tc', name: 'Technetium', nameZh: '锝', atomicNumber: 43, atomicMass: 98, covalentRadius: 1.47, vdwRadius: 2.16, color: '#3B9E9E' },
  { symbol: 'Ru', name: 'Ruthenium', nameZh: '钌', atomicNumber: 44, atomicMass: 101.07, covalentRadius: 1.46, vdwRadius: 2.13, color: '#248F8F' },
  { symbol: 'Rh', name: 'Rhodium', nameZh: '铑', atomicNumber: 45, atomicMass: 102.91, covalentRadius: 1.42, vdwRadius: 2.1, color: '#0A7D8C' },
  { symbol: 'Pd', name: 'Palladium', nameZh: '钯', atomicNumber: 46, atomicMass: 106.42, covalentRadius: 1.39, vdwRadius: 2.05, color: '#006985' },
  { symbol: 'Ag', name: 'Silver', nameZh: '银', atomicNumber: 47, atomicMass: 107.87, covalentRadius: 1.45, vdwRadius: 2.03, color: '#C0C0C0' },
  { symbol: 'Cd', name: 'Cadmium', nameZh: '镉', atomicNumber: 48, atomicMass: 112.41, covalentRadius: 1.44, vdwRadius: 2.18, color: '#FFD98F' },
  { symbol: 'In', name: 'Indium', nameZh: '铟', atomicNumber: 49, atomicMass: 114.82, covalentRadius: 1.42, vdwRadius: 1.93, color: '#A67573' },
  { symbol: 'Sn', name: 'Tin', nameZh: '锡', atomicNumber: 50, atomicMass: 118.71, covalentRadius: 1.39, vdwRadius: 2.17, color: '#668080' },
  { symbol: 'Sb', name: 'Antimony', nameZh: '锑', atomicNumber: 51, atomicMass: 121.76, covalentRadius: 1.39, vdwRadius: 2.06, color: '#9E63B5' },
  { symbol: 'Te', name: 'Tellurium', nameZh: '碲', atomicNumber: 52, atomicMass: 127.6, covalentRadius: 1.38, vdwRadius: 2.06, color: '#D47A00' },
  { symbol: 'I', name: 'Iodine', nameZh: '碘', atomicNumber: 53, atomicMass: 126.9, covalentRadius: 1.39, vdwRadius: 1.98, color: '#940094' },
  { symbol: 'Xe', name: 'Xenon', nameZh: '氙', atomicNumber: 54, atomicMass: 131.29, covalentRadius: 1.4, vdwRadius: 2.16, color: '#429EB0' },
  { symbol: 'Cs', name: 'Caesium', nameZh: '铯', atomicNumber: 55, atomicMass: 132.91, covalentRadius: 2.44, vdwRadius: 3.43, color: '#57178F' },
  { symbol: 'Ba', name: 'Barium', nameZh: '钡', atomicNumber: 56, atomicMass: 137.33, covalentRadius: 2.15, vdwRadius: 2.68, color: '#00C900' },
  { symbol: 'Pt', name: 'Platinum', nameZh: '铂', atomicNumber: 78, atomicMass: 195.08, covalentRadius: 1.36, vdwRadius: 2.13, color: '#D0D0E0' },
  { symbol: 'Au', name: 'Gold', nameZh: '金', atomicNumber: 79, atomicMass: 196.97, covalentRadius: 1.36, vdwRadius: 2.14, color: '#FFD123' },
  { symbol: 'Hg', name: 'Mercury', nameZh: '汞', atomicNumber: 80, atomicMass: 200.59, covalentRadius: 1.32, vdwRadius: 2.23, color: '#B8B8D0' },
  { symbol: 'Pb', name: 'Lead', nameZh: '铅', atomicNumber: 82, atomicMass: 207.2, covalentRadius: 1.46, vdwRadius: 2.02, color: '#575961' },
  { symbol: 'Bi', name: 'Bismuth', nameZh: '铋', atomicNumber: 83, atomicMass: 208.98, covalentRadius: 1.48, vdwRadius: 2.07, color: '#9E4FB5' }
]

const DEFAULT_COVALENT_RADIUS = 0.77
const DEFAULT_VDW_RADIUS = 1.7
const DEFAULT_ELEMENT_COLOR = '#B0B0B0'

const ELEMENTS_BY_SYMBOL: Record<string, ElementInfo> = {}
const ATOMIC_NUMBER_TO_SYMBOL: Record<number, string> = {}

for (const seed of ELEMENT_SEEDS) {
  ELEMENTS_BY_SYMBOL[seed.symbol] = { ...seed }
  ATOMIC_NUMBER_TO_SYMBOL[seed.atomicNumber] = seed.symbol
}

/** 以元素符号为键的元素表（大小写敏感，符号已规范化）。 */
export const elements: Readonly<Record<string, ElementInfo>> = ELEMENTS_BY_SYMBOL

function canonicalSymbol(raw: string): string {
  const letters = raw.trim().replace(/[^A-Za-z]/g, '')
  if (!letters) return ''
  return letters.charAt(0).toUpperCase() + letters.slice(1).toLowerCase()
}

/**
 * 查询元素；支持大小写混写、尾部编号（C1/H12）和原子序数（26 / '26'）。
 * 查询不到返回 null。
 */
export function getElement(symbol: string | number | null | undefined): ElementInfo | null {
  if (symbol === null || symbol === undefined) return null
  if (typeof symbol === 'number') {
    if (!Number.isInteger(symbol)) return null
    const key = ATOMIC_NUMBER_TO_SYMBOL[symbol]
    return key ? ELEMENTS_BY_SYMBOL[key] ?? null : null
  }
  const raw = symbol.trim()
  if (!raw) return null
  if (/^\d{1,3}$/.test(raw)) {
    const key = ATOMIC_NUMBER_TO_SYMBOL[Number(raw)]
    return key ? ELEMENTS_BY_SYMBOL[key] ?? null : null
  }
  const stripped = raw.replace(/\d+$/, '')
  if (!stripped) return null
  const direct = ELEMENTS_BY_SYMBOL[stripped]
  if (direct) return direct
  return ELEMENTS_BY_SYMBOL[canonicalSymbol(stripped)] ?? null
}

/** 把任意写法规范成元素表里的符号；未知则返回 null。 */
export function normalizeElementSymbol(raw: string | null | undefined): string | null {
  return getElement(raw)?.symbol ?? null
}

/** 由原子序数取元素符号；越界返回 null。 */
export function elementSymbolFromAtomicNumber(atomicNumber: number): string | null {
  if (!Number.isInteger(atomicNumber)) return null
  return ATOMIC_NUMBER_TO_SYMBOL[atomicNumber] ?? null
}

export function elementAtomicNumber(symbol: string): number {
  return getElement(symbol)?.atomicNumber ?? 0
}

export function elementMass(symbol: string): number {
  return getElement(symbol)?.atomicMass ?? 0
}

export function elementCovalentRadius(symbol: string): number {
  return getElement(symbol)?.covalentRadius ?? DEFAULT_COVALENT_RADIUS
}

export function elementVdwRadius(symbol: string): number {
  return getElement(symbol)?.vdwRadius ?? DEFAULT_VDW_RADIUS
}

export function elementColor(symbol: string): string {
  return getElement(symbol)?.color ?? DEFAULT_ELEMENT_COLOR
}

/** 解析 PDB/XYZ 中出现的元素写法（OW、CA、Fe2、26 ...），未知时保留首字母大写的符号。 */
function resolveElementToken(raw: string): { symbol: string; known: boolean } | null {
  if (typeof raw !== 'string') return null
  const token = raw.trim().replace(/^[^A-Za-z0-9]+|[^A-Za-z0-9]+$/g, '')
  if (!token) return null
  if (/^\d{1,3}$/.test(token)) {
    const symbol = elementSymbolFromAtomicNumber(Number(token))
    return symbol ? { symbol, known: true } : null
  }
  const direct = ELEMENTS_BY_SYMBOL[token] ?? ELEMENTS_BY_SYMBOL[canonicalSymbol(token)]
  if (direct) return { symbol: direct.symbol, known: true }
  const stripped = token.replace(/\d+$/, '')
  if (stripped && stripped !== token) {
    const byStripped = ELEMENTS_BY_SYMBOL[canonicalSymbol(stripped)]
    if (byStripped) return { symbol: byStripped.symbol, known: true }
  }
  const letters = token.match(/^[A-Za-z]{1,3}/)?.[0]
  if (!letters) return null
  if (letters.length >= 2) {
    const two = ELEMENTS_BY_SYMBOL[canonicalSymbol(letters.slice(0, 2))]
    if (two) return { symbol: two.symbol, known: true }
  }
  const one = ELEMENTS_BY_SYMBOL[canonicalSymbol(letters.slice(0, 1))]
  if (one) return { symbol: one.symbol, known: true }
  return { symbol: canonicalSymbol(letters), known: false }
}

// ---------------------------------------------------------------------------
// 分子对象与不可变编辑
// ---------------------------------------------------------------------------

function nowIso(): string {
  return new Date().toISOString()
}

function asFinite(value: unknown, fallback: number): number {
  if (typeof value === 'number') return Number.isFinite(value) ? value : fallback
  if (typeof value === 'string' && value.trim()) {
    const parsed = Number(value)
    return Number.isFinite(parsed) ? parsed : fallback
  }
  return fallback
}

function asInteger(value: unknown, fallback: number): number {
  const number = typeof value === 'number' ? value : Number(value)
  return Number.isInteger(number) ? number : fallback
}

function normalizeBondOrder(value: unknown): BondOrder {
  const order = typeof value === 'number' ? value : Number(value)
  if (!Number.isFinite(order)) return 1
  if (order >= 3) return 3
  if (order >= 2) return 2
  return 1
}

function pairKey(a: unknown, b: unknown): string {
  const left = typeof a === 'string' ? a : ''
  const right = typeof b === 'string' ? b : ''
  return left < right ? `${left}\u0000${right}` : `${right}\u0000${left}`
}

function copyMetadata(metadata: Record<string, unknown> | undefined): Record<string, unknown> | undefined {
  return metadata ? { ...metadata } : undefined
}

function sanitizeAtom(raw: MoleculeAtomInput, index: number, used: Set<string>): MoleculeAtom {
  const source = (raw && typeof raw === 'object' ? raw : {}) as MoleculeAtomInput
  const element = resolveElementToken(typeof source.element === 'string' ? source.element : '')?.symbol ?? 'X'
  let id = typeof source.id === 'string' ? source.id.trim() : ''
  if (!id || used.has(id)) {
    let candidate = index + 1
    while (used.has(`a${candidate}`)) candidate += 1
    id = `a${candidate}`
  }
  used.add(id)
  const atom: MoleculeAtom = {
    id,
    element,
    x: asFinite(source.x, 0),
    y: asFinite(source.y, 0),
    z: asFinite(source.z, 0)
  }
  const charge = asFinite(source.charge, Number.NaN)
  if (Number.isFinite(charge)) atom.charge = charge
  if (typeof source.label === 'string' && source.label.trim()) atom.label = source.label.trim()
  return atom
}

function sanitizeBonds(bonds: MoleculeBondInput[] | undefined, atomIds: Set<string>): MoleculeBond[] {
  const result: MoleculeBond[] = []
  const seen = new Set<string>()
  if (!Array.isArray(bonds)) return result
  for (const bond of bonds) {
    if (!bond || typeof bond !== 'object') continue
    const a = typeof bond.a === 'string' ? bond.a : ''
    const b = typeof bond.b === 'string' ? bond.b : ''
    if (!a || !b || a === b || !atomIds.has(a) || !atomIds.has(b)) continue
    const key = pairKey(a, b)
    if (seen.has(key)) continue
    seen.add(key)
    result.push({ a, b, order: normalizeBondOrder(bond.order) })
  }
  return result
}

function coerceMolecule(value: Molecule | null | undefined): Molecule {
  if (!value || typeof value !== 'object') return createMolecule()
  const used = new Set<string>()
  const atoms = Array.isArray(value.atoms)
    ? value.atoms.map((atom, index) => sanitizeAtom(atom as MoleculeAtomInput, index, used))
    : []
  const atomIds = new Set(atoms.map(atom => atom.id))
  const createdAt = typeof value.createdAt === 'string' && value.createdAt ? value.createdAt : nowIso()
  return {
    version: 1,
    name: typeof value.name === 'string' && value.name.trim() ? value.name : 'Molecule',
    atoms,
    bonds: sanitizeBonds(Array.isArray(value.bonds) ? value.bonds : [], atomIds),
    charge: asInteger(value.charge, 0),
    multiplicity: Math.max(1, asInteger(value.multiplicity, 1)),
    createdAt,
    updatedAt: typeof value.updatedAt === 'string' && value.updatedAt ? value.updatedAt : createdAt,
    metadata: value.metadata && typeof value.metadata === 'object' ? { ...value.metadata } : undefined
  }
}

function nextMolecule(base: Molecule, changes: Partial<Molecule>): Molecule {
  return {
    ...base,
    ...changes,
    version: 1,
    metadata: copyMetadata(changes.metadata ?? base.metadata),
    updatedAt: nowIso()
  }
}

let atomIdSeed = 0

/** 生成进程内唯一的原子 id（便于界面新增原子时保持键引用稳定）。 */
export function createAtomId(prefix = 'a'): string {
  atomIdSeed += 1
  return `${prefix}${atomIdSeed}`
}

export function createAtom(
  element: string,
  x = 0,
  y = 0,
  z = 0,
  options: { id?: string; charge?: number; label?: string } = {}
): MoleculeAtom {
  const resolved = resolveElementToken(typeof element === 'string' ? element : '')
  const atom: MoleculeAtom = {
    id: options.id?.trim() || createAtomId(),
    element: resolved?.symbol ?? 'X',
    x: asFinite(x, 0),
    y: asFinite(y, 0),
    z: asFinite(z, 0)
  }
  const charge = asFinite(options.charge, Number.NaN)
  if (Number.isFinite(charge)) atom.charge = charge
  if (typeof options.label === 'string' && options.label.trim()) atom.label = options.label.trim()
  return atom
}

export function createMolecule(init: MoleculeInit = {}): Molecule {
  const now = nowIso()
  const used = new Set<string>()
  const atoms = Array.isArray(init.atoms)
    ? init.atoms.map((atom, index) => sanitizeAtom(atom, index, used))
    : []
  const atomIds = new Set(atoms.map(atom => atom.id))
  const created = typeof init.createdAt === 'string' && init.createdAt ? init.createdAt : now
  const updated = typeof init.updatedAt === 'string' && init.updatedAt ? init.updatedAt : created
  return {
    version: 1,
    name: typeof init.name === 'string' && init.name.trim() ? init.name : 'Molecule',
    atoms,
    bonds: sanitizeBonds(init.bonds, atomIds),
    charge: asInteger(init.charge, 0),
    multiplicity: Math.max(1, asInteger(init.multiplicity, 1)),
    createdAt: created,
    updatedAt: updated,
    metadata: init.metadata && typeof init.metadata === 'object' ? { ...init.metadata } : undefined
  }
}

export function cloneMolecule(mol: Molecule): Molecule {
  const base = coerceMolecule(mol)
  return {
    ...base,
    atoms: base.atoms.map(atom => ({ ...atom })),
    bonds: base.bonds.map(bond => ({ ...bond })),
    metadata: copyMetadata(base.metadata)
  }
}

export function getAtom(mol: Molecule, atomId: string): MoleculeAtom | undefined {
  return coerceMolecule(mol).atoms.find(atom => atom.id === atomId)
}

export function bondBetween(mol: Molecule, a: string, b: string): MoleculeBond | undefined {
  const key = pairKey(a, b)
  return coerceMolecule(mol).bonds.find(bond => pairKey(bond.a, bond.b) === key)
}

export function addAtom(mol: Molecule, atom: MoleculeAtomInput): Molecule {
  const base = coerceMolecule(mol)
  const used = new Set(base.atoms.map(item => item.id))
  const nextAtom = sanitizeAtom(atom, base.atoms.length, used)
  return nextMolecule(base, { atoms: [...base.atoms, nextAtom] })
}

export function removeAtom(mol: Molecule, atomId: string): Molecule {
  const base = coerceMolecule(mol)
  if (!atomId || !base.atoms.some(atom => atom.id === atomId)) {
    return nextMolecule(base, { atoms: [...base.atoms], bonds: [...base.bonds] })
  }
  return nextMolecule(base, {
    atoms: base.atoms.filter(atom => atom.id !== atomId),
    bonds: base.bonds.filter(bond => bond.a !== atomId && bond.b !== atomId)
  })
}

export function updateAtom(mol: Molecule, atomId: string, patch: MoleculeAtomPatch): Molecule {
  const base = coerceMolecule(mol)
  const atoms = base.atoms.map(atom => {
    if (atom.id !== atomId) return atom
    const next: MoleculeAtom = { ...atom }
    if (typeof patch.element === 'string') next.element = resolveElementToken(patch.element)?.symbol ?? 'X'
    if (patch.x !== undefined) next.x = asFinite(patch.x, atom.x)
    if (patch.y !== undefined) next.y = asFinite(patch.y, atom.y)
    if (patch.z !== undefined) next.z = asFinite(patch.z, atom.z)
    if (patch.charge === null) delete next.charge
    else if (patch.charge !== undefined) {
      const charge = asFinite(patch.charge, Number.NaN)
      if (Number.isFinite(charge)) next.charge = charge
    }
    if (patch.label === null) delete next.label
    else if (typeof patch.label === 'string') {
      const label = patch.label.trim()
      if (label) next.label = label
      else delete next.label
    }
    return next
  })
  return nextMolecule(base, { atoms })
}

export function addBond(mol: Molecule, bond: MoleculeBondInput): Molecule {
  const base = coerceMolecule(mol)
  const a = typeof bond?.a === 'string' ? bond.a.trim() : ''
  const b = typeof bond?.b === 'string' ? bond.b.trim() : ''
  const ids = new Set(base.atoms.map(atom => atom.id))
  if (!a || !b || a === b || !ids.has(a) || !ids.has(b)) {
    return nextMolecule(base, { atoms: [...base.atoms], bonds: [...base.bonds] })
  }
  const order = normalizeBondOrder(bond?.order)
  const key = pairKey(a, b)
  const index = base.bonds.findIndex(item => pairKey(item.a, item.b) === key)
  const bonds = index >= 0
    ? base.bonds.map((item, itemIndex) => (itemIndex === index ? { a, b, order } : item))
    : [...base.bonds, { a, b, order }]
  return nextMolecule(base, { atoms: [...base.atoms], bonds })
}

export function removeBond(mol: Molecule, a: string, b: string): Molecule {
  const base = coerceMolecule(mol)
  const key = pairKey(a, b)
  return nextMolecule(base, {
    atoms: [...base.atoms],
    bonds: base.bonds.filter(bond => pairKey(bond.a, bond.b) !== key)
  })
}

/** 设置键级；不存在该键时按 addBond 语义新建。 */
export function setBondOrder(mol: Molecule, a: string, b: string, order: BondOrder): Molecule {
  return addBond(mol, { a, b, order })
}

export function isEmptyMolecule(mol: Molecule): boolean {
  return coerceMolecule(mol).atoms.length === 0
}

/** 结构校验；返回中文问题列表，空数组表示没有问题。 */
export function validateMolecule(mol: Molecule): string[] {
  const issues: string[] = []
  if (!mol || typeof mol !== 'object') {
    issues.push('分子对象无效')
    return issues
  }
  if (mol.version !== 1) issues.push(`不支持的分子版本：${String(mol.version)}`)
  if (!Array.isArray(mol.atoms) || !Array.isArray(mol.bonds)) {
    issues.push('atoms 与 bonds 必须是数组')
    return issues
  }
  if (!Number.isInteger(mol.charge)) issues.push('分子总电荷必须是整数')
  if (!Number.isInteger(mol.multiplicity) || mol.multiplicity < 1) issues.push('自旋多重度必须是不小于 1 的整数')

  const ids = new Set<string>()
  mol.atoms.forEach((atom, index) => {
    const label = `原子 ${index + 1}`
    if (!atom || typeof atom !== 'object') {
      issues.push(`${label} 不是对象`)
      return
    }
    if (typeof atom.id !== 'string' || !atom.id.trim()) issues.push(`${label} 缺少 id`)
    else if (ids.has(atom.id)) issues.push(`${label} 的 id 重复：${atom.id}`)
    else ids.add(atom.id)
    if (typeof atom.element !== 'string' || !atom.element.trim()) issues.push(`${label} 缺少元素符号`)
    else if (!getElement(atom.element)) issues.push(`${label} 的元素不在元素表中：${atom.element}`)
    if (typeof atom.x !== 'number' || !Number.isFinite(atom.x)) issues.push(`${label} 的 x 坐标无效`)
    if (typeof atom.y !== 'number' || !Number.isFinite(atom.y)) issues.push(`${label} 的 y 坐标无效`)
    if (typeof atom.z !== 'number' || !Number.isFinite(atom.z)) issues.push(`${label} 的 z 坐标无效`)
    if (atom.charge !== undefined && (typeof atom.charge !== 'number' || !Number.isFinite(atom.charge))) {
      issues.push(`${label} 的电荷无效`)
    }
  })

  const pairs = new Set<string>()
  mol.bonds.forEach((bond, index) => {
    const label = `键 ${index + 1}`
    if (!bond || typeof bond !== 'object') {
      issues.push(`${label} 不是对象`)
      return
    }
    if (!ids.has(bond.a) || !ids.has(bond.b)) issues.push(`${label} 引用了不存在的原子`)
    if (bond.a === bond.b) issues.push(`${label} 的两端是同一个原子`)
    const key = pairKey(bond.a, bond.b)
    if (pairs.has(key)) issues.push(`${label} 重复定义同一对原子`)
    else pairs.add(key)
    if (bond.order !== 1 && bond.order !== 2 && bond.order !== 3) issues.push(`${label} 的键级必须是 1、2 或 3`)
  })
  return issues
}

// ---------------------------------------------------------------------------
// 成键推断
// ---------------------------------------------------------------------------

function distance3d(a: { x: number; y: number; z: number }, b: { x: number; y: number; z: number }): number {
  const dx = a.x - b.x
  const dy = a.y - b.y
  const dz = a.z - b.z
  return Math.sqrt(dx * dx + dy * dy + dz * dz)
}

/** 按距离与共价半径和推测键级：<0.80 三键，<0.89 双键，其余单键（芳香键按单键处理）。 */
function bondOrderFor(distance: number, reference: number): BondOrder {
  if (!Number.isFinite(reference) || reference <= 0) return 1
  const ratio = distance / reference
  if (ratio < 0.8) return 3
  if (ratio < 0.89) return 2
  return 1
}

/**
 * 仅根据几何推断共价键，不修改输入分子。
 * 判据为 d <= r_i + r_j + tolerance；空间哈希分桶，近线性复杂度，可用于蛋白质大小的体系。
 */
export function inferBonds(mol: Molecule, tolerance = 0.45): MoleculeBond[] {
  const base = coerceMolecule(mol)
  const atoms = base.atoms
  if (atoms.length < 2) return []
  const tol = Number.isFinite(tolerance) ? Math.max(0, tolerance) : 0.45
  const existing = new Set(base.bonds.map(bond => pairKey(bond.a, bond.b)))
  const radii = atoms.map(atom => elementCovalentRadius(atom.element))
  const maxRadius = radii.reduce((max, value) => Math.max(max, value), 0)
  const cell = Math.max(1, 2 * maxRadius + tol)
  const grid = new Map<string, number[]>()

  atoms.forEach((atom, index) => {
    const key = `${Math.floor(atom.x / cell)},${Math.floor(atom.y / cell)},${Math.floor(atom.z / cell)}`
    const bucket = grid.get(key)
    if (bucket) bucket.push(index)
    else grid.set(key, [index])
  })

  const bonds: MoleculeBond[] = []
  const seen = new Set(existing)

  atoms.forEach((atom, index) => {
    const cx = Math.floor(atom.x / cell)
    const cy = Math.floor(atom.y / cell)
    const cz = Math.floor(atom.z / cell)
    for (let dx = -1; dx <= 1; dx += 1) {
      for (let dy = -1; dy <= 1; dy += 1) {
        for (let dz = -1; dz <= 1; dz += 1) {
          const bucket = grid.get(`${cx + dx},${cy + dy},${cz + dz}`)
          if (!bucket) continue
          for (const otherIndex of bucket) {
            if (otherIndex <= index) continue
            const other = atoms[otherIndex]
            const key = pairKey(atom.id, other.id)
            if (seen.has(key)) continue
            const distance = distance3d(atom, other)
            if (!Number.isFinite(distance) || distance < 0.4) continue
            const reference = radii[index] + radii[otherIndex]
            if (distance > reference + tol) continue
            seen.add(key)
            bonds.push({ a: atom.id, b: other.id, order: bondOrderFor(distance, reference) })
          }
        }
      }
    }
  })
  return bonds
}

/** 推断并合并缺失的键，返回新分子。 */
export function applyInferredBonds(mol: Molecule, tolerance = 0.45): Molecule {
  const base = coerceMolecule(mol)
  const inferred = inferBonds(base, tolerance)
  if (!inferred.length) {
    return nextMolecule(base, { atoms: [...base.atoms], bonds: [...base.bonds] })
  }
  return nextMolecule(base, {
    atoms: [...base.atoms],
    bonds: [...base.bonds, ...inferred]
  })
}

// ---------------------------------------------------------------------------
// 分子式、分子量与几何中心
// ---------------------------------------------------------------------------

/** Hill 顺序分子式：含碳时 C、H 优先，其余按字母序；不含碳时全部按字母序。 */
export function estimateMolecularFormula(mol: Molecule): string {
  const base = coerceMolecule(mol)
  if (!base.atoms.length) return ''
  const counts = new Map<string, number>()
  for (const atom of base.atoms) {
    const symbol = normalizeElementSymbol(atom.element) ?? atom.element
    counts.set(symbol, (counts.get(symbol) ?? 0) + 1)
  }
  const hasCarbon = counts.has('C')
  const symbols = [...counts.keys()].sort((a, b) => {
    if (hasCarbon) {
      if (a === 'C' && b !== 'C') return -1
      if (b === 'C' && a !== 'C') return 1
      if (a === 'H' && b !== 'H') return -1
      if (b === 'H' && a !== 'H') return 1
    }
    if (a < b) return -1
    if (a > b) return 1
    return 0
  })
  return symbols
    .map(symbol => {
      const count = counts.get(symbol) ?? 0
      return count > 1 ? `${symbol}${count}` : symbol
    })
    .join('')
}

export function molecularWeight(mol: Molecule): number {
  return coerceMolecule(mol).atoms.reduce((total, atom) => total + elementMass(atom.element), 0)
}

export function centerOfMass(mol: Molecule): Vec3 {
  const base = coerceMolecule(mol)
  if (!base.atoms.length) return { x: 0, y: 0, z: 0 }
  let totalMass = 0
  let x = 0
  let y = 0
  let z = 0
  for (const atom of base.atoms) {
    const mass = elementMass(atom.element)
    if (!Number.isFinite(mass) || mass <= 0) continue
    totalMass += mass
    x += atom.x * mass
    y += atom.y * mass
    z += atom.z * mass
  }
  if (totalMass <= 0) return centerOfGeometry(base)
  return { x: x / totalMass, y: y / totalMass, z: z / totalMass }
}

export function centerOfGeometry(mol: Molecule): Vec3 {
  const base = coerceMolecule(mol)
  if (!base.atoms.length) return { x: 0, y: 0, z: 0 }
  let x = 0
  let y = 0
  let z = 0
  for (const atom of base.atoms) {
    x += atom.x
    y += atom.y
    z += atom.z
  }
  const count = base.atoms.length
  return { x: x / count, y: y / count, z: z / count }
}

// ---------------------------------------------------------------------------
// 文本小工具
// ---------------------------------------------------------------------------

function asText(value: unknown): string {
  return typeof value === 'string' ? value : ''
}

function parseNumericToken(value: string | null | undefined): number | null {
  if (typeof value !== 'string') return null
  const text = value.trim().replace(/,+$/, '')
  if (!text) return null
  const normalized = text.replace(/[dD]([+-]?\d+)$/, 'e$1')
  if (!/^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/.test(normalized)) return null
  const parsed = Number(normalized)
  return Number.isFinite(parsed) ? parsed : null
}

function parseIntegerToken(value: string | null | undefined): number | null {
  const parsed = parseNumericToken(value)
  return parsed !== null && Number.isInteger(parsed) ? parsed : null
}

function extractNumbers(text: string): number[] {
  const matches = text.match(/-?\d+\.\d+(?:[EeDd][+-]?\d+)?/g) ?? []
  const values: number[] = []
  for (const match of matches) {
    const value = parseNumericToken(match)
    if (value !== null) values.push(value)
  }
  return values
}

function fixed(value: number, digits = 6): string {
  const number = Number.isFinite(value) ? value : 0
  const text = number.toFixed(digits)
  return text === '-0.000000' ? text.slice(1) : text
}

function emptyMolecule(name: string, format: string, error: string): Molecule {
  return createMolecule({
    name,
    metadata: { format, source: format, error, warnings: [] }
  })
}

function pushUnique(target: string[], message: string): void {
  const text = message.trim()
  if (text && !target.includes(text) && target.length < 50) target.push(text)
}

// ---------------------------------------------------------------------------
// XYZ
// ---------------------------------------------------------------------------

interface ParsedAtomLine {
  element: string
  x: number
  y: number
  z: number
  charge?: number
}

function parseXyzAtomLine(line: string): ParsedAtomLine | null {
  const tokens = line.trim().split(/\s+/)
  if (tokens.length < 2) return null

  let elementIndex = -1
  let element = ''
  for (let index = 0; index < Math.min(tokens.length, 2); index += 1) {
    if (parseNumericToken(tokens[index]) !== null) continue
    const resolved = resolveElementToken(tokens[index])
    if (resolved) {
      elementIndex = index
      element = resolved.symbol
      break
    }
  }
  if (elementIndex < 0) {
    const resolved = resolveElementToken(tokens[0])
    if (!resolved) return null
    elementIndex = 0
    element = resolved.symbol
  }

  let coordinateStart = -1
  for (let index = elementIndex + 1; index <= tokens.length - 3; index += 1) {
    if (
      parseNumericToken(tokens[index]) !== null &&
      parseNumericToken(tokens[index + 1]) !== null &&
      parseNumericToken(tokens[index + 2]) !== null
    ) {
      coordinateStart = index
      break
    }
  }
  if (coordinateStart < 0) return null

  const x = parseNumericToken(tokens[coordinateStart])
  const y = parseNumericToken(tokens[coordinateStart + 1])
  const z = parseNumericToken(tokens[coordinateStart + 2])
  if (x === null || y === null || z === null) return null

  const parsed: ParsedAtomLine = { element, x, y, z }
  const chargeToken = tokens[coordinateStart + 3]
  if (chargeToken !== undefined) {
    const charge = parseNumericToken(chargeToken)
    if (charge !== null) parsed.charge = Math.abs(charge) <= 10 ? charge : undefined
    if (parsed.charge === undefined) delete parsed.charge
  }
  return parsed
}

function nameFromComment(comment: string): string | null {
  const name = comment.trim()
  if (!name) return null
  return name.length > 120 ? name.slice(0, 120) : name
}

/**
 * 解析 XYZ 文本，返回全部帧（多帧文件全部保留）。无法解析返回空数组。
 * 兼容：可选注释行、原子序号列、元素+电荷列、D 指数、缺少原子数行的宽松格式。
 */
export function parseXyzFrames(text: string, name = 'XYZ'): Molecule[] {
  const source = asText(text)
  if (!source.trim()) return []
  const lines = source.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n').split('\n')
  let index = 0
  while (index < lines.length && !lines[index].trim()) index += 1
  if (index >= lines.length) return []

  const countPattern = /^(\d+)(?:\s+.*)?$/
  const firstMatch = lines[index].trim().match(countPattern)
  if (!firstMatch) {
    const atoms: MoleculeAtomInput[] = []
    for (; index < lines.length; index += 1) {
      const line = lines[index]
      if (!line.trim()) continue
      const parsed = parseXyzAtomLine(line)
      if (!parsed) break
      atoms.push(parsed)
    }
    if (!atoms.length) return []
    return [
      createMolecule({
        name,
        atoms,
        metadata: {
          format: 'xyz',
          source: 'xyz',
          frame: 1,
          frameCount: 1,
          warnings: ['缺少原子数行，已按宽松格式解析']
        }
      })
    ]
  }

  const frames: Molecule[] = []
  let frameIndex = 0
  while (index < lines.length && frameIndex < 1000) {
    while (index < lines.length && !lines[index].trim()) index += 1
    if (index >= lines.length) break
    const countMatch = lines[index].trim().match(countPattern)
    if (!countMatch) break
    const atomCount = Number(countMatch[1])
    index += 1
    let comment = ''
    if (index < lines.length) {
      comment = lines[index].trim()
      index += 1
    }
    const warnings: string[] = []
    const atoms: MoleculeAtomInput[] = []
    while (atoms.length < atomCount && index < lines.length) {
      const line = lines[index]
      index += 1
      if (!line.trim()) continue
      const parsed = parseXyzAtomLine(line)
      if (!parsed) {
        warnings.push(`第 ${frameIndex + 1} 帧忽略无法解析的坐标行：${line.trim().slice(0, 40)}`)
        continue
      }
      atoms.push(parsed)
    }
    if (atoms.length < atomCount) {
      warnings.push(`第 ${frameIndex + 1} 帧原子数不足：声明 ${atomCount}，实际 ${atoms.length}`)
    }
    if (!atoms.length) break
    const frameName = nameFromComment(comment) ?? (frameIndex === 0 ? name : `${name} #${frameIndex + 1}`)
    frames.push(
      createMolecule({
        name: frameName,
        atoms,
        metadata: {
          format: 'xyz',
          source: 'xyz',
          frame: frameIndex + 1,
          frameCount: 0,
          warnings
        }
      })
    )
    frameIndex += 1
  }

  for (const frame of frames) {
    if (frame.metadata) frame.metadata.frameCount = frames.length
  }
  return frames
}

/** 解析 XYZ 文本的第一帧；失败时返回空分子，并在 metadata.error 中写中文原因。 */
export function parseXyz(text: string, name = 'XYZ molecule'): Molecule {
  if (!asText(text).trim()) return emptyMolecule(name, 'xyz', 'XYZ 文本为空')
  const frames = parseXyzFrames(text, name)
  const first = frames[0]
  if (!first) return emptyMolecule(name, 'xyz', 'XYZ 文本中没有可解析的原子坐标')
  return first
}

/** 序列化为 XYZ 文本；首行原子数，第二行名称，之后每行“元素 x y z”（6 位小数）。 */
export function toXyz(mol: Molecule): string {
  const base = coerceMolecule(mol)
  const title = base.name.replace(/[\r\n]+/g, ' ').trim() || 'Molecule'
  const lines = [String(base.atoms.length), title]
  for (const atom of base.atoms) {
    lines.push(`${atom.element.padEnd(4)} ${fixed(atom.x)} ${fixed(atom.y)} ${fixed(atom.z)}`)
  }
  return `${lines.join('\n')}\n`
}

// ---------------------------------------------------------------------------
// PDB
// ---------------------------------------------------------------------------

interface DraftAtom {
  element: string
  x: number
  y: number
  z: number
  charge?: number
}

function parsePdbCoordinates(line: string): Vec3 | null {
  const x = parseNumericToken(line.length >= 38 ? line.slice(30, 38) : '')
  const y = parseNumericToken(line.length >= 46 ? line.slice(38, 46) : '')
  const z = parseNumericToken(line.length >= 54 ? line.slice(46, 54) : '')
  if (x !== null && y !== null && z !== null) return { x, y, z }

  // 列不整齐时退回按空白切分，从第 7 个字段起寻找连续三个数字。
  const tokens = line.trim().split(/\s+/)
  for (let start = 6; start <= tokens.length - 3; start += 1) {
    const a = parseNumericToken(tokens[start])
    const b = parseNumericToken(tokens[start + 1])
    const c = parseNumericToken(tokens[start + 2])
    if (a !== null && b !== null && c !== null) return { x: a, y: b, z: c }
  }
  return null
}

function elementFromAtomName(line: string, atomName: string): string {
  const body = atomName.trim().replace(/^\d+/, '')
  if (!body) return 'C'
  const startsInColumn13 = line.length >= 13 && line.charAt(12) !== ' '
  const letters = body.match(/^[A-Za-z]{1,2}/)?.[0] ?? ''
  if (startsInColumn13 && letters.length === 2) {
    const two = normalizeElementSymbol(letters)
    if (two) return two
  }
  const one = normalizeElementSymbol(letters.charAt(0))
  if (one) return one
  const any = normalizeElementSymbol(letters)
  if (any) return any
  return letters ? canonicalSymbol(letters) : 'C'
}

function parsePdbElement(line: string, atomName: string): string {
  const field = line.length >= 78 ? line.slice(76, 78) : ''
  const direct = normalizeElementSymbol(field)
  if (direct) return direct
  if (field.trim()) {
    const resolved = resolveElementToken(field)
    if (resolved) return resolved.symbol
  }
  return elementFromAtomName(line, atomName)
}

function parsePdbCharge(line: string): number | null {
  if (line.length < 80) return null
  const text = line.slice(78, 80).trim()
  if (!text) return null
  const normal = text.match(/^(\d)([+-])$/)
  if (normal) return (normal[2] === '-' ? -1 : 1) * Number(normal[1])
  const reversed = text.match(/^([+-])(\d)$/)
  if (reversed) return (reversed[1] === '-' ? -1 : 1) * Number(reversed[2])
  return null
}

function pdbName(value: string): string {
  const text = value
    .replace(/[\r\n]+/g, ' ')
    .replace(/[^\x20-\x7E]/g, '')
    .trim()
  return text || 'Molecule'
}

function formatPdbNumber(value: number, width = 8, digits = 3): string {
  return fixed(value, digits).padStart(width, ' ')
}

function pdbAtomLabel(atom: MoleculeAtom, index: number): string {
  const label = (atom.label ?? atom.element).replace(/\s+/g, '').slice(0, 4)
  return (label || `X${index + 1}`).padEnd(4, ' ').slice(0, 4)
}

function pdbConectLine(central: number, partners: number[]): string {
  return `CONECT${String(central).padStart(5, ' ')}${partners
    .map(serial => String(serial).padStart(5, ' '))
    .join('')}`
}

/**
 * 解析 PDB 文本。
 * - 支持固定列与空白分隔两种布局；取第一帧 MODEL；跳过非 A 的 altLoc。
 * - 有 CONECT 时按 CONECT 建键（同一伙伴重复次数即键级，取多行最大值），
 *   没有 CONECT 时按几何推断键并在 metadata.bondsInferred 标记。
 */
export function parsePdb(text: string, name = 'PDB molecule'): Molecule {
  const source = asText(text)
  if (!source.trim()) return emptyMolecule(name, 'pdb', 'PDB 文本为空')
  const lines = source.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n').split('\n')
  const warnings: string[] = []
  const atoms: MoleculeAtomInput[] = []
  const serialToId = new Map<number, string>()
  const conectLines: Array<{ central: number; partners: Map<number, number> }> = []
  let pdbNameValue = name
  let nameAssigned = false
  let modelSeen = 0

  for (let lineIndex = 0; lineIndex < lines.length; lineIndex += 1) {
    const line = lines[lineIndex]
    if (!line.trim()) continue
    const record = line.slice(0, 6).trim().toUpperCase()
    if (record === 'MODEL') {
      modelSeen += 1
      if (modelSeen > 1) break
      continue
    }
    if (record === 'ENDMDL') {
      if (modelSeen >= 1) break
      continue
    }
    if (record === 'END') break
    if (record === 'TITLE') {
      const candidate = line.slice(10).trim()
      if (!nameAssigned && candidate && !/^MOL_ID/i.test(candidate)) {
        pdbNameValue = candidate
        nameAssigned = true
      }
      continue
    }
    if (record === 'COMPND') {
      const candidate = line.slice(10).trim()
      const looksSimple = candidate.length > 0 && !candidate.includes(':') && !/^\d+\s/.test(candidate)
      if (!nameAssigned && looksSimple) {
        pdbNameValue = candidate
        nameAssigned = true
      }
      continue
    }
    if (record === 'CONECT') {
      const tokens = line.slice(6).match(/-?\d+/g) ?? []
      const serials = tokens.map(token => Number(token)).filter(value => Number.isInteger(value))
      if (serials.length < 2) continue
      const central = serials[0]
      const partners = new Map<number, number>()
      for (const serial of serials.slice(1)) {
        partners.set(serial, (partners.get(serial) ?? 0) + 1)
      }
      conectLines.push({ central, partners })
      continue
    }
    if (record !== 'ATOM' && record !== 'HETATM') continue

    const altLoc = line.charAt(16)
    if (altLoc && altLoc !== ' ' && altLoc !== 'A' && altLoc !== '1') {
      warnings.push(`第 ${lineIndex + 1} 行是替代构象 ${altLoc}，已跳过`)
      continue
    }
    if (atoms.length >= 100000) {
      warnings.push('原子数超过 100000，后续原子已忽略')
      break
    }
    const coordinates = parsePdbCoordinates(line)
    if (!coordinates) {
      warnings.push(`第 ${lineIndex + 1} 行坐标无法解析，已跳过`)
      continue
    }
    const atomName = line.length >= 16 ? line.slice(12, 16).trim() : ''
    const element = parsePdbElement(line, atomName)
    let serial = parseIntegerToken(line.length >= 11 ? line.slice(6, 11) : '')
    if (serial === null) {
      serial = atoms.length + 1
      warnings.push(`第 ${lineIndex + 1} 行缺少原子序号，已按 ${serial} 处理`)
    }
    if (serialToId.has(serial)) {
      warnings.push(`第 ${lineIndex + 1} 行原子序号 ${serial} 重复，已跳过`)
      continue
    }
    const id = `a${serial}`
    serialToId.set(serial, id)
    const atom: MoleculeAtomInput = {
      id,
      element,
      x: coordinates.x,
      y: coordinates.y,
      z: coordinates.z
    }
    if (atomName) atom.label = atomName
    const charge = parsePdbCharge(line)
    if (charge !== null) atom.charge = charge
    atoms.push(atom)
  }

  if (!atoms.length) {
    return emptyMolecule(name, 'pdb', 'PDB 文本中没有可解析的 ATOM/HETATM 原子')
  }

  const base = createMolecule({
    name: pdbNameValue,
    atoms,
    metadata: { format: 'pdb', source: 'pdb', warnings }
  })

  const bondOrders = new Map<string, MoleculeBondInput>()
  for (const entry of conectLines) {
    const aId = serialToId.get(entry.central)
    if (!aId) {
      warnings.push(`CONECT 引用了不存在的原子序号 ${entry.central}`)
      continue
    }
    for (const [serial, count] of entry.partners) {
      const bId = serialToId.get(serial)
      if (!bId || bId === aId) continue
      const order = Math.min(3, Math.max(1, count))
      const key = pairKey(aId, bId)
      const existing = bondOrders.get(key)
      if (!existing || (existing.order ?? 1) < order) {
        bondOrders.set(key, { a: aId, b: bId, order })
      }
    }
  }

  if (bondOrders.size > 0) {
    return createMolecule({
      name: pdbNameValue,
      atoms,
      bonds: [...bondOrders.values()],
      metadata: { format: 'pdb', source: 'pdb', warnings, bondsInferred: false }
    })
  }

  const inferred = applyInferredBonds(base)
  if (inferred.metadata) inferred.metadata.bondsInferred = true
  if (inferred.bonds.length) {
    warnings.push(`PDB 未提供 CONECT，已按共价半径推断 ${inferred.bonds.length} 个键`)
  }
  return inferred
}

/** 序列化为 PDB 文本：COMPND + HETATM + CONECT + END。 */
export function toPdb(mol: Molecule): string {
  const base = coerceMolecule(mol)
  const lines: string[] = [`COMPND    ${pdbName(base.name)}`]
  base.atoms.forEach((atom, index) => {
    const serial = index + 1
    const element = (normalizeElementSymbol(atom.element) ?? atom.element ?? 'X').slice(0, 2)
    const label = pdbAtomLabel(atom, index)
    const charge = Number.isFinite(atom.charge) && atom.charge !== undefined && atom.charge !== 0
      ? `${Math.min(9, Math.round(Math.abs(atom.charge)))}${atom.charge > 0 ? '+' : '-'}`
      : '  '
    lines.push(
      `HETATM${String(serial).padStart(5, ' ')} ${label} MOL A   1    ` +
        `${formatPdbNumber(atom.x)}${formatPdbNumber(atom.y)}${formatPdbNumber(atom.z)}` +
        `  1.00  0.00          ${element.padStart(2, ' ')}${charge}`
    )
  })

  if (base.bonds.length) {
    const serialById = new Map(base.atoms.map((atom, index) => [atom.id, index + 1]))
    for (let index = 0; index < base.atoms.length; index += 1) {
      const atom = base.atoms[index]
      const groups: number[][] = []
      for (const bond of base.bonds) {
        let otherId = ''
        if (bond.a === atom.id) otherId = bond.b
        else if (bond.b === atom.id) otherId = bond.a
        else continue
        const serial = serialById.get(otherId)
        if (!serial) continue
        const group: number[] = []
        for (let repeat = 0; repeat < bond.order; repeat += 1) group.push(serial)
        groups.push(group)
      }
      if (!groups.length) continue
      let chunk: number[] = []
      for (const group of groups) {
        if (chunk.length > 0 && chunk.length + group.length > 4) {
          lines.push(pdbConectLine(index + 1, chunk))
          chunk = []
        }
        chunk.push(...group)
      }
      if (chunk.length) lines.push(pdbConectLine(index + 1, chunk))
    }
  }

  lines.push('END')
  return `${lines.join('\n')}\n`
}

/** 读取 MDL MOL/SDF（V2000）首个记录；SDF 多记录时只取第一帧。 */
export function parseMol(text: string, name = 'MOL molecule'): Molecule {
  const source = asText(text).replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n')
  if (!source.trim()) return emptyMolecule(name, 'mol', 'MOL 文本为空')
  const lines = source.split('\n')
  if (lines.length < 4) return emptyMolecule(name, 'mol', 'MOL 文件行数不足')
  const counts = lines[3] ?? ''
  const atomCount = Number.parseInt(counts.slice(0, 3), 10)
  const bondCount = Number.parseInt(counts.slice(3, 6), 10)
  if (!Number.isFinite(atomCount) || !Number.isFinite(bondCount) || atomCount <= 0 || atomCount > 20000 || bondCount < 0) {
    return emptyMolecule(name, 'mol', 'MOL 原子/键数量无效')
  }
  const atomLines = lines.slice(4, 4 + atomCount)
  if (atomLines.length !== atomCount) return emptyMolecule(name, 'mol', 'MOL 原子行不完整')
  const atoms: MoleculeAtomInput[] = []
  for (let index = 0; index < atomLines.length; index += 1) {
    const line = atomLines[index] ?? ''
    const x = Number.parseFloat(line.slice(0, 10))
    const y = Number.parseFloat(line.slice(10, 20))
    const z = Number.parseFloat(line.slice(20, 30))
    const element = line.slice(31, 34).trim() || line.slice(31).trim().split(/\s+/)[0] || 'C'
    if (![x, y, z].every(Number.isFinite)) return emptyMolecule(name, 'mol', `MOL 原子行 ${index + 1} 坐标无效`)
    atoms.push({ element, x, y, z, id: `a${index + 1}` })
  }
  const bonds: MoleculeBondInput[] = []
  const bondLines = lines.slice(4 + atomCount, 4 + atomCount + bondCount)
  for (const [index, line] of bondLines.entries()) {
    const a = Number.parseInt(line.slice(0, 3), 10)
    const b = Number.parseInt(line.slice(3, 6), 10)
    const order = Number.parseInt(line.slice(6, 9), 10)
    if (!Number.isFinite(a) || !Number.isFinite(b) || a < 1 || b < 1 || a > atomCount || b > atomCount) {
      return emptyMolecule(name, 'mol', `MOL 键行 ${index + 1} 无效`)
    }
    bonds.push({ a: `a${a}`, b: `a${b}`, order: order === 2 ? 2 : order === 3 ? 3 : 1 })
  }
  const chargeMatch = source.match(/^M\s+CHG\s+\d+\s+(.+)$/m)
  const charges = new Map<number, number>()
  if (chargeMatch?.[1]) {
    const values = chargeMatch[1].trim().split(/\s+/).map((item) => Number.parseInt(item, 10))
    for (let index = 0; index + 1 < values.length; index += 2) {
      const atom = values[index]
      const charge = values[index + 1]
      if (atom && Number.isFinite(charge)) charges.set(atom, charge)
    }
  }
  for (const [atom, charge] of charges) if (atoms[atom - 1]) atoms[atom - 1]!.charge = charge
  return createMolecule({
    name: (lines[0] ?? '').trim() || name,
    atoms,
    bonds,
    metadata: { format: 'mol', source: 'file' }
  })
}

/** 序列化为 MDL MOL V2000（单记录）。 */
export function toMol(mol: Molecule): string {
  const base = coerceMolecule(mol)
  const pad = (value: string | number, width: number): string => String(value).slice(0, width).padStart(width, ' ')
  const lines: string[] = [base.name.replace(/[\r\n]+/g, ' ').slice(0, 80), '  SciArk', '']
  lines.push(`${pad(base.atoms.length, 3)}${pad(base.bonds.length, 3)}  0  0  0  0  0  0  0  0999 V2000`)
  for (const atom of base.atoms) {
    lines.push(`${fixed(atom.x).padStart(10)}${fixed(atom.y).padStart(10)}${fixed(atom.z).padStart(10)} ${(atom.element ?? 'C').padEnd(3).slice(0, 3)} 0  0  0  0  0  0  0  0  0  0  0  0`)
  }
  for (const bond of base.bonds) {
    const a = base.atoms.findIndex((atom) => atom.id === bond.a) + 1
    const b = base.atoms.findIndex((atom) => atom.id === bond.b) + 1
    if (a <= 0 || b <= 0) continue
    lines.push(`${pad(a, 3)}${pad(b, 3)}${pad(bond.order, 3)}  0  0  0  0`)
  }
  const charged = base.atoms
    .map((atom, index) => ({ atom, index: index + 1 }))
    .filter(({ atom }) => Number.isFinite(atom.charge) && atom.charge !== 0)
  if (charged.length) {
    lines.push(`M  CHG${pad(charged.length, 3)}${charged.map(({ atom, index }) => `${pad(index, 4)}${pad(atom.charge ?? 0, 4)}`).join('')}`)
  }
  lines.push('M  END')
  return `${lines.join('\n')}\n`
}

// ---------------------------------------------------------------------------
// Gaussian / ORCA 输入生成
// ---------------------------------------------------------------------------

export type GaussianJobType = 'single' | 'opt' | 'freq' | 'opt+freq'

export interface GaussianInputOptions {
  jobType?: GaussianJobType
  method?: string
  basis?: string
  charge?: number
  multiplicity?: number
  title?: string
  nproc?: number
  mem?: string | number
  solvent?: string
  chk?: string
  extra?: string | string[]
}

export type OrcaJobType = 'single' | 'opt' | 'freq' | 'opt+freq'

export interface OrcaInputOptions {
  jobType?: OrcaJobType
  method?: string
  basis?: string
  charge?: number
  multiplicity?: number
  title?: string
  nproc?: number
  mem?: string
  maxcore?: number
  solvent?: string
  extra?: string | string[]
}

function singleLine(value: unknown, fallback: string): string {
  if (typeof value !== 'string') return fallback
  const text = value.replace(/[\r\n]+/g, ' ').replace(/\s+/g, ' ').trim()
  return text || fallback
}

function cleanWord(value: unknown, fallback: string): string {
  return singleLine(value, fallback).replace(/\s+/g, '')
}

function flattenExtra(value: unknown): string {
  if (typeof value === 'string') {
    return value.replace(/[\r\n]+/g, ' ').replace(/\s+/g, ' ').trim()
  }
  if (Array.isArray(value)) {
    return value
      .filter(item => typeof item === 'string')
      .join(' ')
      .replace(/\s+/g, ' ')
      .trim()
  }
  return ''
}

function clampInt(value: unknown, fallback: number, min: number, max: number): number {
  const number = typeof value === 'number' ? value : Number(value)
  if (!Number.isFinite(number)) return fallback
  return Math.min(max, Math.max(min, Math.round(number)))
}

function normalizeMem(value: unknown): string {
  if (typeof value === 'number' && Number.isFinite(value) && value > 0) return `${Math.round(value)}GB`
  if (typeof value !== 'string') return '4GB'
  const text = value.trim().toUpperCase().replace(/\s+/g, '')
  if (!text) return '4GB'
  if (/^\d+(?:\.\d+)?$/.test(text)) return `${text}GB`
  if (/^\d+(?:\.\d+)?(?:MB|GB|TB|MW|KW|W)$/.test(text)) return text
  return '4GB'
}

function memoryToMb(value: string): number | null {
  const text = value.trim().toUpperCase().replace(/\s+/g, '')
  const match = text.match(/^(\d+(?:\.\d+)?)(TB|GB|MB|T|G|M)?$/)
  if (!match) return null
  const amount = Number(match[1])
  if (!Number.isFinite(amount) || amount <= 0) return null
  const unit = match[2] ?? 'MB'
  if (unit === 'TB' || unit === 'T') return Math.round(amount * 1024 * 1024)
  if (unit === 'GB' || unit === 'G') return Math.round(amount * 1024)
  return Math.round(amount)
}

function normalizeGaussianJobType(value: unknown): GaussianJobType {
  const raw = typeof value === 'string' ? value.trim().toLowerCase().replace(/[\s_-]+/g, '') : ''
  if (raw === 'freq' || raw === 'frequency') return 'freq'
  if (raw === 'opt+freq' || raw === 'optfreq' || raw === 'opt&freq') return 'opt+freq'
  if (raw === 'single' || raw === 'sp' || raw === 'singlepoint') return 'single'
  return 'opt'
}

function normalizeOrcaJobType(value: unknown): OrcaJobType {
  const raw = typeof value === 'string' ? value.trim().toLowerCase().replace(/[\s_-]+/g, '') : ''
  if (raw === 'freq' || raw === 'frequency') return 'freq'
  if (raw === 'opt+freq' || raw === 'optfreq' || raw === 'opt&freq') return 'opt+freq'
  if (raw === 'single' || raw === 'sp' || raw === 'singlepoint') return 'single'
  return 'opt'
}

function sanitizeSolvent(value: unknown): string {
  if (typeof value !== 'string') return ''
  return value.replace(/[\r\n"'()]/g, ' ').replace(/\s+/g, '').trim()
}

function normalizeChkName(value: unknown): string {
  const raw = typeof value === 'string' ? value : ''
  let name = raw
    .trim()
    .replace(/[\\/:*?"<>|]/g, '_')
    .replace(/\s+/g, '_')
    .replace(/[^\w.-]/g, '')
  if (!name.replace(/[_-]/g, '')) name = 'molecule'
  name = name.slice(0, 100)
  if (!/\.chk$/i.test(name)) name += '.chk'
  return name
}

function gaussianCoordinateLine(atom: MoleculeAtom): string {
  return `${atom.element.padEnd(4)}${fixed(atom.x).padStart(12, ' ')}${fixed(atom.y).padStart(12, ' ')}${fixed(atom.z).padStart(12, ' ')}`
}

function orcaCoordinateLine(atom: MoleculeAtom): string {
  return `${atom.element.padEnd(4)}${fixed(atom.x).padStart(14, ' ')}${fixed(atom.y).padStart(14, ' ')}${fixed(atom.z).padStart(14, ' ')}`
}

/** 生成 Gaussian 输入文件文本（route、标题、电荷/多重度、坐标）。 */
export function generateGaussianInput(mol: Molecule, options: GaussianInputOptions = {}): string {
  const base = coerceMolecule(mol)
  const job = normalizeGaussianJobType(options.jobType)
  const keywords: string[] = []
  if (job === 'opt') keywords.push('opt')
  else if (job === 'freq') keywords.push('freq')
  else if (job === 'opt+freq') keywords.push('opt', 'freq')
  else keywords.push('sp')
  keywords.push(`${cleanWord(options.method, 'B3LYP')}/${cleanWord(options.basis, '6-31G(d)')}`)
  const solvent = sanitizeSolvent(options.solvent)
  if (solvent) keywords.push(`scrf=(smd,solvent=${solvent})`)
  const extra = flattenExtra(options.extra)
  if (extra) keywords.push(extra)

  const nproc = clampInt(options.nproc, 4, 1, 256)
  const mem = normalizeMem(options.mem)
  const title = singleLine(options.title ?? base.name, 'SciArk molecule')
  const charge = clampInt(options.charge ?? base.charge, 0, -10, 10)
  const multiplicity = clampInt(options.multiplicity ?? base.multiplicity, 1, 1, 10)
  const chk = normalizeChkName(options.chk ?? title)

  const lines = [
    `%chk=${chk}`,
    `%nprocshared=${nproc}`,
    `%mem=${mem}`,
    `#p ${keywords.join(' ')}`,
    '',
    title,
    '',
    `${charge} ${multiplicity}`,
    ...base.atoms.map(gaussianCoordinateLine),
    ''
  ]
  return `${lines.join('\n')}\n`
}

function resolveOrcaMaxcore(options: OrcaInputOptions, nproc: number): number {
  if (typeof options.maxcore === 'number' && Number.isFinite(options.maxcore) && options.maxcore > 0) {
    return Math.round(options.maxcore)
  }
  if (typeof options.mem === 'string') {
    const totalMb = memoryToMb(options.mem)
    if (totalMb !== null) return Math.max(50, Math.floor(totalMb / nproc))
  }
  return 2000
}

/** 生成 ORCA 输入文件文本（# 注释、! 路由、%pal/%maxcore/%cpcm、坐标块）。 */
export function generateOrcaInput(mol: Molecule, options: OrcaInputOptions = {}): string {
  const base = coerceMolecule(mol)
  const job = normalizeOrcaJobType(options.jobType)
  const route: string[] = []
  if (job === 'opt') route.push('Opt')
  else if (job === 'freq') route.push('Freq')
  else if (job === 'opt+freq') route.push('Opt', 'Freq')
  else route.push('SP')
  route.push(cleanWord(options.method, 'B3LYP'), cleanWord(options.basis, 'def2-SVP'))
  const extra = flattenExtra(options.extra)
  if (extra) route.push(extra)

  const nproc = clampInt(options.nproc, 4, 1, 512)
  const maxcore = resolveOrcaMaxcore(options, nproc)
  const title = singleLine(options.title ?? base.name, 'SciArk molecule')
  const charge = clampInt(options.charge ?? base.charge, 0, -10, 10)
  const multiplicity = clampInt(options.multiplicity ?? base.multiplicity, 1, 1, 10)
  const solvent = sanitizeSolvent(options.solvent)

  const lines = [
    `# ${title}`,
    `! ${route.join(' ')}`,
    `%pal nprocs ${nproc} end`,
    `%maxcore ${maxcore}`
  ]
  if (solvent) {
    lines.push('%cpcm', '  smd true', `  SMDsolvent "${solvent}"`, 'end')
  }
  lines.push('', `* xyz ${charge} ${multiplicity}`, ...base.atoms.map(orcaCoordinateLine), '*')
  return `${lines.join('\n')}\n`
}

// ---------------------------------------------------------------------------
// 量子化学输出解析
// ---------------------------------------------------------------------------

export interface QuantumThermo {
  /** Hartree。 */
  zpe?: number
  /** Hartree。 */
  enthalpy?: number
  /** Hartree。 */
  gibbs?: number
  /** K。 */
  temperature?: number
}

export interface QuantumJobSummary {
  normalTermination: boolean
  scfConverged: boolean
  /** 全部单点能，Hartree。 */
  energies: number[]
  /** eV；占据轨道最高能级。 */
  homo?: number
  /** eV；空轨道最低能级。 */
  lumo?: number
  /** eV；lumo - homo。 */
  gap?: number
  /** Debye。 */
  dipole?: number
  /** cm^-1。 */
  frequencies: number[]
  /** 最后一个几何结构（若日志里有 orientation/坐标块），键由几何推断。 */
  geometry?: Molecule
  thermo?: QuantumThermo
  errors: string[]
}

export type GaussianLogResult = QuantumJobSummary
export type OrcaOutputResult = QuantumJobSummary

const HARTREE_TO_EV = 27.211386245988

function numbersAfterDash(line: string): number[] {
  const marker = line.lastIndexOf('--')
  return extractNumbers(marker >= 0 ? line.slice(marker + 2) : line)
}

function collectContinuationNumbers(lines: string[], start: number): number[] {
  const values: number[] = []
  for (let index = start + 1; index < lines.length; index += 1) {
    const line = lines[index]
    if (!line.trim()) break
    if (/^\s*[A-Za-z]/.test(line)) break
    const numbers = extractNumbers(line)
    if (!numbers.length) break
    values.push(...numbers)
  }
  return values
}

interface OrientationAtom {
  element: string
  x: number
  y: number
  z: number
}

function parseGaussianOrientation(lines: string[], headerIndex: number): OrientationAtom[] | null {
  const atoms: OrientationAtom[] = []
  for (let index = headerIndex + 1; index < lines.length; index += 1) {
    const line = lines[index]
    if (!line.trim()) {
      if (atoms.length) break
      continue
    }
    if (/^\s*-{3,}/.test(line)) {
      if (atoms.length) break
      continue
    }
    const tokens = line.trim().split(/\s+/)
    if (tokens.length < 6) {
      if (atoms.length) break
      continue
    }
    const center = parseIntegerToken(tokens[0])
    const atomicNumber = parseIntegerToken(tokens[1])
    const type = parseIntegerToken(tokens[2])
    const x = parseNumericToken(tokens[3])
    const y = parseNumericToken(tokens[4])
    const z = parseNumericToken(tokens[5])
    if (center === null || atomicNumber === null || type === null || x === null || y === null || z === null) {
      if (atoms.length) break
      continue
    }
    atoms.push({ element: elementSymbolFromAtomicNumber(atomicNumber) ?? 'X', x, y, z })
  }
  return atoms.length ? atoms : null
}

function parseGaussianThermo(lines: string[]): QuantumThermo | undefined {
  const thermo: QuantumThermo = {}
  let found = false
  for (const line of lines) {
    let match = line.match(/Zero-point correction=\s*(-?\d+\.\d+)/)
    if (match) {
      const value = parseNumericToken(match[1])
      if (value !== null) {
        thermo.zpe = value
        found = true
      }
    }
    match = line.match(/Sum of electronic and thermal Enthalpies=\s*(-?\d+\.\d+)/)
    if (match) {
      const value = parseNumericToken(match[1])
      if (value !== null) {
        thermo.enthalpy = value
        found = true
      }
    }
    match = line.match(/Sum of electronic and thermal Free Energies=\s*(-?\d+\.\d+)/)
    if (match) {
      const value = parseNumericToken(match[1])
      if (value !== null) {
        thermo.gibbs = value
        found = true
      }
    }
    match = line.match(/Temperature\s+(-?\d+(?:\.\d+)?)\s+Kelvin/)
    if (match) {
      const value = parseNumericToken(match[1])
      if (value !== null) thermo.temperature = value
    }
  }
  return found ? thermo : undefined
}

/**
 * 解析 Gaussian 日志。容错：空文本、乱文本、截断日志都返回安全默认值并写 errors，不抛异常。
 * 几何取最后一个 Standard orientation；没有则退回最后一个 Input orientation；键由几何推断。
 */
export function parseGaussianLog(log: string): QuantumJobSummary {
  const summary: QuantumJobSummary = {
    normalTermination: false,
    scfConverged: false,
    energies: [],
    frequencies: [],
    errors: []
  }
  const text = asText(log)
  if (!text.trim()) {
    summary.errors.push('Gaussian 日志为空或不是文本')
    return summary
  }
  if (!/Gaussian|SCF Done|Standard orientation|Normal termination/i.test(text)) {
    summary.errors.push('未识别到 Gaussian 输出特征')
    return summary
  }
  const lines = text.replace(/\r\n?/g, '\n').split('\n')
  const energies: number[] = []
  for (const line of lines) {
    const match = line.match(/SCF Done:\s+E\([^)]*\)\s*=\s*(-?\d+(?:\.\d+)?(?:[EeDd][+-]?\d+)?)/i)
    if (!match) continue
    const value = parseNumericToken(match[1])
    if (value !== null) energies.push(value)
  }
  summary.energies = energies
  summary.scfConverged = energies.length > 0
  if (/SCF has NOT converged|SCF did not converge/i.test(text)) {
    summary.scfConverged = false
    pushUnique(summary.errors, 'SCF 未收敛')
  }
  const occupiedSets: number[][] = []
  const virtualSets: number[][] = []
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index]
    if (/^\s*(?:Alpha|Beta)\s+occ\.\s+eigenvalues\s+--/i.test(line)) {
      occupiedSets.push([...numbersAfterDash(line), ...collectContinuationNumbers(lines, index)])
    } else if (/^\s*(?:Alpha|Beta)\s+virt\.\s+eigenvalues\s+--/i.test(line)) {
      virtualSets.push([...numbersAfterDash(line), ...collectContinuationNumbers(lines, index)])
    }
  }
  const occupied = occupiedSets.flat()
  const virtual = virtualSets.flat()
  if (occupied.length) summary.homo = Math.max(...occupied)
  if (virtual.length) summary.lumo = Math.min(...virtual)
  if (summary.homo !== undefined && summary.lumo !== undefined) {
    summary.gap = (summary.lumo - summary.homo) * HARTREE_TO_EV
    summary.homo *= HARTREE_TO_EV
    summary.lumo *= HARTREE_TO_EV
  }

  for (let index = 0; index < lines.length; index += 1) {
    if (!/Dipole moment/i.test(lines[index]) || !/Debye/i.test(lines[index])) continue
    for (let offset = 0; offset <= 3 && index + offset < lines.length; offset += 1) {
      const match = lines[index + offset].match(/Tot=\s*(-?\d+(?:\.\d+)?)/)
      if (!match) continue
      const value = parseNumericToken(match[1])
      if (value !== null) summary.dipole = value
      break
    }
  }

  for (const line of lines) {
    const match = line.match(/^\s*Frequencies\s+--+\s+(.+)$/i)
    if (!match) continue
    summary.frequencies.push(...extractNumbers(match[1]))
  }

  summary.thermo = parseGaussianThermo(lines)

  let charge = 0
  let multiplicity = 1
  for (const line of lines) {
    const match = line.match(/Charge\s*=\s*(-?\d+)\s+Multiplicity\s*=\s*(\d+)/i)
    if (!match) continue
    const parsedCharge = parseIntegerToken(match[1])
    const parsedMultiplicity = parseIntegerToken(match[2])
    if (parsedCharge !== null) charge = parsedCharge
    if (parsedMultiplicity !== null) multiplicity = Math.max(1, parsedMultiplicity)
  }

  let standard: OrientationAtom[] | null = null
  let input: OrientationAtom[] | null = null
  for (let index = 0; index < lines.length; index += 1) {
    if (/^\s*Standard orientation:/i.test(lines[index])) {
      const parsed = parseGaussianOrientation(lines, index)
      if (parsed) standard = parsed
    } else if (/^\s*Input orientation:/i.test(lines[index])) {
      const parsed = parseGaussianOrientation(lines, index)
      if (parsed) input = parsed
    }
  }
  const drafts = standard ?? input
  if (drafts) {
    const geometry = createMolecule({
      name: 'Gaussian geometry',
      atoms: drafts.map((atom, index) => ({
        id: `g${index + 1}`,
        element: atom.element,
        x: atom.x,
        y: atom.y,
        z: atom.z
      })),
      charge,
      multiplicity,
      metadata: { format: 'gaussian', source: 'gaussian-log' }
    })
    const bonded = applyInferredBonds(geometry)
    if (bonded.metadata && bonded.bonds.length) bonded.metadata.bondsInferred = true
    summary.geometry = bonded
  }

  let lastNormal = -1
  let lastError = -1
  for (let index = 0; index < lines.length; index += 1) {
    if (/Normal termination of Gaussian/i.test(lines[index])) lastNormal = index
    if (/Error termination/i.test(lines[index])) lastError = index
  }
  summary.normalTermination = lastNormal >= 0 && lastNormal > lastError
  if (lastError >= 0) pushUnique(summary.errors, lines[lastError].trim())
  if (!summary.normalTermination) {
    pushUnique(summary.errors, lastError >= 0 ? 'Gaussian 任务异常终止' : '未找到 Gaussian 正常终止标记')
  } else if (!energies.length) {
    pushUnique(summary.errors, '未找到 SCF 能量')
  }
  return summary
}

function parseOrcaThermo(lines: string[]): QuantumThermo | undefined {
  const thermo: QuantumThermo = {}
  let found = false
  for (const line of lines) {
    let match = line.match(/Zero point energy\s+\.*\s*(-?\d+\.\d+)\s+Eh/i)
    if (match) {
      const value = parseNumericToken(match[1])
      if (value !== null) {
        thermo.zpe = value
        found = true
      }
    }
    match = line.match(/Total Enthalpy\s+\.*\s*(-?\d+\.\d+)\s+Eh/i)
    if (match) {
      const value = parseNumericToken(match[1])
      if (value !== null) {
        thermo.enthalpy = value
        found = true
      }
    }
    match = line.match(/Final Gibbs free energy\s+\.*\s*(-?\d+\.\d+)\s+Eh/i)
    if (match) {
      const value = parseNumericToken(match[1])
      if (value !== null) {
        thermo.gibbs = value
        found = true
      }
    }
    match = line.match(/Temperature\s+\.*\s*(-?\d+(?:\.\d+)?)\s*K/i)
    if (match) {
      const value = parseNumericToken(match[1])
      if (value !== null) thermo.temperature = value
    }
  }
  return found ? thermo : undefined
}

/**
 * 解析 ORCA 输出。容错语义与 parseGaussianLog 相同。
 * 几何取最后一个 CARTESIAN COORDINATES (ANGSTROEM)；键由几何推断。
 */
export function parseOrcaOutput(output: string): QuantumJobSummary {
  const summary: QuantumJobSummary = {
    normalTermination: false,
    scfConverged: false,
    energies: [],
    frequencies: [],
    errors: []
  }
  const text = asText(output)
  if (!text.trim()) {
    summary.errors.push('ORCA 输出为空或不是文本')
    return summary
  }
  if (!/ORCA|FINAL SINGLE POINT ENERGY|SCF CONVERGED/i.test(text)) {
    summary.errors.push('未识别到 ORCA 输出特征')
    return summary
  }
  const lines = text.replace(/\r\n?/g, '\n').split('\n')

  const energies: number[] = []
  for (const line of lines) {
    const match = line.match(/FINAL SINGLE POINT ENERGY\s+(-?\d+(?:\.\d+)?(?:[EeDd][+-]?\d+)?)/i)
    if (!match) continue
    const value = parseNumericToken(match[1])
    if (value !== null) energies.push(value)
  }
  summary.energies = energies
  summary.scfConverged = energies.length > 0
  if (/SCF NOT CONVERGED|SCF has NOT converged/i.test(text)) {
    summary.scfConverged = false
    pushUnique(summary.errors, 'SCF 未收敛')
  }

  let orbitalStart = -1
  for (let index = 0; index < lines.length; index += 1) {
    if (/ORBITAL ENERGIES/i.test(lines[index])) orbitalStart = index
  }
  if (orbitalStart >= 0) {
    let header = orbitalStart + 1
    while (header < lines.length && !/E\(eV\)/i.test(lines[header])) header += 1
    if (header < lines.length) {
      const occupied: number[] = []
      const virtual: number[] = []
      for (let index = header + 1; index < lines.length; index += 1) {
        const line = lines[index]
        if (!line.trim()) break
        const tokens = line.trim().split(/\s+/)
        if (tokens.length < 4) break
        const no = parseIntegerToken(tokens[0])
        const occ = parseNumericToken(tokens[1])
        const energy = parseNumericToken(tokens[3])
        if (no === null || occ === null || energy === null) break
        if (occ > 0.5) occupied.push(energy)
        else virtual.push(energy)
      }
      if (occupied.length) summary.homo = Math.max(...occupied)
      if (virtual.length) summary.lumo = Math.min(...virtual)
      if (summary.homo !== undefined && summary.lumo !== undefined) {
        summary.gap = summary.lumo - summary.homo
      }
    }
  }

  for (const line of lines) {
    const match = line.match(/Magnitude\s*\(Debye\)\s*:\s*(-?\d+(?:\.\d+)?)/i)
    if (!match) continue
    const value = parseNumericToken(match[1])
    if (value !== null) summary.dipole = value
  }

  let inFrequencies = false
  for (const line of lines) {
    if (/VIBRATIONAL FREQUENCIES/i.test(line)) {
      inFrequencies = true
      continue
    }
    if (!inFrequencies) continue
    if (/^\s*(?:NORMAL MODES|IR SPECTRUM|THERMOCHEMISTRY)/i.test(line)) {
      inFrequencies = false
      continue
    }
    const match = line.match(/^\s*\d+:\s+(-?\d+(?:\.\d+)?)\s+cm\*\*-1/)
    if (!match) continue
    const value = parseNumericToken(match[1])
    if (value !== null) summary.frequencies.push(value)
  }

  summary.thermo = parseOrcaThermo(lines)

  let charge = 0
  let multiplicity = 1
  for (const line of lines) {
    let match = line.match(/Total Charge\s+Charge\s+\.*\s*(-?\d+)/i)
    if (match) {
      const value = parseIntegerToken(match[1])
      if (value !== null) charge = value
    }
    match = line.match(/Multiplicity\s+Mult\s+\.*\s*(\d+)/i)
    if (match) {
      const value = parseIntegerToken(match[1])
      if (value !== null) multiplicity = Math.max(1, value)
    }
  }

  let geometryStart = -1
  for (let index = 0; index < lines.length; index += 1) {
    if (/CARTESIAN COORDINATES\s*\(ANGSTROEM\)/i.test(lines[index])) geometryStart = index
  }
  if (geometryStart >= 0) {
    const drafts: OrientationAtom[] = []
    for (let index = geometryStart + 1; index < lines.length; index += 1) {
      const line = lines[index]
      if (!line.trim()) {
        if (drafts.length) break
        continue
      }
      if (/^-{3,}/.test(line.trim())) continue
      const tokens = line.trim().split(/\s+/)
      if (tokens.length < 4) {
        if (drafts.length) break
        continue
      }
      const element = normalizeElementSymbol(tokens[0])
      const x = parseNumericToken(tokens[1])
      const y = parseNumericToken(tokens[2])
      const z = parseNumericToken(tokens[3])
      if (!element || x === null || y === null || z === null) {
        if (drafts.length) break
        continue
      }
      drafts.push({ element, x, y, z })
    }
    if (drafts.length) {
      const geometry = createMolecule({
        name: 'ORCA geometry',
        atoms: drafts.map((atom, index) => ({
          id: `o${index + 1}`,
          element: atom.element,
          x: atom.x,
          y: atom.y,
          z: atom.z
        })),
        charge,
        multiplicity,
        metadata: { format: 'orca', source: 'orca-output' }
      })
      const bonded = applyInferredBonds(geometry)
      if (bonded.metadata && bonded.bonds.length) bonded.metadata.bondsInferred = true
      summary.geometry = bonded
    }
  }

  const normal = /ORCA TERMINATED NORMALLY/i.test(text)
  const abnormal = /ORCA TERMINATED ABNORMALLY|error termination/i.test(text)
  summary.normalTermination = normal && !abnormal
  if (abnormal) pushUnique(summary.errors, 'ORCA 任务异常终止')
  if (!normal) pushUnique(summary.errors, '未找到 ORCA TERMINATED NORMALLY 标记')
  else if (!energies.length) pushUnique(summary.errors, '未找到最终单点能')
  return summary
}
