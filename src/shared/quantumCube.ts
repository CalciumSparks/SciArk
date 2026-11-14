/**
 * Minimal Gaussian/ORCA cube reader + isosurface extractor.
 *
 * The parser is deliberately dependency-free so it can run in the renderer and
 * in Node tests. Coordinates are normalised to Ångström; cube values keep the
 * original units (a.u. for orbitals/density, a.u. or kcal/mol for ESP cubes).
 */

export type CubeVec3 = [number, number, number]

export interface CubeAtom {
  element: string
  atomicNumber: number
  x: number
  y: number
  z: number
  charge: number
}

export interface CubeDataset {
  label: string
  values: Float32Array
}

export interface CubeGrid {
  comment: string
  atoms: CubeAtom[]
  origin: CubeVec3
  axes: [CubeVec3, CubeVec3, CubeVec3]
  dims: [number, number, number]
  datasets: CubeDataset[]
  /** Number of values in the file header (negative means multiple datasets). */
  rawAtomCount: number
  source: string
}

export interface Isosurface {
  positions: Float32Array
  values: Float32Array
  /** Scalar field sampled at each vertex (ESP value, density, …). */
  surfaceValues: Float32Array | null
  min: number
  max: number
  iso: number
  triangles: number
}

const BOHR_TO_ANGSTROM = 0.529177210903

const ELEMENTS: Record<number, string> = {
  1: 'H', 2: 'He', 3: 'Li', 4: 'Be', 5: 'B', 6: 'C', 7: 'N', 8: 'O', 9: 'F', 10: 'Ne',
  11: 'Na', 12: 'Mg', 13: 'Al', 14: 'Si', 15: 'P', 16: 'S', 17: 'Cl', 18: 'Ar', 19: 'K', 20: 'Ca',
  21: 'Sc', 22: 'Ti', 23: 'V', 24: 'Cr', 25: 'Mn', 26: 'Fe', 27: 'Co', 28: 'Ni', 29: 'Cu', 30: 'Zn',
  31: 'Ga', 32: 'Ge', 33: 'As', 34: 'Se', 35: 'Br', 36: 'Kr'
}

export function elementFromAtomicNumber(z: number): string {
  return ELEMENTS[Math.round(z)] ?? `X${Math.round(z)}`
}

function numbers(line: string): number[] {
  return line
    .trim()
    .split(/\s+/)
    .map((part) => Number(part))
    .filter((value) => Number.isFinite(value))
}

export function parseCube(text: string, source = 'cube'): CubeGrid {
  const lines = text.split(/\r?\n/)
  if (lines.length < 8) throw new Error('cube 文件内容过短，无法解析。')
  // cube 允许 0..n 行注释。找到第一条 “原子数 + 原点” 行，而不是硬编码第 3 行。
  let headerIndex = -1
  for (let index = 0; index < Math.min(6, lines.length); index += 1) {
    const probe = numbers(lines[index] ?? '')
    if (probe.length === 4 && Number.isInteger(probe[0]) && Math.abs(probe[0]!) <= 20000) {
      headerIndex = index
      break
    }
  }
  if (headerIndex < 0) throw new Error('cube 找不到原子数/原点行。')
  const comment = lines.slice(0, headerIndex).join(' ').trim()
  const atomHeader = numbers(lines[headerIndex]!)
  const rawAtomCount = Math.trunc(atomHeader[0]!)
  const atomCount = Math.abs(rawAtomCount)
  const datasetCount = rawAtomCount < 0 ? Math.max(1, Math.abs(rawAtomCount)) : 1
  if (atomCount > 20000) throw new Error('cube 原子数异常，拒绝载入。')

  const dims: [number, number, number] = [0, 0, 0]
  const axes: [CubeVec3, CubeVec3, CubeVec3] = [
    [0, 0, 0],
    [0, 0, 0],
    [0, 0, 0]
  ]
  for (let axis = 0; axis < 3; axis += 1) {
    const parsed = numbers(lines[headerIndex + 1 + axis] ?? '')
    if (parsed.length < 4) throw new Error(`cube 第 ${headerIndex + 2 + axis} 行缺少网格维度。`)
    dims[axis] = Math.max(1, Math.trunc(parsed[0]!))
    axes[axis] = [
      parsed[1]! * BOHR_TO_ANGSTROM,
      parsed[2]! * BOHR_TO_ANGSTROM,
      parsed[3]! * BOHR_TO_ANGSTROM
    ]
  }
  const origin: CubeVec3 = [
    atomHeader[1]! * BOHR_TO_ANGSTROM,
    atomHeader[2]! * BOHR_TO_ANGSTROM,
    atomHeader[3]! * BOHR_TO_ANGSTROM
  ]
  const cellCount = dims[0] * dims[1] * dims[2]
  if (cellCount > 60_000_000) throw new Error('cube 网格过大，拒绝载入。')

  const atoms: CubeAtom[] = []
  let cursor = headerIndex + 4
  for (let index = 0; index < atomCount; index += 1, cursor += 1) {
    const parsed = numbers(lines[cursor] ?? '')
    if (parsed.length < 5) throw new Error(`cube 原子行 ${cursor + 1} 不完整。`)
    const atomicNumber = Math.round(parsed[0]!)
    atoms.push({
      atomicNumber,
      element: elementFromAtomicNumber(atomicNumber),
      charge: parsed[1]!,
      x: parsed[2]! * BOHR_TO_ANGSTROM,
      y: parsed[3]! * BOHR_TO_ANGSTROM,
      z: parsed[4]! * BOHR_TO_ANGSTROM
    })
  }

  const raw = lines.slice(cursor).join('\n')
  const all = raw
    .trim()
    .split(/\s+/)
    .map((part) => Number(part))
    .filter((value) => Number.isFinite(value))
  if (all.length < cellCount * datasetCount) {
    throw new Error(`cube 数据不足：需要 ${cellCount * datasetCount} 个值，实际 ${all.length} 个。`)
  }

  const datasets: CubeDataset[] = []
  for (let dataset = 0; dataset < datasetCount; dataset += 1) {
    const values = new Float32Array(cellCount)
    const offset = dataset * cellCount
    for (let index = 0; index < cellCount; index += 1) values[index] = all[offset + index]!
    datasets.push({
      label: datasetCount > 1 ? `数据 ${dataset + 1}` : '电子密度 / 轨道',
      values
    })
  }
  return { comment, atoms, origin, axes, dims, datasets, rawAtomCount, source }
}

export function cubeValueAt(grid: CubeGrid, dataset: number, x: number, y: number, z: number): number {
  const values = grid.datasets[dataset]?.values
  if (!values) return 0
  const [nx, ny, nz] = grid.dims
  const dx = Math.abs(grid.axes[0][0]) + Math.abs(grid.axes[0][1]) + Math.abs(grid.axes[0][2])
  const dy = Math.abs(grid.axes[1][0]) + Math.abs(grid.axes[1][1]) + Math.abs(grid.axes[1][2])
  const dz = Math.abs(grid.axes[2][0]) + Math.abs(grid.axes[2][1]) + Math.abs(grid.axes[2][2])
  const fx = clamp(((x - grid.origin[0]) / (dx || 1)) * (nx - 1), 0, nx - 1)
  const fy = clamp(((y - grid.origin[1]) / (dy || 1)) * (ny - 1), 0, ny - 1)
  const fz = clamp(((z - grid.origin[2]) / (dz || 1)) * (nz - 1), 0, nz - 1)
  const x0 = Math.floor(fx)
  const y0 = Math.floor(fy)
  const z0 = Math.floor(fz)
  const x1 = Math.min(nx - 1, x0 + 1)
  const y1 = Math.min(ny - 1, y0 + 1)
  const z1 = Math.min(nz - 1, z0 + 1)
  const tx = fx - x0
  const ty = fy - y0
  const tz = fz - z0
  const sample = (ix: number, iy: number, iz: number): number => values[ix + nx * (iy + ny * iz)] ?? 0
  const c00 = sample(x0, y0, z0) * (1 - tx) + sample(x1, y0, z0) * tx
  const c10 = sample(x0, y1, z0) * (1 - tx) + sample(x1, y1, z0) * tx
  const c01 = sample(x0, y0, z1) * (1 - tx) + sample(x1, y0, z1) * tx
  const c11 = sample(x0, y1, z1) * (1 - tx) + sample(x1, y1, z1) * tx
  return (c00 * (1 - ty) + c10 * ty) * (1 - tz) + (c01 * (1 - ty) + c11 * ty) * tz
}

interface GridPoint {
  x: number
  y: number
  z: number
  value: number
}

function gridPoint(grid: CubeGrid, dataset: number, ix: number, iy: number, iz: number): GridPoint {
  const [nx, ny] = grid.dims
  const v = grid.datasets[dataset]?.values[ix + nx * (iy + ny * iz)] ?? 0
  return {
    x: grid.origin[0] + grid.axes[0][0] * ix + grid.axes[1][0] * iy + grid.axes[2][0] * iz,
    y: grid.origin[1] + grid.axes[0][1] * ix + grid.axes[1][1] * iy + grid.axes[2][1] * iz,
    z: grid.origin[2] + grid.axes[0][2] * ix + grid.axes[1][2] * iy + grid.axes[2][2] * iz,
    value: v
  }
}

function lerpPoint(a: GridPoint, b: GridPoint, iso: number): CubeVec3 {
  const delta = b.value - a.value
  const t = Math.abs(delta) < 1e-12 ? 0.5 : (iso - a.value) / delta
  return [a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t]
}

function center(points: CubeVec3[]): CubeVec3 {
  const out: CubeVec3 = [0, 0, 0]
  for (const point of points) {
    out[0] += point[0]
    out[1] += point[1]
    out[2] += point[2]
  }
  return [out[0] / points.length, out[1] / points.length, out[2] / points.length]
}

function emitTriangle(
  positions: number[],
  values: number[],
  a: CubeVec3,
  b: CubeVec3,
  c: CubeVec3,
  iso: number
): void {
  const ab: CubeVec3 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
  const ac: CubeVec3 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]]
  const normal: CubeVec3 = [
    ab[1] * ac[2] - ab[2] * ac[1],
    ab[2] * ac[0] - ab[0] * ac[2],
    ab[0] * ac[1] - ab[1] * ac[0]
  ]
  const flip = normal[0] * (a[0] + b[0] + c[0]) + normal[1] * (a[1] + b[1] + c[1]) + normal[2] * (a[2] + b[2] + c[2]) < 0
  const order = flip ? [a, c, b] : [a, b, c]
  for (const point of order) {
    positions.push(point[0], point[1], point[2])
    values.push(iso)
  }
}

/**
 * Marching tetrahedra over a strided cube grid. The stride keeps the surface
 * usable on laptops (default max edge ≈ 48 samples) while preserving topology.
 */
export function extractIsosurface(
  grid: CubeGrid,
  dataset = 0,
  iso = 0.02,
  options: { maxEdge?: number; scalarDataset?: number | null } = {}
): Isosurface {
  const maxEdge = Math.max(12, options.maxEdge ?? 48)
  const stride = Math.max(1, Math.ceil(Math.max(...grid.dims) / maxEdge))
  const [nx, ny, nz] = grid.dims
  const positions: number[] = []
  const fieldValues: number[] = []
  const scalarValues: number[] = []
  const scalarDataset = options.scalarDataset ?? null

  const corners: Array<[number, number, number]> = [
    [0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0],
    [0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]
  ]
  const tets: Array<[number, number, number, number]> = [
    [0, 5, 1, 6], [0, 1, 2, 6], [0, 2, 3, 6], [0, 3, 7, 6], [0, 7, 4, 6], [0, 4, 5, 6]
  ]

  for (let iz = 0; iz < nz - 1; iz += stride) {
    for (let iy = 0; iy < ny - 1; iy += stride) {
      for (let ix = 0; ix < nx - 1; ix += stride) {
        const pts = corners.map(([dx, dy, dz]) =>
          gridPoint(grid, dataset, Math.min(nx - 1, ix + dx * stride), Math.min(ny - 1, iy + dy * stride), Math.min(nz - 1, iz + dz * stride))
        )
        const vals = pts.map((point) => point.value)
        const min = Math.min(...vals)
        const max = Math.max(...vals)
        if (!(min <= iso && max >= iso)) continue
        for (const tet of tets) {
          const inside: GridPoint[] = []
          const outside: GridPoint[] = []
          for (const index of tet) (vals[index]! < iso ? inside : outside).push(pts[index]!)
          if (!inside.length || !outside.length) continue
          const intersections: CubeVec3[] = []
          for (const a of inside) {
            for (const b of outside) intersections.push(lerpPoint(a, b, iso))
          }
          if (intersections.length < 3) continue
          if (intersections.length === 3) {
            emitTriangle(positions, fieldValues, intersections[0]!, intersections[1]!, intersections[2]!, iso)
            for (let i = 0; i < 3; i += 1) {
              scalarValues.push(scalarDataset == null ? iso : cubeValueAt(grid, scalarDataset, ...intersections[i]!))
            }
          } else {
            const hub = center(intersections)
            const sorted = intersections.slice().sort((a, b) => Math.atan2(a[2], a[0]) - Math.atan2(b[2], b[0]))
            for (let i = 0; i < sorted.length; i += 1) {
              const a = sorted[i]!
              const b = sorted[(i + 1) % sorted.length]!
              emitTriangle(positions, fieldValues, hub, a, b, iso)
              for (const point of [hub, a, b]) {
                scalarValues.push(scalarDataset == null ? iso : cubeValueAt(grid, scalarDataset, ...point))
              }
            }
          }
        }
      }
    }
  }

  const sampled = scalarValues.length ? new Float32Array(scalarValues) : null
  let sMin = 0
  let sMax = 0
  if (sampled) {
    for (const value of sampled) {
      if (value < sMin) sMin = value
      if (value > sMax) sMax = value
    }
  }
  return {
    positions: new Float32Array(positions),
    values: new Float32Array(fieldValues),
    surfaceValues: sampled,
    min: sMin,
    max: sMax,
    iso,
    triangles: positions.length / 9
  }
}

export interface CubeStats {
  electronCount: number
  min: number
  max: number
  positive: number
  negative: number
  extent: [number, number, number]
}

export function cubeStats(grid: CubeGrid, dataset = 0): CubeStats {
  const values = grid.datasets[dataset]?.values
  if (!values) throw new Error('cube 数据为空。')
  const cellVolume = Math.abs(
    grid.axes[0][0] * (grid.axes[1][1] * grid.axes[2][2] - grid.axes[1][2] * grid.axes[2][1]) -
      grid.axes[0][1] * (grid.axes[1][0] * grid.axes[2][2] - grid.axes[1][2] * grid.axes[2][0]) +
      grid.axes[0][2] * (grid.axes[1][0] * grid.axes[2][1] - grid.axes[1][1] * grid.axes[2][0])
  )
  let min = Infinity
  let max = -Infinity
  let positive = 0
  let negative = 0
  let sum = 0
  for (const value of values) {
    if (value < min) min = value
    if (value > max) max = value
    if (value > 0) positive += 1
    if (value < 0) negative += 1
    sum += value
  }
  return {
    electronCount: sum * cellVolume,
    min,
    max,
    positive,
    negative,
    extent: [
      Math.abs(grid.axes[0][0]) * (grid.dims[0] - 1),
      Math.abs(grid.axes[1][1]) * (grid.dims[1] - 1),
      Math.abs(grid.axes[2][2]) * (grid.dims[2] - 1)
    ]
  }
}

export function espColor(value: number, min: number, max: number): [number, number, number] {
  const span = Math.max(Math.abs(min), Math.abs(max), 1e-9)
  const t = clamp(value / span, -1, 1)
  // 常规静电势配色：负值偏红（富电子），零附近近白，正值偏蓝（缺电子）。
  if (t >= 0) return [1 - t * 0.82, 1 - t * 0.6, 1 - t * 0.12]
  return [1 + t * 0.12, 1 + t * 0.7, 1 + t * 0.82]
}

export function orbitalColor(sign: number): [number, number, number] {
  return sign >= 0 ? [0.18, 0.78, 0.86] : [1, 0.42, 0.4]
}

function clamp(value: number, min: number, max: number): number {
  return value < min ? min : value > max ? max : value
}
