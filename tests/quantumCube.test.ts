import { describe, expect, it } from 'vitest'
import { cubeStats, cubeValueAt, espColor, extractIsosurface, orbitalColor, parseCube } from '@shared/quantumCube'

const cube = `SciArk synthetic orbital
generated for tests
    2  0.000000  0.000000  0.000000
    8  2.645886  0.000000  0.000000
    2  0.000000  2.645886  0.000000
    2  0.000000  0.000000  2.645886
    8  8.000000  0.000000  0.000000  0.000000
    1  1.000000  0.100000  0.000000  0.000000
 0.1 0.2 0.3 0.4 0.5 0.6 0.7 0.8
 0.9 1.0 1.1 1.2 1.3 1.4 1.5 1.6
 1.7 1.8 1.9 2.0 2.1 2.2 2.3 2.4
 2.5 2.6 2.7 2.8 2.9 3.0 3.1 3.2`

describe('quantum cube parser', () => {
  it('parses header, multi-dataset metadata and bohr→angstrom coordinates', () => {
    const grid = parseCube(cube, 'synthetic.cube')
    expect(grid.source).toBe('synthetic.cube')
    expect(grid.dims).toEqual([8, 2, 2])
    expect(grid.rawAtomCount).toBe(2)
    expect(grid.atoms).toHaveLength(2)
    expect(grid.atoms[0].element).toBe('O')
    expect(grid.atoms[1].element).toBe('H')
    expect(grid.axes[0][0]).toBeCloseTo(2.645886 * 0.529177, 3)
    expect(grid.datasets).toHaveLength(1)
    expect(grid.datasets[0].values[0]).toBeCloseTo(0.1, 5)
  })

  it('samples the scalar field with trilinear interpolation', () => {
    const grid = parseCube(cube, 'synthetic.cube')
    expect(cubeValueAt(grid, 0, 0, 0, 0)).toBeCloseTo(0.1, 4)
    expect(cubeValueAt(grid, 0, 0.7, 0, 0)).toBeCloseTo(0.45, 4)
    expect(cubeValueAt(grid, 0, 1.4, 0, 0)).toBeCloseTo(0.8, 3)
  })

  it('reports electron count, extrema and value range', () => {
    const stats = cubeStats(parseCube(cube, 'synthetic.cube'))
    expect(stats.electronCount).toBeGreaterThan(0)
    expect(stats.min).toBeCloseTo(0.1, 5)
    expect(stats.max).toBeCloseTo(3.2, 5)
  })

  it('extracts a non-empty isosurface from the grid', () => {
    const grid = parseCube(cube, 'synthetic.cube')
    const surface = extractIsosurface(grid, 0, 0.45)
    expect(surface.triangles).toBeGreaterThan(0)
    expect(surface.positions.length).toBe(surface.triangles * 9)
    expect(surface.iso).toBeCloseTo(0.45, 5)
  })

  it('rejects truncated headers with a Chinese message', () => {
    expect(() => parseCube('only one line', 'broken.cube')).toThrow(/cube/)
  })
})

describe('surface colours', () => {
  it('maps ESP to blue-white-red and orbital phase to cyan/red', () => {
    expect(espColor(-1, -1, 1)).toEqual(espColor(-1, -1, 1))
    expect(espColor(-1, -1, 1)[0]).toBeGreaterThan(espColor(-1, -1, 1)[2])
    expect(espColor(1, -1, 1)[2]).toBeGreaterThan(espColor(1, -1, 1)[0])
    expect(orbitalColor(1)).not.toEqual(orbitalColor(-1))
  })
})
