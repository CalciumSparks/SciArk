import { BrowserWindow, WebContentsView, session, shell } from 'electron'
import type { CampusArticleImportResult, CampusArticlePayload } from '../shared/campusArticle'
import { IPC } from '../shared/ipc'
import type { CampusState } from '../shared/types'
import type { CampusArticlePage } from './campusImport'
import type { SettingsStore } from './settings'

const TOOLBAR_HEIGHT = 76
const PARTITION = 'persist:sciark-campus'

function isHttpUrl(value: string): boolean {
  try {
    const url = new URL(value)
    return url.protocol === 'http:' || url.protocol === 'https:'
  } catch {
    return false
  }
}

function normalizeTarget(value: string): string {
  if (!isHttpUrl(value)) return ''
  return value
}

const EMPTY_PORTAL_HTML = `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8" />
<style>
  html,body{height:100%;margin:0;background:#f6f4ef;color:#20251f;font-family:"Microsoft YaHei UI","Noto Sans SC",system-ui,sans-serif;display:grid;place-items:center}
  .card{max-width:520px;padding:40px 44px;border:1px solid #d8d2c4;border-radius:12px;background:#fffdf8;box-shadow:0 18px 40px rgba(32,37,31,.08)}
  .eyebrow{font:10px/1 "Cascadia Mono",Consolas,monospace;letter-spacing:.18em;color:#8a8374}
  h1{font-size:24px;margin:14px 0 10px;font-weight:600}
  p{font-size:14px;line-height:1.75;color:#5d5a50;margin:0 0 10px}
  ol{font-size:13px;line-height:1.9;color:#5d5a50;padding-left:20px;margin:0}
  code{font-family:"Cascadia Mono",Consolas,monospace;font-size:12px;background:#eee9dc;padding:2px 6px;border-radius:4px}
</style></head><body><div class="card">
  <div class="eyebrow">CAMPUS PORTAL / 校园门户</div>
  <h1>先填写你所在学校的校园门户</h1>
  <p>SciArk 不再预置任何学校地址。请在「设置 → 校园通道」填写 WebVPN 或图书馆门户地址，再打开这个窗口登录。</p>
  <ol><li>打开设置，填写校园门户地址</li><li>回到校园通道，重新点击「校园门户」</li><li>登录后从学校数据库列表进入已购资源</li></ol>
  <p style="margin-top:16px">校园门户示例：<code>https://webvpn.example.edu.cn/</code></p>
</div></body></html>`

function escapeHtml(text: string): string {
  return text.replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c] ?? c)
}

/**
 * Runs inside the campus page. Keep it dependency-free: executeJavaScript has
 * no access to the app's shared modules.
 */
const EXTRACT_ARTICLE_FN = String.raw`function sciarkExtractArticle() {
  const readMeta = (names) => {
    for (const name of names) {
      const node = document.querySelector('meta[name="' + name + '"], meta[property="' + name + '"]');
      const content = node && node.getAttribute('content');
      if (content && content.trim()) return content.trim();
    }
    return '';
  };
  const text = (selector) => {
    const node = document.querySelector(selector);
    return node ? (node.innerText || node.textContent || '').trim() : '';
  };
  const citationTitle = readMeta(['citation_title', 'dc.title']);
  const ogTitle = readMeta(['og:title', 'twitter:title']);
  const h1 = text('h1');
  const pageTitle = document.title || '';
  let title = citationTitle || ogTitle || h1 || pageTitle;
  title = title.replace(/\s+/g, ' ').trim();
  const doiMeta = readMeta(['citation_doi', 'dc.identifier', 'dc.identifier.doi', 'prism.doi']);
  const doiLink = document.querySelector('a[href*="doi.org/10."]');
  const doiText = doiMeta || (doiLink ? doiLink.href : '');
  const doiMatch = String(doiText).match(/10\.\d{4,9}\/[-._;()/:A-Z0-9]+/i);
  const authors = [];
  for (const node of document.querySelectorAll('meta[name="citation_author"], meta[name="dc.creator"], meta[name="citation_authors"]')) {
    const content = node.getAttribute('content');
    if (!content) continue;
    for (const name of content.split(/\s*;\s*/)) {
      const clean = name.trim();
      if (clean && authors.indexOf(clean) === -1) authors.push(clean);
    }
  }
  if (!authors.length) {
    const authorText = text('.authors, .author-list, .contributors, [class*="author"]');
    for (const name of authorText.split(/\s*;\s*|\s+and\s+/i)) {
      const clean = name.replace(/\s+/g, ' ').trim();
      if (clean && clean.length < 200 && authors.indexOf(clean) === -1) authors.push(clean);
    }
  }
  const venue = readMeta(['citation_journal_title', 'citation_conference_title', 'dc.source', 'prism.publicationName']);
  const dateText = readMeta(['citation_publication_date', 'citation_date', 'citation_online_date', 'dc.date', 'article:published_time']);
  const yearMatch = String(dateText).match(/(?:18|19|20|21)\d{2}/);
  const abstract = readMeta(['citation_abstract', 'dc.description', 'description', 'og:description']) ||
    text('.abstract, #abstract, .abstract-content, [class*="abstract"]');
  const canonical = document.querySelector('link[rel="canonical"]');
  const url = canonical && canonical.href ? canonical.href : location.href;
  const ogType = String(readMeta(['og:type'])).toLowerCase();
  const path = location.pathname.toLowerCase();
  const looksArticle = Boolean(doiMatch) || Boolean(citationTitle) ||
    ogType === 'article' || /(article|abs|full|doi|record|detail|document|paper|chapter|book|view)/.test(path);
  if (!looksArticle || !title) return null;
  return {
    title,
    authors,
    year: yearMatch ? Number(yearMatch[0]) : null,
    venue,
    doi: doiMatch ? doiMatch[0].replace(/[.,;)\]}]+$/, '') : null,
    abstract,
    url,
    pageTitle,
    pageUrl: location.href
  };
}`

const INJECT_ARTICLE_BUTTON = String.raw`(() => {
  const old = document.getElementById('sciark-import-article');
  if (old) old.remove();
  const extract = ${EXTRACT_ARTICLE_FN};
  const article = extract();
  if (!article) return;
  const button = document.createElement('button');
  button.id = 'sciark-import-article';
  button.type = 'button';
  button.title = '把当前论文题录收入当前 SciArk 课题';
  button.setAttribute('aria-label', '导入当前论文到 SciArk');
  button.textContent = '导入 SciArk';
  Object.assign(button.style, {
    position: 'fixed', right: '18px', bottom: '18px', zIndex: '2147483647',
    padding: '9px 14px', border: '1px solid #2f6f5e', borderRadius: '7px',
    background: '#f7f4e9', color: '#1f3d34', font: '600 13px/1 "Microsoft YaHei UI", system-ui, sans-serif',
    boxShadow: '0 8px 24px rgba(20,32,27,.28)', cursor: 'pointer'
  });
  let timer = 0;
  const toast = (message, bad) => {
    let el = document.getElementById('sciark-import-toast');
    if (!el) {
      el = document.createElement('div');
      el.id = 'sciark-import-toast';
      Object.assign(el.style, {
        position: 'fixed', right: '18px', bottom: '62px', zIndex: '2147483647',
        maxWidth: '360px', padding: '9px 12px', borderRadius: '6px',
        background: '#14201b', color: '#f2efe6', font: '12px/1.6 "Microsoft YaHei UI", system-ui, sans-serif',
        boxShadow: '0 8px 24px rgba(20,32,27,.28)'
      });
      document.documentElement.appendChild(el);
    }
    el.textContent = message;
    el.style.background = bad ? '#6d2e24' : '#14201b';
    clearTimeout(timer);
    timer = setTimeout(() => { if (el && el.parentNode) el.parentNode.removeChild(el); }, 7000);
  };
  button.onclick = () => {
    const current = extract();
    if (!current) { toast('没有识别到论文题录，请打开论文详情页。', true); return; }
    button.disabled = true;
    button.textContent = '正在导入…';
    const payload = encodeURIComponent(JSON.stringify(current));
    window.location.href = 'sciark-import://article?data=' + payload;
    setTimeout(() => {
      if (!button.isConnected) return;
      button.disabled = false;
      button.textContent = '导入 SciArk';
    }, 5000);
  };
  document.documentElement.appendChild(button);
})()`

const PAGE_TOAST_FN = String.raw`function sciarkShowToast(message, bad) {
  let el = document.getElementById('sciark-import-toast');
  if (!el) {
    el = document.createElement('div');
    el.id = 'sciark-import-toast';
    Object.assign(el.style, {
      position: 'fixed', right: '18px', bottom: '62px', zIndex: '2147483647',
      maxWidth: '360px', padding: '9px 12px', borderRadius: '6px',
      background: '#14201b', color: '#f2efe6', font: '12px/1.6 "Microsoft YaHei UI", system-ui, sans-serif',
      boxShadow: '0 8px 24px rgba(20,32,27,.28)'
    });
    document.documentElement.appendChild(el);
  }
  el.textContent = message;
  el.style.background = bad ? '#6d2e24' : '#14201b';
  clearTimeout(el.__sciarkTimer);
  el.__sciarkTimer = setTimeout(() => { if (el.parentNode) el.parentNode.removeChild(el); }, 7000);
}`

function toolbarHtml(vpnHome: string, preloadUrl: string): string {
  const safeHome = escapeHtml(vpnHome)
  return `<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline';" />
<title>SciArk 校园通道</title>
<style>
  :root { color-scheme: dark; }
  * { box-sizing: border-box; }
  html, body { margin: 0; height: 100%; background: #14201b; color: #f2efe6; font-family: "Microsoft YaHei UI", "Noto Sans SC", system-ui, sans-serif; overflow: hidden; }
  .bar { height: ${TOOLBAR_HEIGHT}px; display: grid; grid-template-columns: 195px 1fr auto; grid-template-rows: 44px 32px; border-bottom: 1px solid rgba(242,239,230,.16); -webkit-app-region: drag; }
  .brand { display: flex; align-items: center; gap: 10px; padding: 0 14px; grid-row: 1 / 3; border-right: 1px solid rgba(242,239,230,.12); }
  .mark { width: 30px; height: 30px; border: 1px solid rgba(217,237,114,.75); border-radius: 50%; display: grid; place-items: center; color: #d9ed72; font-family: "Microsoft YaHei UI", "Noto Sans SC", system-ui, sans-serif; font-size: 15px; }
  .brand strong { display: block; font-size: 12px; font-weight: 600; letter-spacing: .08em; }
  .brand small { display: block; color: #9fae9f; font-size: 10px; margin-top: 2px; letter-spacing: .06em; }
  .nav { display: flex; align-items: center; gap: 4px; padding: 6px 12px 2px; -webkit-app-region: no-drag; }
  button { appearance: none; border: 1px solid transparent; background: transparent; color: #d6ddd3; font: inherit; font-size: 12px; height: 28px; padding: 0 9px; border-radius: 5px; cursor: pointer; }
  button:hover { background: rgba(242,239,230,.08); border-color: rgba(242,239,230,.14); }
  button:active { transform: translateY(1px); }
  button:disabled { opacity: .35; cursor: default; transform: none; }
  button.primary { border-color: rgba(217,237,114,.4); color: #d9ed72; }
  .urlbox { grid-column: 2; grid-row: 2; margin: 0 12px 5px; border: 1px solid rgba(242,239,230,.14); height: 24px; border-radius: 4px; display: flex; align-items: center; gap: 8px; padding: 0 9px; min-width: 0; background: rgba(0,0,0,.14); }
  .dot { width: 6px; height: 6px; border-radius: 50%; background: #d9ed72; flex: 0 0 auto; }
  .dot.loading { animation: pulse 1.1s ease-in-out infinite; }
  .dot.error { background: #d36c56; }
  @keyframes pulse { 50% { opacity: .25; transform: scale(.75); } }
  .url { color: #b9c4b9; font-family: "Cascadia Mono", Consolas, monospace; font-size: 10.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .guide { grid-column: 3; grid-row: 1 / 3; display: flex; align-items: center; gap: 8px; padding: 0 16px; color: #9fae9f; font-size: 10.5px; border-left: 1px solid rgba(242,239,230,.12); -webkit-app-region: no-drag; white-space: nowrap; }
  .guide b { color: #f2efe6; font-weight: 500; }
  .hint { height: 22px; padding: 0 5px; color: #9fae9f; font-size: 10.5px; border-color: transparent; }
  .hint:hover { color: #f2efe6; background: rgba(242,239,230,.08); border-color: rgba(242,239,230,.14); }
  .campus-toast { max-width: 300px; color: #d9ed72; font-size: 10.5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .campus-toast.warn { color: #e2a08f; }
  .sep { width: 1px; height: 18px; background: rgba(242,239,230,.14); margin: 0 3px; }
  .right-actions { display: flex; gap: 4px; margin-left: auto; }
  .status-row { display: flex; align-items: center; gap: 8px; }
  .title { color: #f2efe6; font-size: 11px; white-space: nowrap; max-width: 380px; overflow: hidden; text-overflow: ellipsis; }
  .home-note { color: #7f9185; font-size: 9.5px; }
  .error { color: #e2a08f; font-size: 10px; }
</style>
</head>
<body>
  <div class="bar">
    <div class="brand">
      <div class="mark">SA</div>
      <div><strong>校园通道</strong><small>CAMPUS · WEBVPN</small></div>
    </div>
    <div class="nav">
      <button id="back" title="后退（Alt+←）">← 后退</button>
      <button id="forward" title="前进（Alt+→）">前进 →</button>
      <button id="reload" title="刷新（Ctrl+R）">刷新</button>
      <div class="sep"></div>
      <button id="home" class="primary" title="打开校园门户">校园门户</button>
      <button id="cnki" title="尝试打开中国知网">知网</button>
      <div class="right-actions">
        <button id="external" title="在系统浏览器打开当前页">↗ 外部浏览器</button>
      </div>
    </div>
    <div class="urlbox">
      <span id="dot" class="dot"></span>
      <span id="url" class="url">${safeHome}</span>
      <span id="title" class="title"></span>
    </div>
    <div class="guide">
      <button class="hint" id="hintLogin"><b>登录</b> 校园门户</button><span class="sep"></span>
      <button class="hint" id="hintCnki">进入知网检索</button><span class="sep"></span>
      <button class="hint" id="hintImportCurrent"><b>导入本篇</b></button><span class="sep"></span>
      <button class="hint" id="hintRis">导出 RIS</button><span class="sep"></span>
      <button class="hint" id="hintImport"><b>回 SciArk 导入</b></button>
      <span id="campus-toast" class="campus-toast" role="status"></span>
    </div>
  </div>
  <script>
    const $ = (id) => document.getElementById(id);
    const state = { canGoBack: false, canGoForward: false, loading: true };
    function apply(next) {
      Object.assign(state, next || {});
      $('back').disabled = !state.canGoBack;
      $('forward').disabled = !state.canGoForward;
      $('dot').className = 'dot' + (state.error ? ' error' : state.loading ? ' loading' : '');
      if (state.url) $('url').textContent = state.url;
      $('title').textContent = state.error || state.title || '';
      $('title').className = state.error ? 'error' : 'title';
    }
    $('back').onclick = () => window.campusBridge.back();
    $('forward').onclick = () => window.campusBridge.forward();
    $('reload').onclick = () => window.campusBridge.reload();
    $('home').onclick = () => window.campusBridge.home();
    $('cnki').onclick = () => window.campusBridge.cnki();
    $('external').onclick = () => window.campusBridge.openExternal();
    let toastTimer = 0;
    function notice(message, tone) {
      const el = $('campus-toast');
      el.textContent = message || '';
      el.className = 'campus-toast' + (tone ? ' ' + tone : '');
      clearTimeout(toastTimer);
      toastTimer = setTimeout(() => { el.textContent = ''; el.className = 'campus-toast'; }, 6000);
    }
    $('hintLogin').onclick = () => window.campusBridge.home();
    $('hintCnki').onclick = () => window.campusBridge.cnki();
    $('hintImportCurrent').onclick = async () => {
      try {
        const result = await window.campusBridge.importCurrent();
        notice(result && result.message, result && result.ok ? '' : 'warn');
      } catch (error) { notice('导入失败：' + (error && error.message ? error.message : error), 'warn'); }
    };
    $('hintRis').onclick = async () => {
      try {
        const result = await window.campusBridge.exportRis();
        notice(result && result.message, result && result.ok ? '' : 'warn');
      } catch (error) { notice('导出 RIS 失败：' + (error && error.message ? error.message : error), 'warn'); }
    };
    $('hintImport').onclick = async () => {
      try {
        const ok = await window.campusBridge.backToImport();
        if (!ok) notice('主窗口不可用，请从 SciArk 文献雷达手动导入。', 'warn');
      } catch (error) { notice('无法返回 SciArk：' + (error && error.message ? error.message : error), 'warn'); }
    };
    document.addEventListener('keydown', (event) => {
      if (event.altKey && event.key === 'ArrowLeft') window.campusBridge.back();
      if (event.altKey && event.key === 'ArrowRight') window.campusBridge.forward();
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'r') { event.preventDefault(); window.campusBridge.reload(); }
    });
    window.campusBridge.onState(apply);
    window.campusBridge.getState().then((s) => s && apply(s));
  </script>
</body>
</html>`
}

export class CampusBrowser {
  private win: Electron.BrowserWindow | null = null
  private view: Electron.WebContentsView | null = null
  private state: CampusState | null = null
  private homeUrl: string
  private preloadPath: string
  private parent: Electron.BrowserWindow | null
  private settings: SettingsStore
  private closedHandler: (() => void) | null = null
  private articleImporter:
    | ((payload: CampusArticlePayload | null, page: CampusArticlePage) => Promise<CampusArticleImportResult>)
    | null = null

  constructor(settings: SettingsStore, preloadPath: string, parent: Electron.BrowserWindow | null) {
    this.settings = settings
    this.preloadPath = preloadPath
    this.parent = parent
    this.homeUrl = normalizeTarget(settings.getAll().campus.vpnUrl)
  }

  setArticleImportHandler(
    handler: (payload: CampusArticlePayload | null, page: CampusArticlePage) => Promise<CampusArticleImportResult>
  ): void {
    this.articleImporter = handler
  }

  getState(): CampusState | null {
    return this.state
  }

  currentPage(): { url: string; title: string; loading: boolean } | null {
    const wc = this.view?.webContents
    if (!wc || wc.isDestroyed()) return null
    return {
      url: wc.getURL(),
      title: wc.getTitle(),
      loading: wc.isLoading()
    }
  }

  async executeInPage<T>(script: string): Promise<T | null> {
    const wc = this.view?.webContents
    if (!wc || wc.isDestroyed()) return null
    try {
      return (await wc.executeJavaScript(script, true)) as T
    } catch {
      return null
    }
  }

  async extractCurrentArticle(): Promise<CampusArticlePayload | null> {
    return this.executeInPage<CampusArticlePayload | null>(`(${EXTRACT_ARTICLE_FN})()`)
  }

  async importCurrentArticle(): Promise<CampusArticleImportResult> {
    const page = this.currentPage()
    if (!page) {
      return {
        ok: false,
        message: '校园窗口未打开，请先打开校园门户。',
        title: '',
        source: 'campus',
        added: false,
        duplicate: false
      }
    }
    const payload = await this.extractCurrentArticle()
    if (!payload) {
      const result: CampusArticleImportResult = {
        ok: false,
        message: '没有识别到论文题录。请打开论文详情页，再点“导入 SciArk”。',
        title: '',
        source: 'campus',
        added: false,
        duplicate: false
      }
      await this.showPageToast(result.message, true)
      return result
    }
    return this.runArticleImport(payload, page)
  }

  private async runArticleImport(
    payload: CampusArticlePayload,
    page: CampusArticlePage
  ): Promise<CampusArticleImportResult> {
    if (!this.articleImporter) {
      const result: CampusArticleImportResult = {
        ok: false,
        message: '当前运行方式不支持校园论文导入。',
        title: '',
        source: 'campus',
        added: false,
        duplicate: false
      }
      await this.showPageToast(result.message, true)
      return result
    }
    try {
      const result = await this.articleImporter(payload, page)
      await this.showPageToast(result.message, !result.ok)
      if (result.added && this.parent && !this.parent.isDestroyed()) {
        this.parent.webContents.send(IPC.appMenuEvent, 'campus-article-imported')
      }
      return result
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      const result: CampusArticleImportResult = {
        ok: false,
        message,
        title: '',
        source: 'campus',
        added: false,
        duplicate: false
      }
      await this.showPageToast(message, true)
      return result
    }
  }

  private async showPageToast(message: string, bad = false): Promise<void> {
    const wc = this.view?.webContents
    if (!wc || wc.isDestroyed()) return
    try {
      await wc.executeJavaScript(
        `(() => { ${PAGE_TOAST_FN}; sciarkShowToast(${JSON.stringify(message)}, ${bad ? 'true' : 'false'}); })()`,
        true
      )
    } catch {
      // A page may navigate away while the toast is being injected.
    }
  }

  private async installArticleImporter(): Promise<void> {
    const wc = this.view?.webContents
    if (!wc || wc.isDestroyed()) return
    try {
      await wc.executeJavaScript(INJECT_ARTICLE_BUTTON, true)
    } catch {
      // Untrusted pages can still use the toolbar "导入本篇" fallback.
    }
  }

  private async importFromPayloadUrl(raw: string): Promise<void> {
    try {
      const parsed = new URL(raw)
      const data = parsed.searchParams.get('data')
      if (!data) throw new Error('导入数据为空。')
      const payload = JSON.parse(decodeURIComponent(data)) as CampusArticlePayload
      const page = this.currentPage()
      if (!page) throw new Error('校园窗口已关闭。')
      await this.runArticleImport(payload, page)
    } catch (error) {
      await this.showPageToast(error instanceof Error ? error.message : String(error), true)
    }
  }

  /**
   * Load a search URL in the campus window without stealing focus when the
   * window is already open. The visible WebVPN session is what makes deep
   * links to subscribed databases work, so search templates must run here
   * rather than in an unauthenticated hidden window.
   */
  async loadForSearch(url: string): Promise<boolean> {
    if (!isHttpUrl(url)) return false
    if (!this.win || this.win.isDestroyed()) {
      this.open(url)
    } else {
      const wc = this.view?.webContents
      if (!wc || wc.isDestroyed()) return false
      try {
        await wc.loadURL(url)
      } catch {
        return false
      }
      return true
    }
    const wc = this.view?.webContents
    if (!wc || wc.isDestroyed()) return false
    if (!wc.isLoading()) return true
    await new Promise<void>((resolve) => {
      const timer = setTimeout(resolve, 12_000)
      const done = (): void => {
        clearTimeout(timer)
        wc.removeListener('did-finish-load', done)
        wc.removeListener('did-fail-load', done)
        resolve()
      }
      wc.once('did-finish-load', done)
      wc.once('did-fail-load', done)
    })
    return true
  }

  open(targetUrl?: string): void {
    if (this.win && !this.win.isDestroyed()) {
      this.win.focus()
      if (targetUrl && isHttpUrl(targetUrl)) this.view?.webContents.loadURL(targetUrl)
      return
    }
    const requested = targetUrl && isHttpUrl(targetUrl) ? targetUrl : this.settings.getAll().campus.vpnUrl
    this.homeUrl = normalizeTarget(requested)
    const emptyPortal = !this.homeUrl
    const startUrl = emptyPortal
      ? `data:text/html;charset=UTF-8,${encodeURIComponent(EMPTY_PORTAL_HTML)}`
      : this.homeUrl
    const win = new BrowserWindow({
      width: 1280,
      height: 820,
      minWidth: 900,
      minHeight: 600,
      title: 'SciArk 校园通道',
      backgroundColor: '#14201b',
      autoHideMenuBar: true,
      show: false,
      ...(this.parent ? { parent: this.parent } : {}),
      webPreferences: {
        preload: this.preloadPath,
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: true
      }
    })
    this.win = win
    if (this.parent) {
      win.setMenuBarVisibility(false)
    }

    win.once('ready-to-show', () => win.show())
    win.loadURL(
      `data:text/html;charset=UTF-8,${encodeURIComponent(toolbarHtml(this.homeUrl, this.preloadPath))}`
    )

    const externalSession = session.fromPartition(PARTITION)
    externalSession.setPermissionRequestHandler((_wc, _permission, callback) => callback(false))
    externalSession.setPermissionCheckHandler(() => false)

    const view = new WebContentsView({
      webPreferences: {
        partition: PARTITION,
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: true,
        webSecurity: true,
        spellcheck: false
      }
    })
    this.view = view
    win.contentView.addChildView(view)
    this.layout()

    const wc = view.webContents
    const updateState = (patch: Partial<CampusState> = {}): void => {
      const previous = this.state
      this.state = {
        url: emptyPortal ? '' : wc.getURL() || this.homeUrl,
        title: wc.getTitle() || (emptyPortal ? '请先在设置中填写校园门户地址' : '校园通道'),
        canGoBack: wc.navigationHistory.canGoBack(),
        canGoForward: wc.navigationHistory.canGoForward(),
        loading: wc.isLoading(),
        ...(previous?.error ? { error: previous.error } : {}),
        ...patch
      }
      if (!win.isDestroyed()) win.webContents.send(IPC.campusState, this.state)
    }

    wc.on('did-start-loading', () => updateState({ loading: true, error: undefined }))
    wc.on('did-stop-loading', () => updateState({ loading: false, error: undefined }))
    wc.on('did-finish-load', () => {
      void this.installArticleImporter()
    })
    wc.on('did-navigate', () => updateState({ error: undefined }))
    wc.on('did-navigate-in-page', (_event, _url, isMainFrame) => {
      updateState({ error: undefined })
      if (isMainFrame) void this.installArticleImporter()
    })
    wc.on('page-title-updated', (_event, title) => updateState({ title, error: undefined }))
    wc.on('did-fail-load', (_event, errorCode, errorDescription, validatedURL, isMainFrame) => {
      if (!isMainFrame || errorCode === -3) return
      updateState({ loading: false, error: `加载失败：${errorDescription}（${errorCode}）`, url: validatedURL || this.homeUrl })
    })
    wc.setWindowOpenHandler(({ url }) => {
      if (isHttpUrl(url)) {
        void wc.loadURL(url)
      } else if (url.startsWith('mailto:')) {
        void shell.openExternal(url)
      }
      return { action: 'deny' }
    })
    wc.on('will-navigate', (event, url) => {
      if (url.startsWith('sciark-import:')) {
        event.preventDefault()
        void this.importFromPayloadUrl(url)
        return
      }
      if (!isHttpUrl(url) && !url.startsWith('about:')) event.preventDefault()
    })
    view.setBackgroundColor('#ffffff')
    updateState({
      loading: true,
      url: emptyPortal ? '' : this.homeUrl,
      title: emptyPortal ? '请先在设置中填写校园门户地址' : '正在连接校园门户'
    })
    void wc.loadURL(startUrl).catch((error: Error) => {
      updateState({ loading: false, error: `无法打开校园通道：${error.message}` })
    })

    win.on('resize', () => this.layout())
    win.on('closed', () => {
      this.view?.webContents.close()
      this.view = null
      this.win = null
      this.state = null
      this.closedHandler?.()
      this.closedHandler = null
    })
  }

  private layout(): void {
    if (!this.win || !this.view) return
    const [width, height] = this.win.getContentSize()
    this.view.setBounds({ x: 0, y: TOOLBAR_HEIGHT, width, height: Math.max(0, height - TOOLBAR_HEIGHT) })
  }

  navigate(action: 'back' | 'forward' | 'reload' | 'home' | 'cnki' | 'wanfang'): void {
    const view = this.view
    if (!view || view.webContents.isDestroyed()) return
    const wc = view.webContents
    if (action === 'back' && wc.navigationHistory.canGoBack()) wc.navigationHistory.goBack()
    else if (action === 'forward' && wc.navigationHistory.canGoForward()) wc.navigationHistory.goForward()
    else if (action === 'reload') wc.reload()
    else if (action === 'home') {
      if (this.homeUrl) void wc.loadURL(this.homeUrl)
      else void wc.loadURL(`data:text/html;charset=UTF-8,${encodeURIComponent(EMPTY_PORTAL_HTML)}`)
    }
    else if (action === 'cnki') void wc.loadURL('https://www.cnki.net/')
    else if (action === 'wanfang') void wc.loadURL('https://www.wanfangdata.com.cn/')
  }

  openExternal(targetUrl?: string): void {
    const url = targetUrl || this.state?.url
    if (url && isHttpUrl(url)) void shell.openExternal(url)
  }

  async exportRis(): Promise<{ ok: boolean; message: string }> {
    const view = this.view
    if (!view || view.webContents.isDestroyed()) {
      return { ok: false, message: '校园窗口未打开，请先登录校园门户。' }
    }
    try {
      const result = (await view.webContents.executeJavaScript(`(() => {
        const visible = (el) => {
          const rect = el.getBoundingClientRect();
          return rect.width > 0 && rect.height > 0 && getComputedStyle(el).visibility !== 'hidden';
        };
        const boxes = [...document.querySelectorAll('input[type=checkbox]:checked')].filter((el) => visible(el) && !el.disabled);
        if (!boxes.length) return { selected: 0, clicked: false };
        const candidates = [...document.querySelectorAll('button,a,span,div,li')].filter((el) => {
          if (!visible(el)) return false;
          const text = (el.textContent || '').replace(/\\s+/g, ' ').trim();
          return text === '导出' || text === '导出/参考文献' || text === '导出参考文献' || text === '批量导出';
        });
        const target = candidates.sort((a, b) => a.textContent.length - b.textContent.length)[0];
        if (!target) return { selected: boxes.length, clicked: false };
        target.click();
        return { selected: boxes.length, clicked: true };
      })()`)) as { selected?: number; clicked?: boolean }
      const selected = result?.selected ?? 0
      if (!selected) return { ok: false, message: '请先在知网结果页勾选文献，再点「导出 RIS」。' }
      if (!result?.clicked) {
        return { ok: false, message: `已选中 ${selected} 条，但未找到导出按钮；请在页面选择「导出/参考文献」后选 RIS。` }
      }
      return { ok: true, message: `已选中 ${selected} 条并打开导出面板，请选择 RIS 格式下载。` }
    } catch (error) {
      return { ok: false, message: `导出 RIS 失败：${error instanceof Error ? error.message : String(error)}` }
    }
  }

  focusForImport(): boolean {
    const parent = this.parent
    if (!parent || parent.isDestroyed()) return false
    if (parent.isMinimized()) parent.restore()
    parent.show()
    parent.focus()
    parent.webContents.send(IPC.appMenuEvent, 'campus-import')
    return true
  }

  onClosed(callback: () => void): void {
    this.closedHandler = callback
  }

  close(): void {
    if (this.win && !this.win.isDestroyed()) this.win.close()
    else {
      this.view?.webContents.close()
      this.view = null
      this.win = null
      this.state = null
    }
  }
}

export { TOOLBAR_HEIGHT }



