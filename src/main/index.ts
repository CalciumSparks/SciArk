import { app, BrowserWindow, Menu, Tray, nativeImage, dialog, shell, session } from 'electron'
import { join, dirname } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { appendFileSync, closeSync, mkdirSync, openSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs'
import { AIService } from './ai'
import { ProjectStore } from './projectStore'
import { SettingsStore } from './settings'
import { LiteratureService } from './literature'
import { LiteratureSmartService } from './literatureSmart'
import { EvolutionService } from './evolution'
import { CampusBrowser } from './campus'
import { CampusArticleImporter } from './campusImport'
import { CampusSearchService } from './campusSearch'
import { CampusRegistryService } from './campusRegistry'
import { CampusPageProbeService } from './campusPageProbe'
import { ExternalAppsService } from './externalApps'
import { UsageLedger } from './usage'
import { AnnotationsService } from './annotations'
import { JobService } from './jobs'
import { PiKernel } from './piAgent'
import { RagService } from './rag'
import { RunService } from './runs'
import { CapabilityRegistry } from './capabilities'
import { ClusterService } from './cluster'
import { ManuscriptService } from './manuscript'
import { LongformService } from './longform'
import { LatexPreviewService } from './latexPreview'
import { ZoteroService } from './zotero'
import { currentLan, registerIpc } from './ipc'
import type { SciArkDB } from './db'
import { IPC } from '../shared/ipc'

app.setName('SciArk')

function writeStartupLog(message: string): void {
  try {
    const dir = app.getPath('userData')
    mkdirSync(dir, { recursive: true })
    appendFileSync(join(dir, 'startup.log'), `[${new Date().toISOString()}] ${message}\n`, 'utf8')
  } catch {
    // diagnostics must never prevent startup
  }
}

writeStartupLog(`main module loaded; packaged=${app.isPackaged}; electron=${process.versions.electron}; node=${process.versions.node}`)
process.on('uncaughtException', (error) => {
  writeStartupLog(`uncaughtException: ${error.stack ?? error.message}`)
})
process.on('unhandledRejection', (reason) => {
  writeStartupLog(`unhandledRejection: ${String(reason)}`)
})

if (process.env.SCIARK_DEBUG_PORT) {
  app.commandLine.appendSwitch('remote-debugging-port', process.env.SCIARK_DEBUG_PORT)
}
if (process.platform === 'win32') app.setAppUserModelId('SciArk')
const gotLock = app.requestSingleInstanceLock()
writeStartupLog(`single instance lock=${gotLock}`)
if (!gotLock) {
  // 立即退出，避免第二个实例继续注册 whenReady 后再弹出窗口。
  app.exit(0)
  process.exit(0)
}

const rootDir = dirname(fileURLToPath(import.meta.url))
const preloadPath = join(rootDir, '../preload/index.cjs')
const campusPreloadPath = join(rootDir, '../preload/campus.cjs')
let mainWindow: Electron.BrowserWindow | null = null
let appDb: SciArkDB | null = null
let projectStore: ProjectStore | null = null
let settingsStore: SettingsStore | null = null
let aiService: AIService | null = null
let campus: CampusBrowser | null = null
let campusSearch: CampusSearchService | null = null
let campusRegistry: CampusRegistryService | null = null
let campusPageProbe: CampusPageProbeService | null = null
let piKernel: PiKernel | null = null
let tray: Electron.Tray | null = null
let quitting = false
let instanceLockPath: string | null = null
let creatingMainWindow = false
let trayHintShown = false

function acquireInstanceFileLock(): boolean {
  try {
    const dir = app.getPath('userData')
    mkdirSync(dir, { recursive: true })
    const path = join(dir, 'instance.lock')
    const write = (): void => {
      const fd = openSync(path, 'wx')
      writeFileSync(fd, String(process.pid), 'utf8')
      closeSync(fd)
      instanceLockPath = path
    }
    try {
      write()
      return true
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'EEXIST') return true
      try {
        const pid = Number(readFileSync(path, 'utf8').trim())
        if (Number.isFinite(pid) && pid > 0 && pid !== process.pid) {
          process.kill(pid, 0)
          writeStartupLog(`instance lock held by pid=${pid}; exiting duplicate`)
          return false
        }
      } catch {
        // stale lock: remove and retry
      }
      try {
        unlinkSync(path)
      } catch {
        // ignore
      }
      try {
        write()
        return true
      } catch {
        return false
      }
    }
  } catch (error) {
    writeStartupLog(`instance file lock error: ${(error as Error).message}`)
    return true
  }
}
function sendMenuAction(action: string): void {
  if (mainWindow && !mainWindow.isDestroyed()) mainWindow.webContents.send(IPC.appMenuEvent, action)
}

function buildMenu(): void {
  const isDev = !app.isPackaged
  const template: Electron.MenuItemConstructorOptions[] = [
    {
      label: '文件',
      submenu: [
        { label: '新建研究课题…', accelerator: 'CmdOrCtrl+N', click: () => sendMenuAction('new-project') },
        { label: '导入文献题录…', accelerator: 'CmdOrCtrl+I', click: () => sendMenuAction('import-papers') },
        { type: 'separator' },
        { label: '打开数据目录', click: () => void shell.openPath(app.getPath('userData')) },
        { type: 'separator' },
        { role: 'quit', label: '退出 SciArk' }
      ]
    },
    {
      label: '编辑',
      submenu: [
        { role: 'undo', label: '撤销' },
        { role: 'redo', label: '重做' },
        { type: 'separator' },
        { role: 'cut', label: '剪切' },
        { role: 'copy', label: '复制' },
        { role: 'paste', label: '粘贴' },
        { role: 'selectAll', label: '全选' }
      ]
    },
    {
      label: '视图',
      submenu: [
        { label: '命令面板', accelerator: 'CmdOrCtrl+K', click: () => sendMenuAction('command-palette') },
        { label: '帮助与快捷键', accelerator: 'F1', click: () => sendMenuAction('help') },
        { type: 'separator' },
        { role: 'reload', label: '重新载入界面' },
        { role: 'togglefullscreen', label: '全屏' },
        ...(isDev
          ? [
              { type: 'separator' as const },
              { role: 'toggleDevTools' as const, label: '开发者工具' }
            ]
          : [])
      ]
    },
    {
      label: '帮助',
      submenu: [
        { label: '查看使用指南', click: () => sendMenuAction('help') },
        { label: '校园通道与知网', click: () => sendMenuAction('campus') },
        { label: '文献数据来源说明', click: () => sendMenuAction('sources') },
        {
          label: '关于智研方舟',
          click: () => {
            if (!mainWindow) return
            void dialog.showMessageBox(mainWindow, {
              type: 'info',
              title: '关于智研方舟 SciArk',
              message: '智研方舟 SciArk',
              detail: `从文献到论文的本地优先科研工作台\n版本 ${app.getVersion()} · Electron ${process.versions.electron}\n\n数据与 API Key 保存在本机。AI 输出需要研究者核验。`,
              buttons: ['知道了']
            })
          }
        }
      ]
    }
  ]
  Menu.setApplicationMenu(Menu.buildFromTemplate(template))
}

function appIconPath(): string {
  return app.isPackaged ? join(process.resourcesPath, 'icon.ico') : join(app.getAppPath(), 'build', 'icon.ico')
}

function trayIconPath(): string {
  return app.isPackaged ? join(process.resourcesPath, 'icon.png') : join(app.getAppPath(), 'build', 'icon.png')
}

function showMainWindow(): void {
  if (!mainWindow || mainWindow.isDestroyed()) {
    mainWindow = createMainWindow()
    return
  }
  if (mainWindow.isMinimized()) mainWindow.restore()
  mainWindow.show()
  mainWindow.focus()
}

function createTray(): void {
  if (tray) return
  try {
    let image = nativeImage.createFromPath(trayIconPath())
    if (image.isEmpty()) {
      writeStartupLog(`tray icon missing: ${trayIconPath()}`)
      image = nativeImage.createEmpty()
    }
    if (process.platform === 'win32') {
      image = image.resize({ width: 16, height: 16, quality: 'best' })
    }
    tray = new Tray(image)
    tray.setToolTip('智研方舟 SciArk · 后台运行中')
    const menu = Menu.buildFromTemplate([
      { label: '显示研究工作台', click: () => showMainWindow() },
      {
        label: '隐藏到托盘',
        click: () => {
          if (mainWindow && !mainWindow.isDestroyed()) mainWindow.hide()
        }
      },
      { type: 'separator' },
      {
        label: '新建研究课题',
        click: () => {
          showMainWindow()
          sendMenuAction('new-project')
        }
      },
      {
        label: '打开数据目录',
        click: () => {
          void shell.openPath(app.getPath('userData'))
        }
      },
      { type: 'separator' },
      { label: '退出 SciArk', click: () => app.quit() }
    ])
    tray.setContextMenu(menu)
    tray.on('double-click', () => showMainWindow())
    writeStartupLog('tray ready')
  } catch (error) {
    writeStartupLog(`tray error: ${(error as Error).message}`)
  }
}

let closePromptOpen = false

function runningTaskLines(): string[] {
  try {
    const project = projectStore?.currentProject()
    if (!project || !appDb) return []
    const lines: string[] = []
    const jobs = appDb.listJobs(project.id).filter((job) => job.status === 'queued' || job.status === 'running')
    if (jobs.length) lines.push(`计算任务 ${jobs.length} 个（${jobs.slice(0, 2).map((job) => job.title).join('、')}${jobs.length > 2 ? '…' : ''}）`)
    const runs = appDb.listRuns(project.id).filter((run) => run.status === 'queued' || run.status === 'running')
    if (runs.length) lines.push(`深度研究运行 ${runs.length} 个`)
    const sessions = appDb.listAgentSessions(project.id).filter((session) => session.status === 'running')
    if (sessions.length) lines.push(`研究代理会话 ${sessions.length} 个`)
    return lines
  } catch {
    return []
  }
}

function hideToTray(win: Electron.BrowserWindow): void {
  if (!tray || win.isDestroyed()) return
  win.hide()
  if (process.platform === 'win32' && !trayHintShown) {
    trayHintShown = true
    tray.displayBalloon({
      title: 'SciArk 仍在后台运行',
      content: '窗口已收进托盘；右键托盘图标可以退出。',
      iconType: 'info'
    })
  }
}

async function promptWindowClose(win: Electron.BrowserWindow): Promise<void> {
  if (closePromptOpen) return
  closePromptOpen = true
  try {
    const current = settingsStore?.getAll()
    const action = current?.desktop.closeAction ?? 'ask'
    const tasks = runningTaskLines()
    const detail = tasks.length
      ? `仍有任务在运行：\n\n${tasks.map((line) => `· ${line}`).join('\n')}\n\n最小化到托盘会继续在后台执行；直接退出会中断这些任务（已生成的内容会保留）。`
      : '最小化到托盘后 SciArk 仍在后台运行，可随时从托盘恢复；直接退出会结束所有本地服务。'
    const result = await dialog.showMessageBox(win, {
      type: tasks.length ? 'warning' : 'question',
      title: tasks.length ? '还有任务在运行' : '关闭 SciArk',
      message: tasks.length ? '现在还有任务没有结束。' : '关闭窗口后要做什么？',
      detail,
      buttons: ['最小化到托盘', '退出 SciArk', '取消'],
      defaultId: 0,
      cancelId: 2,
      checkboxLabel: '不再提醒，并记住这次选择',
      checkboxChecked: false,
      noLink: true
    })
    if (result.response === 2) return
    if (result.checkboxChecked && settingsStore) {
      settingsStore.update({
        desktop: { closeAction: result.response === 0 ? 'tray' : 'quit', skipClosePrompt: true }
      })
    }
    if (result.response === 0) {
      hideToTray(win)
    } else {
      quitting = true
      app.quit()
    }
  } finally {
    closePromptOpen = false
  }
}

function requestWindowClose(win: Electron.BrowserWindow): void {
  const current = settingsStore?.getAll()
  if (!current) return
  const tasks = runningTaskLines()
  const action = current.desktop.closeAction
  writeStartupLog(`window close requested; action=${action}; skip=${current.desktop.skipClosePrompt}; tasks=${tasks.length}`)
  if (action === 'ask' || (!current.desktop.skipClosePrompt && tasks.length > 0)) {
    void promptWindowClose(win)
    return
  }
  if (action === 'tray' && tray) {
    hideToTray(win)
    return
  }
  quitting = true
  app.quit()
}
function createMainWindow(): Electron.BrowserWindow {
  if (mainWindow && !mainWindow.isDestroyed()) {
    mainWindow.show()
    mainWindow.focus()
    return mainWindow
  }
  if (creatingMainWindow) throw new Error('主窗口正在创建，请稍候。')
  creatingMainWindow = true
  const win = new BrowserWindow({
    width: 1440,
    height: 900,
    minWidth: 1180,
    minHeight: 720,
    show: false,
    backgroundColor: '#F2EFE6',
    title: '智研方舟 SciArk',
    icon: appIconPath(),
    titleBarStyle: process.platform === 'win32' ? 'hidden' : 'default',
    ...(process.platform === 'win32'
      ? {
          titleBarOverlay: {
            color: '#14201B',
            symbolColor: '#F2EFE6',
            height: 38
          }
        }
      : {}),
    autoHideMenuBar: true,
    webPreferences: {
      preload: preloadPath,
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: true,
      devTools: true
    }
  })

  win.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https?:\/\//i.test(url)) void shell.openExternal(url)
    return { action: 'deny' }
  })
  win.webContents.on('will-navigate', (event, url) => {
    const current = win.webContents.getURL()
    if (url !== current) {
      event.preventDefault()
      if (/^https?:\/\//i.test(url)) void shell.openExternal(url)
    }
  })
  win.webContents.on('before-input-event', (event, input) => {
    if (input.type === 'keyDown' && input.key === 'F12' && !app.isPackaged) {
      win.webContents.toggleDevTools()
      event.preventDefault()
    }
  })

  win.webContents.on('render-process-gone', (_event, details) => {
    writeStartupLog(`renderer gone: ${JSON.stringify(details)}`)
  })
  win.webContents.on('did-fail-load', (_event, code, description, url) => {
    writeStartupLog(`did-fail-load ${code} ${description} ${url}`)
  })

  win.once('ready-to-show', () => win.show())
  win.on('close', (event) => {
    if (quitting) return
    if (!tray) {
      quitting = true
      app.quit()
      return
    }
    event.preventDefault()
    requestWindowClose(win)
  })
  win.on('closed', () => {
    mainWindow = null
  })
  win.on('unresponsive', () => {
    if (win.isDestroyed()) return
    void dialog.showMessageBox(win, {
      type: 'warning',
      title: '界面响应缓慢',
      message: 'SciArk 暂时没有响应。',
      detail: '可以等待几秒，或在任务管理器中结束进程后重新打开。你的数据已经落盘。',
      buttons: ['继续等待']
    })
  })

  const devUrl = process.env.ELECTRON_RENDERER_URL
  if (devUrl) {
    void win.loadURL(devUrl)
  } else {
    void win.loadURL(pathToFileURL(join(rootDir, '../renderer/index.html')).toString())
  }
  creatingMainWindow = false
  return win
}

app.whenReady().then(() => {
  writeStartupLog('app ready')
  if (!acquireInstanceFileLock()) {
    app.exit(0)
    return
  }
  // SCIARK_USER_DATA is the same test/CI override the headless server honours.
  const userData = process.env.SCIARK_USER_DATA?.trim() || app.getPath('userData')
  let db
  try {
    projectStore = new ProjectStore({
      userData,
      projectsDir: process.env.SCIARK_PROJECTS_DIR?.trim() || join(app.getPath('documents'), 'SciArk Projects')
    })
    db = projectStore.db
    appDb = db
    writeStartupLog('project store ready (per-project folders)')
  } catch (error) {
    writeStartupLog(`database error: ${(error as Error).stack ?? (error as Error).message}`)
    void dialog.showErrorBox('无法打开本地数据库', `${(error as Error).message}\n\n数据目录：${userData}`)
    app.quit()
    return
  }
  settingsStore = new SettingsStore({ dataDir: userData })
  const usageLedger = new UsageLedger(db, settingsStore)
  aiService = new AIService(settingsStore, usageLedger, () => projectStore?.currentProject()?.id ?? null)
  campusSearch = new CampusSearchService(settingsStore, aiService)
  campusRegistry = new CampusRegistryService(settingsStore)
  campusPageProbe = new CampusPageProbeService(settingsStore, aiService)
  const externalApps = new ExternalAppsService()
  const literature = new LiteratureService(settingsStore, campusSearch)
  const literatureSmart = new LiteratureSmartService(settingsStore, literature, aiService, campusSearch)
  const evolution = new EvolutionService(db, userData)
  const annotations = new AnnotationsService(db, projectStore, aiService)
  const broadcast = (channel: string, payload: unknown): void => {
    for (const win of BrowserWindow.getAllWindows()) {
      if (!win.isDestroyed()) win.webContents.send(channel, payload)
    }
  }
  const jobs = new JobService(db, projectStore, settingsStore, (event) => broadcast(IPC.jobsEvent, event))
  const rag = new RagService(db, aiService)
  const runs = new RunService(db, projectStore, aiService, rag, (event) =>
    broadcast(IPC.runsEvent, event)
  )
  const cluster = new ClusterService(db, aiService)
  const manuscript = new ManuscriptService(db, aiService)
  const longform = new LongformService(db, aiService)
  const latexPreview = new LatexPreviewService()
  const capabilities = new CapabilityRegistry({
    db,
    projects: projectStore,
    settings: settingsStore,
    ai: aiService,
    literature,
    literatureSmart,
    rag,
    usage: usageLedger,
    jobs,
    runs,
    lan: currentLan,
    annotations,
    longform,
    campusSearch,
    campusRegistry,
    external: externalApps
  })
  piKernel = new PiKernel(db, projectStore, settingsStore, (event) => broadcast(IPC.agentEvent, event), {
    capabilities,
    cluster,
    manuscript
  })
  const zotero = new ZoteroService()
  buildMenu()
  mainWindow = createMainWindow()
  createTray()
  writeStartupLog('main window created')
  campus = new CampusBrowser(settingsStore, campusPreloadPath, mainWindow)
  campusSearch.setCampusBrowser(campus)
  campusPageProbe.setCampusBrowser(campus)
  const campusArticleImporter = new CampusArticleImporter(db, projectStore)
  campus.setArticleImportHandler((payload, page) => campusArticleImporter.import(payload, page))
  registerIpc({
    db,
    projects: projectStore,
    settings: settingsStore,
    ai: aiService,
    literature,
    evolution,
    campus,
    campusSearch,
    campusRegistry,
    campusPageProbe,
    longform,
    latexPreview,
    usage: usageLedger,
    annotations,
    jobs,
    agent: piKernel,
    rag,
    runs,
    zotero,
    capabilities,
    cluster,
    manuscript,
    getMainWindow: () => mainWindow,
    preloadPath,
    dataDir: userData,
    appVersion: app.getVersion()
  })
  writeStartupLog('ipc registered')

  session.defaultSession.setPermissionRequestHandler((_wc, permission, callback) => {
    callback(permission === 'geolocation')
  })
  session.defaultSession.setPermissionCheckHandler((_wc, permission) => permission === 'geolocation')
  app.on('activate', () => {
    showMainWindow()
  })
}).catch((error: Error) => {
  writeStartupLog(`whenReady failure: ${error.stack ?? error.message}`)
  void dialog.showErrorBox('智研方舟启动失败', `${error.message}\n\n诊断日志已写入数据目录。`)
  app.quit()
})

app.on('second-instance', (_event, argv) => {
  writeStartupLog('second-instance: ' + argv.join(' '))
  showMainWindow()
})

app.on('window-all-closed', () => {
  if (process.platform === 'darwin') return
  // 有托盘时关闭窗口只是隐藏；真正的退出由托盘菜单/应用菜单触发。
  if (tray && !quitting) return
  app.quit()
})

app.on('will-quit', () => {
  tray?.destroy()
  if (instanceLockPath) { try { unlinkSync(instanceLockPath) } catch { /* ignore */ } instanceLockPath = null }
  tray = null
})

app.on('before-quit', () => {
  if (quitting) return
  quitting = true
  aiService?.cancelAll()
  void piKernel?.disposeAll()
  campusSearch?.close()
  campus?.close()
  projectStore?.close()
})









