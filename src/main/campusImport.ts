import type { CampusArticleImportResult, CampusArticlePayload } from '../shared/campusArticle'
import { articleToImportRecord } from '../shared/campusArticle'
import { campusPageSource } from '../shared/campusSearch'
import { SOURCE_BY_ID } from '../shared/sources'
import type { ImportRecord, LiteratureSourceId } from '../shared/types'
import type { SciArkDB } from './db'
import type { ProjectStore } from './projectStore'

export interface CampusArticlePage {
  url: string
  title: string
}

function importSource(page: CampusArticlePage): ImportRecord['source'] {
  const detected = campusPageSource(page.url, page.title)
  if (detected === 'cnki') return 'campus-cnki'
  if (detected === 'wanfang') return 'campus-wanfang'
  if (detected === 'scholar') return 'campus-scholar'
  return detected ?? 'campus'
}

export class CampusArticleImporter {
  constructor(
    private readonly db: SciArkDB,
    private readonly projects: ProjectStore
  ) {}

  async import(payload: CampusArticlePayload | null, page: CampusArticlePage): Promise<CampusArticleImportResult> {
    const project = this.projects.currentProject()
    if (!project) {
      throw new Error('请先在 SciArk 打开一个课题，再从校园窗口导入论文。')
    }
    const source = importSource(page)
    const record = articleToImportRecord(payload, page, source)
    if (!record) {
      return {
        ok: false,
        message: '没有识别到论文题录。请打开论文详情页，再点“导入 SciArk”。',
        title: '',
        source,
        added: false,
        duplicate: false
      }
    }
    const result = this.db.addPaperRecords(project.id, [record])
    if (!result.added.length) {
      return {
        ok: true,
        message: `《${record.title}》已在当前课题文献库中（重复跳过）。`,
        title: record.title,
        source,
        added: false,
        duplicate: true
      }
    }
    const paper = result.added[0]
    const label =
      source === 'campus'
        ? '校园手动入口'
        : SOURCE_BY_ID[source as LiteratureSourceId]?.shortName ?? source
    return {
      ok: true,
      message: `已收入《${record.title}》（来源：${label}）。`,
      title: record.title,
      source,
      added: true,
      duplicate: false,
      paperId: paper?.id
    }
  }
}
