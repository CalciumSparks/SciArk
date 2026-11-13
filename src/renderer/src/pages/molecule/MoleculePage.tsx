import type React from 'react'
import { useEffect, useMemo, useRef, useState } from 'react'
import * as THREE from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { ArrowsOutSimple, Atom, DownloadSimple, FileArrowUp, Flask, Plus, Trash } from '@phosphor-icons/react'
import {
  addAtom,
  applyInferredBonds,
  createMolecule,
  elementColor,
  elementCovalentRadius,
  estimateMolecularFormula,
  generateGaussianInput,
  generateOrcaInput,
  molecularWeight,
  parseGaussianLog,
  parseOrcaOutput,
  parsePdb,
  parseXyz,
  removeAtom,
  toPdb,
  toXyz,
  type GaussianJobType,
  type Molecule,
  type OrcaJobType,
  type QuantumJobSummary
} from '@shared/molecule'
import { Button } from '@/components/ui/Button'
import { toast } from '@/store/toast'
import { readFileText } from '@/lib/files'
import './molecule.css'

const PRESETS: { label: string; xyz: string }[] = [
  {
    label: '水 H₂O',
    xyz: `3
water
O 0.0000 0.0000 0.1173
H 0.0000 0.7572 -0.4692
H 0.0000 -0.7572 -0.4692`
  },
  {
    label: '甲烷 CH₄',
    xyz: `5
methane
C 0.0000 0.0000 0.0000
H 0.6291 0.6291 0.6291
H -0.6291 -0.6291 0.6291
H -0.6291 0.6291 -0.6291
H 0.6291 -0.6291 -0.6291`
  },
  {
    label: '苯 C₆H₆',
    xyz: `12
benzene
C 1.3960 0.0000 0.0000
C 0.6980 1.2090 0.0000
C -0.6980 1.2090 0.0000
C -1.3960 0.0000 0.0000
C -0.6980 -1.2090 0.0000
C 0.6980 -1.2090 0.0000
H 2.4790 0.0000 0.0000
H 1.2390 2.1460 0.0000
H -1.2390 2.1460 0.0000
H -2.4790 0.0000 0.0000
H -1.2390 -2.1460 0.0000
H 1.2390 -2.1460 0.0000`
  }
]

const ELEMENTS = ['H', 'C', 'N', 'O', 'F', 'Si', 'P', 'S', 'Cl', 'Fe', 'Co', 'Ni', 'Cu', 'Zn', 'Br', 'I']

function downloadText(name: string, text: string): void {
  const url = URL.createObjectURL(new Blob([text], { type: 'text/plain;charset=utf-8' }))
  const anchor = document.createElement('a')
  anchor.href = url
  anchor.download = name
  anchor.click()
  URL.revokeObjectURL(url)
}

function MoleculeCanvas({
  molecule,
  selected,
  onSelect
}: {
  molecule: Molecule
  selected: string | null
  onSelect: (id: string | null) => void
}): React.JSX.Element {
  const host = useRef<HTMLDivElement | null>(null)
  const sceneRef = useRef<{
    renderer: THREE.WebGLRenderer
    scene: THREE.Scene
    camera: THREE.PerspectiveCamera
    controls: OrbitControls
    group: THREE.Group
    frame: number
  } | null>(null)
  const selectedRef = useRef(selected)
  selectedRef.current = selected

  useEffect(() => {
    const element = host.current
    if (!element) return
    const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true })
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2))
    renderer.setSize(element.clientWidth, element.clientHeight)
    renderer.domElement.className = 'molecule-canvas'
    element.appendChild(renderer.domElement)

    const scene = new THREE.Scene()
    scene.fog = new THREE.Fog(0x0b1120, 18, 42)
    const camera = new THREE.PerspectiveCamera(42, element.clientWidth / element.clientHeight, 0.1, 200)
    camera.position.set(5.5, 4.2, 7.5)
    const controls = new OrbitControls(camera, renderer.domElement)
    controls.enableDamping = true
    controls.dampingFactor = 0.08
    controls.autoRotate = true
    controls.autoRotateSpeed = 0.55
    controls.minDistance = 2.2
    controls.maxDistance = 30

    scene.add(new THREE.AmbientLight(0xb8d8ff, 0.9))
    const key = new THREE.DirectionalLight(0xffffff, 2.1)
    key.position.set(6, 9, 7)
    scene.add(key)
    const rim = new THREE.DirectionalLight(0x4ecdd8, 1.1)
    rim.position.set(-7, -4, -6)
    scene.add(rim)

    const grid = new THREE.GridHelper(24, 24, 0x1e3a5f, 0x13263f)
    grid.position.y = -2.4
    scene.add(grid)

    const group = new THREE.Group()
    scene.add(group)

    const raycaster = new THREE.Raycaster()
    const pointer = new THREE.Vector2()
    const onClick = (event: MouseEvent): void => {
      const rect = renderer.domElement.getBoundingClientRect()
      pointer.x = ((event.clientX - rect.left) / rect.width) * 2 - 1
      pointer.y = -((event.clientY - rect.top) / rect.height) * 2 + 1
      raycaster.setFromCamera(pointer, camera)
      const hit = raycaster.intersectObjects(group.children, true).find((item) => item.object.userData.atomId)
      onSelect((hit?.object.userData.atomId as string | undefined) ?? null)
    }
    renderer.domElement.addEventListener('click', onClick)

    const resize = new ResizeObserver(() => {
      if (!element.clientWidth || !element.clientHeight) return
      camera.aspect = element.clientWidth / element.clientHeight
      camera.updateProjectionMatrix()
      renderer.setSize(element.clientWidth, element.clientHeight)
    })
    resize.observe(element)

    const state = { renderer, scene, camera, controls, group, frame: 0 }
    sceneRef.current = state
    const animate = (): void => {
      state.frame = requestAnimationFrame(animate)
      controls.update()
      renderer.render(scene, camera)
    }
    animate()
    return () => {
      cancelAnimationFrame(state.frame)
      resize.disconnect()
      renderer.domElement.removeEventListener('click', onClick)
      controls.dispose()
      renderer.dispose()
      renderer.domElement.remove()
      sceneRef.current = null
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  useEffect(() => {
    const state = sceneRef.current
    if (!state) return
    const group = state.group
    while (group.children.length) {
      const child = group.children.pop()
      if (child instanceof THREE.Mesh) {
        child.geometry.dispose()
        const material = child.material as THREE.Material | THREE.Material[]
        if (Array.isArray(material)) material.forEach((item) => item.dispose())
        else material.dispose()
      }
    }
    if (!molecule.atoms.length) return
    const atoms = new Map(molecule.atoms.map((atom) => [atom.id, atom]))
    const maxRadius = Math.max(...molecule.atoms.map((atom) => elementCovalentRadius(atom.element)), 0.4)

    for (const atom of molecule.atoms) {
      const color = new THREE.Color(elementColor(atom.element))
      const active = atom.id === selectedRef.current
      const sphere = new THREE.Mesh(
        new THREE.SphereGeometry(Math.max(0.24, elementCovalentRadius(atom.element) * 0.52), 28, 20),
        new THREE.MeshStandardMaterial({
          color,
          roughness: 0.36,
          metalness: 0.12,
          emissive: active ? new THREE.Color(0xffffff) : new THREE.Color(0x000000),
          emissiveIntensity: active ? 0.42 : 0
        })
      )
      sphere.position.set(atom.x, atom.y, atom.z)
      sphere.userData.atomId = atom.id
      group.add(sphere)
    }

    for (const bond of molecule.bonds) {
      const a = atoms.get(bond.a)
      const b = atoms.get(bond.b)
      if (!a || !b) continue
      const start = new THREE.Vector3(a.x, a.y, a.z)
      const end = new THREE.Vector3(b.x, b.y, b.z)
      const direction = end.clone().sub(start)
      const length = direction.length()
      if (!length) continue
      const offsets = bond.order === 2 ? [-0.09, 0.09] : bond.order === 3 ? [-0.13, 0, 0.13] : [0]
      for (const offset of offsets) {
        const cylinder = new THREE.Mesh(
          new THREE.CylinderGeometry(0.075, 0.075, length, 12, 1, true),
          new THREE.MeshStandardMaterial({ color: 0x9fb6c9, roughness: 0.55, metalness: 0.3 })
        )
        cylinder.position.copy(start).add(end).multiplyScalar(0.5)
        cylinder.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), direction.clone().normalize())
        cylinder.translateX(offset)
        group.add(cylinder)
      }
    }

    const box = new THREE.Box3().setFromObject(group)
    const center = box.getCenter(new THREE.Vector3())
    const size = box.getSize(new THREE.Vector3())
    group.position.sub(center)
    const span = Math.max(size.x, size.y, size.z, maxRadius * 3)
    state.camera.position.setLength(Math.max(5.2, span * 2.4))
    state.camera.lookAt(0, 0, 0)
    state.controls.target.set(0, 0, 0)
    state.controls.update()
  }, [molecule])

  return (
    <div className="molecule-canvas-host" ref={host}>
      <div className="molecule-canvas-hint">拖动旋转 · 滚轮缩放 · 右键平移 · 点击原子选中</div>
    </div>
  )
}

export function MoleculePage(): React.JSX.Element {
  const [molecule, setMolecule] = useState<Molecule>(() => parseXyz(PRESETS[0]!.xyz, '水 H₂O'))
  const [selected, setSelected] = useState<string | null>(null)
  const [element, setElement] = useState('C')
  const [coord, setCoord] = useState({ x: '0', y: '0', z: '0' })
  const [jobType, setJobType] = useState<GaussianJobType>('opt+freq')
  const [method, setMethod] = useState('B3LYP')
  const [basis, setBasis] = useState('6-31G(d)')
  const [solvent, setSolvent] = useState('')
  const [result, setResult] = useState<QuantumJobSummary | null>(null)
  const [resultName, setResultName] = useState('')
  const fileRef = useRef<HTMLInputElement | null>(null)

  const formula = useMemo(() => estimateMolecularFormula(molecule), [molecule])
  const weight = useMemo(() => molecularWeight(molecule), [molecule])
  const inputText = useMemo(
    () =>
      generateGaussianInput(molecule, {
        jobType,
        method,
        basis,
        charge: molecule.charge,
        multiplicity: molecule.multiplicity,
        title: molecule.name,
        solvent: solvent || undefined
      }),
    [basis, jobType, method, molecule, solvent]
  )

  const importFile = async (file: File): Promise<void> => {
    const text = await readFileText(file)
    try {
      const parsed = file.name.toLowerCase().endsWith('.pdb') ? parsePdb(text, file.name) : parseXyz(text, file.name)
      if (!parsed.atoms.length) throw new Error(parsed.metadata?.error ? String(parsed.metadata.error) : '没有识别到原子。')
      setMolecule(parsed)
      setSelected(null)
      setResult(null)
      toast.success(`已载入 ${parsed.name}（${parsed.atoms.length} 个原子）。`)
    } catch (error) {
      toast.error(error instanceof Error ? error.message : '无法解析这个结构文件。')
    }
  }

  const addManualAtom = (): void => {
    const x = Number(coord.x)
    const y = Number(coord.y)
    const z = Number(coord.z)
    if (![x, y, z].every(Number.isFinite)) {
      toast.error('坐标必须是数字。')
      return
    }
    setMolecule((current) => addAtom(current, { element, x, y, z }))
  }

  const infer = (): void => {
    setMolecule((current) => applyInferredBonds(current))
    toast.info('已按共价半径推断缺失的化学键。')
  }

  return (
    <div className="page molecule-page">
      <header className="page-head molecule-head">
        <div>
          <div className="eyebrow">MOLECULE / 计算化学工作台</div>
          <h1 className="page-title">把结构、输入与结果放在同一张工作台上。</h1>
          <p className="page-sub">
            三维查看与编辑分子，推断成键，生成 Gaussian / ORCA 输入，并解析计算日志。结构只在本地处理。
          </p>
        </div>
        <div className="molecule-head__actions">
          <input
            ref={fileRef}
            type="file"
            accept=".xyz,.pdb,.gjf,.com,.log,.out"
            hidden
            onChange={(event) => {
              const file = event.target.files?.[0]
              if (file) void importFile(file)
              event.target.value = ''
            }}
          />
          <Button icon={<FileArrowUp size={15} />} onClick={() => fileRef.current?.click()}>
            导入结构 / 结果
          </Button>
          <Button icon={<ArrowsOutSimple size={15} />} onClick={infer}>
            推断成键
          </Button>
        </div>
      </header>

      <div className="molecule-layout">
        <section className="molecule-stage">
          <div className="molecule-stage__bar">
            <div className="molecule-stage__identity">
              <Atom size={16} />
              <strong>{molecule.name}</strong>
              <span className="mono">{formula}</span>
              <span className="mono">{weight.toFixed(2)} g/mol</span>
              <span className="mono">{molecule.atoms.length} atoms / {molecule.bonds.length} bonds</span>
            </div>
            <div className="molecule-stage__presets">
              {PRESETS.map((preset) => (
                <button
                  key={preset.label}
                  type="button"
                  onClick={() => {
                    setMolecule(parseXyz(preset.xyz, preset.label))
                    setSelected(null)
                  }}
                >
                  {preset.label}
                </button>
              ))}
            </div>
          </div>
          <MoleculeCanvas molecule={molecule} selected={selected} onSelect={setSelected} />
        </section>

        <aside className="molecule-inspector">
          <section className="molecule-card">
            <header><span>结构编辑</span><span className="mono">{selected ? selected.slice(0, 8) : '未选中'}</span></header>
            <div className="molecule-add">
              <label>
                元素
                <select value={element} onChange={(event) => setElement(event.target.value)}>
                  {ELEMENTS.map((symbol) => <option key={symbol}>{symbol}</option>)}
                </select>
              </label>
              {(['x', 'y', 'z'] as const).map((axis) => (
                <label key={axis}>
                  {axis.toUpperCase()}
                  <input
                    value={coord[axis]}
                    inputMode="decimal"
                    onChange={(event) => setCoord((current) => ({ ...current, [axis]: event.target.value }))}
                  />
                </label>
              ))}
              <Button size="sm" icon={<Plus size={13} />} onClick={addManualAtom}>添加原子</Button>
            </div>
            <div className="molecule-atoms">
              {molecule.atoms.map((atom) => (
                <div key={atom.id} className={`molecule-atom${selected === atom.id ? ' is-selected' : ''}`}>
                  <button type="button" className="molecule-atom__main" onClick={() => setSelected(atom.id)}>
                    <span className="molecule-atom__dot" style={{ background: elementColor(atom.element) }} />
                    <strong>{atom.element}</strong>
                    <span className="mono">{atom.x.toFixed(2)} {atom.y.toFixed(2)} {atom.z.toFixed(2)}</span>
                  </button>
                  <button
                    type="button"
                    className="molecule-atom__remove"
                    title="删除原子"
                    aria-label={`删除 ${atom.element} 原子`}
                    onClick={() => {
                      setMolecule((current) => removeAtom(current, atom.id))
                      if (selected === atom.id) setSelected(null)
                    }}
                  >
                    <Trash size={12} />
                  </button>
                </div>
              ))}
            </div>
            <div className="molecule-export">
              <button type="button" onClick={() => downloadText(`${molecule.name}.xyz`, toXyz(molecule))}>
                <DownloadSimple size={13} /> XYZ
              </button>
              <button type="button" onClick={() => downloadText(`${molecule.name}.pdb`, toPdb(molecule))}>
                <DownloadSimple size={13} /> PDB
              </button>
            </div>
          </section>

          <section className="molecule-card">
            <header><span>生成计算输入</span><span className="mono">Gaussian</span></header>
            <div className="molecule-fields">
              <label>
                任务
                <select value={jobType} onChange={(event) => setJobType(event.target.value as GaussianJobType)}>
                  <option value="single">单点能</option>
                  <option value="opt">几何优化</option>
                  <option value="freq">频率</option>
                  <option value="opt+freq">优化 + 频率</option>
                </select>
              </label>
              <label>
                方法
                <input value={method} onChange={(event) => setMethod(event.target.value)} />
              </label>
              <label>
                基组
                <input value={basis} onChange={(event) => setBasis(event.target.value)} />
              </label>
              <label>
                溶剂（可空）
                <input value={solvent} placeholder="水 / 乙腈…" onChange={(event) => setSolvent(event.target.value)} />
              </label>
            </div>
            <pre className="molecule-code">{inputText}</pre>
            <div className="molecule-export">
              <button type="button" onClick={() => downloadText(`${molecule.name}.gjf`, inputText)}>
                <DownloadSimple size={13} /> .gjf
              </button>
              <button
                type="button"
                onClick={() => {
                  void navigator.clipboard?.writeText(inputText).then(() => toast.success('输入文件已复制。'))
                }}
              >
                复制
              </button>
              <button
                type="button"
                onClick={() => {
                  const orca = generateOrcaInput(molecule, {
                    jobType: jobType as OrcaJobType,
                    method,
                    basis,
                    solvent: solvent || undefined
                  })
                  downloadText(`${molecule.name}.inp`, orca)
                }}
              >
                ORCA .inp
              </button>
            </div>
          </section>

          <section className="molecule-card">
            <header><span>结果后处理</span><span className="mono">{resultName || 'Gaussian / ORCA 日志'}</span></header>
            {result ? (
              <div className="molecule-result">
                <div className="molecule-result__grid">
                  <div><span>终止</span><strong>{result.normalTermination ? '正常' : '异常'}</strong></div>
                  <div><span>SCF</span><strong>{result.scfConverged ? '收敛' : '未收敛'}</strong></div>
                  <div><span>HOMO</span><strong>{result.homo?.toFixed(3) ?? '—'} eV</strong></div>
                  <div><span>LUMO</span><strong>{result.lumo?.toFixed(3) ?? '—'} eV</strong></div>
                  <div><span>Gap</span><strong>{result.gap?.toFixed(3) ?? '—'} eV</strong></div>
                  <div><span>偶极</span><strong>{result.dipole?.toFixed(2) ?? '—'} D</strong></div>
                </div>
                {result.energies.length ? <p className="mono">E = {result.energies[result.energies.length - 1]!.toFixed(6)} Hartree</p> : null}
                {result.frequencies.length ? <p className="mono">ν = {result.frequencies.slice(0, 6).map((value) => value.toFixed(1)).join(', ')} cm⁻¹</p> : null}
                {result.errors.length ? <p className="molecule-error">{result.errors.join('；')}</p> : null}
                {result.geometry ? (
                  <Button size="sm" onClick={() => setMolecule(result.geometry!)}>载入末帧几何</Button>
                ) : null}
              </div>
            ) : (
              <p className="molecule-empty">导入 Gaussian .log 或 ORCA .out 后，这里显示能量、轨道、频率与末帧几何。</p>
            )}
            <label className="molecule-upload">
              <Flask size={14} /> 选择日志文件
              <input
                type="file"
                accept=".log,.out,.txt"
                hidden
                onChange={async (event) => {
                  const file = event.target.files?.[0]
                  event.target.value = ''
                  if (!file) return
                  const text = await readFileText(file)
                  const parsed = file.name.toLowerCase().endsWith('.out') ? parseOrcaOutput(text) : parseGaussianLog(text)
                  setResult(parsed)
                  setResultName(file.name)
                  if (parsed.errors.length) toast.error(parsed.errors[0]!)
                  else toast.success('已解析计算日志。')
                }}
              />
            </label>
          </section>
        </aside>
      </div>
    </div>
  )
}
