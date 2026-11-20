import type { ImportRecord, Paper } from './types'

/**
 * Zotero 本地库互操作层（纯函数）。
 *
 * 这个文件只做数据映射与 BibTeX 序列化，不接触 electron / node:sqlite，
 * 因而可以同时被主进程和渲染进程复用，也方便单元测试。
 */

/** Zotero 分类（集合）摘要。 */
export interface ZoteroCollection {
  id: number
  name: string
  parentId: number | null
  itemCount: number
}

/** 从 creatorData / itemCreators 连接后得到的一行作者信息。 */
export interface ZoteroCreatorRow {
  firstName?: string | null
  lastName?: string | null
  /**
   * Zotero 的 fieldMode：1 表示“单字段姓名”，整个姓名都存放在 lastName 里，
   * 此时不能把 firstName 再拼上去。
   */
  fieldMode?: number | null
  /** itemCreators.orderIndex，用于稳定排序。 */
  orderIndex?: number | null
}

/**
 * Zotero 条目的扁平视图：itemType + itemData 字段表 + 作者 + 标签。
 * 由主进程从 Zotero 的 schema 组装，纯函数据此生成 ImportRecord。
 */
export interface ZoteroItemRow {
  itemID?: number | null
  itemType: string
  /** fieldName -> value，例如 title / date / publicationTitle / DOI。 */
  fields?: Record<string, string | null | undefined>
  creators?: ZoteroCreatorRow[]
  tags?: string[]
}

/** 本地库探测结果。 */
export interface ZoteroDetectResult {
  available: boolean
  /** 实际找到的 zotero.sqlite 路径；找不到时为 null。 */
  path: string | null
  /** Zotero 数据库结构版本（PRAGMA user_version），读不到时省略。 */
  version?: string
}

/** Zotero 连接状态（在探测结果上增加实时同步信息）。 */
export interface ZoteroSyncStatus extends ZoteroDetectResult {
  /** zotero.sqlite 最后修改时间，ISO 字符串。 */
  lastModified: string | null
  /** Zotero 桌面端 connector 服务是否在线。 */
  connector: boolean
  /** connector 返回的 Zotero 版本。 */
  appVersion?: string
  /** Zotero 条目总数（读不到时省略）。 */
  itemCount?: number
}

export interface ZoteroPullResult {
  collections: number
  added: number
  updated: number
  duplicates: number
}

export interface ZoteroPushResult {
  pushed: number
  message: string
}

/** 非文献条目：附件、笔记、批注都不算可导入的文献。 */
const NON_REGULAR_ITEM_TYPES = new Set(['attachment', 'note', 'annotation'])

/**
 * 规范化 DOI：去掉 doi.org 前缀、doi: 前缀与句末标点，并校验基本形状。
 * 与 shared/importers.ts 的规则保持一致，避免同一 DOI 在库里出现两种写法。
 */
function normalizeDoi(value: string | null | undefined): string | null {
  if (!value) return null
  const cleaned = value
    .trim()
    .replace(/^https?:\/\/(?:dx\.)?doi\.org\//i, '')
    .replace(/^doi:\s*/i, '')
    .replace(/[.,;]+$/, '')
  return /^10\.\d{4,9}\/\S+/i.test(cleaned) ? cleaned : null
}

/** 从 Zotero 的 date 字段（"2020" / "2020-05-01 May 1, 2020"）里取年份。 */
function parseYear(value: string | null | undefined): number | null {
  if (!value) return null
  const match = value.match(/(19|20)\d{2}/)
  return match ? Number(match[0]) : null
}

/** 按顺序取第一个非空字段值。 */
function readField(fields: Record<string, string | null | undefined>, ...names: string[]): string {
  for (const name of names) {
    const value = fields[name]
    if (typeof value === 'string' && value.trim()) return value.trim()
  }
  return ''
}

/** 把多行文本压成单行，避免摘要里的换行破坏列表展示。 */
function oneLine(value: string): string {
  return value.replace(/\s+/g, ' ').trim()
}

/** 生成作者的显示名；fieldMode=1 时只用 lastName。 */
function creatorName(row: ZoteroCreatorRow): string {
  const first = (row.firstName ?? '').trim()
  const last = (row.lastName ?? '').trim()
  if ((row.fieldMode ?? 0) === 1) return last || first
  return [first, last].filter(Boolean).join(' ')
}

/**
 * 把一条 Zotero 条目映射成项目库的 ImportRecord。
 *
 * 返回 null 的情形：附件 / 笔记 / 批注，或标题为空的条目。
 * 注意这里不写库、不生成 id，导入决策留给主进程。
 */
export function zoteroItemToRecord(row: ZoteroItemRow): ImportRecord | null {
  const itemType = (row.itemType ?? '').trim()
  if (!itemType || NON_REGULAR_ITEM_TYPES.has(itemType)) return null

  const fields = row.fields ?? {}
  const title = oneLine(readField(fields, 'title'))
  if (!title) return null

  // 作者按 orderIndex 排序；orderIndex 缺失时保持调用方给出的顺序。
  const creators = [...(row.creators ?? [])].sort(
    (a, b) => (a.orderIndex ?? 0) - (b.orderIndex ?? 0)
  )
  const authors = creators.map(creatorName).filter(Boolean)

  const doi = normalizeDoi(readField(fields, 'DOI', 'doi'))
  // publicationTitle 是期刊/会议论文的主字段；其余作为不同条目类型的兜底。
  const venue = oneLine(
    readField(fields, 'publicationTitle', 'bookTitle', 'proceedingsTitle', 'conferenceName', 'publisher')
  )
  const tags = Array.from(
    new Set((row.tags ?? []).map((tag) => tag.trim()).filter(Boolean))
  )

  const metadata: Record<string, unknown> = {
    importFormat: 'zotero',
    itemType,
    zoteroItemType: itemType,
    zoteroItemID: row.itemID ?? null,
    tags
  }
  // 保留常被写作/引文模块用到的字段，值统一为字符串。
  const extraFields: Array<[string, string[]]> = [
    ['volume', ['volume']],
    ['issue', ['issue']],
    ['pages', ['pages']],
    ['publisher', ['publisher']],
    ['language', ['language']],
    ['issn', ['ISSN']],
    ['isbn', ['ISBN']],
    ['conferenceName', ['conferenceName']]
  ]
  for (const [key, names] of extraFields) {
    const value = readField(fields, ...names)
    if (value) metadata[key] = value
  }

  return {
    title,
    authors,
    year: parseYear(readField(fields, 'date', 'issueDate')),
    venue,
    doi,
    abstract: oneLine(readField(fields, 'abstractNote', 'abstract')),
    url: readField(fields, 'url', 'URL') || null,
    pdfUrl: null,
    // Zotero 属于本地文件库导入，沿用现有的 'file' 来源标记。
    source: 'file',
    openAccess: false,
    metadata
  }
}

/** Zotero connector saveItems 接口接受的最小条目形状。 */
export interface ZoteroSaveItem {
  itemType: string
  title: string
  creators: Array<{ creatorType: 'author'; firstName?: string; lastName: string }>
  date?: string
  publicationTitle?: string
  DOI?: string
  url?: string
  abstractNote?: string
  tags: Array<{ tag: string }>
  extra?: string
}

function splitAuthor(author: string): { firstName: string; lastName: string } {
  const value = author.trim()
  if (!value) return { firstName: '', lastName: '' }
  if (value.includes(',')) {
    const [last, first] = value.split(',', 2)
    return { firstName: (first ?? '').trim(), lastName: last.trim() }
  }
  const parts = value.split(/\s+/)
  if (parts.length === 1) return { firstName: '', lastName: parts[0] }
  return { firstName: parts.slice(0, -1).join(' '), lastName: parts[parts.length - 1] }
}

/** 把 SciArk 文献转换成 Zotero connector 可保存的条目。 */
export function paperToZoteroItem(paper: Paper): ZoteroSaveItem {
  const creators = (paper.authors ?? [])
    .map(splitAuthor)
    .filter((creator) => creator.lastName)
    .map((creator) => ({ creatorType: 'author' as const, ...creator }))
  const tags = Array.from(new Set([...(paper.tags ?? []), 'SciArk'])).map((tag) => ({ tag }))
  return {
    itemType: 'journalArticle',
    title: paper.title,
    creators,
    date: paper.year ? String(paper.year) : undefined,
    publicationTitle: paper.venue || undefined,
    DOI: paper.doi || undefined,
    url: paper.url || undefined,
    abstractNote: paper.abstract || undefined,
    tags,
    extra: `SciArk paper ID: ${paper.id}`
  }
}

/* -------------------------------------------------------------------------- */
/* BibTeX 导出                                                                 */
/* -------------------------------------------------------------------------- */

const LATEX_ESCAPES: Record<string, string> = {
  '\\': '\\textbackslash{}',
  '&': '\\&',
  '%': '\\%',
  $: '\\$',
  '#': '\\#',
  _: '\\_',
  '{': '\\{',
  '}': '\\}',
  '~': '\\textasciitilde{}',
  '^': '\\textasciicircum{}'
}

/** 转义 LaTeX 特殊字符；不处理已有的命令，导出数据按纯文本对待。 */
export function escapeLatex(value: string): string {
  return value.replace(/[\\&%$#_{}~^]/g, (char) => LATEX_ESCAPES[char] ?? char)
}

/** 去掉重音符号与非 ASCII 字符，得到可安全放进 BibTeX key 的片段。 */
function keyPart(value: string): string {
  return value
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^A-Za-z0-9]/g, '')
    .toLowerCase()
}

/** 取第一作者的姓："Ming Zhang" → Zhang；"Zhang, Ming" → Zhang。 */
function firstAuthorSurname(authors: string[]): string {
  const first = (authors[0] ?? '').trim()
  if (!first) return 'anon'
  if (first.includes(',')) return first.slice(0, first.indexOf(',')).trim()
  const parts = first.split(/\s+/).filter(Boolean)
  return parts[parts.length - 1] ?? first
}

/** 取标题第一个词，用于 key。 */
function firstTitleWord(title: string): string {
  const first = title.trim().split(/\s+/)[0] ?? ''
  return keyPart(first) || 'untitled'
}

/** 0 → a, 25 → z, 26 → aa …… */
function letterSuffix(index: number): string {
  let result = ''
  let n = index
  do {
    result = String.fromCharCode(97 + (n % 26)) + result
    n = Math.floor(n / 26) - 1
  } while (n >= 0)
  return result
}

/** 生成稳定且去重的 key：第一作者姓 + 年份 + 标题首词，冲突时追加 a/b/c…。 */
function bibtexKey(paper: Paper, used: Set<string>): string {
  const surname = keyPart(firstAuthorSurname(paper.authors)) || 'anon'
  const year = paper.year && Number.isFinite(paper.year) ? String(paper.year) : 'nd'
  const base = `${surname}${year}${firstTitleWord(paper.title ?? '')}`
  let key = base
  let index = 0
  while (used.has(key)) {
    key = base + letterSuffix(index)
    index += 1
  }
  used.add(key)
  return key
}

/** 从仓库元数据里推断是 @article 还是 @inproceedings（近似即可）。 */
function isConferencePaper(paper: Paper): boolean {
  const metadata = paper.metadata ?? {}
  const hint = ['itemType', 'zoteroItemType', 'type']
    .map((key) => (typeof metadata[key] === 'string' ? String(metadata[key]) : ''))
    .join(' ')
    .toLowerCase()
  if (/(conference|proceedings|symposium|workshop|inproceedings|cpaper|congress|colloquium)/.test(hint)) {
    return true
  }
  const venue = (paper.venue ?? '').toLowerCase()
  return /(conference|proceedings|symposium|workshop|congress|colloquium)/.test(venue)
}

/** 读取 metadata 里的字符串字段。 */
function metadataText(metadata: Record<string, unknown> | undefined, key: string): string {
  const value = metadata?.[key]
  return typeof value === 'string' ? oneLine(value) : ''
}

/**
 * 把项目库中的文献导出为 BibTeX。
 *
 * - key 稳定：第一作者姓 + 年份 + 标题首词，重复时追加 a/b/c；
 * - 期刊论文输出 @article + journal，会议论文输出 @inproceedings + booktitle；
 * - 文本字段统一做 LaTeX 特殊字符转义；
 * - 多条记录之间空一行，末尾保留一个空行，方便直接追加/拼接。
 */
export function papersToBibtex(papers: Paper[]): string {
  const used = new Set<string>()
  const entries: string[] = []

  for (const paper of papers) {
    if (!paper || typeof paper.title !== 'string' || !paper.title.trim()) continue

    const type = isConferencePaper(paper) ? 'inproceedings' : 'article'
    const key = bibtexKey(paper, used)
    const rows: Array<[string, string]> = []

    rows.push(['title', escapeLatex(oneLine(paper.title))])

    const authors = (paper.authors ?? [])
      .map((author) => oneLine(author))
      .filter(Boolean)
      .map(escapeLatex)
    if (authors.length) rows.push(['author', authors.join(' and ')])

    if (paper.year && Number.isFinite(paper.year)) rows.push(['year', String(paper.year)])

    const venue = oneLine(paper.venue ?? '')
    if (venue) rows.push([type === 'inproceedings' ? 'booktitle' : 'journal', escapeLatex(venue)])

    const metadata = paper.metadata ?? {}
    const volume = metadataText(metadata, 'volume')
    const issue = metadataText(metadata, 'issue') || metadataText(metadata, 'number')
    const pages = metadataText(metadata, 'pages')
    const publisher = metadataText(metadata, 'publisher')
    if (volume) rows.push(['volume', escapeLatex(volume)])
    if (issue) rows.push(['number', escapeLatex(issue)])
    if (pages) rows.push(['pages', escapeLatex(pages)])
    if (publisher) rows.push(['publisher', escapeLatex(publisher)])

    if (paper.doi) rows.push(['doi', escapeLatex(paper.doi)])
    if (paper.url) rows.push(['url', escapeLatex(paper.url)])
    if (paper.abstract) rows.push(['abstract', escapeLatex(oneLine(paper.abstract))])

    const body = rows.map(([field, value]) => `  ${field} = {${value}}`).join(',\n')
    entries.push(`@${type}{${key},\n${body}\n}`)
  }

  return entries.length ? `${entries.join('\n\n')}\n\n` : ''
}
