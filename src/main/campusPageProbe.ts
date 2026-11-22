import type { AIService } from './ai'
import type { CampusBrowser } from './campus'
import type { SettingsStore } from './settings'
import {
  CAMPUS_DATABASE_PLATFORMS,
  CAMPUS_PAGE_FIELDS,
  CAMPUS_PAGE_FIELD_LABEL,
  normalizeCampusPageSchema
} from '../shared/campusRegistry'
import {
  campusPageSource,
  campusSearchLabel,
  looksLikeCampusLoginPage,
  normalizeCampusSearchSource
} from '../shared/campusSearch'
import { extractJson } from '../shared/validation'
import type {
  CampusPageCandidate,
  CampusPageForm,
  CampusPageFormInput,
  CampusPageProbe,
  CampusPageProbeRequest,
  CampusPageProbeResult,
  CampusPageSchema
} from '../shared/types'

const MAX_PAGE_TEXT = 8_000
const MAX_FORMS = 10
const MAX_FORM_INPUTS = 20
const MAX_CANDIDATES = 8
const MAX_SAMPLE_TITLES = 5
const MAX_SELECTOR = 400

/**
 * Runs inside the campus page. It must stay dependency-free because
 * `executeJavaScript` has no access to the app's modules. Only structure is
 * collected: no clicks, no scrolling, no form submission.
 */
const PROBE_PAGE_FN = String.raw`function sciarkProbePage() {
  const clean = (value, max) => String(value == null ? '' : value).replace(/\s+/g, ' ').trim().slice(0, max || 200);
  const cssEscape = (value) => {
    try { return window.CSS && CSS.escape ? CSS.escape(value) : String(value).replace(/[^a-zA-Z0-9_-]/g, '\\$&'); }
    catch (error) { return String(value); }
  };
  const selectorOf = (node) => {
    if (!node || node.nodeType !== 1) return '';
    if (node.id) return '#' + cssEscape(node.id);
    const parts = [];
    let current = node;
    while (current && current.nodeType === 1 && parts.length < 4) {
      let part = current.tagName.toLowerCase();
      const classes = current.classList ? Array.prototype.slice.call(current.classList, 0, 2) : [];
      if (classes.length) part += '.' + classes.map(cssEscape).join('.');
      const parent = current.parentElement;
      if (parent) {
        const same = Array.prototype.filter.call(parent.children, (child) => child.tagName === current.tagName);
        if (same.length > 1) part += ':nth-of-type(' + (same.indexOf(current) + 1) + ')';
      }
      parts.unshift(part);
      if (current.id) { parts[0] = '#' + cssEscape(current.id); break; }
      current = parent;
    }
    return parts.join(' > ');
  };
  const forms = [];
  const formNodes = document.querySelectorAll('form');
  for (let i = 0; i < formNodes.length && forms.length < 10; i += 1) {
    const form = formNodes[i];
    const inputs = [];
    const inputNodes = form.querySelectorAll('input, select, textarea');
    for (let j = 0; j < inputNodes.length && inputs.length < 20; j += 1) {
      const input = inputNodes[j];
      const type = String(input.getAttribute('type') || input.tagName).toLowerCase();
      if (type === 'hidden') continue;
      const name = clean(input.getAttribute('name'), 120);
      const placeholder = clean(input.getAttribute('placeholder') || input.getAttribute('aria-label'), 160);
      if (!name && !placeholder && type !== 'submit' && type !== 'button') continue;
      inputs.push({ name: name, type: type, placeholder: placeholder, selector: selectorOf(input) });
    }
    forms.push({
      selector: selectorOf(form),
      action: clean(form.getAttribute('action'), 500),
      method: clean(form.getAttribute('method'), 10).toLowerCase() || 'get',
      inputs: inputs
    });
  }
  const candidates = [];
  const seen = {};
  const containers = [];
  const containerSelectors = [
    'table tbody',
    '[class*="result-list"] > div',
    '[class*="resultList"] > div',
    '[class*="search-list"] > div',
    '[class*="searchList"] > div',
    '[class*="result"] > li',
    '[class*="result"] > div',
    '[class*="list"] > li',
    '[class*="item"] > li'
  ];
  for (const selector of containerSelectors) {
    let nodes = [];
    try { nodes = Array.prototype.slice.call(document.querySelectorAll(selector), 0, 6); } catch (error) { nodes = []; }
    for (const node of nodes) {
      if (containers.indexOf(node) >= 0) continue;
      containers.push(node);
      if (containers.length > 40) break;
    }
    if (containers.length > 40) break;
  }
  // Fall back to plain lists/rows when class names do not match a known shape.
  if (containers.length === 0) {
    for (const selector of ['table tbody', 'ul', 'ol']) {
      let nodes = [];
      try { nodes = Array.prototype.slice.call(document.querySelectorAll(selector), 0, 6); } catch (error) { nodes = []; }
      for (const node of nodes) containers.push(node);
      if (containers.length > 20) break;
    }
  }
  for (const node of containers) {
    if (candidates.length >= 8) break;
    const children = Array.prototype.slice.call(node.children || []);
    if (children.length < 4) continue;
    const titles = [];
    for (let k = 0; k < children.length && titles.length < 5; k += 1) {
      const child = children[k];
      const link = child.querySelector ? child.querySelector('a') : null;
      const title = clean(link ? link.textContent : child.textContent, 140);
      if (title.length >= 4) titles.push(title);
    }
    if (titles.length < 3) continue;
    const selector = selectorOf(node);
    if (!selector || seen[selector]) continue;
    seen[selector] = true;
    candidates.push({ selector: selector, count: children.length, sampleTitles: titles });
  }
  const text = document.body ? clean(document.body.innerText || document.body.textContent, 8000) : '';
  const title = clean(document.title, 200);
  const url = String(location.href || '');
  const loginWall =
    !!document.querySelector('input[type="password"]') ||
    /login|passport|signin|sso|authserver/i.test(url) ||
    /(统一身份认证|请登录|登录后|账号登录|密码登录|sign in|log in)/i.test(title + ' ' + text.slice(0, 2000));
  const captcha =
    /(验证码|captcha|人机验证|安全验证|滑块验证|访问过于频繁|verify you are human)/i.test(title + ' ' + text.slice(0, 3000)) ||
    !!document.querySelector('input[name*="captcha" i], input[id*="captcha" i], [class*="captcha"], [id*="captcha"]');
  return {
    url: url,
    title: title,
    loginWall: loginWall,
    captcha: captcha,
    forms: forms,
    candidates: candidates,
    text: text
  };
}`

interface RawProbe {
  url?: unknown
  title?: unknown
  loginWall?: unknown
  captcha?: unknown
  forms?: unknown
  candidates?: unknown
  text?: unknown
}

function asText(value: unknown, max: number): string {
  return typeof value === 'string' ? value.replace(/\s+/g, ' ').trim().slice(0, max) : ''
}

function emptyProbe(): CampusPageProbe {
  return {
    url: '',
    title: '',
    source: '',
    platformId: '',
    loginWall: false,
    captcha: false,
    forms: [],
    candidates: [],
    text: '',
    capturedAt: new Date().toISOString()
  }
}

function sanitizeForms(value: unknown): CampusPageForm[] {
  if (!Array.isArray(value)) return []
  const forms: CampusPageForm[] = []
  for (const raw of value.slice(0, MAX_FORMS)) {
    if (!raw || typeof raw !== 'object') continue
    const record = raw as Record<string, unknown>
    const inputs: CampusPageFormInput[] = []
    if (Array.isArray(record.inputs)) {
      for (const item of record.inputs.slice(0, MAX_FORM_INPUTS)) {
        if (!item || typeof item !== 'object') continue
        const input = item as Record<string, unknown>
        inputs.push({
          name: asText(input.name, 120),
          type: asText(input.type, 30).toLowerCase(),
          placeholder: asText(input.placeholder, 160),
          selector: asText(input.selector, MAX_SELECTOR)
        })
      }
    }
    forms.push({
      selector: asText(record.selector, MAX_SELECTOR),
      action: asText(record.action, 500),
      method: asText(record.method, 10).toLowerCase() || 'get',
      inputs
    })
  }
  return forms
}

function sanitizeCandidates(value: unknown): CampusPageCandidate[] {
  if (!Array.isArray(value)) return []
  const candidates: CampusPageCandidate[] = []
  for (const raw of value.slice(0, MAX_CANDIDATES)) {
    if (!raw || typeof raw !== 'object') continue
    const record = raw as Record<string, unknown>
    const selector = asText(record.selector, MAX_SELECTOR)
    const count = Number(record.count)
    if (!selector || !Number.isFinite(count) || count < 2) continue
    const sampleTitles = Array.isArray(record.sampleTitles)
      ? record.sampleTitles
          .slice(0, MAX_SAMPLE_TITLES)
          .map((title) => asText(title, 140))
          .filter(Boolean)
      : []
    candidates.push({ selector, count: Math.floor(count), sampleTitles })
  }
  return candidates
}

function platformIdFor(source: string): string {
  const normalized = normalizeCampusSearchSource(source)
  if (!normalized) return ''
  if (normalized === 'cnki') return 'cnki'
  if (normalized === 'wanfang') return 'wanfang'
  if (normalized === 'scholar') return ''
  const match = /^campus-db-(\d+)$/.exec(normalized)
  if (!match) return ''
  return CAMPUS_DATABASE_PLATFORMS[Number(match[1]) - 1] ?? ''
}

function resolveSource(explicit: string | undefined, url: string, title: string): string {
  if (explicit && explicit.trim()) {
    const normalized = normalizeCampusSearchSource(explicit.trim())
    if (!normalized) throw new Error(`不支持的校园页面来源：${explicit.trim().slice(0, 40)}`)
    return normalized
  }
  return campusPageSource(url, title) ?? ''
}

function isSearchInput(input: CampusPageFormInput): boolean {
  const type = input.type || 'text'
  if (!['text', 'search', 'textarea', 'url'].includes(type)) return false
  const haystack = `${input.name} ${input.placeholder} ${input.selector}`.toLowerCase()
  return /(kw|keyword|query|search|word|q\b|检索|搜索|关键词|题名|主题)/i.test(haystack)
}

function inputSelector(input: CampusPageFormInput): string {
  if (input.selector) return input.selector
  if (input.name) return `input[name="${input.name.replace(/"/g, '\\"')}"]`
  if (input.type) return `input[type="${input.type.replace(/"/g, '\\"')}"]`
  return ''
}

function buttonSelector(form: CampusPageForm): string {
  const submit = form.inputs.find((input) => input.type === 'submit' || input.type === 'button')
  if (submit) return inputSelector(submit)
  const base = form.selector || 'form'
  return `${base} button[type="submit"], ${base} button`
}

/**
 * Pure heuristic that maps a probe to the 10-field page schema contract.
 * It never guesses values that the page did not reveal; the AI refinement is a
 * separate step (`refineCampusPageSchemaWithAI`).
 */
export function proposeCampusPageSchema(probe: CampusPageProbe, source?: string): CampusPageSchema | null {
  const resolved = resolveSource(source ?? probe.source, probe.url, probe.title)
  const forms = Array.isArray(probe.forms) ? probe.forms : []
  const candidates = Array.isArray(probe.candidates) ? probe.candidates : []
  const queryForm = forms.find((form) => form.inputs.some(isSearchInput)) ?? forms.find((form) => form.inputs.length > 0)
  const queryInput = queryForm?.inputs.find(isSearchInput)
  const queryInputSelector = queryInput ? inputSelector(queryInput) : ''
  const submitSelector = queryForm && queryInput ? buttonSelector(queryForm) : ''

  const ranked = [...candidates]
    .filter((candidate) => candidate.selector && candidate.count >= 3)
    .sort(
      (a, b) =>
        b.sampleTitles.length - a.sampleTitles.length ||
        b.count - a.count ||
        a.selector.localeCompare(b.selector)
    )
  const best = ranked[0]
  const itemSelector = best ? best.selector : ''
  const titleSelector = itemSelector ? `${itemSelector} a` : ''
  const linkSelector = titleSelector
  const authorsSelector = itemSelector ? `${itemSelector} [class*="author"], ${itemSelector} .authors` : ''
  const yearSelector = itemSelector ? `${itemSelector} [class*="year"], ${itemSelector} .date` : ''
  const venueSelector = itemSelector
    ? `${itemSelector} [class*="source"], ${itemSelector} [class*="journal"], ${itemSelector} .journal`
    : ''
  const abstractSelector = itemSelector
    ? `${itemSelector} [class*="abstract"], ${itemSelector} .abstract, ${itemSelector} .summary`
    : ''
  const nextPageSelector = itemSelector
    ? 'a[rel="next"], .pagination a.next, a[class*="next"], a[title*="下一页"], a[title*="Next"]'
    : ''

  let confidence = 0.15
  if (queryInputSelector) confidence += 0.2
  if (submitSelector) confidence += 0.1
  if (itemSelector) confidence += 0.35
  if (itemSelector && titleSelector) confidence += 0.1
  if (probe.loginWall) confidence -= 0.25
  if (probe.captcha) confidence -= 0.05
  if (!forms.length && !candidates.length) confidence -= 0.1
  confidence = Math.max(0, Math.min(1, Math.round(confidence * 100) / 100))

  const notes: string[] = []
  if (resolved) notes.push(`来源：${campusSearchLabel(resolved)}。`)
  notes.push(`启发式捕获：${forms.length} 个表单、${candidates.length} 组候选条目。`)
  if (probe.loginWall) notes.push('检测到登录墙，需先在校园窗口完成登录。')
  if (probe.captcha) notes.push('检测到验证码/人机验证，自动提取可能失败。')
  if (!itemSelector) notes.push('未识别到稳定的结果条目容器。')

  const base = normalizeCampusPageSchema({
    url: probe.url,
    title: probe.title,
    source: resolved,
    platformId: platformIdFor(resolved),
    generatedBy: 'heuristic',
    confidence,
    capturedAt: probe.capturedAt || new Date().toISOString(),
    notes: notes.join(' ').slice(0, 500)
  })
  if (!base) return null
  base.queryInputSelector = queryInputSelector
  base.submitSelector = submitSelector
  base.itemSelector = itemSelector
  base.titleSelector = titleSelector
  base.linkSelector = linkSelector
  base.authorsSelector = authorsSelector
  base.yearSelector = yearSelector
  base.venueSelector = venueSelector
  base.abstractSelector = abstractSelector
  base.nextPageSelector = nextPageSelector
  return base
}

function promptFor(probe: CampusPageProbe): string {
  const fields = CAMPUS_PAGE_FIELDS.map((field) => `${field}（${CAMPUS_PAGE_FIELD_LABEL[field]}）`).join('、')
  return [
    `页面地址：${probe.url}`,
    `页面标题：${probe.title}`,
    `识别来源：${probe.source || '未知'}`,
    `登录墙：${probe.loginWall ? '是' : '否'}；验证码：${probe.captcha ? '是' : '否'}`,
    `表单：${JSON.stringify(probe.forms).slice(0, 6000)}`,
    `候选条目容器：${JSON.stringify(probe.candidates).slice(0, 6000)}`,
    `页面可见正文：${probe.text.slice(0, 20000)}`,
    `需要输出的字段：${fields}。`,
    '请输出 JSON：{"queryInputSelector":"","submitSelector":"","itemSelector":"","titleSelector":"","linkSelector":"","authorsSelector":"","yearSelector":"","venueSelector":"","abstractSelector":"","nextPageSelector":""}',
    '规则：只使用在当前页面 document.querySelector 中真实可用的 CSS 选择器；无法确定的字段输出空字符串；不要编造选择器，不要输出解释。'
  ].join('\n')
}

/**
 * Optional Gate M4 AI refinement. Returns null when the model produced no
 * usable JSON so the caller can fall back to the heuristic schema.
 */
export async function refineCampusPageSchemaWithAI(
  ai: AIService,
  probe: CampusPageProbe,
  candidate: CampusPageSchema
): Promise<CampusPageSchema | null> {
  const completion = await ai.complete({
    messages: [
      {
        role: 'system',
        content:
          '你是校园数据库结果页的结构提取器。根据页面的表单、候选条目和可见正文，给出可在浏览器中直接使用的 CSS 选择器。只输出 JSON；不确定的字段留空，禁止编造。'
      },
      { role: 'user', content: promptFor(probe) }
    ],
    temperature: 0.1,
    maxTokens: 1200,
    json: true,
    metadata: { feature: 'campus-page-probe' }
  })
  const parsed = extractJson(completion.content)
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return null
  const record = parsed as Record<string, unknown>
  let filled = 0
  for (const field of CAMPUS_PAGE_FIELDS) {
    const value = record[field]
    if (typeof value !== 'string') continue
    const selector = value.trim()
    if (!selector || selector.length > MAX_SELECTOR || /[<>]/.test(selector)) continue
    candidate[field] = selector
    filled += 1
  }
  if (filled === 0) return null
  candidate.generatedBy = 'ai'
  candidate.aiModel = completion.model || ''
  candidate.confidence = Math.min(0.95, Math.round((0.5 + filled * 0.04) * 100) / 100)
  return candidate
}

export interface ProbeCampusPageOptions {
  browser: CampusBrowser | null
  settings: SettingsStore
  ai: AIService
  request?: CampusPageProbeRequest
}

/** Captures the live campus window's page structure and proposes a schema. */
export async function probeCampusPage(options: ProbeCampusPageOptions): Promise<CampusPageProbeResult> {
  const { browser, settings, ai } = options
  const request = options.request ?? {}
  if (!browser) {
    return {
      probe: emptyProbe(),
      proposed: null,
      warning: '校园窗口不可用：当前环境没有可探测的校园浏览器。'
    }
  }
  const page = browser.currentPage()
  if (!page) {
    return {
      probe: emptyProbe(),
      proposed: null,
      warning: '校园窗口未打开。请先在「校园通道」打开学校门户并登录，再捕获页面结构。'
    }
  }
  const explicitSource = typeof request.source === 'string' ? request.source.trim() : ''
  let raw: RawProbe | null = null
  try {
    raw = await browser.executeInPage<RawProbe>(`(${PROBE_PAGE_FN})()`)
  } catch {
    raw = null
  }
  if (!raw || typeof raw !== 'object') {
    return {
      probe: emptyProbe(),
      proposed: null,
      warning: '无法读取校园页面结构（可能仍在加载或被站点安全策略拦截）。请等待页面加载完成后重试。'
    }
  }

  const url = asText(raw.url, 2000) || page.url
  const title = asText(raw.title, 200) || page.title
  const text = asText(raw.text, MAX_PAGE_TEXT)
  let source = ''
  try {
    source = resolveSource(explicitSource, url, title)
  } catch (error) {
    return {
      probe: emptyProbe(),
      proposed: null,
      warning: (error as Error).message
    }
  }
  const probe: CampusPageProbe = {
    url,
    title,
    source,
    platformId: platformIdFor(source),
    loginWall: Boolean(raw.loginWall) || looksLikeCampusLoginPage(url, text),
    captcha: Boolean(raw.captcha),
    forms: sanitizeForms(raw.forms),
    candidates: sanitizeCandidates(raw.candidates),
    text,
    capturedAt: new Date().toISOString()
  }
  let proposed = proposeCampusPageSchema(probe)
  const warnings: string[] = []
  if (probe.loginWall) warnings.push('页面看起来是登录页，请先完成登录再捕获结构。')
  if (request.useAI && proposed) {
    let hasKey = false
    try {
      hasKey = Boolean(settings.getApiKey().trim())
    } catch {
      hasKey = false
    }
    if (!hasKey) {
      warnings.push('尚未配置 AI 引擎，已使用启发式规则。')
    } else {
      try {
        const refined = await refineCampusPageSchemaWithAI(ai, probe, proposed)
        if (refined) proposed = refined
        else warnings.push('AI 未返回有效选择器，已使用启发式规则。')
      } catch (error) {
        warnings.push(`AI 精修失败：${(error as Error).message}（已使用启发式规则）`)
      }
    }
  }
  return {
    probe,
    proposed,
    ...(warnings.length ? { warning: warnings.join(' ') } : {})
  }
}

/** Thin service wrapper so main/IPC can share one configured probe. */
export class CampusPageProbeService {
  private browser: CampusBrowser | null = null

  constructor(
    private readonly settings: SettingsStore,
    private readonly ai: AIService
  ) {}

  setCampusBrowser(browser: CampusBrowser | null): void {
    this.browser = browser
  }

  probe(request: CampusPageProbeRequest = {}): Promise<CampusPageProbeResult> {
    return probeCampusPage({ browser: this.browser, settings: this.settings, ai: this.ai, request })
  }
}
