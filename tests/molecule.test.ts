import { describe, expect, it } from 'vitest'

import {
  addAtom,
  addBond,
  applyInferredBonds,
  bondBetween,
  centerOfGeometry,
  centerOfMass,
  cloneMolecule,
  createAtom,
  createMolecule,
  elementAtomicNumber,
  elementColor,
  elementCovalentRadius,
  elements,
  elementMass,
  elementSymbolFromAtomicNumber,
  elementVdwRadius,
  estimateMolecularFormula,
  generateGaussianInput,
  generateOrcaInput,
  getAtom,
  getElement,
  inferBonds,
  isEmptyMolecule,
  molecularWeight,
  normalizeElementSymbol,
  parseGaussianLog,
  parseOrcaOutput,
  parsePdb,
  parseXyz,
  parseXyzFrames,
  removeAtom,
  removeBond,
  setBondOrder,
  toPdb,
  toXyz,
  updateAtom,
  validateMolecule
} from '../src/shared/molecule'
import type { Molecule, MoleculeAtomInput } from '../src/shared/molecule'

function atom(element: string, x: number, y: number, z: number): MoleculeAtomInput {
  return { element, x, y, z }
}

function water(): Molecule {
  return createMolecule({
    name: 'water',
    atoms: [atom('O', 0, 0, 0), atom('H', 0.757, 0.586, 0), atom('H', -0.757, 0.586, 0)]
  })
}

function methane(): Molecule {
  return createMolecule({
    name: 'methane',
    atoms: [
      atom('C', 0, 0, 0),
      atom('H', 0.629, 0.629, 0.629),
      atom('H', 0.629, -0.629, -0.629),
      atom('H', -0.629, 0.629, -0.629),
      atom('H', -0.629, -0.629, 0.629)
    ]
  })
}

function ethylene(): Molecule {
  return createMolecule({
    name: 'ethylene',
    atoms: [
      atom('C', 0.6695, 0, 0),
      atom('C', -0.6695, 0, 0),
      atom('H', 1.2321, 0.9236, 0),
      atom('H', 1.2321, -0.9236, 0),
      atom('H', -1.2321, 0.9236, 0),
      atom('H', -1.2321, -0.9236, 0)
    ]
  })
}

function acetylene(): Molecule {
  return createMolecule({
    name: 'acetylene',
    atoms: [atom('C', 0.6, 0, 0), atom('C', -0.6, 0, 0), atom('H', 1.66, 0, 0), atom('H', -1.66, 0, 0)]
  })
}

function benzene(): Molecule {
  const atoms: MoleculeAtomInput[] = []
  for (let index = 0; index < 6; index += 1) {
    const angle = (Math.PI / 3) * index
    atoms.push(atom('C', 1.39 * Math.cos(angle), 1.39 * Math.sin(angle), 0))
    atoms.push(atom('H', 2.48 * Math.cos(angle), 2.48 * Math.sin(angle), 0))
  }
  return createMolecule({ name: 'benzene', atoms })
}

function pdbAtom(
  serial: number,
  name: string,
  element: string,
  x: number,
  y: number,
  z: number
): string {
  return (
    'HETATM' +
    String(serial).padStart(5, ' ') +
    ' ' +
    name.padEnd(4, ' ').slice(0, 4) +
    ' MOL A' +
    String(1).padStart(4, ' ') +
    '    ' +
    x.toFixed(3).padStart(8, ' ') +
    y.toFixed(3).padStart(8, ' ') +
    z.toFixed(3).padStart(8, ' ') +
    '  1.00  0.00          ' +
    element.padStart(2, ' ') +
    '  '
  )
}

function pdbWater(withConect: boolean): string {
  const lines = [
    'COMPND    WATER',
    pdbAtom(1, 'O', 'O', 0, 0, 0),
    pdbAtom(2, 'H', 'H', 0.757, 0.586, 0),
    pdbAtom(3, 'H', 'H', -0.757, 0.586, 0)
  ]
  if (withConect) {
    lines.push('CONECT    1    2    3', 'CONECT    2    1', 'CONECT    3    1')
  }
  lines.push('END')
  return `${lines.join('\n')}\n`
}

const gaussianLog = [
  ' Entering Gaussian System',
  ' Charge = 0 Multiplicity = 1',
  ' SCF Done:  E(RB3LYP) =  -76.408945     A.U. after    9 cycles',
  ' Alpha  occ. eigenvalues --  -19.11050  -1.00000  -0.55000',
  ' Alpha virt. eigenvalues --    0.10000   0.30000',
  ' Dipole moment (field-independent basis, Debye):',
  '    X=     0.0000    Y=     0.0000    Z=     0.0000  Tot=     0.0000',
  ' Frequencies --  1600.0000  3700.0000',
  ' Standard orientation:',
  ' ---------------------------------------------------------------------',
  ' Center     Atomic      Atomic             Coordinates (Angstroms)',
  ' Number     Number       Type             X           Y           Z',
  ' ---------------------------------------------------------------------',
  '      1          8           0        0.000000    0.000000    0.000000',
  '      2          1           0        0.757000    0.586000    0.000000',
  '      3          1           0       -0.757000    0.586000    0.000000',
  ' ---------------------------------------------------------------------',
  ' Zero-point correction=                           0.021000 (Hartree/Particle)',
  ' Sum of electronic and thermal Enthalpies=      -76.380000',
  ' Sum of electronic and thermal Free Energies=   -76.400000',
  ' Temperature   298.150 Kelvin.  Pressure   1.00000 Atm.',
  ' SCF Done:  E(RB3LYP) =  -76.409000     A.U. after    8 cycles',
  ' Normal termination of Gaussian 16'
].join('\n')

const orcaOutput = [
  '                              *****************',
  '                              * O   R   C   A *',
  '                              *****************',
  '',
  ' Total Charge           Charge          ....    0',
  ' Multiplicity           Mult            ....    1',
  '',
  ' SCF CONVERGED AFTER  10 CYCLES',
  '',
  ' FINAL SINGLE POINT ENERGY      -76.410000000000',
  '',
  ' ORBITAL ENERGIES',
  ' ----------------',
  '  NO   OCC          E(Eh)            E(eV)',
  '   0   2.0000     -19.1105      -520.0200',
  '   1   2.0000      -1.0000       -27.2100',
  '   2   2.0000      -0.5500       -14.9700',
  '   3   0.0000       0.1000         2.7200',
  '   4   0.0000       0.3000         8.1600',
  '',
  ' Dipole moment (Debye)',
  ' Magnitude (Debye)      :      0.0000',
  '',
  ' VIBRATIONAL FREQUENCIES',
  ' -----------------------',
  '    0:       0.00 cm**-1',
  '    1:    1600.00 cm**-1',
  '    2:    3700.00 cm**-1',
  '',
  ' CARTESIAN COORDINATES (ANGSTROEM)',
  ' ---------------------------------',
  ' O      0.000000    0.000000    0.000000',
  ' H      0.757000    0.586000    0.000000',
  ' H     -0.757000    0.586000    0.000000',
  '',
  ' THERMOCHEMISTRY AT 298.15K',
  ' --------------------------',
  ' Temperature         ...      298.15 K',
  ' Zero point energy   ...        0.02100 Eh',
  ' Total Enthalpy      ...      -76.38000 Eh',
  ' Final Gibbs free energy  ...    -76.40000 Eh',
  '',
  ' ORCA TERMINATED NORMALLY'
].join('\n')

describe('元素表', () => {
  it('包含常用元素并提供中英文名与 CPK 颜色', () => {
    expect(elements.H.atomicNumber).toBe(1)
    expect(elements.Fe.nameZh).toBe('铁')
    expect(elements.Cl.symbol).toBe('Cl')
    expect(elements.Br.atomicNumber).toBe(35)
    expect(elementColor('O')).toMatch(/^#[0-9a-fA-F]{6}$/)
  })

  it('按符号、大小写和原子序数查找元素', () => {
    expect(getElement('fe')?.symbol).toBe('Fe')
    expect(getElement('CL')?.atomicNumber).toBe(17)
    expect(getElement(26)?.symbol).toBe('Fe')
    expect(getElement('Xx')).toBeNull()
    expect(getElement(null)).toBeNull()
    expect(normalizeElementSymbol(' c ')).toBe('C')
    expect(normalizeElementSymbol('C1')).toBe('C')
    expect(elementSymbolFromAtomicNumber(6)).toBe('C')
    expect(elementSymbolFromAtomicNumber(999)).toBeNull()
  })

  it('提供质量与半径数据', () => {
    expect(elementMass('C')).toBeCloseTo(12.011, 3)
    expect(elementMass('H')).toBeCloseTo(1.008, 3)
    expect(elementCovalentRadius('C')).toBeCloseTo(0.76, 3)
    expect(elementVdwRadius('O')).toBeGreaterThan(1)
    expect(elementAtomicNumber('Fe')).toBe(26)
  })

  it('未知元素不会抛异常', () => {
    expect(elementMass('Xx')).toBe(0)
    expect(elementCovalentRadius('Xx')).toBeGreaterThan(0)
    expect(elementColor('Xx')).toMatch(/^#/)
  })
})

describe('分子对象与不可变编辑', () => {
  it('createMolecule 补齐原子 id、时间戳与默认值', () => {
    const mol = water()
    expect(mol.version).toBe(1)
    expect(mol.atoms.map(item => item.id)).toEqual(['a1', 'a2', 'a3'])
    expect(mol.charge).toBe(0)
    expect(mol.multiplicity).toBe(1)
    expect(mol.createdAt).toBeTruthy()
    expect(mol.updatedAt).toBeTruthy()
  })

  it('createAtom 支持元素规范化与显式属性', () => {
    const created = createAtom('cl', 1, 2, 3, { id: 'x1', charge: -1, label: 'CL1' })
    expect(created).toEqual({ id: 'x1', element: 'Cl', x: 1, y: 2, z: 3, charge: -1, label: 'CL1' })
  })

  it('addAtom 不修改原分子', () => {
    const mol = water()
    const next = addAtom(mol, atom('H', 0, 1.8, 0))
    expect(mol.atoms).toHaveLength(3)
    expect(next.atoms).toHaveLength(4)
    expect(next).not.toBe(mol)
    expect(getAtom(next, 'a4')?.element).toBe('H')
    expect(validateMolecule(next)).toEqual([])
  })

  it('removeAtom 同时移除关联键', () => {
    const bonded = applyInferredBonds(water())
    expect(bonded.bonds).toHaveLength(2)
    const next = removeAtom(bonded, 'a1')
    expect(next.atoms).toHaveLength(2)
    expect(next.bonds).toHaveLength(0)
    expect(bondBetween(next, 'a2', 'a3')).toBeUndefined()
  })

  it('updateAtom 修改坐标、元素并可用 null 删除电荷/标签', () => {
    const mol = addAtom(water(), { element: 'H', x: 0, y: 0, z: 0, charge: 0.5, label: 'H1' })
    const moved = updateAtom(mol, 'a4', { element: 'cl', x: 2, y: 0, z: 0, charge: null, label: null })
    const updated = getAtom(moved, 'a4')
    expect(updated?.element).toBe('Cl')
    expect(updated?.x).toBe(2)
    expect(updated?.charge).toBeUndefined()
    expect(updated?.label).toBeUndefined()
    expect(getAtom(mol, 'a4')?.charge).toBe(0.5)
  })

  it('addBond 校验原子、去重并支持键级更新', () => {
    const mol = water()
    const once = addBond(mol, { a: 'a1', b: 'a2' })
    expect(once.bonds).toHaveLength(1)
    const twice = addBond(once, { a: 'a2', b: 'a1', order: 2 })
    expect(twice.bonds).toHaveLength(1)
    expect(twice.bonds[0].order).toBe(2)
    expect(addBond(twice, { a: 'a1', b: 'a1' }).bonds).toHaveLength(1)
    expect(addBond(twice, { a: 'a1', b: 'missing' }).bonds).toHaveLength(1)
  })

  it('setBondOrder、removeBond 与 bondBetween 按无序原子对工作', () => {
    const mol = addBond(water(), { a: 'a1', b: 'a2' })
    const triple = setBondOrder(mol, 'a2', 'a1', 3)
    expect(bondBetween(triple, 'a1', 'a2')?.order).toBe(3)
    expect(removeBond(triple, 'a2', 'a1').bonds).toHaveLength(0)
  })

  it('cloneMolecule 是深拷贝', () => {
    const mol = applyInferredBonds(water())
    const copy = cloneMolecule(mol)
    copy.atoms[0].x = 5
    copy.bonds.pop()
    expect(mol.atoms[0].x).toBe(0)
    expect(mol.bonds).toHaveLength(2)
  })

  it('validateMolecule 报告结构问题', () => {
    expect(validateMolecule(water())).toEqual([])
    const broken: Molecule = {
      ...createMolecule({ atoms: [atom('O', 0, 0, 0)] }),
      bonds: [{ a: 'a1', b: 'ghost', order: 1 }]
    }
    expect(validateMolecule(broken).length).toBeGreaterThan(0)
    expect(isEmptyMolecule(createMolecule())).toBe(true)
    expect(isEmptyMolecule(water())).toBe(false)
  })
})

describe('成键推断', () => {
  it('水分子推断出两个 O-H 单键', () => {
    const bonds = inferBonds(water())
    expect(bonds).toHaveLength(2)
    expect(bonds.every(bond => bond.order === 1)).toBe(true)
    expect(applyInferredBonds(water()).bonds).toHaveLength(2)
  })

  it('甲烷推断出四个 C-H 键', () => {
    expect(inferBonds(methane())).toHaveLength(4)
  })

  it('乙烯识别 C=C 双键', () => {
    const mol = applyInferredBonds(ethylene())
    expect(mol.bonds).toHaveLength(5)
    expect(bondBetween(mol, 'a1', 'a2')?.order).toBe(2)
  })

  it('乙炔识别 C≡C 三键', () => {
    const mol = applyInferredBonds(acetylene())
    expect(mol.bonds).toHaveLength(3)
    expect(bondBetween(mol, 'a1', 'a2')?.order).toBe(3)
  })

  it('苯环六个 C-C 与六个 C-H，芳香键按单键处理', () => {
    const bonds = inferBonds(benzene())
    expect(bonds).toHaveLength(12)
    expect(bonds.filter(bond => bond.order === 1)).toHaveLength(12)
  })

  it('不重复添加已有键', () => {
    const mol = addBond(water(), { a: 'a1', b: 'a2' })
    const inferred = inferBonds(mol)
    expect(inferred).toHaveLength(1)
    expect(pairOf(inferred[0])).toBe('a1/a3')
  })

  it('没有原子或距离过近时返回安全结果', () => {
    expect(inferBonds(createMolecule())).toEqual([])
    const overlapping = createMolecule({ atoms: [atom('C', 0, 0, 0), atom('C', 0.1, 0, 0)] })
    expect(inferBonds(overlapping)).toEqual([])
  })
})

function pairOf(bond: { a: string; b: string }): string {
  return [bond.a, bond.b].sort().join('/')
}

describe('分子式、分子量与几何中心', () => {
  it('按 Hill 顺序生成分子式', () => {
    expect(estimateMolecularFormula(water())).toBe('H2O')
    expect(estimateMolecularFormula(methane())).toBe('CH4')
    expect(estimateMolecularFormula(benzene())).toBe('C6H6')
    expect(estimateMolecularFormula(ethylene())).toBe('C2H4')
    expect(estimateMolecularFormula(createMolecule())).toBe('')
  })

  it('无碳分子按字母序排列', () => {
    const ammonia = createMolecule({
      atoms: [atom('N', 0, 0, 0), atom('H', 0.94, 0, 0), atom('H', -0.47, 0.81, 0), atom('H', -0.47, -0.81, 0)]
    })
    expect(estimateMolecularFormula(ammonia)).toBe('H3N')
  })

  it('分子量是元素质量之和', () => {
    expect(molecularWeight(water())).toBeCloseTo(18.015, 2)
    expect(molecularWeight(methane())).toBeCloseTo(16.043, 2)
    expect(molecularWeight(createMolecule())).toBe(0)
  })

  it('质心按质量加权，空分子回退原点', () => {
    const h2 = createMolecule({ atoms: [atom('H', 0, 0, 0), atom('H', 2, 0, 0)] })
    expect(centerOfMass(h2).x).toBeCloseTo(1, 6)
    expect(centerOfMass(createMolecule())).toEqual({ x: 0, y: 0, z: 0 })
    expect(centerOfGeometry(water()).y).toBeCloseTo(0.3907, 3)
  })
})

describe('XYZ 解析与序列化', () => {
  const xyz = [
    '3',
    'water molecule',
    'O 0.000000 0.000000 0.000000',
    'H 0.757000 0.586000 0.000000',
    'H -0.757000 0.586000 0.000000'
  ].join('\n')

  it('解析标准 XYZ 并保留注释名', () => {
    const mol = parseXyz(xyz)
    expect(mol.atoms).toHaveLength(3)
    expect(mol.name).toBe('water molecule')
    expect(mol.atoms[0].element).toBe('O')
    expect(mol.atoms[1].x).toBeCloseTo(0.757, 6)
    expect(mol.metadata?.format).toBe('xyz')
    expect(mol.metadata?.frameCount).toBe(1)
  })

  it('多帧文件取第一帧，parseXyzFrames 返回全部帧', () => {
    const multi = [xyz, '', '3', 'second frame', 'O 1 0 0', 'H 1.757 0.586 0', 'H 0.243 0.586 0'].join('\n')
    const frames = parseXyzFrames(multi)
    expect(frames).toHaveLength(2)
    expect(frames[1].name).toBe('second frame')
    expect(frames[0].metadata?.frameCount).toBe(2)
    expect(parseXyz(multi).name).toBe('water molecule')
  })

  it('兼容原子序号、元素后电荷与 D 指数', () => {
    const liberal = ['1', 'indexed', '1 O 0.0 0.0 0.0 -8.34D-1'].join('\n')
    const mol = parseXyz(liberal)
    expect(mol.atoms).toHaveLength(1)
    expect(mol.atoms[0].charge).toBeCloseTo(-0.834, 6)
  })

  it('缺少原子数行时按宽松格式解析', () => {
    const loose = 'O 0 0 0\nH 0.757 0.586 0\nH -0.757 0.586 0'
    const mol = parseXyz(loose)
    expect(mol.atoms).toHaveLength(3)
    expect(mol.metadata?.warnings).toContain('缺少原子数行，已按宽松格式解析')
  })

  it('toXyz 输出可再次解析', () => {
    const text = toXyz(water())
    expect(text.startsWith('3\nwater\n')).toBe(true)
    expect(text.endsWith('\n')).toBe(true)
    const roundtrip = parseXyz(text)
    expect(roundtrip.atoms).toHaveLength(3)
    expect(roundtrip.atoms[0].x).toBeCloseTo(0, 6)
    expect(roundtrip.atoms[1].y).toBeCloseTo(0.586, 6)
  })

  it('空输入与乱文本返回带错误信息的空分子', () => {
    const empty = parseXyz('')
    expect(empty.atoms).toHaveLength(0)
    expect(String(empty.metadata?.error)).toContain('XYZ')
    const garbage = parseXyz('this is not a molecule')
    expect(garbage.atoms).toHaveLength(0)
    expect(String(garbage.metadata?.error)).toContain('XYZ')
    expect(parseXyzFrames('')).toEqual([])
  })
})

describe('PDB 解析与序列化', () => {
  it('解析固定列 ATOM 记录与 CONECT 键', () => {
    const mol = parsePdb(pdbWater(true))
    expect(mol.name).toBe('WATER')
    expect(mol.atoms).toHaveLength(3)
    expect(mol.atoms.map(item => item.element)).toEqual(['O', 'H', 'H'])
    expect(mol.atoms[1].x).toBeCloseTo(0.757, 3)
    expect(mol.atoms[1].label).toBe('H')
    expect(mol.bonds).toHaveLength(2)
    expect(bondBetween(mol, 'a1', 'a2')?.order).toBe(1)
    expect(mol.metadata?.bondsInferred).toBe(false)
  })

  it('没有 CONECT 时按几何推断键并标记', () => {
    const mol = parsePdb(pdbWater(false))
    expect(mol.bonds).toHaveLength(2)
    expect(mol.metadata?.bondsInferred).toBe(true)
  })

  it('CONECT 重复伙伴表示键级', () => {
    const lines = [
      pdbAtom(1, 'C', 'C', 0, 0, 0),
      pdbAtom(2, 'C', 'C', 1.34, 0, 0),
      'CONECT    1    2    2',
      'CONECT    2    1    1',
      'END'
    ].join('\n')
    const mol = parsePdb(lines)
    expect(mol.bonds).toHaveLength(1)
    expect(mol.bonds[0].order).toBe(2)
  })

  it('toPdb 输出可再次解析并保留键', () => {
    const source = applyInferredBonds(water())
    const text = toPdb(source)
    expect(text).toContain('COMPND')
    expect(text).toContain('HETATM')
    expect(text).toContain('CONECT')
    expect(text.trimEnd().endsWith('END')).toBe(true)
    const roundtrip = parsePdb(text)
    expect(roundtrip.atoms).toHaveLength(3)
    expect(roundtrip.bonds).toHaveLength(2)
    expect(roundtrip.atoms.map(item => item.element)).toEqual(['O', 'H', 'H'])
    expect(roundtrip.atoms[2].x).toBeCloseTo(-0.757, 3)
  })

  it('空输入与乱文本返回带错误信息的空分子', () => {
    const empty = parsePdb('')
    expect(empty.atoms).toHaveLength(0)
    expect(String(empty.metadata?.error)).toContain('PDB')
    const garbage = parsePdb('REMARK nothing to see here\nEND')
    expect(garbage.atoms).toHaveLength(0)
    expect(String(garbage.metadata?.error)).toContain('ATOM')
  })
})

describe('Gaussian 输入生成', () => {
  it('默认生成 opt/B3LYP/6-31G(d) 并包含 Link 0 与坐标', () => {
    const text = generateGaussianInput(water())
    expect(text).toContain('%chk=water.chk')
    expect(text).toContain('%nprocshared=4')
    expect(text).toContain('%mem=4GB')
    expect(text).toContain('#p opt B3LYP/6-31G(d)')
    expect(text).toContain('\n\nwater\n\n0 1\n')
    expect(text).toMatch(/O\s+0\.000000\s+0\.000000\s+0\.000000/)
    expect(text.endsWith('\n\n')).toBe(true)
  })

  it('支持单点、自定义方法/基组、溶剂、电荷与多重度', () => {
    const text = generateGaussianInput(water(), {
      jobType: 'single',
      method: 'M06-2X',
      basis: 'def2-TZVP',
      nproc: 8,
      mem: '8GB',
      solvent: 'water',
      charge: 1,
      multiplicity: 2,
      chk: 'job-1'
    })
    expect(text).toContain('%chk=job-1.chk')
    expect(text).toContain('%nprocshared=8')
    expect(text).toContain('%mem=8GB')
    expect(text).toContain('#p sp M06-2X/def2-TZVP scrf=(smd,solvent=water)')
    expect(text).toContain('\n1 2\n')
  })

  it('把标题压成单行并夹取非法参数', () => {
    const text = generateGaussianInput(water(), { title: 'a\nb', nproc: 0, multiplicity: 99 })
    expect(text).toContain('\na b\n')
    expect(text).toContain('%nprocshared=1')
    expect(text).toContain('\n0 10\n')
  })
})

describe('ORCA 输入生成', () => {
  it('默认生成 Opt/B3LYP/def2-SVP 与并行设置', () => {
    const text = generateOrcaInput(water())
    expect(text).toContain('# water')
    expect(text).toContain('! Opt B3LYP def2-SVP')
    expect(text).toContain('%pal nprocs 4 end')
    expect(text).toContain('%maxcore 2000')
    expect(text).toContain('* xyz 0 1')
    expect(text.trimEnd().endsWith('*')).toBe(true)
  })

  it('支持频率任务、SMD 溶剂、显式 maxcore 与多重度', () => {
    const text = generateOrcaInput(water(), {
      jobType: 'freq',
      nproc: 2,
      mem: '4000MB',
      maxcore: 1500,
      solvent: 'water',
      charge: -1,
      multiplicity: 2
    })
    expect(text).toContain('! Freq B3LYP def2-SVP')
    expect(text).toContain('%pal nprocs 2 end')
    expect(text).toContain('%maxcore 1500')
    expect(text).toContain('%cpcm')
    expect(text).toContain('SMDsolvent "water"')
    expect(text).toContain('* xyz -1 2')
  })

  it('根据 mem 和核数推导 maxcore', () => {
    const text = generateOrcaInput(water(), { nproc: 4, mem: '8000MB' })
    expect(text).toContain('%maxcore 2000')
  })
})

describe('Gaussian 输出解析', () => {
  it('提取能量、轨道、偶极、频率、几何与热化学数据', () => {
    const result = parseGaussianLog(gaussianLog)
    expect(result.normalTermination).toBe(true)
    expect(result.scfConverged).toBe(true)
    expect(result.energies).toHaveLength(2)
    expect(result.energies[1]).toBeCloseTo(-76.409, 6)
    expect(result.homo).toBeCloseTo(-0.55 * 27.211386245988, 4)
    expect(result.lumo).toBeCloseTo(0.1 * 27.211386245988, 4)
    expect(result.gap).toBeCloseTo(0.65 * 27.211386245988, 4)
    expect(result.dipole).toBe(0)
    expect(result.frequencies).toEqual([1600, 3700])
    expect(result.geometry?.atoms).toHaveLength(3)
    expect(result.geometry?.bonds).toHaveLength(2)
    expect(result.geometry?.metadata?.bondsInferred).toBe(true)
    expect(result.geometry?.charge).toBe(0)
    expect(result.thermo?.zpe).toBeCloseTo(0.021, 6)
    expect(result.thermo?.enthalpy).toBeCloseTo(-76.38, 6)
    expect(result.thermo?.gibbs).toBeCloseTo(-76.4, 6)
    expect(result.thermo?.temperature).toBeCloseTo(298.15, 2)
    expect(result.errors).toEqual([])
  })

  it('识别异常终止', () => {
    const failed = [
      ' Charge = 0 Multiplicity = 1',
      ' SCF Done:  E(RB3LYP) =  -76.400000     A.U.',
      ' Error termination via Lnk1e in /g16/l502.exe'
    ].join('\n')
    const result = parseGaussianLog(failed)
    expect(result.normalTermination).toBe(false)
    expect(result.energies).toHaveLength(1)
    expect(result.errors.join(' ')).toContain('异常终止')
  })

  it('空文本与乱文本返回安全默认值', () => {
    const empty = parseGaussianLog('')
    expect(empty.energies).toEqual([])
    expect(empty.errors.length).toBeGreaterThan(0)
    const garbage = parseGaussianLog('hello world')
    expect(garbage.normalTermination).toBe(false)
    expect(garbage.errors.length).toBeGreaterThan(0)
  })
})

describe('ORCA 输出解析', () => {
  it('提取能量、轨道、偶极、频率、几何与热化学数据', () => {
    const result = parseOrcaOutput(orcaOutput)
    expect(result.normalTermination).toBe(true)
    expect(result.scfConverged).toBe(true)
    expect(result.energies).toHaveLength(1)
    expect(result.energies[0]).toBeCloseTo(-76.41, 6)
    expect(result.homo).toBeCloseTo(-14.97, 2)
    expect(result.lumo).toBeCloseTo(2.72, 2)
    expect(result.gap).toBeCloseTo(17.69, 2)
    expect(result.dipole).toBe(0)
    expect(result.frequencies).toEqual([0, 1600, 3700])
    expect(result.geometry?.atoms).toHaveLength(3)
    expect(result.geometry?.bonds).toHaveLength(2)
    expect(result.geometry?.metadata?.bondsInferred).toBe(true)
    expect(result.thermo?.zpe).toBeCloseTo(0.021, 6)
    expect(result.thermo?.enthalpy).toBeCloseTo(-76.38, 6)
    expect(result.thermo?.gibbs).toBeCloseTo(-76.4, 6)
    expect(result.thermo?.temperature).toBeCloseTo(298.15, 2)
    expect(result.errors).toEqual([])
  })

  it('识别 SCF 未收敛与异常终止', () => {
    const failed = [
      'SCF NOT CONVERGED AFTER 125 CYCLES',
      'ORCA finished by error termination in SCF'
    ].join('\n')
    const result = parseOrcaOutput(failed)
    expect(result.normalTermination).toBe(false)
    expect(result.scfConverged).toBe(false)
    expect(result.errors.join(' ')).toContain('SCF 未收敛')
    expect(result.errors.join(' ')).toContain('异常终止')
  })

  it('空文本与乱文本返回安全默认值', () => {
    const empty = parseOrcaOutput('')
    expect(empty.energies).toEqual([])
    expect(empty.errors.length).toBeGreaterThan(0)
    const garbage = parseOrcaOutput('hello world')
    expect(garbage.normalTermination).toBe(false)
    expect(garbage.errors.length).toBeGreaterThan(0)
  })
})
