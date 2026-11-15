import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { draftToPapilotLatex, papilotFolderName, parseEsterProject, parsePapilotLatex } from '../src/shared/interop'
import { exportPapilotProject, readEsterProject, readPapilotProject } from '../src/main/interop'
import type { Draft } from '../src/shared/types'

const draft: Draft = {
  id: 'draft-1',
  projectId: 'project-1',
  title: 'Hard carbon anodes',
  sections: [
    { key: 'abstract', title: '摘要', content: '硬碳负极的首次库仑效率仍是瓶颈。', wordCount: 18 },
    { key: 'introduction', title: '引言', content: 'Hard carbon has attracted attention.\n\nThis work studies sodium storage.', wordCount: 12 }
  ],
  createdAt: '2026-01-01T00:00:00.000Z',
  updatedAt: '2026-01-01T00:00:00.000Z'
}

describe('Ester project import', () => {
  it('extracts structures from manifest state and skips duplicates', () => {
    const manifest = JSON.stringify({
      schema: 'sciyue-project/v1',
      formatVersion: 16,
      projectId: 'ester-1',
      appVersion: '2.1.1',
      assets: [{ relativePath: 'models/asset-a.bin' }],
      state: {
        schema: 'sciyue-workspace-project/v1',
        registryAsset: 'workspace-models.json',
        documents: [{
          id: 'doc-1',
          model: {
            document: {
              name: 'water',
              atoms: [
                { element: 'O', x: 0, y: 0, z: 0.1173 },
                { element: 'H', x: 0, y: 0.7572, z: -0.4692 },
                { element: 'H', x: 0, y: -0.7572, z: -0.4692 }
              ],
              bonds: [{ a: 0, b: 1, order: 1 }, { a: 0, b: 2, order: 1 }],
              charge: 0,
              multiplicity: 1
            }
          }
        }]
      }
    })
    const result = parseEsterProject(manifest, {
      'models/asset-a.bin': JSON.stringify({
        documents: [{
          name: 'water copy',
          atoms: [
            { symbol: 'O', x: 0, y: 0, z: 0.1173 },
            { symbol: 'H', x: 0, y: 0.7572, z: -0.4692 },
            { symbol: 'H', x: 0, y: -0.7572, z: -0.4692 }
          ]
        }]
      })
    })
    expect(result.projectId).toBe('ester-1')
    expect(result.structures).toHaveLength(1)
    expect(result.structures[0]!.molecule.atoms).toHaveLength(3)
    expect(result.structures[0]!.molecule.bonds).toHaveLength(2)
  })

  it('parses XYZ assets and reports unsupported manifests', () => {
    const result = parseEsterProject(JSON.stringify({ schema: 'other', assets: [] }), {
      'sources/asset-b.bin': '3\nwater\nO 0 0 0\nH 0 0.7572 -0.4692\nH 0 -0.7572 -0.4692\n'
    })
    expect(result.structures).toHaveLength(1)
    expect(result.structures[0]!.format).toBe('xyz')
    expect(result.warnings.some((warning) => warning.includes('schema'))).toBe(true)
  })

  it('rejects invalid JSON', () => {
    expect(() => parseEsterProject('not json')).toThrow(/JSON/)
  })
})

describe('Papilot bridge', () => {
  it('builds a deterministic folder name', () => {
    expect(papilotFolderName('Hard carbon anodes')).toBe('papilot-hard-carbon-anodes')
    expect(papilotFolderName('硬碳 负极')).toBe('papilot-硬碳-负极')
  })

  it('exports a full LaTeX document and parses sections back', () => {
    const tex = draftToPapilotLatex(draft)
    expect(tex).toContain('\\documentclass')
    expect(tex).toContain('\\section{')
    const parsed = parsePapilotLatex(tex)
    expect(parsed.title).toBe('Hard carbon anodes')
    expect(parsed.sections.length).toBeGreaterThanOrEqual(1)
  })

  it('maps Papilot sections to stable keys and converts inline LaTeX to Markdown', () => {
    const source = [
      '\\documentclass{article}',
      '\\title{Test paper}',
      '\\begin{document}',
      '\\begin{abstract}',
      '\\textbf{摘要：}本文测试导入。',
      '\\end{abstract}',
      '\\section{Results}',
      '\\noindent \\textbf{主要结果}',
      '效应量为 0.42。',
      '\\section{References}',
      '\\begin{thebibliography}{1}',
      '\\bibitem{1} Ref.',
      '\\end{thebibliography}',
      '\\end{document}'
    ].join('\n')
    const parsed = parsePapilotLatex(source)
    expect(parsed.sections.map((section) => section.key)).toEqual(['abstract', 'results', 'references'])
    expect(parsed.sections[0]!.content).toContain('**摘要：**')
    expect(parsed.sections[1]!.content).toContain('**主要结果**')
    expect(parsed.sections[1]!.content).not.toContain('\\textbf')
    expect(parsed.sections[2]!.content).not.toContain('\\end{document}')
  })

  it('preserves an existing complete LaTeX source', () => {
    const existing = { ...draft, latexSource: '\\documentclass{article}\\begin{document}\\section{A}Hello\\end{document}' }
    expect(draftToPapilotLatex(existing)).toBe(existing.latexSource)
    const parsed = parsePapilotLatex(existing.latexSource)
    expect(parsed.title).toBe('Papilot 文稿')
    expect(parsed.sections[0]!.title).toBe('A')
  })

  it('round-trips a Papilot project folder through the filesystem', () => {
    const root = mkdtempSync(join(tmpdir(), 'sciark-papilot-'))
    try {
      const exported = exportPapilotProject(draft, root)
      expect(exported.sectionCount).toBe(2)
      const imported = readPapilotProject(exported.folder)
      expect(imported.sections.length).toBe(2)
      expect(imported.latexSource).toContain('\\documentclass')
      expect(imported.title).toBe('Hard carbon anodes')
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })

  it('reads a real .es project from disk and ignores missing assets', () => {
    const root = mkdtempSync(join(tmpdir(), 'sciark-ester-'))
    try {
      const project = join(root, 'demo')
      mkdirSync(join(project, 'models'), { recursive: true })
      const manifest = {
        schema: 'sciyue-project/v1',
        formatVersion: 16,
        projectId: 'demo-id',
        assets: [
          { relativePath: 'models/asset-a.bin', category: 'models' },
          { relativePath: 'models/missing.bin', category: 'models' }
        ],
        state: {
          documents: [{
            name: 'methane',
            atoms: [
              { element: 'C', x: 0, y: 0, z: 0 },
              { element: 'H', x: 1, y: 0, z: 0 }
            ]
          }]
        }
      }
      writeFileSync(join(project, 'demo.es'), JSON.stringify(manifest), 'utf8')
      writeFileSync(join(project, 'models', 'asset-a.bin'), 'not a structure', 'utf8')
      const result = readEsterProject(join(project, 'demo.es'))
      expect(result.projectId).toBe('demo-id')
      expect(result.structures).toHaveLength(1)
      expect(result.structures[0]!.molecule.atoms).toHaveLength(2)
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })
})
