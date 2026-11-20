import { randomUUID } from 'node:crypto'
import { copyFileSync, existsSync, mkdtempSync, rmSync, statSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import type { ImportRecord } from '../shared/types'
import {
  zoteroItemToRecord,
  type ZoteroCollection,
  type ZoteroCreatorRow,
  type ZoteroDetectResult,
  type ZoteroPushResult,
  type ZoteroSaveItem,
  type ZoteroSyncStatus
} from '../shared/zotero'

/**
 * Zotero 本地库连接器（主进程侧）。
 *
 * 设计要点：
 * - 只读消费 Zotero 的 zotero.sqlite，不写入、不改动原始数据目录；
 * - Zotero 运行时会独占/加锁数据库，因此每次查询前把主库与 -wal/-shm 复制到
 *   os.tmpdir() 下的私有临时目录，查询结束后在 finally 中清理；
 * - 所有对外方法都做了容错：未安装、库损坏、schema 版本不符时返回空结果，
 *   而不是把异常抛给 IPC 层。
 */

/** 注入点：测试或“自定义数据目录”场景可以显式指定路径。 */
export interface ZoteroServiceOptions {
  /** 直接指定 zotero.sqlite 的完整路径；一旦指定则不再回退到默认位置。 */
  dbPath?: string | null
  /** 指定 Zotero 数据目录，内部拼接 zotero.sqlite。 */
  dataDir?: string | null
}

type Row = Record<string, unknown>

function textOf(value: unknown, fallback = ''): string {
  if (typeof value === 'string') return value
  if (typeof value === 'number' || typeof value === 'bigint') return String(value)
  return fallback
}

function intOf(value: unknown, fallback = 0): number {
  const parsed = typeof value === 'number' ? value : Number(value)
  return Number.isFinite(parsed) ? parsed : fallback
}

function intOrNull(value: unknown): number | null {
  if (value === null || value === undefined) return null
  const parsed = typeof value === 'number' ? value : Number(value)
  return Number.isFinite(parsed) ? parsed : null
}

/** 判断数据库里是否存在某张表；用于兼容不同版本的 Zotero schema。 */
function hasTable(db: DatabaseSync, table: string): boolean {
  try {
    const row = db
      .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?")
      .get(table) as Row | undefined
    return Boolean(row)
  } catch {
    return false
  }
}

/** 判断表中是否存在某列；用于兼容 Zotero 4/5 的 creators 结构差异。 */
function hasColumn(db: DatabaseSync, table: string, column: string): boolean {
  try {
    const safe = table.replace(/'/g, "''")
    const rows = db.prepare(`SELECT name FROM pragma_table_info('${safe}')`).all() as Row[]
    return rows.some((row) => textOf(row.name) === column)
  } catch {
    return false
  }
}

export class ZoteroService {
  private readonly options: ZoteroServiceOptions

  constructor(options: ZoteroServiceOptions = {}) {
    this.options = options
  }

  /**
   * 探测本机 Zotero 数据目录。
   *
   * 路径优先级：显式 dbPath → 显式 dataDir → 环境变量 ZOTERO_DATA_DIR →
   * %USERPROFILE%\Zotero\zotero.sqlite → %APPDATA%\Zotero\zotero.sqlite。
   * 找不到文件时返回 available:false，不抛错。
   */
  detect(): ZoteroDetectResult {
    const path = this.resolveDatabasePath()
    if (!path) return { available: false, path: null }

    const info = this.withTempDatabase((db) => {
      // 只有真正的 Zotero 库才有 items 表；普通 SQLite 文件不算可用。
      if (!hasTable(db, 'items')) return null
      const row = db.prepare('PRAGMA user_version').get() as Row | undefined
      const version = row ? intOf(row.user_version, 0) : 0
      return { version: version > 0 ? String(version) : 'unknown' }
    }, null)

    if (!info) {
      // 文件存在但打不开 / 不是 Zotero schema：保留 path 便于界面给出诊断。
      return { available: false, path }
    }
    return { available: true, path, version: info.version }
  }

  /** 探测数据库 + Zotero connector，用于界面上的“实时”状态。 */
  async status(): Promise<ZoteroSyncStatus> {
    const detected = this.detect()
    let lastModified: string | null = null
    let itemCount: number | undefined
    if (detected.path) {
      try {
        lastModified = statSync(detected.path).mtime.toISOString()
        itemCount = this.withTempDatabase((db) => {
          if (!hasTable(db, 'items')) return 0
          const row = db.prepare('SELECT COUNT(*) AS count FROM items').get() as Row | undefined
          return intOf(row?.count, 0)
        }, 0)
      } catch {
        // 数据库被 Zotero 锁定时只读探测失败，保留路径即可。
      }
    }
    let connector = false
    let appVersion: string | undefined
    try {
      const response = await fetch('http://127.0.0.1:23119/connector/ping', {
        signal: AbortSignal.timeout(1_500)
      })
      connector = response.ok
      appVersion = response.headers.get('x-zotero-version') ?? undefined
    } catch {
      connector = false
    }
    return { ...detected, lastModified, connector, appVersion, itemCount }
  }

  /** 把 SciArk 文献通过 Zotero 桌面端 connector 保存到当前 Zotero 分类。 */
  async push(items: ZoteroSaveItem[]): Promise<ZoteroPushResult> {
    if (!items.length) return { pushed: 0, message: '没有可推送的文献。' }
    let response: Response
    try {
      response = await fetch('http://127.0.0.1:23119/connector/saveItems', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          sessionID: randomUUID(),
          uri: 'https://sciark.local/library',
          items
        }),
        signal: AbortSignal.timeout(15_000)
      })
    } catch {
      throw new Error('Zotero 没有运行，或没有开启“允许其他应用与 Zotero 通信”。请先打开 Zotero 后重试。')
    }
    if (!response.ok) {
      throw new Error(`Zotero 拒绝保存（HTTP ${response.status}）。请确认 Zotero 已打开且 connector 可用。`)
    }
    return { pushed: items.length, message: `已推送 ${items.length} 条到 Zotero 当前分类。` }
  }

  /** 读取全部分类（集合）及每个集合中可导入的文献数量。 */
  collections(): ZoteroCollection[] {
    return this.withTempDatabase((db) => {
      if (!hasTable(db, 'collections') || !hasTable(db, 'collectionItems')) return []

      // 能识别 items/itemTypes/deletedItems 时精确计数；否则退回简单计数。
      const canCountRegular =
        hasTable(db, 'items') && hasTable(db, 'itemTypes') && hasTable(db, 'deletedItems')
      const countExpression = canCountRegular
        ? `(SELECT COUNT(*) FROM collectionItems ci
             JOIN items i ON i.itemID = ci.itemID
             JOIN itemTypes it ON it.itemTypeID = i.itemTypeID
             WHERE ci.collectionID = c.collectionID
               AND i.itemID NOT IN (SELECT itemID FROM deletedItems)
               AND it.typeName NOT IN ('attachment', 'note', 'annotation'))`
        : '(SELECT COUNT(*) FROM collectionItems ci WHERE ci.collectionID = c.collectionID)'

      const rows = db
        .prepare(
          `SELECT c.collectionID AS id,
                  c.collectionName AS name,
                  c.parentCollectionID AS parentId,
                  ${countExpression} AS itemCount
             FROM collections c
            ORDER BY c.collectionName COLLATE NOCASE ASC, c.collectionID ASC`
        )
        .all() as Row[]

      return rows
        .map((row) => {
          const id = intOrNull(row.id)
          if (id === null) return null
          return {
            id,
            name: textOf(row.name, `未命名分类 ${id}`),
            parentId: intOrNull(row.parentId),
            itemCount: intOf(row.itemCount, 0)
          } satisfies ZoteroCollection
        })
        .filter((collection): collection is ZoteroCollection => Boolean(collection))
    }, [])
  }

  /**
   * 读取一个分类下的文献，并映射为项目库可消费的 ImportRecord。
   * 不写项目库；去重、落库由调用方决定。
   */
  importCollection(collectionId: number): ImportRecord[] {
    if (!Number.isInteger(collectionId)) return []
    return this.importItems(collectionId)
  }

  /** 读取“我的文库”中全部 regular item（含未分类条目）。 */
  importAll(): ImportRecord[] {
    return this.importItems('all')
  }

  private importItems(scope: number | 'all'): ImportRecord[] {
    const all = scope === 'all'
    const scopeParams: number[] = all ? [] : [scope]

    return this.withTempDatabase((db) => {
      if (
        !hasTable(db, 'collectionItems') ||
        !hasTable(db, 'items') ||
        !hasTable(db, 'itemTypes')
      ) {
        return []
      }

      const hasDeleted = hasTable(db, 'deletedItems')
      const deletedFilter = hasDeleted
        ? 'AND i.itemID NOT IN (SELECT itemID FROM deletedItems)'
        : ''

      // 只取 regular item：排除附件、笔记、批注，以及回收站中的条目。
      const itemRows = db
        .prepare(
          `SELECT i.itemID AS itemID, it.typeName AS typeName
             FROM ${all ? 'items i' : 'collectionItems ci JOIN items i ON i.itemID = ci.itemID'}
             JOIN itemTypes it ON it.itemTypeID = i.itemTypeID
            WHERE ${all ? '1 = 1' : 'ci.collectionID = ?'}
              ${deletedFilter}
              AND it.typeName NOT IN ('attachment', 'note', 'annotation')
            ORDER BY ${all ? 'i.itemID ASC' : 'ci.orderIndex ASC, i.itemID ASC'}`
        )
        .all(...scopeParams) as Row[]

      if (!itemRows.length) return []

      const fieldsByItem = new Map<number, Record<string, string>>()
      if (hasTable(db, 'itemData') && hasTable(db, 'itemDataValues') && hasTable(db, 'fields')) {
        const dataRows = db
          .prepare(
            `SELECT d.itemID AS itemID, f.fieldName AS fieldName, v.value AS value
               FROM itemData d
               JOIN fields f ON f.fieldID = d.fieldID
               JOIN itemDataValues v ON v.valueID = d.valueID
              WHERE d.itemID IN (SELECT itemID FROM ${all ? 'items' : 'collectionItems WHERE collectionID = ?'})`
          )
          .all(...scopeParams) as Row[]

        for (const row of dataRows) {
          const itemID = intOrNull(row.itemID)
          const fieldName = textOf(row.fieldName)
          const value = row.value
          if (itemID === null || !fieldName || value === null || value === undefined) continue
          const bag = fieldsByItem.get(itemID) ?? {}
          bag[fieldName] = textOf(value)
          fieldsByItem.set(itemID, bag)
        }
      }

      const creatorsByItem = new Map<number, ZoteroCreatorRow[]>()
      if (hasTable(db, 'itemCreators') && hasTable(db, 'creators')) {
        // Zotero 5+：creators 只存 creatorDataID，姓名在 creatorData 中。
        // Zotero 4：creators 直接带 firstName/lastName。两种结构都兼容。
        let creatorSql = ''
        if (hasTable(db, 'creatorData') && hasColumn(db, 'creators', 'creatorDataID')) {
          creatorSql = `SELECT ic.itemID AS itemID,
                               cd.firstName AS firstName,
                               cd.lastName AS lastName,
                               cd.fieldMode AS fieldMode,
                               ic.orderIndex AS orderIndex
                          FROM itemCreators ic
                          JOIN creators c ON c.creatorID = ic.creatorID
                          JOIN creatorData cd ON cd.creatorDataID = c.creatorDataID
                          ${all ? '' : 'JOIN collectionItems ci ON ci.itemID = ic.itemID'}
                         WHERE ${all ? 'ic.itemID IN (SELECT itemID FROM items)' : 'ci.collectionID = ?'}
                         ORDER BY ic.itemID ASC, ic.orderIndex ASC`
        } else if (hasColumn(db, 'creators', 'firstName') || hasColumn(db, 'creators', 'lastName')) {
          creatorSql = `SELECT ic.itemID AS itemID,
                               c.firstName AS firstName,
                               c.lastName AS lastName,
                               c.fieldMode AS fieldMode,
                               ic.orderIndex AS orderIndex
                          FROM itemCreators ic
                          JOIN creators c ON c.creatorID = ic.creatorID
                          ${all ? '' : 'JOIN collectionItems ci ON ci.itemID = ic.itemID'}
                         WHERE ${all ? 'ic.itemID IN (SELECT itemID FROM items)' : 'ci.collectionID = ?'}
                         ORDER BY ic.itemID ASC, ic.orderIndex ASC`
        }

        if (creatorSql) {
          const creatorRows = db.prepare(creatorSql).all(...scopeParams) as Row[]
          for (const row of creatorRows) {
            const itemID = intOrNull(row.itemID)
            if (itemID === null) continue
            const list = creatorsByItem.get(itemID) ?? []
            list.push({
              firstName: textOf(row.firstName) || null,
              lastName: textOf(row.lastName) || null,
              fieldMode: intOf(row.fieldMode, 0),
              orderIndex: intOf(row.orderIndex, 0)
            })
            creatorsByItem.set(itemID, list)
          }
        }
      }

      const tagsByItem = new Map<number, string[]>()
      if (hasTable(db, 'itemTags') && hasTable(db, 'tags')) {
        const tagRows = db
          .prepare(
            `SELECT it.itemID AS itemID, t.name AS name
               FROM itemTags it
               JOIN tags t ON t.tagID = it.tagID
               ${all ? '' : 'JOIN collectionItems ci ON ci.itemID = it.itemID'}
              WHERE ${all ? 'it.itemID IN (SELECT itemID FROM items)' : 'ci.collectionID = ?'}
              ORDER BY t.name ASC`
          )
          .all(...scopeParams) as Row[]

        for (const row of tagRows) {
          const itemID = intOrNull(row.itemID)
          const name = textOf(row.name).trim()
          if (itemID === null || !name) continue
          const list = tagsByItem.get(itemID) ?? []
          list.push(name)
          tagsByItem.set(itemID, list)
        }
      }

      const records: ImportRecord[] = []
      for (const row of itemRows) {
        const itemID = intOrNull(row.itemID)
        if (itemID === null) continue
        const record = zoteroItemToRecord({
          itemID,
          itemType: textOf(row.typeName),
          fields: fieldsByItem.get(itemID) ?? {},
          creators: creatorsByItem.get(itemID) ?? [],
          tags: tagsByItem.get(itemID) ?? []
        })
        if (record) records.push(record)
      }
      return records
    }, [])
  }

  /** 解析出实际可用的 zotero.sqlite 路径；显式配置优先且不回退。 */
  private resolveDatabasePath(): string | null {
    const explicitFile = this.options.dbPath
    if (explicitFile) return this.fileIfExists(resolve(explicitFile))

    const explicitDir = this.options.dataDir
    if (explicitDir) return this.resolveFromDataDir(explicitDir)

    // 环境变量 ZOTERO_DATA_DIR 允许用户指向非默认数据目录。
    const envDir = process.env.ZOTERO_DATA_DIR
    if (envDir) return this.resolveFromDataDir(envDir)

    const home = process.env.USERPROFILE || homedir()
    const candidates = [
      home ? join(home, 'Zotero', 'zotero.sqlite') : null,
      process.env.APPDATA ? join(process.env.APPDATA, 'Zotero', 'zotero.sqlite') : null
    ]
    for (const candidate of candidates) {
      if (!candidate) continue
      const found = this.fileIfExists(candidate)
      if (found) return found
    }
    return null
  }

  /** dataDir 既可以是目录，也容忍直接指向 zotero.sqlite 文件。 */
  private resolveFromDataDir(dir: string): string | null {
    const full = resolve(dir)
    const asFile = this.fileIfExists(full)
    if (asFile) return asFile
    return this.fileIfExists(join(full, 'zotero.sqlite'))
  }

  private fileIfExists(path: string): string | null {
    try {
      return statSync(path).isFile() ? path : null
    } catch {
      return null
    }
  }

  /**
   * 把数据库复制到临时目录，在副本上执行查询，最后清理副本。
   * 这样即使 Zotero 正在运行、原库被锁，也不会阻塞或写坏原库。
   */
  private withTempDatabase<T>(run: (db: DatabaseSync) => T, fallback: T): T {
    const source = this.resolveDatabasePath()
    if (!source) return fallback

    let tempDir: string | null = null
    let db: DatabaseSync | null = null
    try {
      tempDir = mkdtempSync(join(tmpdir(), 'sciark-zotero-'))
      const copyPath = join(tempDir, 'zotero.sqlite')
      copyFileSync(source, copyPath)
      // WAL/SHM 一并复制，保证未 checkpoint 的最新条目也能读到。
      for (const suffix of ['-wal', '-shm']) {
        const sidecar = `${source}${suffix}`
        try {
          if (existsSync(sidecar)) copyFileSync(sidecar, `${copyPath}${suffix}`)
        } catch {
          // 单个 sidecar 复制失败不影响主库读取。
        }
      }
      db = this.openCopy(copyPath)
      return run(db)
    } catch {
      // 未安装 Zotero、文件被占用、schema 不兼容等都走容错分支。
      return fallback
    } finally {
      try {
        db?.close()
      } catch {
        // 关闭失败无需上抛。
      }
      if (tempDir) {
        try {
          rmSync(tempDir, { recursive: true, force: true })
        } catch {
          // 临时目录清理失败不应影响结果。
        }
      }
    }
  }

  /**
   * 优先以只读方式打开副本。WAL 副本上可能残留 Zotero 进程的锁状态，
   * 若只读探测失败，则退回读写方式打开“临时副本”（仍不触碰原库）。
   */
  private openCopy(copyPath: string): DatabaseSync {
    let readOnly: DatabaseSync | null = null
    try {
      readOnly = new DatabaseSync(copyPath, { readOnly: true, timeout: 5000 })
      // 真正读一页 schema，提前暴露只读 WAL 的锁问题。
      readOnly.prepare('SELECT name FROM sqlite_master LIMIT 1').get()
      return readOnly
    } catch {
      try {
        readOnly?.close()
      } catch {
        // 忽略关闭异常。
      }
      return new DatabaseSync(copyPath, { timeout: 5000 })
    }
  }
}
