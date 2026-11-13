import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { ZoteroService } from '../src/main/zotero'
import type { Paper } from '../src/shared/types'
import { escapeLatex, papersToBibtex, zoteroItemToRecord } from '../src/shared/zotero'

/**
 * Zotero 连接器测试。
 *
 * 本机不要求安装 Zotero：测试在临时目录里按 Zotero 5 的最小 schema 建库，
 * 再用 ZoteroService 的显式 dbPath 指向它。这样既覆盖真实 SQL 路径，
 * 又不会读取（或写入）开发机上的真实 Zotero 数据。
 */

let fixtureDir = ''
let dbPath = ''
let emptyDir = ''
let corruptDir = ''

/** 建一个最小但结构真实的 Zotero 库。 */
function seedZoteroDatabase(path: string): void {
  const db = new DatabaseSync(path)
  db.exec(`
    CREATE TABLE itemTypes (
      itemTypeID INTEGER PRIMARY KEY,
      typeName TEXT NOT NULL
    );
    CREATE TABLE items (
      itemID INTEGER PRIMARY KEY,
      itemTypeID INTEGER NOT NULL,
      key TEXT
    );
    CREATE TABLE deletedItems (itemID INTEGER PRIMARY KEY);
    CREATE TABLE fields (
      fieldID INTEGER PRIMARY KEY,
      fieldName TEXT NOT NULL
    );
    CREATE TABLE itemDataValues (
      valueID INTEGER PRIMARY KEY,
      value TEXT
    );
    CREATE TABLE itemData (
      itemID INTEGER NOT NULL,
      fieldID INTEGER NOT NULL,
      valueID INTEGER NOT NULL,
      PRIMARY KEY (itemID, fieldID)
    );
    CREATE TABLE creators (
      creatorID INTEGER PRIMARY KEY,
      creatorDataID INTEGER
    );
    CREATE TABLE creatorData (
      creatorDataID INTEGER PRIMARY KEY,
      firstName TEXT,
      lastName TEXT,
      fieldMode INTEGER
    );
    CREATE TABLE itemCreators (
      itemID INTEGER NOT NULL,
      creatorID INTEGER NOT NULL,
      orderIndex INTEGER,
      PRIMARY KEY (itemID, creatorID)
    );
    CREATE TABLE collections (
      collectionID INTEGER PRIMARY KEY,
      collectionName TEXT NOT NULL,
      parentCollectionID INTEGER
    );
    CREATE TABLE collectionItems (
      collectionID INTEGER NOT NULL,
      itemID INTEGER NOT NULL,
      orderIndex INTEGER,
      PRIMARY KEY (collectionID, itemID)
    );
    CREATE TABLE tags (
      tagID INTEGER PRIMARY KEY,
      name TEXT NOT NULL
    );
    CREATE TABLE itemTags (
      itemID INTEGER NOT NULL,
      tagID INTEGER NOT NULL,
      PRIMARY KEY (itemID, tagID)
    );
    PRAGMA user_version = 125;
  `)

  const insert = (sql: string, ...params: Array<string | number>) =>
    db.prepare(sql).run(...params)

  // 条目类型：1 期刊论文、2 会议论文、3 附件、4 笔记、5 预印本。
  insert('INSERT INTO itemTypes (itemTypeID, typeName) VALUES (?, ?)', 1, 'journalArticle')
  insert('INSERT INTO itemTypes (itemTypeID, typeName) VALUES (?, ?)', 2, 'conferencePaper')
  insert('INSERT INTO itemTypes (itemTypeID, typeName) VALUES (?, ?)', 3, 'attachment')
  insert('INSERT INTO itemTypes (itemTypeID, typeName) VALUES (?, ?)', 4, 'note')
  insert('INSERT INTO itemTypes (itemTypeID, typeName) VALUES (?, ?)', 5, 'preprint')

  // 字段表。
  const fields: Array<[number, string]> = [
    [1, 'title'],
    [2, 'date'],
    [3, 'publicationTitle'],
    [4, 'DOI'],
    [5, 'abstractNote'],
    [6, 'url'],
    [7, 'volume'],
    [8, 'pages'],
    [9, 'publisher'],
    [10, 'proceedingsTitle'],
    [11, 'conferenceName'],
    [12, 'issue'],
    [13, 'language']
  ]
  for (const [fieldID, fieldName] of fields) {
    insert('INSERT INTO fields (fieldID, fieldName) VALUES (?, ?)', fieldID, fieldName)
  }

  // 100：正常期刊论文；101：会议论文；102：预印本；103：附件；
  // 104：已在回收站的期刊论文；105：笔记。后三者都不应被导入。
  const items: Array<[number, number, string]> = [
    [100, 1, 'ITEM0001'],
    [101, 2, 'ITEM0002'],
    [102, 5, 'ITEM0003'],
    [103, 3, 'ITEM0004'],
    [104, 1, 'ITEM0005'],
    [105, 4, 'ITEM0006']
  ]
  for (const [itemID, itemTypeID, key] of items) {
    insert('INSERT INTO items (itemID, itemTypeID, key) VALUES (?, ?, ?)', itemID, itemTypeID, key)
  }
  insert('INSERT INTO deletedItems (itemID) VALUES (?)', 104)

  let valueID = 0
  const addData = (itemID: number, fieldID: number, value: string) => {
    valueID += 1
    insert('INSERT INTO itemDataValues (valueID, value) VALUES (?, ?)', valueID, value)
    insert('INSERT INTO itemData (itemID, fieldID, valueID) VALUES (?, ?, ?)', itemID, fieldID, valueID)
  }

  addData(100, 1, 'Attention Is All You Need')
  addData(100, 2, '2017')
  addData(100, 3, 'Advances in Neural Information Processing Systems')
  addData(100, 4, 'https://doi.org/10.5555/3295222.3295349')
  addData(100, 5, 'The dominant sequence transduction models\nare based on complex recurrent networks.')
  addData(100, 6, 'https://arxiv.org/abs/1706.03762')
  addData(100, 7, '30')
  addData(100, 8, '5998-6008')
  addData(100, 9, 'Curran Associates')

  addData(101, 1, 'Deep Residual Learning for Image Recognition')
  addData(101, 2, '2016-06-01')
  addData(101, 10, 'Proceedings of the IEEE Conference on Computer Vision and Pattern Recognition')
  addData(101, 4, 'doi:10.1109/CVPR.2016.90')
  addData(101, 11, 'CVPR 2016')

  addData(102, 1, 'An arXiv Preprint About Graphs')
  addData(102, 2, '2020')

  addData(103, 1, 'supplementary.pdf')
  addData(104, 1, 'A Paper Already Deleted From The Library')
  addData(105, 1, 'Some Reading Notes')

  // Zotero 5 的姓名拆分：creatorData + creators.creatorDataID。
  insert(
    'INSERT INTO creatorData (creatorDataID, firstName, lastName, fieldMode) VALUES (?, ?, ?, ?)',
    1,
    'Ashish',
    'Vaswani',
    0
  )
  insert(
    'INSERT INTO creatorData (creatorDataID, firstName, lastName, fieldMode) VALUES (?, ?, ?, ?)',
    2,
    'Noam',
    'Shazeer',
    0
  )
  // fieldMode=1：单字段姓名，整串姓名都在 lastName 里。
  insert(
    'INSERT INTO creatorData (creatorDataID, firstName, lastName, fieldMode) VALUES (?, ?, ?, ?)',
    3,
    '',
    'He, Kaiming',
    1
  )
  for (const creatorID of [1, 2, 3]) {
    insert('INSERT INTO creators (creatorID, creatorDataID) VALUES (?, ?)', creatorID, creatorID)
  }
  // 故意乱序插入，验证读取端按 orderIndex 排序。
  insert('INSERT INTO itemCreators (itemID, creatorID, orderIndex) VALUES (?, ?, ?)', 100, 2, 1)
  insert('INSERT INTO itemCreators (itemID, creatorID, orderIndex) VALUES (?, ?, ?)', 100, 1, 0)
  insert('INSERT INTO itemCreators (itemID, creatorID, orderIndex) VALUES (?, ?, ?)', 101, 3, 0)

  insert('INSERT INTO tags (tagID, name) VALUES (?, ?)', 1, 'transformers')
  insert('INSERT INTO tags (tagID, name) VALUES (?, ?)', 2, 'attention')
  insert('INSERT INTO tags (tagID, name) VALUES (?, ?)', 3, 'deep-learning')
  insert('INSERT INTO itemTags (itemID, tagID) VALUES (?, ?)', 100, 2)
  insert('INSERT INTO itemTags (itemID, tagID) VALUES (?, ?)', 100, 1)
  insert('INSERT INTO itemTags (itemID, tagID) VALUES (?, ?)', 101, 3)

  insert(
    'INSERT INTO collections (collectionID, collectionName, parentCollectionID) VALUES (?, ?, ?)',
    10,
    'Machine Learning',
    null
  )
  insert(
    'INSERT INTO collections (collectionID, collectionName, parentCollectionID) VALUES (?, ?, ?)',
    11,
    'Transformers',
    10
  )

  const collectionItems: Array<[number, number, number]> = [
    [10, 100, 0],
    [10, 101, 1],
    [10, 103, 0],
    [10, 104, 2],
    [11, 102, 0],
    [11, 105, 0]
  ]
  for (const [collectionID, itemID, orderIndex] of collectionItems) {
    insert(
      'INSERT INTO collectionItems (collectionID, itemID, orderIndex) VALUES (?, ?, ?)',
      collectionID,
      itemID,
      orderIndex
    )
  }

  db.close()
}

beforeAll(() => {
  fixtureDir = mkdtempSync(join(tmpdir(), 'sciark-zotero-fixture-'))
  dbPath = join(fixtureDir, 'zotero.sqlite')
  seedZoteroDatabase(dbPath)

  emptyDir = mkdtempSync(join(tmpdir(), 'sciark-zotero-empty-'))

  corruptDir = mkdtempSync(join(tmpdir(), 'sciark-zotero-corrupt-'))
  writeFileSync(join(corruptDir, 'zotero.sqlite'), 'not a sqlite database', 'utf8')
})

afterAll(() => {
  for (const dir of [fixtureDir, emptyDir, corruptDir]) {
    if (dir) {
      try {
        rmSync(dir, { recursive: true, force: true })
      } catch {
        // 清理失败不影响测试结论。
      }
    }
  }
})

describe('ZoteroService.detect', () => {
  it('识别数据库路径、可用性与 schema 版本', () => {
    const service = new ZoteroService({ dbPath })
    expect(service.detect()).toEqual({ available: true, path: dbPath, version: '125' })
  })

  it('dataDir 既可以是目录，也可以直接指向 sqlite 文件', () => {
    expect(new ZoteroService({ dataDir: fixtureDir }).detect()).toEqual({
      available: true,
      path: dbPath,
      version: '125'
    })
    expect(new ZoteroService({ dataDir: dbPath }).detect()).toEqual({
      available: true,
      path: dbPath,
      version: '125'
    })
  })

  it('支持 ZOTERO_DATA_DIR 环境变量', () => {
    const previous = process.env.ZOTERO_DATA_DIR
    process.env.ZOTERO_DATA_DIR = fixtureDir
    try {
      expect(new ZoteroService().detect()).toEqual({
        available: true,
        path: dbPath,
        version: '125'
      })
    } finally {
      if (previous === undefined) delete process.env.ZOTERO_DATA_DIR
      else process.env.ZOTERO_DATA_DIR = previous
    }
  })

  it('数据库不存在时返回 available:false，不抛错', () => {
    const service = new ZoteroService({ dbPath: join(emptyDir, 'missing.sqlite') })
    expect(service.detect()).toEqual({ available: false, path: null })
    expect(service.collections()).toEqual([])
    expect(service.importCollection(10)).toEqual([])
  })

  it('文件损坏或不是 Zotero schema 时容错', () => {
    const corruptPath = join(corruptDir, 'zotero.sqlite')
    const service = new ZoteroService({ dbPath: corruptPath })
    expect(service.detect()).toEqual({ available: false, path: corruptPath })
    expect(() => service.collections()).not.toThrow()
    expect(service.collections()).toEqual([])
    expect(service.importCollection(10)).toEqual([])
  })
})

describe('ZoteroService.collections', () => {
  it('按名称排序并排除回收站、附件与笔记', () => {
    const service = new ZoteroService({ dbPath })
    expect(service.collections()).toEqual([
      { id: 10, name: 'Machine Learning', parentId: null, itemCount: 2 },
      { id: 11, name: 'Transformers', parentId: 10, itemCount: 1 }
    ])
  })
})

describe('ZoteroService.importCollection', () => {
  it('映射期刊与会议论文，并过滤非文献条目', () => {
    const service = new ZoteroService({ dbPath })
    const records = service.importCollection(10)

    expect(records).toHaveLength(2)
    const attention = records[0]
    const residual = records[1]

    expect(attention?.title).toBe('Attention Is All You Need')
    expect(attention?.authors).toEqual(['Ashish Vaswani', 'Noam Shazeer'])
    expect(attention?.year).toBe(2017)
    expect(attention?.venue).toBe('Advances in Neural Information Processing Systems')
    expect(attention?.doi).toBe('10.5555/3295222.3295349')
    expect(attention?.url).toBe('https://arxiv.org/abs/1706.03762')
    expect(attention?.source).toBe('file')
    expect(attention?.openAccess).toBe(false)
    expect(attention?.abstract).not.toContain('\n')
    expect(attention?.metadata).toMatchObject({
      importFormat: 'zotero',
      itemType: 'journalArticle',
      zoteroItemID: 100,
      tags: ['attention', 'transformers'],
      volume: '30',
      pages: '5998-6008',
      publisher: 'Curran Associates'
    })

    expect(residual?.title).toBe('Deep Residual Learning for Image Recognition')
    expect(residual?.authors).toEqual(['He, Kaiming'])
    expect(residual?.year).toBe(2016)
    expect(residual?.venue).toBe(
      'Proceedings of the IEEE Conference on Computer Vision and Pattern Recognition'
    )
    expect(residual?.doi).toBe('10.1109/CVPR.2016.90')
    expect(residual?.metadata).toMatchObject({
      itemType: 'conferencePaper',
      conferenceName: 'CVPR 2016'
    })
  })

  it('导入预印本并忽略笔记', () => {
    const service = new ZoteroService({ dbPath })
    const records = service.importCollection(11)
    expect(records).toHaveLength(1)
    expect(records[0]?.title).toBe('An arXiv Preprint About Graphs')
    expect(records[0]?.year).toBe(2020)
    expect(records[0]?.metadata).toMatchObject({ itemType: 'preprint' })
  })

  it('非法分类 id 返回空数组', () => {
    const service = new ZoteroService({ dbPath })
    expect(service.importCollection(Number.NaN)).toEqual([])
    expect(service.importCollection(99_999)).toEqual([])
  })
})

describe('zoteroItemToRecord', () => {
  it('过滤附件、笔记、批注与空标题', () => {
    for (const itemType of ['attachment', 'note', 'annotation']) {
      expect(
        zoteroItemToRecord({ itemType, fields: { title: 'Something' } })
      ).toBeNull()
    }
    expect(zoteroItemToRecord({ itemType: 'journalArticle', fields: { title: '   ' } })).toBeNull()
  })

  it('规范化字段、作者、DOI 与 tags', () => {
    const record = zoteroItemToRecord({
      itemID: 7,
      itemType: 'journalArticle',
      fields: {
        title: '  A   Title\nWith Breaks ',
        date: '2021-03-04',
        publicationTitle: 'Journal of Tests',
        DOI: 'https://doi.org/10.1000/XYZ. ',
        abstractNote: 'line one\nline two',
        volume: '12',
        issue: '3',
        pages: '1-9',
        publisher: 'Test Press',
        language: 'en',
        ISSN: '1234-5678',
        ISBN: '978-0-00-000000-0'
      },
      creators: [
        { firstName: 'Ada', lastName: 'Lovelace', fieldMode: 0, orderIndex: 1 },
        { firstName: '', lastName: 'Solo', fieldMode: 1, orderIndex: 0 }
      ],
      tags: ['b', 'a', 'a', '  ']
    })

    expect(record).not.toBeNull()
    expect(record?.title).toBe('A Title With Breaks')
    expect(record?.abstract).toBe('line one line two')
    expect(record?.authors).toEqual(['Solo', 'Ada Lovelace'])
    expect(record?.year).toBe(2021)
    expect(record?.doi).toBe('10.1000/XYZ')
    expect(record?.metadata).toMatchObject({
      importFormat: 'zotero',
      zoteroItemID: 7,
      tags: ['b', 'a'],
      volume: '12',
      issue: '3',
      pages: '1-9',
      publisher: 'Test Press',
      language: 'en',
      issn: '1234-5678',
      isbn: '978-0-00-000000-0'
    })
  })

  it('无效 DOI 置为 null，并用 bookTitle 兜底 venue', () => {
    const record = zoteroItemToRecord({
      itemType: 'bookSection',
      fields: { title: 'A Chapter', DOI: 'not-a-doi', bookTitle: 'Collected Essays' }
    })
    expect(record?.doi).toBeNull()
    expect(record?.venue).toBe('Collected Essays')
    expect(record?.year).toBeNull()
  })
})

/* -------------------------------------------------------------------------- */
/* BibTeX                                                                     */
/* -------------------------------------------------------------------------- */

function makePaper(overrides: Partial<Paper> = {}): Paper {
  return {
    id: 'paper-1',
    projectId: 'project-1',
    title: 'Attention Is All You Need',
    authors: ['Ashish Vaswani', 'Noam Shazeer'],
    year: 2017,
    venue: 'Advances in Neural Information Processing Systems',
    doi: '10.5555/3295222.3295349',
    abstract: 'A & B 100%',
    url: 'https://arxiv.org/abs/1706.03762',
    pdfUrl: null,
    source: 'file',
    citationCount: 100,
    openAccess: false,
    tags: [],
    notes: '',
    readingStatus: 'unread',
    starred: false,
    metadata: { itemType: 'journalArticle' },
    fullText: '',
    addedAt: '2025-01-01T00:00:00.000Z',
    updatedAt: '2025-01-01T00:00:00.000Z',
    ...overrides
  }
}

describe('escapeLatex', () => {
  it('转义 LaTeX 特殊字符', () => {
    expect(escapeLatex('50% & $5 #1 _x_ {y} ~ ^ \\')).toBe(
      '50\\% \\& \\$5 \\#1 \\_x\\_ \\{y\\} \\textasciitilde{} \\textasciicircum{} \\textbackslash{}'
    )
  })
})

describe('papersToBibtex', () => {
  it('空数组返回空字符串', () => {
    expect(papersToBibtex([])).toBe('')
  })

  it('生成 @article，包含作者、期刊、DOI 与转义后的摘要', () => {
    const bib = papersToBibtex([makePaper()])
    expect(bib.startsWith('@article{vaswani2017attention,')).toBe(true)
    expect(bib).toContain('  author = {Ashish Vaswani and Noam Shazeer},')
    expect(bib).toContain('  journal = {Advances in Neural Information Processing Systems},')
    expect(bib).toContain('  doi = {10.5555/3295222.3295349},')
    expect(bib).toContain('  abstract = {A \\& B 100\\%}')
    expect(bib.endsWith('\n\n')).toBe(true)
  })

  it('会议论文使用 @inproceedings 与 booktitle', () => {
    const bib = papersToBibtex([
      makePaper({
        title: 'Deep Residual Learning for Image Recognition',
        authors: ['Kaiming He'],
        year: 2016,
        venue: 'CVPR',
        metadata: { itemType: 'conferencePaper' }
      })
    ])
    expect(bib.startsWith('@inproceedings{he2016deep,')).toBe(true)
    expect(bib).toContain('  booktitle = {CVPR},')
    expect(bib).not.toContain('  journal = ')
  })

  it('重复 key 依次追加 a/b/c', () => {
    const bib = papersToBibtex([makePaper(), makePaper(), makePaper()])
    expect(bib.match(/@article\{[^,]+,/g)).toEqual([
      '@article{vaswani2017attention,',
      '@article{vaswani2017attentiona,',
      '@article{vaswani2017attentionb,'
    ])
  })

  it('年份缺失时 key 使用 nd，并输出 metadata 中的卷期页码', () => {
    const bib = papersToBibtex([
      makePaper({
        title: 'Untitled Work',
        authors: ['Ming Zhang'],
        year: null,
        metadata: { volume: '30', pages: '5998-6008', publisher: 'Curran Associates' }
      })
    ])
    expect(bib.startsWith('@article{zhangnduntitled,')).toBe(true)
    expect(bib).not.toContain('  year = ')
    expect(bib).toContain('  volume = {30},')
    expect(bib).toContain('  pages = {5998-6008},')
    expect(bib).toContain('  publisher = {Curran Associates},')
  })
})
