import { describe, expect, it } from 'vitest'
import { paperLibraryIndex, paperMethodDigest } from '../src/shared/prompts'
import type { Paper } from '../src/shared/types'

const papers: Paper[] = [
  {
    id: 'p1',
    projectId: 'project-1',
    title: 'First paper',
    authors: ['A'],
    year: 2024,
    venue: 'Journal',
    doi: '10.1/first',
    abstract: 'First abstract.',
    source: 'crossref',
    type: 'journal-article',
    tags: [],
    createdAt: '2026-01-01T00:00:00.000Z',
    updatedAt: '2026-01-01T00:00:00.000Z'
  },
  {
    id: 'p2',
    projectId: 'project-1',
    title: 'Second paper',
    authors: ['B'],
    year: 2025,
    venue: 'Journal',
    doi: '10.1/second',
    abstract: 'Second abstract.',
    source: 'openalex',
    type: 'journal-article',
    tags: [],
    createdAt: '2026-01-01T00:00:00.000Z',
    updatedAt: '2026-01-01T00:00:00.000Z'
  }
]

describe('draft prompt evidence labels', () => {
  it('labels the citation library with the same [P#] ids used by the manuscript', () => {
    const index = paperLibraryIndex(papers)
    expect(index).toContain('[P1] First paper')
    expect(index).toContain('[P2] Second paper')
    expect(index).not.toContain('1. First paper')
  })

  it('labels method digests with [P#] ids', () => {
    const digest = paperMethodDigest(papers)
    expect(digest).toContain('[P1] First paper')
    expect(digest).toContain('[P2] Second paper')
  })
})
