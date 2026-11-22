import { BrowserWindow, session } from 'electron'
import type { AIService } from './ai'
import type { CampusBrowser } from './campus'
import type { SettingsStore } from './settings'
import type {
  CampusSearchRequest,
  CampusSearchResponse,
  CampusSearchSource,
  LiteratureSourceId,
  RawSearchResult
} from '../shared/types'
import { extractJson } from '../shared/validation'
import { effectiveCampusTemplates } from '../shared/campusRegistry'
import {
  buildCampusSearchUrl,
  campusPageMatches,
  campusPageSource,
  campusSearchLabel,
  campusSearchTemplate,
  looksLikeCampusLoginPage,
  normalizeCampusSearchSource
} from '../shared/campusSearch'

const PARTITION = 'persist:sciark-campus'
const PAGE_TIMEOUT = 26_000
const SETTLE_TIME = 1_100
const SEARCH_TIMEOUT = 45_000
const AI_TIMEOUT = 20_000
const EXTRACT_TIMEOUT = 8_000
const MAX_PAGE_TEXT = 55_000

const SOURCE_TO_LITERATURE: Record<string, LiteratureSourceId> = {
  cnki: 'campus-cnki',
  wanfang: 'campus-wanfang',
  scholar: 'campus-scholar'
}

const CHROME_UA =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36'

interface ScrapedItem {
  title: string
  url: string | null
  authors: string[]
  year: number | null
  venue: string
  abstract: string
}

interface ScrapeResult {
  url: string
  title: string
  needsLogin: boolean
  items: ScrapedItem[]
  bodyText: string
}

function clean(value: unknown, max = 8_000): string {
  if (typeof value !== 'string') return ''
  return value.replace(/\s+/g, ' ').trim().slice(0, max)
}

function yearOf(value: unknown): number | null {
  if (typeof value === 'number' && Number.isFinite(value)) return Math.round(value)
  const match = String(value ?? '').match(/(19|20)\d{2}/)
  return match ? Number(match[0]) : null
}

function authorsOf(value: unknown): string[] {
  if (Array.isArray(value)) {
    return value.map((item) => clean(item, 120)).filter(Boolean).slice(0, 30)
  }
  const text = clean(value, 500)
  if (!text) return []
  return text
    .split(/[;,，；、]/)
    .map((name) => name.trim())
    .filter(Boolean)
    .slice(0, 30)
}

function doiOf(value: unknown): string | null {
  const text = clean(value, 500)
  const match = text.match(/10\.\d{4,9}\/[-._;()/:A-Z0-9]+/i)
  return match ? match[0] : null
}

function absoluteUrl(href: string, base: string): string | null {
  try {
    return new URL(href, base).toString()
  } catch {
    return null
  }
}

function pageScript(): string {
  return `(() => {
    const clean = (value) => (value || '').replace(/\\s+/g, ' ').trim();
    const abs = (href) => { try { return new URL(href, location.href).toString(); } catch { return null; } };
    const seen = new Set();
    const items = [];
    const push = (title, href, box, extra = {}) => {
      const name = clean(title);
      if (!name || name.length < 6 || name.length > 400) return;
      const key = name.toLowerCase();
      if (seen.has(key)) return;
      seen.add(key);
      const body = clean(box ? box.innerText : '').slice(0, 1200);
      const authorNode = box && box.querySelector ? box.querySelector('.author, .authors, td.author, .creator, [class*="author"]') : null;
      const sourceNode = box && box.querySelector ? box.querySelector('.source, .journal, td.source, [class*="source"]') : null;
      const dateNode = box && box.querySelector ? box.querySelector('.date, .year, td.date, [class*="date"]') : null;
      const absNode = box && box.querySelector ? box.querySelector('.abstract, .summary, td.abstract, [class*="abstract"]') : null;
      items.push({
        title: name,
        url: href ? abs(href) : null,
        authors: clean(authorNode ? authorNode.innerText : (extra.authors || '')),
        year: clean(dateNode ? dateNode.innerText : (extra.year || '')),
        venue: clean(sourceNode ? sourceNode.innerText : (extra.venue || '')),
        abstract: clean(absNode ? absNode.innerText : (extra.abstract || '')).slice(0, 1200),
        snippet: body
      });
    };

    // CNKI result table (new and legacy layouts).
    document.querySelectorAll('.result-table-list tbody tr, table.result-table-list tbody tr').forEach((row) => {
      const link = row.querySelector('td.name a, .name a, a.fz14, a[href*="kcms"], a[href*="detail"]');
      if (link) push(link.innerText, link.getAttribute('href'), row);
    });

    // ScienceDirect / Elsevier result list.
    document.querySelectorAll('li.ResultItem, .ResultItem').forEach((box) => {
      const link = box.querySelector('a.result-list-title-link, h3 a, a[href*="/science/article/"]');
      if (link) push(link.innerText, link.getAttribute('href'), box);
    });

    // IEEE Xplore result cards.
    document.querySelectorAll('xpl-results-item, .List-item').forEach((box) => {
      const link = box.querySelector('h3 a, .title a, a[href*="/document/"]');
      if (link) push(link.innerText, link.getAttribute('href'), box);
    });

    // Wanfang and generic Chinese database result cards.
    document.querySelectorAll('.normal-list .list-item, .result-item, .paper-item, .search-result, .list-item').forEach((box) => {
      const link = box.querySelector('h3 a, .title a, a.title, a[href]');
      if (link) push(link.innerText, link.getAttribute('href'), box);
    });

    // Google Scholar cards.
    document.querySelectorAll('.gs_ri').forEach((box) => {
      const link = box.querySelector('h3 a, h3');
      const meta = box.querySelector('.gs_a');
      const snippet = box.querySelector('.gs_rs');
      if (link) push(link.innerText, link.getAttribute('href'), box, {
        authors: meta ? clean(meta.innerText).split(' - ')[0] : '',
        venue: meta ? clean(meta.innerText).split(' - ')[1] || '' : '',
        year: meta ? clean(meta.innerText).match(/(19|20)\\d{2}/)?.[0] || '' : '',
        abstract: snippet ? snippet.innerText : ''
      });
    });

    // Last-resort generic extraction: content anchors inside likely result containers.
    if (items.length < 2) {
      document.querySelectorAll('a[href]').forEach((anchor) => {
        const name = clean(anchor.innerText);
        if (name.length < 12 || name.length > 300) return;
        if (/^(首页|登录|注册|检索|搜索|高级检索|返回|更多|下一页|上一页)$/.test(name)) return;
        const box = anchor.closest('li, article, tr, .item, .result, .paper') || anchor.parentElement;
        push(name, anchor.getAttribute('href'), box);
      });
    }

    const body = document.body ? document.body.innerText : '';
    const url = location.href;
    const challenged = /(请输入验证码|人机验证|安全验证|滑块验证|访问过于频繁|verify you are human|captcha)/i.test(body);
    // Result pages often contain a footer or help link mentioning 安全验证.
    // Only treat it as an actual challenge when there is no result list.
    const login = /login|passport|signin|sso|authserver/i.test(url) || (items.length < 2 && challenged);
    return { url, title: document.title, needsLogin: login, items: items.slice(0, 40), bodyText: body.slice(0, 60000) };
  })()`
}

const PAGE_CHROME =
  /^(skip to|jump to|google chrome|ieee spectrum|publisher|出版商处原文|期刊评价报告|网站备案|copyright|©|all rights reserved|login|sign in|登录|注册|首页|高级检索|检索结果|search results?|advanced search)/i

function looksLikePageChrome(title: string): boolean {
  return PAGE_CHROME.test(title.trim())
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms))
}

function withTimeout<T>(promise: Promise<T>, ms: number, message: string): Promise<T> {
  return Promise.race([
    promise,
    new Promise<never>((_, reject) => setTimeout(() => reject(new Error(message)), ms))
  ])
}

export class CampusSearchService {
  private chain: Promise<unknown> = Promise.resolve()
  private activeWindow: BrowserWindow | null = null
  private browser: CampusBrowser | null = null

  constructor(
    private readonly settings: SettingsStore,
    private readonly ai: AIService
  ) {}

  /**
   * The visible campus window is created after the search service, so main
   * injects it once available. It is only read; no navigation is triggered.
   */
  setCampusBrowser(browser: CampusBrowser | null): void {
    this.browser = browser
  }

  search(request: CampusSearchRequest): Promise<CampusSearchResponse> {
    const timed = (): Promise<CampusSearchResponse> =>
      Promise.race([
        this.execute(request),
        new Promise<never>((_, reject) =>
          setTimeout(() => reject(new Error('校园检索超时。请检查校园窗口是否停在验证页或网络是否可用。')), SEARCH_TIMEOUT)
        )
      ])
    const run = this.chain.then(timed, timed)
    this.chain = run.catch(() => undefined)
    return run
  }

  close(): void {
    if (this.activeWindow && !this.activeWindow.isDestroyed()) this.activeWindow.destroy()
    this.activeWindow = null
  }

  async hasSession(): Promise<boolean> {
    if (!this.settings.getAll().campus.vpnUrl.trim()) return false
    try {
      const cookies = await session.fromPartition(PARTITION).cookies.get({})
      return cookies.length > 0
    } catch {
      return false
    }
  }

  private async execute(request: CampusSearchRequest): Promise<CampusSearchResponse> {
    const started = Date.now()
    const source = normalizeCampusSearchSource(request.source)
    const query = (request.query ?? '').trim()
    if (!query) throw new Error('请提供校园检索关键词。')
    if (!source) throw new Error('不支持的校园检索来源。')
    const limit = Math.max(1, Math.min(20, request.limit ?? 10))
    const campusSettings = this.settings.getAll().campus
    // School templates come first; an explicit user template still wins.
    const templates = effectiveCampusTemplates(campusSettings)
    const portal = campusSettings.vpnUrl.trim()

    // Prefer the page the user already opened and authenticated inside the
    // campus window. Static direct URLs cannot carry the WebVPN URL prefix.
    const url = buildCampusSearchUrl(source, query, limit, templates)
    const template = campusSearchTemplate(source, templates)
    const current = await this.fromCurrentPage(source, query, limit, started, template ? url : '')
    if (current) return current
    if (!portal) {
      return {
        source,
        url,
        title: '',
        records: [],
        extractedBy: 'none',
        warning: '尚未配置校园门户。请先在「设置 → 校园通道」填写学校 WebVPN/图书馆门户并登录，再使用校园检索。',
        tookMs: Date.now() - started
      }
    }
    if (!url) {
      return {
        source,
        url: portal,
        title: '',
        records: [],
        extractedBy: 'none',
        warning: `${campusSearchLabel(source)} 没有公开检索入口，需要从学校数据库门户手动进入。已保留该来源用于校园账号检索提示。`,
        tookMs: Date.now() - started
      }
    }

    let scraped: ScrapeResult
    try {
      scraped = await this.scrape(url)
    } catch (error) {
      return {
        source,
        url,
        title: '',
        records: [],
        extractedBy: 'none',
        warning: `校园隐藏检索失败：${(error as Error).message}`,
        tookMs: Date.now() - started
      }
    }

    return this.finalize(source, query, scraped, limit, started, 'hidden')
  }

  private async fromCurrentPage(
    source: CampusSearchSource,
    query: string,
    limit: number,
    started: number,
    templateUrl = ''
  ): Promise<CampusSearchResponse | null> {
    const browser = this.browser
    if (!browser) return null
    const read = async (): Promise<ScrapeResult | null> => {
      const raw = await browser.executeInPage<ScrapeResult>(pageScript())
      if (!raw?.url) return null
      return {
        url: clean(raw.url) || '',
        title: clean(raw.title),
        needsLogin: Boolean(raw.needsLogin),
        items: Array.isArray(raw.items) ? raw.items : [],
        bodyText: clean(raw.bodyText, MAX_PAGE_TEXT)
      }
    }
    for (let attempt = 0; attempt < 4; attempt++) {
      const page = browser.currentPage()
      if (!page || !page.url || /^(data|devtools|chrome|about):/i.test(page.url)) return null
      if (!page.loading) break
      await sleep(500)
    }
    let scraped = await read()
    let origin: 'current' | 'template' = 'current'
    if (!scraped || !campusPageMatches(source, campusPageSource(scraped.url, scraped.title))) {
      if (!templateUrl) return null
      const loaded = await browser.loadForSearch(templateUrl)
      if (!loaded) return null
      for (let attempt = 0; attempt < 20; attempt++) {
        const page = browser.currentPage()
        if (page && !page.loading) break
        await sleep(500)
      }
      await sleep(1_000)
      scraped = await read()
      // CNKI and Wanfang render results after the document load event. Wait
      // briefly instead of treating the initial empty shell as a challenge.
      for (let attempt = 0; attempt < 10 && scraped && scraped.items.length < 2; attempt++) {
        await sleep(700)
        scraped = await read()
      }
      origin = 'template'
    }
    if (!scraped || !campusPageMatches(source, campusPageSource(scraped.url, scraped.title))) return null
    const response = await this.finalize(source, query, scraped, limit, started, origin)
    if (!response.records.length) return scraped.needsLogin ? response : null
    return {
      ...response,
      warning:
        origin === 'template'
          ? `已从校园窗口的检索模板提取 ${response.records.length} 条；如果这不是本次查询的结果，请检查模板中的 {q} 位置。`
          : `已从当前校园窗口提取 ${response.records.length} 条；如果这不是本次查询的结果，请先在校园窗口重新检索。`
    }
  }
  private async finalize(
    source: CampusSearchSource,
    query: string,
    scraped: ScrapeResult,
    limit: number,
    started: number,
    origin: 'current' | 'template' | 'hidden'
  ): Promise<CampusSearchResponse> {
    if (scraped.needsLogin) {
      return {
        source,
        url: scraped.url,
        title: scraped.title,
        records: [],
        extractedBy: 'none',
        warning: `校园会话未登录或要求验证。请先打开校园通道，登录学校门户并进入${campusSearchLabel(source)}完成一次检索；登录状态会保存在本机。`,
        tookMs: Date.now() - started
      }
    }

    const mapped = scraped.items
      .map((item) => ({
        title: clean(item.title, 400),
        url: item.url,
        authors: authorsOf(item.authors),
        year: yearOf(item.year),
        venue: clean(item.venue, 300),
        abstract: clean(item.abstract, 2_000)
      }))
      .filter((item) => item.title && !looksLikePageChrome(item.title))
    // Search result pages often contain navigation, cookie notices, footers or
    // "skip to content" links.  They pass the generic DOM extractor but have
    // nothing to do with the query.  Keep only items that mention at least one
    // query term; if none do, let the AI fallback inspect the visible body.
    const terms = query
      .toLowerCase()
      .split(/\s+/)
      .map((term) => term.replace(/[^\p{L}\p{N}]/gu, ''))
      .filter((term) => term.length >= 2)
    const items = terms.length
      ? mapped.filter((item) => {
          const haystack = `${item.title} ${item.venue} ${item.abstract}`.toLowerCase()
          return terms.some((term) => haystack.includes(term))
        })
      : mapped

    let extractedBy: 'dom' | 'ai' | 'none' = items.length ? 'dom' : 'none'
    let warning: string | undefined
    let finalItems = items.slice(0, limit)

    if (finalItems.length < 2 && scraped.bodyText.trim().length > 200) {
      try {
        const aiItems = await Promise.race([
          this.aiExtract(source, query, scraped, limit),
          new Promise<never>((_, reject) =>
            setTimeout(() => reject(new Error('AI 提取超时。')), AI_TIMEOUT)
          )
        ])
        if (aiItems.length) {
          finalItems = aiItems.slice(0, limit)
          extractedBy = 'ai'
        }
      } catch (error) {
        warning = `AI 结构化提取失败，已保留 DOM 提取结果：${(error as Error).message}`
      }
    }

    const records: RawSearchResult[] = finalItems.map((item, index) => ({
      externalId: `campus-${source}-${index + 1}`,
      title: item.title,
      authors: item.authors,
      year: item.year,
      venue: item.venue,
      doi: doiOf(item.abstract),
      abstract: item.abstract,
      url: item.url ?? scraped.url,
      pdfUrl: null,
      source: (SOURCE_TO_LITERATURE[source] ?? source) as LiteratureSourceId,
      citationCount: null,
      openAccess: false,
      type: 'campus-record',
      metadata: {
        campus: true,
        campusSource: source,
        pageUrl: scraped.url,
        extractedBy,
        pageOrigin: origin
      },
      rank: index
    }))

    if (!records.length) {
      warning =
        warning ??
        (source === 'scholar'
          ? 'Google Scholar 要求人机验证，或当前校园窗口没有可读取的结果页。请先在校园窗口打开 scholar.google.com 完成验证并检索一次。'
          : `没有从${campusSearchLabel(source)}页面提取到题录。可能需要在校园通道中先手动完成一次检索，或页面结构已变化。`)
    }

    return {
      source,
      url: scraped.url,
      title: scraped.title,
      records,
      extractedBy,
      warning,
      tookMs: Date.now() - started
    }
  }

  private async scrape(url: string): Promise<ScrapeResult> {
    const win = new BrowserWindow({
      show: false,
      width: 1280,
      height: 920,
      skipTaskbar: true,
      webPreferences: {
        partition: PARTITION,
        sandbox: true,
        contextIsolation: true,
        nodeIntegration: false,
        spellcheck: false,
        backgroundThrottling: false
      }
    })
    this.activeWindow = win
    const wc = win.webContents
    wc.setUserAgent(CHROME_UA)
    wc.setWindowOpenHandler(() => ({ action: 'deny' }))
    try {
      let timer: NodeJS.Timeout | null = null
      const timeout = new Promise<never>((_, reject) => {
        timer = setTimeout(() => {
          try {
            wc.stop()
          } catch {
            // ignore
          }
          reject(new Error('校园检索页加载超时'))
        }, PAGE_TIMEOUT)
      })
      await Promise.race([win.loadURL(url), timeout])
      if (timer) clearTimeout(timer)
      await sleep(SETTLE_TIME)
      // Nudge lazy-loaded result lists before extracting.
      await withTimeout(
        wc
          .executeJavaScript(
            `(async () => {
              const step = Math.max(240, window.innerHeight * 0.8);
              for (let i = 0; i < 3; i++) {
                window.scrollTo(0, step * (i + 1));
                await new Promise((resolve) => setTimeout(resolve, 220));
              }
              window.scrollTo(0, 0);
            })()`,
            true
          )
          .catch(() => undefined),
        EXTRACT_TIMEOUT,
        '校园检索页脚本无响应（可能被反爬或验证页阻塞）'
      )
      const result = (await withTimeout(
        wc.executeJavaScript(pageScript(), true),
        EXTRACT_TIMEOUT,
        '校园检索页内容读取超时（可能被反爬或页面结构变化）'
      )) as ScrapeResult
      return {
        url: clean(result?.url) || url,
        title: clean(result?.title),
        needsLogin: Boolean(result?.needsLogin) || looksLikeCampusLoginPage(clean(result?.url), clean(result?.bodyText)),
        items: Array.isArray(result?.items) ? result.items : [],
        bodyText: clean(result?.bodyText, MAX_PAGE_TEXT)
      }
    } finally {
      this.activeWindow = null
      if (!win.isDestroyed()) win.destroy()
    }
  }

  private async aiExtract(
    source: CampusSearchSource,
    query: string,
    scraped: ScrapeResult,
    limit: number
  ): Promise<ScrapedItem[]> {
    const candidates = scraped.items.slice(0, 30).map((item) => ({
      title: item.title,
      url: item.url,
      authors: item.authors,
      year: item.year,
      venue: item.venue
    }))
    const completion = await this.ai.complete({
      messages: [
        {
          role: 'system',
          content:
            '你是学术检索结果提取器。只提取页面中真实可见的文献题录，不补充、不推测、不编造作者、年份、期刊、DOI 或摘要。没有的信息留空。只提取与检索词语义相关的条目；如果页面没有明确的结果列表、结果列表为空，或条目与检索词主题无关（例如导航、页脚、广告、推荐阅读），输出空数组。只输出 JSON。'
        },
        {
          role: 'user',
          content: [
            `数据库：${campusSearchLabel(source)}`,
            `检索词：${query}`,
            `页面标题：${scraped.title}`,
            `页面 URL：${scraped.url}`,
            '请输出 JSON：{"records":[{"title":"","authors":[],"year":null,"venue":"","doi":"","abstract":"","url":""}]}',
            `最多 ${limit} 条；优先使用候选条目；候选不足时再从可见正文提取。`,
            '候选条目：',
            JSON.stringify(candidates).slice(0, 20_000),
            '页面可见正文：',
            scraped.bodyText.slice(0, 38_000)
          ].join('\n')
        }
      ],
      temperature: 0.1,
      maxTokens: 4096,
      json: true,
      metadata: { feature: 'campus-search' }
    })
    const parsed = extractJson(completion.content) as unknown
    const list = Array.isArray(parsed)
      ? parsed
      : parsed && typeof parsed === 'object' && Array.isArray((parsed as { records?: unknown[] }).records)
        ? (parsed as { records: unknown[] }).records
        : []
    const records: ScrapedItem[] = []
    for (const raw of list.slice(0, limit)) {
      if (!raw || typeof raw !== 'object') continue
      const record = raw as Record<string, unknown>
      const title = clean(record.title, 400)
      if (!title || looksLikePageChrome(title)) continue
      records.push({
        title,
        url: typeof record.url === 'string' ? absoluteUrl(record.url, scraped.url) : null,
        authors: authorsOf(record.authors),
        year: yearOf(record.year),
        venue: clean(record.venue, 300),
        abstract: clean(record.abstract, 2_000)
      })
    }
    return records
  }
}







