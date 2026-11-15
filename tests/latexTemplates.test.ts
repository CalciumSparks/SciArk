import { describe, expect, it } from 'vitest'
import {
  LATEX_TEMPLATES,
  builtinToPaperTemplate,
  defaultLatexSource,
  latexDocument,
  latexTemplateById,
  latexToSections,
  markdownToLatex
} from '../src/shared/latexTemplates'
import type { Draft } from '../src/shared/types'

const draft: Draft = {
  id: 'draft-1',
  projectId: 'project-1',
  title: 'Hard carbon anodes',
  sections: [
    { key: 'abstract', title: 'Abstract', content: 'A concise abstract.', wordCount: 20 },
    { key: 'introduction', title: 'Introduction', content: 'Hard carbon is promising.', wordCount: 24 }
  ],
  createdAt: '2026-01-01T00:00:00.000Z',
  updatedAt: '2026-01-01T00:00:00.000Z'
}

describe('latexTemplates', () => {
  it('ships a broad, unique journal catalog', () => {
    expect(LATEX_TEMPLATES.length).toBeGreaterThanOrEqual(20)
    expect(new Set(LATEX_TEMPLATES.map((item) => item.id)).size).toBe(LATEX_TEMPLATES.length)
    for (const template of LATEX_TEMPLATES) {
      expect(template.documentClass.length).toBeGreaterThan(0)
      expect(template.sections.length).toBeGreaterThan(2)
      expect(template.packages.length).toBeGreaterThan(0)
    }
  })

  it('resolves builtin template ids with or without the prefix', () => {
    expect(latexTemplateById('builtin-latex-nature').id).toBe('nature')
    expect(latexTemplateById('ieee').id).toBe('ieee')
    expect(latexTemplateById('missing').id).toBe('generic')
  })

  it('renders a compilable document skeleton and escapes user text', () => {
    const source = latexDocument(latexTemplateById('nature'), {
      title: 'Hard carbon & sodium',
      sections: draft.sections
    })
    expect(source).toContain('\\documentclass')
    expect(source).toContain('\\begin{document}')
    expect(source).toContain('\\end{document}')
    expect(source).toContain('\\section{Introduction}')
    expect(source).toContain('Hard carbon \\& sodium')
  })

  it('generates a default source from a draft and a builtin template', () => {
    const source = defaultLatexSource(draft, 'builtin-latex-ieee')
    expect(source).toContain('IEEEtran')
    expect(source).toContain('Hard carbon anodes')
  })

  it('translates internal citation ids when a paper count is supplied', () => {
    const cited = {
      ...draft,
      sections: [
        ...draft.sections,
        {
          key: 'results',
          title: 'Results',
          content: 'Hard carbon delivers 320 mAh g−1 [P2].',
          wordCount: 30
        }
      ]
    }
    const withCount = defaultLatexSource(cited, 'nature', 5)
    expect(withCount).toContain('320 mAh g')
    expect(withCount).toContain('[2]')
    expect(withCount).not.toContain('[P2]')
    expect(defaultLatexSource(cited, 'nature')).toContain('[P2]')
  })

  it('extracts sections back from LaTeX', () => {
    const sections = latexToSections('\\section{Introduction}\nText A\n\\section{Methods}\nText B')
    expect(sections.map((item) => item.title)).toEqual(['Introduction', 'Methods'])
    expect(sections[0].content).toContain('Text A')
  })

  it('converts simple Markdown into LaTeX', () => {
    expect(markdownToLatex('# Title')).toContain('\\section{Title}')
    expect(markdownToLatex('**bold** and *italic*')).toContain('\\textbf{bold}')
    expect(markdownToLatex('- one\n- two')).toContain('\\begin{itemize}')
  })

  it('converts a builtin template into a PaperTemplate', () => {
    const template = builtinToPaperTemplate(latexTemplateById('nature'), 'project-1')
    expect(template.format).toBe('tex')
    expect(template.id).toBe('builtin-latex-nature')
    expect(template.sections.length).toBeGreaterThan(3)
  })
})
