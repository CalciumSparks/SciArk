import type React from 'react'
import { useEffect, useMemo, useRef, useState } from 'react'
import * as THREE from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { ArrowsOutSimple, Atom, DownloadSimple, FileArrowUp, Flask, Notebook, Plus, Trash } from '@phosphor-icons/react'
import {
  addAtom,
  applyInferredBonds,
  createMolecule,
  elementColor,
  elementCovalentRadius,
  estimateMolecularFormula,
  generateGaussianInput,
  generateOrcaInput,
  inferBonds,
  molecularWeight,
  parseGaussianLog,
  parseMol,
  parseOrcaOutput,
  parsePdb,
  parseXyz,
  removeAtom,
  toMol,
  toPdb,
  toXyz,
  type GaussianJobType,
  type Molecule,
  type OrcaJobType,
  type QuantumJobSummary
} from '@shared/molecule'
import {
  cubeStats,
  espColor,
  extractIsosurface,
  orbitalColor,
  parseCube,
  type CubeGrid
} from '@shared/quantumCube'
import { parseSmiles } from '@shared/smiles'
import type { EsterImportResult, EsterImportedStructure } from '@shared/interop'
import { Button } from '@/components/ui/Button'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { useActiveProject } from '@/store/app'
import { buildMoleculeAsset, saveWritingAsset } from '@/lib/writingAssets'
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

const MOLECULE_LIBRARY: { label: string; formula: string; smiles: string }[] = [
  { label: '咖啡因', formula: 'C₈H₁₀N₄O₂', smiles: 'Cn1c(=O)c2c(ncn2C)n(C)c1=O' },
  { label: '阿司匹林', formula: 'C₉H₈O₄', smiles: 'CC(=O)Oc1ccccc1C(=O)O' },
  { label: '苯', formula: 'C₆H₆', smiles: 'c1ccccc1' },
  { label: '乙醇', formula: 'C₂H₆O', smiles: 'CCO' },
  { label: '乙酸', formula: 'C₂H₄O₂', smiles: 'CC(=O)O' },
  { label: '环己烷', formula: 'C₆H₁₂', smiles: 'C1CCCCC1' },
  { label: '萘', formula: 'C₁₀H₈', smiles: 'c1ccc2ccccc2c1' }
]

const ELEMENTS = ['H', 'C', 'N', 'O', 'F', 'Si', 'P', 'S', 'Cl', 'Fe', 'Co', 'Ni', 'Cu', 'Zn', 'Br', 'I']

const WORKBENCH_STEPS = [
  { id: 'structure', label: '结构', hint: '来源与编辑' },
  { id: 'task', label: '任务', hint: 'Gaussian / ORCA' },
  { id: 'method', label: '方法', hint: '级别与表面' },
  { id: 'output', label: '输出', hint: '结果与出图' }
] as const

function downloadText(name: string, text: string): void {
  const url = URL.createObjectURL(new Blob([text], { type: 'text/plain;charset=utf-8' }))
  const anchor = document.createElement('a')
  anchor.href = url
  anchor.download = name
  anchor.click()
  URL.revokeObjectURL(url)
}

interface SurfacePayload {
  positions: Float32Array
  colors: Float32Array
  opacity: number
}

type RenderStyle = 'cpk' | 'cyan-carbon' | 'wireframe' | 'soft'

interface CanvasExportApi {
  capture: (background: 'transparent' | 'white', width?: number) => string | null
}

function MoleculeCanvas({
  molecule,
  selected,
  onSelect,
  surface,
  renderStyle,
  onReady
}: {
  molecule: Molecule
  selected: string | null
  onSelect: (id: string | null) => void
  surface: SurfacePayload | null
  renderStyle: RenderStyle
  onReady?: (api: CanvasExportApi) => void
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
  const onReadyRef = useRef(onReady)
  onReadyRef.current = onReady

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

    const capture = (background: 'transparent' | 'white', width = 2400): string | null => {
      const cssWidth = element.clientWidth || 900
      const cssHeight = element.clientHeight || 640
      const previousBackground = scene.background
      const previousFog = scene.fog
      const previousGrid = grid.visible
      const previousRatio = renderer.getPixelRatio()
      try {
        const scale = Math.max(1, width / cssWidth)
        scene.background = background === 'white' ? new THREE.Color(0xffffff) : null
        scene.fog = null
        grid.visible = false
        renderer.setPixelRatio(1)
        renderer.setSize(Math.round(cssWidth * scale), Math.round(cssHeight * scale), false)
        renderer.render(scene, camera)
        return renderer.domElement.toDataURL('image/png')
      } catch {
        return null
      } finally {
        scene.background = previousBackground
        scene.fog = previousFog
        grid.visible = previousGrid
        renderer.setPixelRatio(previousRatio)
        renderer.setSize(cssWidth, cssHeight)
      }
    }
    onReadyRef.current?.({ capture })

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
      const carbon = atom.element.toUpperCase() === 'C'
      const wireframe = renderStyle === 'wireframe'
      const soft = renderStyle === 'soft'
      const cyan = renderStyle === 'cyan-carbon' && carbon
      const material = wireframe
        ? new THREE.MeshBasicMaterial({ color, wireframe: true, transparent: true, opacity: 0.82 })
        : new THREE.MeshPhysicalMaterial({
            color: cyan ? new THREE.Color(0x2f8f8f) : color,
            roughness: soft ? 0.18 : cyan ? 0.14 : 0.36,
            metalness: soft ? 0.02 : cyan ? 0.48 : 0.12,
            clearcoat: soft ? 1 : cyan ? 1 : 0.25,
            clearcoatRoughness: soft ? 0.08 : cyan ? 0.06 : 0.4,
            transparent: soft,
            opacity: soft ? 0.6 : 1,
            depthWrite: !soft,
            emissive: active ? new THREE.Color(0xffffff) : cyan ? new THREE.Color(0x062b2b) : new THREE.Color(0x000000),
            emissiveIntensity: active ? 0.42 : cyan ? 0.26 : 0
          })
      const sphere = new THREE.Mesh(
        new THREE.SphereGeometry(
          Math.max(0.24, elementCovalentRadius(atom.element) * (cyan ? 0.58 : soft ? 0.54 : 0.52)),
          40,
          28
        ),
        material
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
          renderStyle === 'wireframe'
            ? new THREE.MeshBasicMaterial({ color: 0x9fb6c9, wireframe: true, transparent: true, opacity: 0.7 })
            : renderStyle === 'cyan-carbon'
              ? new THREE.MeshPhysicalMaterial({ color: 0x4aa5a2, roughness: 0.18, metalness: 0.45, clearcoat: 0.9 })
              : renderStyle === 'soft'
                ? new THREE.MeshPhysicalMaterial({
                    color: 0xc8d8df,
                    roughness: 0.22,
                    metalness: 0.05,
                    transparent: true,
                    opacity: 0.5,
                    clearcoat: 1
                  })
                : new THREE.MeshStandardMaterial({ color: 0x9fb6c9, roughness: 0.55, metalness: 0.3 })
        )
        cylinder.position.copy(start).add(end).multiplyScalar(0.5)
        cylinder.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), direction.clone().normalize())
        cylinder.translateX(offset)
        group.add(cylinder)
      }
    }

    if (surface && surface.positions.length) {
      const geometry = new THREE.BufferGeometry()
      geometry.setAttribute('position', new THREE.BufferAttribute(surface.positions, 3))
      geometry.setAttribute('color', new THREE.BufferAttribute(surface.colors, 3))
      geometry.computeVertexNormals()
      const material = new THREE.MeshPhysicalMaterial({
        vertexColors: true,
        transparent: true,
        opacity: surface.opacity,
        roughness: 0.32,
        metalness: 0.04,
        clearcoat: 0.9,
        clearcoatRoughness: 0.14,
        side: THREE.DoubleSide,
        depthWrite: false
      })
      const mesh = new THREE.Mesh(geometry, material)
      mesh.renderOrder = 2
      group.add(mesh)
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
  }, [molecule, renderStyle, surface])

  return (
    <div className="molecule-canvas-host" ref={host}>
      <div className="molecule-canvas-hint">拖动旋转 · 滚轮缩放 · 右键平移 · 点击原子选中</div>
    </div>
  )
}

export function MoleculePage(): React.JSX.Element {
  const project = useActiveProject()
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
  const cubeRef = useRef<HTMLInputElement | null>(null)
  const [cube, setCube] = useState<CubeGrid | null>(null)
  const [cubeName, setCubeName] = useState('')
  const [cubeDataset, setCubeDataset] = useState(0)
  const [surfaceKind, setSurfaceKind] = useState<'orbital' | 'density' | 'esp'>('orbital')
  const [isoValue, setIsoValue] = useState(0.02)
  const [renderStyle, setRenderStyle] = useState<RenderStyle>('cyan-carbon')
  const [inspectorOpen, setInspectorOpen] = useState(true)
  const [activeStep, setActiveStep] = useState<(typeof WORKBENCH_STEPS)[number]['id']>('structure')
  const [cubeError, setCubeError] = useState('')
  const [smilesInput, setSmilesInput] = useState('')
  const [charge, setCharge] = useState('0')
  const [multiplicity, setMultiplicity] = useState('1')
  const [nproc, setNproc] = useState('4')
  const [memory, setMemory] = useState('8GB')
  const [esterImport, setEsterImport] = useState<EsterImportResult | null>(null)
  const [esterBusy, setEsterBusy] = useState(false)
  const canvasApiRef = useRef<CanvasExportApi | null>(null)

  const formula = useMemo(() => estimateMolecularFormula(molecule), [molecule])
  const weight = useMemo(() => molecularWeight(molecule), [molecule])
  const inputText = useMemo(
    () =>
      generateGaussianInput(molecule, {
        jobType,
        method,
        basis,
        charge: Number(charge) || 0,
        multiplicity: Math.max(1, Number(multiplicity) || 1),
        title: molecule.name,
        solvent: solvent || undefined,
        nproc: Math.max(1, Number(nproc) || 1),
        mem: memory || undefined
      }),
    [basis, charge, jobType, memory, method, molecule, multiplicity, nproc, solvent]
  )

  useEffect(() => {
    const nextCharge = Number(charge) || 0
    const nextMultiplicity = Math.max(1, Number(multiplicity) || 1)
    setMolecule((current) =>
      current.charge === nextCharge && current.multiplicity === nextMultiplicity
        ? current
        : { ...current, charge: nextCharge, multiplicity: nextMultiplicity }
    )
  }, [charge, multiplicity])

  const cubeStat = useMemo(() => {
    if (!cube) return null
    try {
      return cubeStats(cube, cubeDataset)
    } catch {
      return null
    }
  }, [cube, cubeDataset])

  const surface = useMemo<SurfacePayload | null>(() => {
    if (!cube) return null
    try {
      const iso = Math.max(0.0005, Math.abs(isoValue))
      const positions: number[] = []
      const colors: number[] = []
      const append = (part: ReturnType<typeof extractIsosurface>, mode: 'sign' | 'esp' | 'density', sign = 1): void => {
        if (!part.positions.length) return
        positions.push(...Array.from(part.positions))
        if (mode === 'sign') {
          const color = orbitalColor(sign)
          for (let index = 0; index < part.positions.length / 3; index += 1) colors.push(...color)
        } else if (mode === 'esp') {
          const values = part.surfaceValues ?? part.values
          for (let index = 0; index < values.length; index += 1) colors.push(...espColor(values[index]!, part.min, part.max))
        } else {
          for (let index = 0; index < part.positions.length / 3; index += 1) colors.push(0.2, 0.78, 0.84)
        }
      }
      if (surfaceKind === 'orbital') {
        append(extractIsosurface(cube, cubeDataset, iso, { maxEdge: 46 }), 'sign', 1)
        append(extractIsosurface(cube, cubeDataset, -iso, { maxEdge: 46 }), 'sign', -1)
      } else if (surfaceKind === 'esp') {
        append(extractIsosurface(cube, cubeDataset, iso, { maxEdge: 46, scalarDataset: cubeDataset }), 'esp')
      } else {
        append(extractIsosurface(cube, cubeDataset, iso, { maxEdge: 46 }), 'density')
      }
      if (!positions.length) return null
      return { positions: new Float32Array(positions), colors: new Float32Array(colors), opacity: 0.56 }
    } catch {
      return null
    }
  }, [cube, cubeDataset, isoValue, surfaceKind])

  const loadCube = async (file: File): Promise<void> => {
    try {
      const grid = parseCube(await readFileText(file), file.name)
      setCube(grid)
      setCubeName(file.name)
      setCubeDataset(0)
      setCubeError('')
      toast.success(`已载入 cube：${grid.dims.join(' × ')} 网格，${grid.datasets.length} 组数据。`)
    } catch (error) {
      const message = error instanceof Error ? error.message : '无法解析这个 cube 文件。'
      setCubeError(message)
      toast.error(message)
    }
  }

  const applyCubeGeometry = (): void => {
    if (!cube) return
    setMolecule(
      applyInferredBonds(
        createMolecule({
          name: cube.source.replace(/\.cube$/i, ''),
          atoms: cube.atoms.map((atom) => ({ element: atom.element, x: atom.x, y: atom.y, z: atom.z }))
        })
      )
    )
    setSelected(null)
    toast.success('已用 cube 中的几何替换当前分子，并推断成键。')
  }

  const downloadMultiwfnGuide = (): void => {
    const guide = [
      'SciArk · Multiwfn 接口说明',
      `生成时间：${new Date().toLocaleString()}`,
      `结构：${molecule.name}`,
      `cube：${cubeName || '（尚未导入）'}`,
      '',
      '1. 先用本页生成 Gaussian/ORCA 输入并完成计算；',
      '2. 在 Gaussian 输入中加入：',
      '   output=wfn 或 output=cube（轨道/密度）；',
      '   cube=(density) 生成密度，cube=(mo=HOMO) 生成轨道；',
      '3. 打开 Multiwfn，载入 .fchk/.molden/.wfn 或 .cube；',
      '4. 常用路径：',
      '   - 主功能 5（布居分析）→ 观察电荷与键级；',
      '   - 主功能 4（轨道）→ 选择 HOMO/LUMO/NTO；',
      '   - 主功能 12（定量分子表面）→ 生成 ESP 映射表面；',
      '5. 将 Multiwfn 导出的 cube 拖回本页，即可查看等值面与色尺。',
      '',
      '注意：本页只做可视化与格式转换，量子化学数值以计算软件输出为准。'
    ].join('\n')
    downloadText(`${molecule.name.replace(/\s+/g, '-')}-multiwfn-guide.txt`, guide)
  }

  const downloadNtoGuide = (): void => {
    const guide = [
      'SciArk · NTO / DFT 接口说明',
      '',
      'NTO（自然跃迁轨道）需要电子激发计算，例如 Gaussian TD-DFT：',
      '#p B3LYP/6-31G(d) TD=(nstates=10) density=current',
      '',
      '计算完成后：',
      '1. 用 GaussView 或 Multiwfn 打开 .fchk/.log；',
      '2. 在 Multiwfn 中选择电子激发分析 → NTO；',
      '3. 导出空穴/电子对应的 cube 文件；',
      '4. 将 cube 导入本页，在“表面类型”选择轨道并调节 iso。',
      '',
      `当前方法：${method}/${basis}；任务：${jobType}。`
    ].join('\n')
    downloadText(`${molecule.name.replace(/\s+/g, '-')}-nto-guide.txt`, guide)
  }

  const importFile = async (file: File): Promise<void> => {
    const text = await readFileText(file)
    try {
      const lower = file.name.toLowerCase()
      const parsed =
        lower.endsWith('.pdb')
          ? parsePdb(text, file.name)
          : lower.endsWith('.mol') || lower.endsWith('.sdf')
            ? parseMol(text, file.name)
            : parseXyz(text, file.name)
      if (!parsed.atoms.length) throw new Error(parsed.metadata?.error ? String(parsed.metadata.error) : '没有识别到原子。')
      setMolecule(parsed)
      setSelected(null)
      setResult(null)
      setCube(null)
      setCubeName('')
      setCubeError('')
      toast.success(`已载入 ${parsed.name}（${parsed.atoms.length} 个原子）。`)
    } catch (error) {
      toast.error(error instanceof Error ? error.message : '无法解析这个结构文件。')
    }
  }

  const loadLibrary = (entry: (typeof MOLECULE_LIBRARY)[number]): void => {
    const parsed = parseSmiles(entry.smiles, entry.label)
    if (parsed.error) {
      toast.error(parsed.error)
      return
    }
    setMolecule(parsed.molecule)
    setSelected(null)
    setResult(null)
    setCube(null)
    setCubeName('')
    setCubeError('')
    setSmilesInput(entry.smiles)
    toast.success(`已载入结构库：${entry.label}（${entry.formula}，预览构型）。`)
  }

  const loadEsterStructure = (structure: EsterImportedStructure): void => {
    const next = structure.molecule.bonds.length ? structure.molecule : { ...structure.molecule, bonds: inferBonds(structure.molecule) }
    setMolecule(next)
    setSelected(null)
    setResult(null)
    setCube(null)
    setCubeName('')
    setCubeError('')
    setEsterImport(null)
    toast.success(`已从 Ester 导入「${next.name}」（${next.atoms.length} atoms）。`)
  }

  const importEster = async (): Promise<void> => {
    setEsterBusy(true)
    try {
      const result = await getAPI().interop.importEster()
      if (!result) return
      if (!result.structures.length) {
        toast.error(result.warnings[0] ?? '没有从 Ester 项目中找到分子结构。')
        return
      }
      if (result.structures.length === 1) {
        loadEsterStructure(result.structures[0]!)
        return
      }
      setEsterImport(result)
    } catch (error) {
      toast.error(`导入 Ester 失败：${readableError(error)}`)
    } finally {
      setEsterBusy(false)
    }
  }

  const exportPng = (background: 'transparent' | 'white'): void => {
    const dataUrl = canvasApiRef.current?.capture(background, 2400)
    if (!dataUrl) {
      toast.error('画布尚未准备好，请稍后再导出。')
      return
    }
    const anchor = document.createElement('a')
    anchor.href = dataUrl
    anchor.download = `${molecule.name.replace(/\s+/g, '-')}-${background === 'white' ? 'white' : 'transparent'}.png`
    anchor.click()
    toast.success(`已导出 ${background === 'white' ? '白底' : '透明背景'} 2400px PNG。`)
  }

  const exportMol = (): void => {
    downloadText(`${molecule.name.replace(/\s+/g, '-')}.mol`, toMol(molecule))
    toast.success('已导出 MDL MOL（V2000）。')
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

  const loadSmiles = (): void => {
    const result = parseSmiles(smilesInput, smilesInput.trim() || 'SMILES')
    if (result.error) {
      toast.error(result.error)
      return
    }
    setMolecule(result.molecule)
    setSelected(null)
    setResult(null)
    setCube(null)
    setCubeName('')
    setCubeError('')
    toast.success(`已解析 ${result.molecule.name}：${result.atomCount} 个原子、${result.bondCount} 根键（坐标为预览构型）。`)
  }

  const addToWriting = async (): Promise<void> => {
    if (!project) {
      toast.error('请先打开一个研究课题。')
      return
    }
    try {
      const asset = buildMoleculeAsset({
        molecule,
        formula,
        weight,
        jobType,
        method,
        basis,
        solvent,
        inputText,
        result,
        cubeName: cubeName || undefined,
        surfaceKind,
        isoValue
      })
      await saveWritingAsset(project.id, asset)
      toast.success('已加入写作舱的「研究产物」，可在写作页插入 Methods / Results。')
    } catch (error) {
      toast.error(`加入写作失败：${error instanceof Error ? error.message : String(error)}`)
    }
  }

  const goStep = (step: (typeof WORKBENCH_STEPS)[number]['id']): void => {
    setActiveStep(step)
    // React 会因 activeStep 重渲染；等提交后再滚动，避免 smooth 动画被取消。
    requestAnimationFrame(() => {
      const target = document.getElementById(`mol-step-${step}`)
      const scroller = document.querySelector<HTMLElement>('.content-scroll')
      if (!target || !scroller) return
      const top =
        target.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop - 16
      scroller.scrollTo({ top: Math.max(0, top), behavior: 'smooth' })
    })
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
            accept=".xyz,.pdb,.mol,.sdf,.gjf,.com,.log,.out,.fchk,.molden"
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
          <Button icon={<Notebook size={15} />} variant="primary" onClick={() => void addToWriting()}>
            加入写作
          </Button>
        </div>
      </header>

      <div className={`molecule-workbench${inspectorOpen ? '' : ' is-collapsed'}`}>
        <nav className="molecule-modebar" aria-label="分子工作台步骤">
          {WORKBENCH_STEPS.map((step, index) => (
            <button
              key={step.id}
              type="button"
              className={activeStep === step.id ? 'is-active' : ''}
              onClick={() => goStep(step.id)}
              title={step.label}
            >
              <span className="mono">{String(index + 1).padStart(2, '0')}</span>
              <small>{step.label}</small>
            </button>
          ))}
        </nav>

        <aside className="molecule-rail">
          <div className="molecule-rail__head">
            <span className="eyebrow">MOLECULE</span>
            <strong>结构 → 任务 → 方法 → 输出</strong>
            <small>先在左侧确定结构，再在右侧完成任务与方法设置；结果日志和出图留在同一张工作台。</small>
          </div>

          <div className="molecule-steps">
            {WORKBENCH_STEPS.map((step, index) => (
              <button
                key={step.id}
                type="button"
                className={activeStep === step.id ? 'is-active' : ''}
                onClick={() => goStep(step.id)}
              >
                <span className="molecule-steps__index mono">{String(index + 1).padStart(2, '0')}</span>
                <span className="molecule-steps__copy">
                  <strong>{step.label}</strong>
                  <small>{step.hint}</small>
                </span>
              </button>
            ))}
          </div>

          <div className="molecule-rail__block">
            <div className="molecule-rail__label">结构来源 <span>SMILES</span></div>
            <div className="molecule-smiles molecule-smiles--rail">
              <input
                value={smilesInput}
                placeholder="CC(=O)Oc1ccccc1C(=O)O"
                spellCheck={false}
                onChange={(event) => setSmilesInput(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    event.preventDefault()
                    loadSmiles()
                  }
                }}
              />
              <Button size="sm" onClick={loadSmiles} disabled={!smilesInput.trim()}>解析</Button>
            </div>
            <p className="molecule-rail__hint">分支、环闭合、芳香小写、方括号电荷；三维坐标为预览构型。</p>
          </div>

          <div className="molecule-rail__block">
            <div className="molecule-rail__label">结构库 <span>{MOLECULE_LIBRARY.length}</span></div>
            <div className="molecule-library molecule-library--rail">
              {MOLECULE_LIBRARY.map((entry) => (
                <button key={entry.label} type="button" onClick={() => loadLibrary(entry)} title={entry.smiles}>
                  <span>{entry.label}</span>
                  <small>{entry.formula}</small>
                </button>
              ))}
            </div>
          </div>

          <div className="molecule-rail__block">
            <div className="molecule-rail__label">互操作 <span>Ester Studio</span></div>
            <Button size="sm" variant="ghost" icon={<FileArrowUp size={13} />} loading={esterBusy} onClick={() => void importEster()}>
              导入 Ester 项目
            </Button>
            <p className="molecule-rail__hint">只读读取 .es 项目中的结构文档、XYZ/MOL 资产；不会修改 Ester 项目或执行其计算。</p>
          </div>

          <div className="molecule-rail__facts">
            <div>
              <span>当前结构</span>
              <strong>{molecule.name}</strong>
              <small>{formula} · {molecule.atoms.length} atoms · {molecule.bonds.length} bonds</small>
            </div>
            <div>
              <span>计算任务</span>
              <strong>{jobType}</strong>
              <small>{method} / {basis}{solvent ? ` · ${solvent}` : ''}</small>
            </div>
            <div>
              <span>结果</span>
              <strong>{result ? resultName : '等待日志'}</strong>
              <small>{result ? '已解析，可在右侧查看轨道与几何' : '导入 .log / .out 后自动填入'}</small>
            </div>
          </div>
        </aside>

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
              <button type="button" className="molecule-panel-toggle" onClick={() => setInspectorOpen((open) => !open)}>
                {inspectorOpen ? '收起右栏' : '展开右栏'}
              </button>
            </div>
          </div>
          <div className="molecule-stage__styles">
            <span className="mono">RENDER</span>
            {([
              ['cpk', 'CPK'],
              ['cyan-carbon', '青碳高光'],
              ['soft', '柔和透明'],
              ['wireframe', '线框']
            ] as const).map(([value, label]) => (
              <button
                key={value}
                type="button"
                className={renderStyle === value ? 'is-active' : ''}
                onClick={() => setRenderStyle(value)}
              >
                {label}
              </button>
            ))}
            <span className="molecule-stage__legend">
              <i className="is-positive" /> 正相位
              <i className="is-negative" /> 负相位
            </span>
          </div>
          <MoleculeCanvas
            molecule={molecule}
            selected={selected}
            onSelect={setSelected}
            surface={surface}
            renderStyle={renderStyle}
            onReady={(api) => {
              canvasApiRef.current = api
            }}
          />
          <div className="molecule-stage__exports">
            <button type="button" onClick={() => exportPng('white')}>导出白底 PNG · 2400px</button>
            <button type="button" onClick={() => exportPng('transparent')}>导出透明 PNG</button>
            <button type="button" onClick={exportMol}>导出 .mol</button>
            <span>出图沿用 Ester 风格：白底、青碳高光、无网格；轨道/ESP 色尺保留在右侧量子表面卡。</span>
          </div>
        </section>

        <aside className="molecule-inspector">
          <section className="molecule-card" id="mol-step-structure">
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

          <section className="molecule-card" id="mol-step-task">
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
              <label>
                电荷
                <input value={charge} inputMode="numeric" onChange={(event) => setCharge(event.target.value)} />
              </label>
              <label>
                自旋多重度
                <input value={multiplicity} inputMode="numeric" onChange={(event) => setMultiplicity(event.target.value)} />
              </label>
              <label>
                核数
                <input value={nproc} inputMode="numeric" onChange={(event) => setNproc(event.target.value)} />
              </label>
              <label>
                内存（Gaussian）
                <input value={memory} onChange={(event) => setMemory(event.target.value)} placeholder="8GB" />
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
                    solvent: solvent || undefined,
                    charge: Number(charge) || 0,
                    multiplicity: Math.max(1, Number(multiplicity) || 1),
                    nproc: Math.max(1, Number(nproc) || 1),
                    maxcore: Math.max(256, Number(memory) * 1024 || 4096)
                  })
                  downloadText(`${molecule.name}.inp`, orca)
                }}
              >
                ORCA .inp
              </button>
            </div>
          </section>

          <section className="molecule-card molecule-quantum" id="mol-step-method">
            <header><span>量子表面</span><span className="mono">{cubeName || 'HOMO / ESP'}</span></header>
            <input
              ref={cubeRef}
              type="file"
              accept=".cube,.cub"
              hidden
              onChange={(event) => {
                const file = event.target.files?.[0]
                if (file) void loadCube(file)
                event.target.value = ''
              }}
            />
            <div className="molecule-export">
              <button type="button" onClick={() => cubeRef.current?.click()}>
                <FileArrowUp size={13} /> 导入 cube
              </button>
              {cube ? (
                <button type="button" onClick={applyCubeGeometry}>
                  <Atom size={13} /> 用 cube 几何
                </button>
              ) : null}
            </div>
            {cube ? (
              <>
                <div className="molecule-fields">
                  <label>
                    数据组
                    <select value={cubeDataset} onChange={(event) => setCubeDataset(Number(event.target.value))}>
                      {cube.datasets.map((dataset, index) => (
                        <option key={dataset.label} value={index}>
                          {dataset.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    表面
                    <select value={surfaceKind} onChange={(event) => setSurfaceKind(event.target.value as 'orbital' | 'density' | 'esp')}>
                      <option value="orbital">轨道 / 自旋密度（±）</option>
                      <option value="density">电子密度</option>
                      <option value="esp">ESP 静电势着色</option>
                    </select>
                  </label>
                </div>
                <label className="molecule-iso">
                  <span>等值面 iso <b className="mono">{isoValue.toFixed(3)} a.u.</b></span>
                  <input
                    type="range"
                    min={surfaceKind === 'esp' ? 0.002 : 0.004}
                    max={surfaceKind === 'esp' ? 0.08 : 0.2}
                    step={0.002}
                    value={isoValue}
                    onChange={(event) => setIsoValue(Number(event.target.value))}
                  />
                </label>
                <div className={`molecule-colorbar is-${surfaceKind}`}>
                  {surfaceKind === 'orbital' ? (
                    <>
                      <span>− 负相位</span>
                      <i />
                      <span>+ 正相位</span>
                    </>
                  ) : surfaceKind === 'esp' ? (
                    <>
                      <span>{cubeStat ? cubeStat.min.toFixed(3) : '—'}</span>
                      <i />
                      <span>{cubeStat ? cubeStat.max.toFixed(3) : '—'}</span>
                    </>
                  ) : (
                    <>
                      <span>低密度</span>
                      <i />
                      <span>高密度</span>
                    </>
                  )}
                </div>
                <div className="molecule-quantum__meta mono">
                  <span>grid {cube.dims.join('×')}</span>
                  <span>{cube.datasets.length} data</span>
                  <span>{surface ? `${surface.positions.length / 9} tri` : '无等值面'}</span>
                  <span>单位 a.u.</span>
                </div>
                <div className="molecule-export">
                  <button type="button" onClick={downloadMultiwfnGuide}>
                    <DownloadSimple size={13} /> Multiwfn 说明
                  </button>
                  <button type="button" onClick={downloadNtoGuide}>
                    <DownloadSimple size={13} /> NTO / DFT 说明
                  </button>
                </div>
              </>
            ) : (
              <p className="molecule-hint">
                导入 Gaussian/ORCA 导出的 cube，查看 HOMO/LUMO、电子密度或 ESP 等值面；拖拽旋转，滚轮缩放。
              </p>
            )}
            {cubeError ? <p className="molecule-error">{cubeError}</p> : null}
          </section>

          <section className="molecule-card" id="mol-step-output">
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
      {esterImport ? (
        <div className="molecule-interop-backdrop" role="presentation" onMouseDown={() => setEsterImport(null)}>
          <div className="molecule-interop" role="dialog" aria-modal="true" aria-label="选择 Ester 结构" onMouseDown={(event) => event.stopPropagation()}>
            <header>
              <div>
                <span className="eyebrow">ESTER IMPORT</span>
                <strong>{esterImport.projectName || 'Ester 项目'}</strong>
                <small>{esterImport.structures.length} 个结构 · {esterImport.assetCount} 个资产{esterImport.appVersion ? ` · v${esterImport.appVersion}` : ''}</small>
              </div>
              <Button size="sm" variant="ghost" onClick={() => setEsterImport(null)}>关闭</Button>
            </header>
            <div className="molecule-interop__list">
              {esterImport.structures.map((structure) => (
                <button key={`${structure.source}-${structure.name}`} type="button" onClick={() => loadEsterStructure(structure)}>
                  <span>
                    <strong>{structure.name}</strong>
                    <small>{structure.molecule.atoms.length} atoms · {structure.molecule.bonds.length} bonds · {structure.format.toUpperCase()}</small>
                  </span>
                  <small className="mono">{structure.source}</small>
                </button>
              ))}
            </div>
            {esterImport.warnings.length ? (
              <div className="molecule-interop__warnings">
                {esterImport.warnings.slice(0, 5).map((warning) => <p key={warning}>{warning}</p>)}
              </div>
            ) : null}
          </div>
        </div>
      ) : null}
    </div>
  )
}
