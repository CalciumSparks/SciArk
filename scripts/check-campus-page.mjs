#!/usr/bin/env node
/**
 * campus-page 桥的逐来源可重复检查（M2.3.1）
 *
 * 用法（三选一，效果相同）：
 *   pnpm campus:check                                   # package.json script
 *   pnpm exec electron scripts/check-campus-page.mjs    # 直接调用
 *   node scripts/check-campus-page.mjs                  # 会自动换到 Electron 主进程
 *
 * 做法：起一个只监听 127.0.0.1 的临时 http 服务（端口 0，随机），把
 * platforms/shared/campus-fixtures/*.html 当成真实检索结果页加载；每个页面
 * 注入 platforms/shared/campus-page.js，再调用 extract(50)，逐条断言题录形状：
 *   · extraction === 'dom'，records 条数、字段集合固定为 7 个
 *   · title 已压缩空白、authors 非空且去重、year 是整数、venue 不带卷期页码
 *   · doi 为空或 10.xxxx/… 全小写、url 是绝对 http(s)
 *   · 每条记录再次 normalizeRecord 后与自身一致（证明输出确实走了归一化）
 *   · probe() 仍返回 url/title/loginWall/captcha/forms/candidates/text 的既有形状
 * 另外对 normalizeRecord 自身跑一组边界用例（脏输入、缺字段、null、javascript: URL）。
 *
 * 为什么必须用真实 http 源：适配器判定依赖 location，file:// 下 hostname 为空，
 * 和 WebVPN 代理后的真实页面差异太大。
 *
 * 为什么脚本会“自我重启”：DSH 这类环境会注入 ELECTRON_RUN_AS_NODE=1，此时
 * `electron script.mjs` 只是普通 Node 进程，require('electron') 只拿到二进制路径，
 * 没有 app/BrowserWindow。检测到 process.type !== 'browser' 时，本脚本会用去掉
 * ELECTRON_RUN_AS_NODE 的环境变量重新拉起 Electron 主进程，并把退出码透传回来。
 */

import { spawn } from 'node:child_process'
import { existsSync } from 'node:fs'
import { readFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import { createRequire } from 'node:module'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const SCRIPT_FILE = fileURLToPath(import.meta.url)
const ROOT = path.resolve(path.dirname(SCRIPT_FILE), '..')
const BRIDGE_FILE = path.join(ROOT, 'platforms', 'shared', 'campus-page.js')
const FIXTURE_DIR = path.join(ROOT, 'platforms', 'shared', 'campus-fixtures')
const EXPECTED_VERSION = 'sciark-campus-page@1'
const CHILD_MARKER = 'SCIARK_CAMPUS_CHECK_CHILD'
const RECORD_FIELDS = ['title', 'authors', 'year', 'venue', 'doi', 'abstract', 'url']

/** 每个来源的夹具、期望出处与期望年份（第一条记录）。 */
const SOURCES = [
  { id: 'cnki', label: 'CNKI 中国知网', file: 'cnki.html', venue: '计算机学报', year: 2024, deduped: true },
  { id: 'ieee', label: 'IEEE Xplore', file: 'ieee.html', venue: 'IEEE Transactions on Medical Imaging', year: 2024, deduped: false },
  { id: 'sciencedirect', label: 'ScienceDirect', file: 'sciencedirect.html', venue: 'Journal of Cleaner Production', year: 2024, deduped: false },
  { id: 'wiley', label: 'Wiley Online Library', file: 'wiley.html', venue: 'Journal of Food Science', year: 2024, deduped: true },
  { id: 'webofscience', label: 'Web of Science', file: 'webofscience.html', venue: 'Nature Communications', year: 2024, deduped: false },
  { id: 'wanfang', label: '万方数据', file: 'wanfang.html', venue: '中华医学杂志', year: 2024, deduped: true },
  { id: 'cqvip', label: '维普中文期刊', file: 'cqvip.html', venue: '图书情报工作', year: 2024, deduped: false },
  { id: 'scholar', label: 'Google Scholar', file: 'scholar.html', venue: '计算机学报', year: 2024, deduped: true }
]

/** 在页面主世界执行：extract(50) + 归一化幂等性 + normalizeRecord 边界用例。 */
const PAGE_SCRIPT = `(function () {
  var api = window.sciarkCampus
  if (!api || typeof api.extract !== 'function') {
    return JSON.stringify({ error: 'window.sciarkCampus 未注入' })
  }
  var result = api.extract(50)
  var records = []
  for (var i = 0; i < result.records.length; i += 1) {
    var record = result.records[i]
    records.push({
      record: record,
      idempotent: JSON.stringify(api.normalizeRecord(record)) === JSON.stringify(record)
    })
  }
  var unit = {
    dirty: api.normalizeRecord({
      title: '  深度   学习  ',
      authors: [' 张三 ', '张三', '', 'Li Si'],
      year: '2024年',
      venue: ' 计算机学报 ',
      doi: 'DOI: 10.1145/ABC.123.',
      url: '/paper/1'
    }),
    missing: api.normalizeRecord({ title: '只说标题', year: '未知' }),
    empty: api.normalizeRecord(null),
    unsafe: api.normalizeRecord({ title: 'x', url: 'javascript:alert(1)' })
  }
  var probe = api.probe()
  return JSON.stringify({
    version: api.version,
    extraction: result.extraction,
    url: result.url,
    count: result.records.length,
    records: records,
    probe: {
      url: probe.url,
      titleType: typeof probe.title,
      loginWallType: typeof probe.loginWall,
      captchaType: typeof probe.captcha,
      formsIsArray: Array.isArray(probe.forms),
      candidatesIsArray: Array.isArray(probe.candidates),
      textLength: typeof probe.text === 'string' ? probe.text.length : -1
    },
    unit: unit
  })
})()`

// ---------------------------------------------------------------------------
// 入口：不是 Electron 主进程 → 换一个干净的 Electron 主进程重新执行自己
// ---------------------------------------------------------------------------

if (process.type !== 'browser') {
  relaunchUnderElectron()
} else {
  void runInElectronMain()
}

function relaunchUnderElectron() {
  if (process.env[CHILD_MARKER] === '1') {
    console.error(
      `[campus:check] 已用干净环境重启过一次，但 process.type 仍是 ${JSON.stringify(process.type)}。` +
        ' 请确认 Electron 安装完好，且当前环境没有强制把 ELECTRON_RUN_AS_NODE=1 注入到子进程。'
    )
    process.exit(1)
  }
  const binary = resolveElectronBinary()
  if (!binary) {
    console.error('[campus:check] 找不到 Electron 可执行文件，请先执行 pnpm install。')
    process.exit(1)
  }
  const env = { ...process.env }
  delete env.ELECTRON_RUN_AS_NODE
  env[CHILD_MARKER] = '1'
  const child = spawn(binary, [SCRIPT_FILE, ...process.argv.slice(2)], {
    cwd: ROOT,
    env,
    stdio: 'inherit',
    windowsHide: false
  })
  child.on('error', (error) => {
    console.error(`[campus:check] 启动 Electron 失败：${error.message}`)
    process.exit(1)
  })
  child.on('exit', (code, signal) => {
    if (signal) {
      console.error(`[campus:check] Electron 被信号 ${signal} 终止`)
      process.exit(1)
    }
    process.exit(typeof code === 'number' ? code : 1)
  })
}

function resolveElectronBinary() {
  try {
    const resolved = require('electron')
    if (typeof resolved === 'string' && existsSync(resolved)) return resolved
  } catch (error) {
    /* 继续用下面的兜底路径 */
  }
  const dist = path.join(ROOT, 'node_modules', 'electron', 'dist')
  const candidates =
    process.platform === 'win32'
      ? [path.join(dist, 'electron.exe')]
      : process.platform === 'darwin'
        ? [path.join(dist, 'Electron.app', 'Contents', 'MacOS', 'Electron')]
        : [path.join(dist, 'electron')]
  for (const candidate of candidates) {
    if (existsSync(candidate)) return candidate
  }
  return ''
}

// ---------------------------------------------------------------------------
// 真正的检查：Electron 主进程 + 隐藏窗口 + 本地 http 夹具
// ---------------------------------------------------------------------------

async function runInElectronMain() {
  const { app, BrowserWindow } = require('electron')
  app.disableHardwareAcceleration()
  app.commandLine.appendSwitch('disable-http-cache')

  let exitCode = 1
  let server = null
  let win = null
  const watchdog = setTimeout(() => {
    console.error('[campus:check] 超时（60s）：Electron 检查未能完成')
    app.exit(1)
  }, 60000)

  try {
    await app.whenReady()
    const startedAt = Date.now()
    const bridgeSource = await readFile(BRIDGE_FILE, 'utf8')
    const bridgeBytes = Buffer.byteLength(bridgeSource, 'utf8')
    const bridgeLines = bridgeSource.replace(/\r?\n$/, '').split(/\r?\n/).length

    server = await startFixtureServer()
    const port = server.address().port

    win = new BrowserWindow({
      show: false,
      width: 1280,
      height: 900,
      webPreferences: {
        sandbox: false,
        contextIsolation: true,
        nodeIntegration: false,
        backgroundThrottling: false,
        spellcheck: false
      }
    })
    win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))

    const report = []
    let unitIssues = []

    for (let i = 0; i < SOURCES.length; i += 1) {
      const source = SOURCES[i]
      const fixture = path.join(FIXTURE_DIR, source.file)
      if (!existsSync(fixture)) {
        report.push({ source, payload: null, problems: [`夹具缺失：${path.relative(ROOT, fixture)}`] })
        continue
      }
      try {
        const payload = await collectSource(win, bridgeSource, source, port)
        const problems = validatePayload(source, payload)
        if (i === 0) unitIssues = validateUnit(payload.unit, port)
        report.push({ source, payload, problems })
      } catch (error) {
        report.push({ source, payload: null, problems: [`加载/注入失败：${errorText(error)}`] })
      }
    }

    printReport({ report, unitIssues, bridgeBytes, bridgeLines, port, elapsedMs: Date.now() - startedAt })
    const passed = report.filter((item) => item.problems.length === 0).length
    exitCode = passed === SOURCES.length && unitIssues.length === 0 ? 0 : 1
  } catch (error) {
    console.error(`[campus:check] 检查过程异常：${errorText(error)}`)
    exitCode = 1
  } finally {
    clearTimeout(watchdog)
    try {
      if (win) win.destroy()
    } catch (error) {
      /* ignore */
    }
    if (server) {
      try {
        server.closeAllConnections?.()
      } catch (error) {
        /* ignore */
      }
      await new Promise((resolve) => server.close(() => resolve()))
    }
    app.exit(exitCode)
  }
}

function startFixtureServer() {
  const server = createServer(async (request, response) => {
    const requested = (request.url || '/').split('?')[0]
    const name = path.basename(decodeURIComponent(requested))
    if (!/^[a-z0-9-]+\.html$/i.test(name)) {
      response.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' })
      response.end('not found')
      return
    }
    try {
      const body = await readFile(path.join(FIXTURE_DIR, name))
      response.writeHead(200, {
        'content-type': 'text/html; charset=utf-8',
        'cache-control': 'no-store'
      })
      response.end(body)
    } catch (error) {
      response.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' })
      response.end(`missing fixture: ${name}`)
    }
  })
  return new Promise((resolve, reject) => {
    server.once('error', reject)
    server.listen(0, '127.0.0.1', () => resolve(server))
  })
}

async function collectSource(win, bridgeSource, source, port) {
  await win.loadURL(`http://127.0.0.1:${port}/${source.file}`)
  await win.webContents.executeJavaScript(bridgeSource, true)
  const raw = await win.webContents.executeJavaScript(PAGE_SCRIPT, true)
  const payload = JSON.parse(String(raw))
  if (payload && payload.error) throw new Error(payload.error)
  return payload
}

// ---------------------------------------------------------------------------
// 断言
// ---------------------------------------------------------------------------

function validatePayload(source, payload) {
  const problems = []
  if (payload.version !== EXPECTED_VERSION) {
    problems.push(`bridge 版本应为 ${EXPECTED_VERSION}，实际 ${JSON.stringify(payload.version)}`)
  }
  if (payload.extraction !== 'dom') {
    problems.push(`extraction 应为 'dom'，实际 ${JSON.stringify(payload.extraction)}`)
  }
  if (payload.count !== 2) {
    problems.push(`应提取到 2 条记录，实际 ${payload.count} 条`)
  }
  if (!Array.isArray(payload.records) || payload.records.length === 0) {
    problems.push('records 为空')
    return problems
  }
  problems.push(...validateProbe(payload.probe, payload))
  payload.records.forEach((entry, index) => {
    problems.push(...validateRecord(source, entry, index))
  })
  const first = payload.records[0].record
  if (!first.venue.includes(source.venue)) {
    problems.push(`第 1 条出处应包含 "${source.venue}"，实际 ${JSON.stringify(first.venue)}`)
  }
  if (first.year !== source.year) {
    problems.push(`第 1 条年份应为 ${source.year}，实际 ${JSON.stringify(first.year)}`)
  }
  if (source.deduped && first.authors.length !== 2) {
    // 夹具里同名作者写了两次：归一化去重后必须只剩 2 位。
    problems.push(`第 1 条作者去重后应为 2 位，实际 ${JSON.stringify(first.authors)}`)
  }
  return problems
}

function validateProbe(probe, payload) {
  if (!probe) return ['probe() 未返回结果']
  const problems = []
  if (probe.url !== payload.url) problems.push('probe().url 与 extract().url 不一致')
  if (probe.titleType !== 'string') problems.push('probe().title 不是字符串')
  if (probe.loginWallType !== 'boolean') problems.push('probe().loginWall 不是布尔值')
  if (probe.captchaType !== 'boolean') problems.push('probe().captcha 不是布尔值')
  if (probe.formsIsArray !== true) problems.push('probe().forms 不是数组')
  if (probe.candidatesIsArray !== true) problems.push('probe().candidates 不是数组')
  if (!(probe.textLength > 0)) problems.push('probe().text 为空')
  return problems
}

function validateRecord(source, entry, index) {
  const problems = []
  const where = `${source.id} 第${index + 1}条`
  const record = entry && entry.record
  if (!entry || !entry.idempotent) {
    problems.push(`${where} 未经过 normalizeRecord（再次归一化结果与输出不一致）`)
  }
  if (!record || typeof record !== 'object') {
    problems.push(`${where} 不是对象`)
    return problems
  }

  const keys = Object.keys(record).sort().join(',')
  if (keys !== RECORD_FIELDS.slice().sort().join(',')) {
    problems.push(`${where} 字段集合异常：[${keys}]`)
  }

  if (typeof record.title !== 'string' || record.title.length === 0) {
    problems.push(`${where} title 为空`)
  } else {
    if (/\s{2,}/.test(record.title)) problems.push(`${where} title 空白未压缩：${JSON.stringify(record.title)}`)
    if (record.title !== record.title.trim()) problems.push(`${where} title 首尾有空白`)
    if (record.title.length > 400) problems.push(`${where} title 超过 400 字符`)
  }

  if (!Array.isArray(record.authors) || record.authors.length === 0) {
    problems.push(`${where} authors 为空`)
  } else {
    const seen = new Set()
    for (const author of record.authors) {
      if (typeof author !== 'string' || author.length === 0) problems.push(`${where} authors 含空项`)
      else if (author !== author.trim()) problems.push(`${where} 作者首尾有空白：${JSON.stringify(author)}`)
      else {
        const key = author.toLowerCase()
        if (seen.has(key)) problems.push(`${where} 作者重复：${author}`)
        seen.add(key)
      }
    }
  }

  if (!Number.isInteger(record.year)) {
    problems.push(`${where} year 必须是整数，实际 ${JSON.stringify(record.year)}`)
  } else if (record.year < 1900 || record.year > 2100) {
    problems.push(`${where} year 超出合理范围：${record.year}`)
  }

  if (typeof record.venue !== 'string' || record.venue.length === 0) {
    problems.push(`${where} venue 为空`)
  } else {
    if (/(?:Year|Volume|Issue|Pages|DOI)\s*:/i.test(record.venue)) {
      problems.push(`${where} venue 混进了卷期页码：${JSON.stringify(record.venue)}`)
    }
    if (record.venue !== record.venue.trim()) problems.push(`${where} venue 首尾有空白`)
  }

  if (typeof record.doi !== 'string') {
    problems.push(`${where} doi 必须是字符串`)
  } else if (record.doi !== '') {
    if (!/^10\.\d{4,9}\/\S+$/.test(record.doi)) problems.push(`${where} doi 格式不对：${JSON.stringify(record.doi)}`)
    if (/[A-Z]/.test(record.doi)) problems.push(`${where} doi 未转小写：${record.doi}`)
    if (/[.,;:]$/.test(record.doi)) problems.push(`${where} doi 尾部仍有标点：${record.doi}`)
  }

  if (typeof record.abstract !== 'string') problems.push(`${where} abstract 必须是字符串`)

  if (typeof record.url !== 'string') {
    problems.push(`${where} url 必须是字符串`)
  } else if (record.url === '') {
    problems.push(`${where} url 为空`)
  } else if (!/^https?:\/\//i.test(record.url)) {
    problems.push(`${where} url 不是绝对 http(s) 地址：${JSON.stringify(record.url)}`)
  }

  return problems
}

function validateUnit(unit, port) {
  const problems = []
  const expect = (condition, message) => {
    if (!condition) problems.push(`normalizeRecord：${message}`)
  }
  if (!unit || !unit.dirty) return ['normalizeRecord：边界用例没有返回结果']

  const dirty = unit.dirty
  expect(dirty.title === '深度 学习', `标题空白未压缩，得到 ${JSON.stringify(dirty.title)}`)
  expect(
    Array.isArray(dirty.authors) &&
      dirty.authors.length === 2 &&
      dirty.authors[0] === '张三' &&
      dirty.authors[1] === 'Li Si',
    `作者未去空/去重，得到 ${JSON.stringify(dirty.authors)}`
  )
  expect(dirty.year === 2024, `"2024年" 未归一化为整数，得到 ${JSON.stringify(dirty.year)}`)
  expect(dirty.venue === '计算机学报', `出处未 trim，得到 ${JSON.stringify(dirty.venue)}`)
  expect(dirty.doi === '10.1145/abc.123', `DOI 未小写/去尾标点，得到 ${JSON.stringify(dirty.doi)}`)
  expect(
    dirty.url === `http://127.0.0.1:${port}/paper/1`,
    `相对 URL 未转绝对地址，得到 ${JSON.stringify(dirty.url)}`
  )

  expect(unit.missing && unit.missing.year === 0, `无效年份应归一化为 0，得到 ${JSON.stringify(unit.missing && unit.missing.year)}`)
  expect(
    unit.empty &&
      unit.empty.title === '' &&
      unit.empty.year === 0 &&
      Array.isArray(unit.empty.authors) &&
      unit.empty.authors.length === 0,
    '传入 null 时应返回全空字段且不抛错'
  )
  expect(unit.unsafe && unit.unsafe.url === '', `javascript: URL 应被丢弃，得到 ${JSON.stringify(unit.unsafe && unit.unsafe.url)}`)

  return problems
}

// ---------------------------------------------------------------------------
// 输出
// ---------------------------------------------------------------------------

function printReport({ report, unitIssues, bridgeBytes, bridgeLines, port, elapsedMs }) {
  const versions = process.versions
  console.log('')
  console.log(`campus-page 逐来源检查 · ${EXPECTED_VERSION}`)
  console.log(
    `  bridge  ${path.relative(ROOT, BRIDGE_FILE)}  ${bridgeBytes} B / ${bridgeLines} 行` +
      `    Electron ${versions.electron || '?'} / Chromium ${versions.chrome || '?'}`
  )
  console.log(`  fixtures ${path.relative(ROOT, FIXTURE_DIR)}/*.html  服务 127.0.0.1:${port}`)
  console.log('')

  report.forEach((item, index) => {
    const tag = `[${index + 1}/${SOURCES.length}]`
    const name = item.source.id.padEnd(14)
    if (item.problems.length > 0) {
      console.log(`${tag} ${name} FAIL`)
      for (const problem of item.problems) console.log(`        ✗ ${problem}`)
      if (item.payload) printDetails(item.payload)
      return
    }
    console.log(`${tag} ${name} PASS  ${summary(item.payload)}`)
    printDetails(item.payload)
  })

  const passed = report.filter((item) => item.problems.length === 0).length
  console.log('')
  if (unitIssues.length > 0) {
    console.log('normalizeRecord 边界用例 FAIL')
    for (const problem of unitIssues) console.log(`  ✗ ${problem}`)
  } else {
    console.log('normalizeRecord 边界用例 PASS（脏输入 / 缺字段 / null / javascript: URL）')
  }
  console.log(`用时 ${(elapsedMs / 1000).toFixed(2)}s`)
  console.log(`${passed}/${SOURCES.length} PASS`)
  if (passed !== SOURCES.length || unitIssues.length > 0) {
    console.log('提示：逐条 ✗ 说明了失败原因；夹具在 platforms/shared/campus-fixtures/。')
  }
}

function summary(payload) {
  const records = payload.records.map((entry) => entry.record)
  const years = records.map((record) => record.year).join(',')
  const authors = records.map((record) => record.authors.length).join(',')
  return `${payload.count} 条 | year=${years} | authors=${authors}`
}

function printDetails(payload) {
  const records = payload.records.map((entry) => entry.record)
  for (const record of records) {
    console.log(
      `        ${record.year} | ${record.venue} | ${record.doi || '（无 DOI）'} | ${record.authors.join('、')}`
    )
    console.log(`        "${record.title}"`)
    console.log(`        ${record.url}`)
  }
}

function errorText(error) {
  if (error && typeof error === 'object' && 'message' in error) return String(error.message)
  return String(error)
}
