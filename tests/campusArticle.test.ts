import { describe, expect, it, vi } from 'vitest'
import { articleToImportRecord } from '../src/shared/campusArticle'
import { LITERATURE_SOURCES } from '../src/shared/sources'
import { CampusArticleImporter } from '../src/main/campusImport'
import type { SciArkDB } from '../src/main/db'
import type { ProjectStore } from '../src/main/projectStore'
import type { ImportRecord } from '../src/shared/types'

const page = {
  url: 'https://www.sciencedirect.com/science/article/pii/S1234567890',
  title: 'Hard carbon anodes - ScienceDirect'
}

describe('campus article import', () => {
  it('normalizes an article page into an import record', () => {
    const record = articleToImportRecord(
      {
        title: 'Hard carbon anodes for sodium-ion batteries - ScienceDirect',
        authors: ['Alice Zhang', 'Alice Zhang', 'Bob Li'],
        year: '2025-03-12',
        venue: 'Energy Storage Materials',
        doi: 'https://doi.org/10.1016/J.ENSM.2025.123456',
        abstract: '  Hard carbon <b>anodes</b> improve sodium storage.  ',
        url: page.url
      },
      page,
      'campus-db-2'
    )
    expect(record).not.toBeNull()
    expect(record?.title).toBe('Hard carbon anodes for sodium-ion batteries')
    expect(record?.authors).toEqual(['Alice Zhang', 'Bob Li'])
    expect(record?.year).toBe(2025)
    expect(record?.doi).toBe('10.1016/j.ensm.2025.123456')
    expect(record?.abstract).toContain('Hard carbon anodes improve sodium storage.')
    expect(record?.source).toBe('campus-db-2')
    expect(record?.metadata?.campusPageUrl).toBe(page.url)
    expect(record?.metadata?.manualEntry).toBe(true)
  })

  it('rejects empty and search-result pages', () => {
    expect(articleToImportRecord(null, page, 'campus')).toBeNull()
    expect(articleToImportRecord({ title: 'Search Results' }, page, 'campus')).toBeNull()
    expect(articleToImportRecord({ title: '   ' }, page, 'campus')).toBeNull()
  })

  it('supports every literature source id as an import source', () => {
    for (const source of LITERATURE_SOURCES) {
      const record = articleToImportRecord(
        { title: `Import check ${source.id}`, authors: ['SciArk Test'], year: 2026 },
        page,
        source.id
      )
      expect(record?.source, source.id).toBe(source.id)
    }
  })

  it('imports into the current project and reports duplicates', async () => {
    const record = articleToImportRecord(
      { title: 'Import check', authors: ['SciArk Test'], year: 2026 },
      page,
      'campus-db-2'
    ) as ImportRecord
    const addPaperRecords = vi
      .fn()
      .mockReturnValueOnce({ added: [{ id: 'paper-1', ...record }], duplicates: 0 })
      .mockReturnValueOnce({ added: [], duplicates: 1 })
    const db = { addPaperRecords } as unknown as SciArkDB
    const projects = { currentProject: () => ({ id: 'project-1' }) } as unknown as ProjectStore
    const importer = new CampusArticleImporter(db, projects)
    const first = await importer.import({ title: 'Import check' }, page)
    expect(first).toMatchObject({ ok: true, added: true, duplicate: false, paperId: 'paper-1' })
    const second = await importer.import({ title: 'Import check' }, page)
    expect(second).toMatchObject({ ok: true, added: false, duplicate: true })
    expect(addPaperRecords).toHaveBeenCalledWith('project-1', expect.any(Array))
  })

  it('detects a manual-entry platform from the article page', async () => {
    const addPaperRecords = vi.fn().mockReturnValue({ added: [{ id: 'paper-wos' }], duplicates: 0 })
    const importer = new CampusArticleImporter(
      { addPaperRecords } as unknown as SciArkDB,
      { currentProject: () => ({ id: 'project-1' }) } as unknown as ProjectStore
    )
    const result = await importer.import(
      { title: 'Manual entry article', authors: ['SciArk Test'], year: 2025 },
      { url: 'https://www.webofscience.com/wos/woscc/full-record/WOS-1', title: 'Web of Science' }
    )
    expect(result.source).toBe('campus-db-1')
    expect(addPaperRecords.mock.calls[0][1][0].source).toBe('campus-db-1')
  })

  it('requires an active project', async () => {
    const importer = new CampusArticleImporter(
      { addPaperRecords: vi.fn() } as unknown as SciArkDB,
      { currentProject: () => null } as unknown as ProjectStore
    )
    await expect(importer.import({ title: 'Import check' }, page)).rejects.toThrow('请先在 SciArk 打开一个课题')
  })
})
