#!/usr/bin/env node
/**
 * Builds the bundled campus registry from the WakeUp reverse-engineering output.
 *
 * Inputs (never committed):
 *   - WakeUp out/cn_university_wvpn_db.min.json
 *   - src/shared/sources.ts CAMPUS_DATABASES (the 30 school-subscribed databases)
 *
 * Outputs (committed):
 *   - resources/campus/university-wvpn.json  full registry for Electron + Rust core
 *   - resources/campus/database-map.json     database index -> WakeUp platform + target host/path
 *
 * Usage:
 *   node scripts/import-campus-registry.mjs [--wakeup <dir>] [--check]
 */
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const outDir = join(root, 'resources', 'campus')

const args = process.argv.slice(2)
const wakeupArg = args.indexOf('--wakeup')
const wakeupDir =
  wakeupArg >= 0
    ? resolve(args[wakeupArg + 1])
    : 'D:/Users/wenyu/Documents/Dev/WakeUp'
const checkOnly = args.includes('--check')

/** SciArk database index (1-based) -> WakeUp platform id. `null` = no bundled platform. */
const DATABASE_PLATFORMS = [
  'web_of_science',
  'sciencedirect',
  'scifinder',
  'wiley',
  'acs',
  'rsc',
  'ieee',
  'dds',
  'metel',
  'foreign_ebooks',
  'traditional_culture_video',
  'yanzhi',
  'cnki',
  'drcnet',
  'bjinfobank',
  'pkulaw',
  'cqvip',
  'wanfang',
  'chaoxing',
  'apabi',
  'zhixin_psy',
  'zhibo',
  'zhangyue',
  'jd_reading',
  'chineseall',
  'qq_reading',
  'cipread',
  'zhiyue',
  'lrts',
  null
]

function fail(message) {
  console.error(`import-campus-registry: ${message}`)
  process.exit(1)
}

/** Minimal parser for the CAMPUS_DATABASES array literal in sources.ts. */
function readCampusDatabases() {
  const text = readFileSync(join(root, 'src', 'shared', 'sources.ts'), 'utf8')
  const start = text.indexOf('export const CAMPUS_DATABASES')
  if (start < 0) fail('CAMPUS_DATABASES not found in src/shared/sources.ts')
  const open = text.indexOf('[', start)
  const end = text.indexOf('\n]\n', open)
  if (open < 0 || end < 0) fail('CAMPUS_DATABASES array bounds not found')
  const block = text.slice(open + 1, end)
  const entries = []
  for (const chunk of block.split(/\n\s*\{\n/).slice(1)) {
    const name = /name:\s*'([^']*)'/.exec(chunk)
    const url = /(?:^|\s)url:\s*'([^']*)'/.exec(chunk)
    const searchUrl = /searchUrl:\s*'([^']*)'/.exec(chunk)
    if (!name || !url) continue
    entries.push({ name: name[1], url: url[1], searchUrl: searchUrl ? searchUrl[1] : '' })
  }
  if (entries.length !== 30) fail(`expected 30 campus databases, parsed ${entries.length}`)
  return entries
}

/** Splits a URL into the parts a WebVPN token needs: host, path and query template. */
function splitTarget(raw) {
  const parsed = new URL(raw)
  const path = parsed.pathname === '/' ? '/' : parsed.pathname.replace(/\/$/, '')
  // Keep the `{q}` placeholder verbatim; URLSearchParams would encode it.
  const query = parsed.search ? parsed.search.slice(1) : ''
  return { host: parsed.hostname, path, query }
}

function main() {
  const databases = readCampusDatabases()
  const wakeupFile = join(wakeupDir, 'out', 'cn_university_wvpn_db.min.json')
  if (!existsSync(wakeupFile)) fail(`missing ${wakeupFile} (pass --wakeup <WakeUp repo>)`)
  const db = JSON.parse(readFileSync(wakeupFile, 'utf8'))
  if (!Array.isArray(db.schools) || !Array.isArray(db.platforms)) fail('unexpected WakeUp database shape')

  const schools = db.schools
    .map((school) => ({
      name: String(school.name || '').trim(),
      roots: Array.isArray(school.roots) ? school.roots.filter(Boolean) : [],
      aliases: Array.isArray(school.aliases) ? school.aliases.filter(Boolean) : [],
      jwc: school.jwc || '',
      carsi: school.carsi
        ? { idp: school.carsi.idp || '', onlineSince: school.carsi.online_since || '' }
        : null,
      vpn: school.vpn
        ? {
            host: school.vpn.host || '',
            type: school.vpn.type || '',
            product: school.vpn.product || '',
            login: school.vpn.login || '',
            key: school.vpn.key || 'wrdvpnisthebest!',
            customKey: Boolean(school.vpn.custom_key),
            confidence: school.vpn.confidence || '',
            source: school.vpn.source || ''
          }
        : null,
      entries: school.entries && typeof school.entries === 'object' ? school.entries : {},
      unsupported: school.unsupported
        ? {
            reason: school.unsupported.reason || '',
            workaround: school.unsupported.workaround || ''
          }
        : null
    }))
    .filter((school) => school.name)

  const platforms = db.platforms.map((platform) => ({
    id: platform.id,
    name: platform.name,
    category: platform.category || '',
    hosts: Array.isArray(platform.hosts) ? platform.hosts : [],
    path: platform.path || '/',
    carsiLikely: Boolean(platform.carsi_likely),
    note: platform.note || ''
  }))

  const withEntries = schools.filter(
    (school) => school.vpn && Object.keys(school.entries).length > 0
  ).length
  const stats = {
    schools: schools.length,
    withWebvpn: schools.filter((school) => school.vpn).length,
    withEntries,
    carsi: schools.filter((school) => school.carsi && school.carsi.idp).length,
    entries: schools.reduce((sum, school) => sum + Object.keys(school.entries).length, 0),
    customKeys: schools.filter((school) => school.vpn && school.vpn.customKey).length
  }

  const registry = {
    schema: 'sciark-campus-registry@1',
    generatedAt: '2026-11-22',
    source: {
      title: '全国高校图书馆数据库 WebVPN 校外入口库',
      derivedFrom: 'WakeUp 唤醒课程表 (com.suda.yzune.wakeupschedule) base.apk.1 内置数据 + 全网探测',
      apkSha256:
        'D5548A5070C44CEFE76AC28B516C872DCBEDAC8C0C174DCD12946053DAB1FA00',
      algorithm: {
        product: '网瑞达 WebVPN / wengine',
        cipher: 'AES-128-CFB',
        defaultKey: 'wrdvpnisthebest!',
        token: 'hex(key) + hex(AES-128-CFB(key, target_host))',
        url: 'https://{vpn_host}/https/{token}/{path}'
      },
      privacy:
        '只收录公开可发现的校外访问入口；不包含账号、密码、Cookie 或任何会话数据。'
    },
    stats,
    platforms,
    schools
  }

  const map = {
    schema: 'sciark-campus-database-map@1',
    databases: databases.map((database, index) => {
      const platform = DATABASE_PLATFORMS[index]
      const target = splitTarget(database.searchUrl || database.url)
      return {
        index: index + 1,
        database: database.name,
        platform,
        host: target.host,
        path: target.path,
        query: target.query,
        home: database.url
      }
    })
  }

  const registryJson = JSON.stringify(registry) + '\n'
  const mapJson = JSON.stringify(map, null, 2) + '\n'

  if (checkOnly) {
    const current = existsSync(join(outDir, 'university-wvpn.json'))
      ? readFileSync(join(outDir, 'university-wvpn.json'), 'utf8')
      : ''
    if (current !== registryJson) fail('resources/campus/university-wvpn.json is stale')
    console.log('campus registry is up to date')
    return
  }

  mkdirSync(outDir, { recursive: true })
  writeFileSync(join(outDir, 'university-wvpn.json'), registryJson)
  writeFileSync(join(outDir, 'database-map.json'), mapJson)
  console.log(
    `wrote ${schools.length} schools (${stats.withWebvpn} WebVPN, ${stats.entries} entries), ` +
      `${platforms.length} platforms, ${databases.length} database mappings`
  )
}

main()
