#!/usr/bin/env node
/**
 * campus-page 桥的合成 DOM 夹具检查（零外部依赖，Node 20+ / CI ubuntu-latest 可跑）
 *
 * 用法：
 *   node scripts/campus-fixtures.mjs
 *
 * 做法：不启动 Electron / 浏览器，而是在本脚本里实现一个够用的小型 HTML 解析器
 * 与 DOM 模拟层，把 platforms/shared/campus-fixtures/*.html 解析成节点树，用
 * node:vm 在带 location/document/window 的上下文里注入 platforms/shared/campus-page.js，
 * 然后对每个夹具调用 window.sciarkCampus.extract(10, candidateUrl) / probe() /
 * autoSearch()，逐条断言题录形状：
 *   · extraction === 'dom'，adapter 等于期望的适配器 id，且至少 2 条记录
 *   · 字段集合固定为 7 个 { title, authors, year, venue, doi, abstract, url }
 *   · title 已压缩空白；authors 非空且去重；year 是整数；venue 非空且不含卷期页码
 *   · doi 为空或 10.xxxx/… 全小写、无尾部标点；url 是绝对 http(s)
 *   · 再次 normalizeRecord(record) 与自身一致（证明输出确实走了归一化）
 *   · probe() 暴露 url/title/loginWall/captcha/adapter/forms/candidates/text
 * 另外覆盖 login-wall、captcha、entry-search、iframe-search、no-search-input、
 * WebVPN 代理（DOM 探针 / candidateUrl）、siteSearchHints 平台提示与 normalizeRecord 边界用例。
 *
 * 注意：这是对夹具 HTML 的确定性合成 DOM 测试，不访问任何真实校园站点，
 * 也不代表真实站点的页面结构已经过校准（见 platforms/shared/CAMPUS-CALIBRATION.md）。
 */

import { spawnSync } from 'node:child_process'
import { readFileSync, readdirSync, existsSync } from 'node:fs'
import path from 'node:path'
import vm from 'node:vm'
import { fileURLToPath } from 'node:url'

const SCRIPT_FILE = fileURLToPath(import.meta.url)
const ROOT = path.resolve(path.dirname(SCRIPT_FILE), '..')
const SHARED_BRIDGE = path.join(ROOT, 'platforms', 'shared', 'campus-page.js')
const ANDROID_BRIDGE = path.join(ROOT, 'platforms', 'android', 'app', 'src', 'main', 'assets', 'campus-page.js')
const FIXTURE_DIR = path.join(ROOT, 'platforms', 'shared', 'campus-fixtures')
const EXPECTED_VERSION = 'sciark-campus-page@1'
const RECORD_FIELDS = ['title', 'authors', 'year', 'venue', 'doi', 'abstract', 'url']

// ===========================================================================
// 1. 极简 HTML 解析器 + DOM 模拟层（只覆盖 campus-page.js 实际用到的能力）
// ===========================================================================

const VOID_TAGS = new Set([
  'area', 'base', 'br', 'col', 'embed', 'hr', 'img', 'input',
  'link', 'meta', 'param', 'source', 'track', 'wbr'
])

function decodeEntities(text) {
  return String(text).replace(/&(#x[0-9a-f]+|#\d+|amp|lt|gt|quot|apos|nbsp);/gi, (match, code) => {
    const lower = String(code).toLowerCase()
    if (lower === 'amp') return '&'
    if (lower === 'lt') return '<'
    if (lower === 'gt') return '>'
    if (lower === 'quot') return '"'
    if (lower === 'apos') return "'"
    if (lower === 'nbsp') return '\u00a0'
    if (lower.startsWith('#x')) return String.fromCodePoint(parseInt(lower.slice(2), 16))
    if (lower.startsWith('#')) return String.fromCodePoint(parseInt(lower.slice(1), 10))
    return match
  })
}

function parseInlineStyle(value) {
  const style = {}
  const raw = String(value || '')
  const parts = raw.split(';')
  for (const part of parts) {
    const index = part.indexOf(':')
    if (index < 0) continue
    const key = part.slice(0, index).trim().toLowerCase()
    const val = part.slice(index + 1).trim().toLowerCase()
    if (key) style[key] = val
  }
  return style
}

class Event {
  constructor(type, init) {
    const options = init || {}
    this.type = String(type)
    this.bubbles = !!options.bubbles
    this.cancelable = !!options.cancelable
    this.defaultPrevented = false
    this.target = null
    this.currentTarget = null
    this.key = options.key || ''
    this.code = options.code || ''
    this.keyCode = options.keyCode || 0
    this.which = options.which || 0
  }
  preventDefault() {
    this.defaultPrevented = true
  }
  stopPropagation() {
    this.__stopped = true
  }
}

class KeyboardEvent extends Event {}

class TextNode {
  constructor(data, ownerDocument) {
    this.nodeType = 3
    this.data = String(data)
    this.ownerDocument = ownerDocument
    this.parentNode = null
  }
  get parentElement() {
    return this.parentNode && this.parentNode.nodeType === 1 ? this.parentNode : null
  }
  get textContent() {
    return this.data
  }
  get innerText() {
    return this.data
  }
}

class Element {
  constructor(tagName, ownerDocument) {
    this.nodeType = 1
    this.localName = String(tagName).toLowerCase()
    this.tagName = this.localName.toUpperCase()
    this.ownerDocument = ownerDocument
    this.attributes = new Map()
    this.childNodes = []
    this.parentNode = null
    this.__listeners = new Map()
  }
  get parentElement() {
    return this.parentNode && this.parentNode.nodeType === 1 ? this.parentNode : null
  }
  get children() {
    return this.childNodes.filter((node) => node.nodeType === 1)
  }
  get firstElementChild() {
    return this.children[0] || null
  }
  get id() {
    return this.attributes.get('id') || ''
  }
  set id(value) {
    this.attributes.set('id', String(value))
  }
  get className() {
    return this.attributes.get('class') || ''
  }
  set className(value) {
    this.attributes.set('class', String(value))
  }
  get classList() {
    const tokens = this.className.split(/\s+/).filter(Boolean)
    const list = {
      length: tokens.length,
      contains: (token) => tokens.indexOf(token) >= 0,
      item: (index) => tokens[index] || null
    }
    for (let i = 0; i < tokens.length; i += 1) list[i] = tokens[i]
    return list
  }
  get style() {
    return parseInlineStyle(this.getAttribute('style'))
  }
  getAttribute(name) {
    const key = String(name).toLowerCase()
    return this.attributes.has(key) ? this.attributes.get(key) : null
  }
  hasAttribute(name) {
    return this.attributes.has(String(name).toLowerCase())
  }
  setAttribute(name, value) {
    this.attributes.set(String(name).toLowerCase(), String(value))
  }
  removeAttribute(name) {
    this.attributes.delete(String(name).toLowerCase())
  }
  get textContent() {
    let out = ''
    for (const child of this.childNodes) out += child.textContent
    return out
  }
  get innerText() {
    return this.textContent
  }
  __hidden() {
    const style = this.style
    if (style.display === 'none' || style.visibility === 'hidden') return true
    if (this.hasAttribute('hidden')) return true
    let current = this
    while (current && current.nodeType === 1) {
      if (current.localName === 'head') return true
      current = current.parentNode
    }
    return false
  }
  getBoundingClientRect() {
    if (this.__hidden()) return { width: 0, height: 0, top: 0, left: 0, right: 0, bottom: 0 }
    return { width: 120, height: 24, top: 0, left: 0, right: 120, bottom: 24 }
  }
  focus() {
    const view = this.ownerDocument && this.ownerDocument.defaultView
    if (view) view.__focused = this
  }
  click() {
    const view = this.ownerDocument && this.ownerDocument.defaultView
    if (view) view.__clicks.push(this)
    this.dispatchEvent(new Event('click', { bubbles: true }))
  }
  submit() {
    const view = this.ownerDocument && this.ownerDocument.defaultView
    if (view) view.__submissions.push({ form: this, method: 'submit', submitter: null })
  }
  requestSubmit(submitter) {
    const view = this.ownerDocument && this.ownerDocument.defaultView
    if (view) view.__submissions.push({ form: this, method: 'requestSubmit', submitter: submitter || null })
  }
  addEventListener(type, listener) {
    const key = String(type)
    if (!this.__listeners.has(key)) this.__listeners.set(key, [])
    this.__listeners.get(key).push(listener)
  }
  removeEventListener(type, listener) {
    const list = this.__listeners.get(String(type)) || []
    const index = list.indexOf(listener)
    if (index >= 0) list.splice(index, 1)
  }
  dispatchEvent(event) {
    if (!event.target) event.target = this
    const view = this.ownerDocument && this.ownerDocument.defaultView
    if (view && view.__events) view.__events.push({ type: event.type, target: this })
    let current = this
    while (current && current.nodeType === 1) {
      event.currentTarget = current
      const list = current.__listeners.get(event.type) || []
      for (const listener of list) listener.call(current, event)
      if (!event.bubbles || event.__stopped) break
      current = current.parentElement
    }
    return !event.defaultPrevented
  }
  get contentDocument() {
    if (this.localName !== 'iframe') return null
    if (this.__contentDocument === undefined) {
      this.__contentDocument = null
      if (this.hasAttribute('srcdoc')) {
        const base = (this.ownerDocument && this.ownerDocument.__url) || 'about:blank'
        const view = this.ownerDocument ? this.ownerDocument.defaultView : null
        this.__contentDocument = parseDocument(this.getAttribute('srcdoc') || '', base, view)
      }
    }
    return this.__contentDocument
  }
  matches(selector) {
    const groups = parseSelectorList(selector)
    for (const parts of groups) {
      if (matchesComplex(this, parts, parts.length - 1)) return true
    }
    return false
  }
  closest(selector) {
    const groups = parseSelectorList(selector)
    let current = this
    while (current && current.nodeType === 1) {
      for (const parts of groups) {
        if (matchesComplex(current, parts, parts.length - 1)) return current
      }
      current = current.parentElement
    }
    return null
  }
  querySelectorAll(selector) {
    return querySelectorAllIn(this, selector)
  }
  querySelector(selector) {
    return querySelectorAllIn(this, selector)[0] || null
  }
}

class HTMLInputElement extends Element {}

Object.defineProperty(HTMLInputElement.prototype, 'value', {
  configurable: true,
  enumerable: true,
  get() {
    if (this.__value !== undefined) return this.__value
    const attr = this.getAttribute('value')
    return attr === null ? '' : attr
  },
  set(value) {
    this.__value = String(value)
  }
})

class Document {
  constructor(url, defaultView) {
    this.nodeType = 9
    this.__url = url
    this.defaultView = defaultView
    this.childNodes = []
  }
  get children() {
    return this.childNodes.filter((node) => node.nodeType === 1)
  }
  get documentElement() {
    const kids = this.children
    for (const child of kids) if (child.localName === 'html') return child
    return kids[0] || null
  }
  get head() {
    const html = this.documentElement
    return html ? html.querySelector('head') : null
  }
  get body() {
    const html = this.documentElement
    return html ? html.querySelector('body') : null
  }
  get title() {
    const node = this.querySelector('title')
    return node ? node.textContent.replace(/\s+/g, ' ').trim() : ''
  }
  get readyState() {
    return 'complete'
  }
  querySelectorAll(selector) {
    return querySelectorAllIn(this, selector)
  }
  querySelector(selector) {
    return querySelectorAllIn(this, selector)[0] || null
  }
  getElementById(id) {
    const wanted = String(id)
    const all = walkElements(this)
    return all.find((el) => el.id === wanted) || null
  }
}

function createElement(tagName, doc) {
  if (tagName === 'input') return new HTMLInputElement(tagName, doc)
  return new Element(tagName, doc)
}

function parseDocument(html, url, defaultView) {
  const doc = new Document(url, defaultView)
  const stack = [doc]
  const src = String(html == null ? '' : html)
  let i = 0

  function addText(raw) {
    if (!raw) return
    const parent = stack[stack.length - 1]
    const text = decodeEntities(raw)
    if (!text) return
    const node = new TextNode(text, doc)
    node.parentNode = parent
    parent.childNodes.push(node)
  }

  while (i < src.length) {
    const lt = src.indexOf('<', i)
    if (lt < 0) {
      addText(src.slice(i))
      break
    }
    if (lt > i) addText(src.slice(i, lt))
    if (src.startsWith('<!--', lt)) {
      const end = src.indexOf('-->', lt + 4)
      i = end < 0 ? src.length : end + 3
      continue
    }
    if (src.startsWith('<!', lt) || src.startsWith('<?', lt)) {
      const end = src.indexOf('>', lt + 2)
      i = end < 0 ? src.length : end + 1
      continue
    }
    if (src.startsWith('</', lt)) {
      const match = /^<\/\s*([A-Za-z][A-Za-z0-9-]*)[^>]*>/.exec(src.slice(lt))
      if (match) {
        const name = match[1].toLowerCase()
        for (let s = stack.length - 1; s >= 1; s -= 1) {
          if (stack[s].localName === name) {
            stack.length = s
            break
          }
        }
        i = lt + match[0].length
      } else {
        i = lt + 2
      }
      continue
    }
    if (!/[A-Za-z]/.test(src[lt + 1] || '')) {
      addText('<')
      i = lt + 1
      continue
    }
    let j = lt + 1
    while (j < src.length && /[A-Za-z0-9-]/.test(src[j])) j += 1
    const tagName = src.slice(lt + 1, j).toLowerCase()
    const el = createElement(tagName, doc)
    let selfClosing = false
    while (j < src.length) {
      while (j < src.length && /\s/.test(src[j])) j += 1
      if (src[j] === '>') {
        j += 1
        break
      }
      if (src[j] === '/' && src[j + 1] === '>') {
        selfClosing = true
        j += 2
        break
      }
      if (src[j] === '/') {
        j += 1
        continue
      }
      let k = j
      while (k < src.length && !/[\s=/>]/.test(src[k])) k += 1
      if (k === j) {
        j += 1
        continue
      }
      const attrName = src.slice(j, k).toLowerCase()
      j = k
      while (j < src.length && /\s/.test(src[j])) j += 1
      let attrValue = ''
      if (src[j] === '=') {
        j += 1
        while (j < src.length && /\s/.test(src[j])) j += 1
        const quote = src[j]
        if (quote === '"' || quote === "'") {
          j += 1
          const end = src.indexOf(quote, j)
          attrValue = src.slice(j, end < 0 ? src.length : end)
          j = end < 0 ? src.length : end + 1
        } else {
          let e = j
          while (e < src.length && !/[\s>]/.test(src[e])) e += 1
          attrValue = src.slice(j, e)
          j = e
        }
      }
      el.attributes.set(attrName, decodeEntities(attrValue))
    }
    el.parentNode = stack[stack.length - 1]
    stack[stack.length - 1].childNodes.push(el)
    if (tagName === 'script' || tagName === 'style') {
      const closeRe = new RegExp('</' + tagName + '\\s*>', 'i')
      const match = closeRe.exec(src.slice(j))
      j = match ? j + match.index + match[0].length : src.length
    } else if (!selfClosing && !VOID_TAGS.has(tagName)) {
      stack.push(el)
    }
    i = j
  }
  return doc
}

function walkElements(root, out) {
  const result = out || []
  if (!root || !root.childNodes) return result
  for (const child of root.childNodes) {
    if (child.nodeType === 1) {
      result.push(child)
      walkElements(child, result)
    }
  }
  return result
}

// ---- CSS 选择器（tag / #id / .class / [attr op value i] / 组合符 / 逗号 / 少量伪类）----

function splitTopLevel(text, separator) {
  const parts = []
  let depth = 0
  let quote = ''
  let start = 0
  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i]
    if (quote) {
      if (ch === quote) quote = ''
      continue
    }
    if (ch === '"' || ch === "'") quote = ch
    else if (ch === '[' || ch === '(') depth += 1
    else if (ch === ']' || ch === ')') depth -= 1
    else if (ch === separator && depth === 0) {
      parts.push(text.slice(start, i))
      start = i + 1
    }
  }
  parts.push(text.slice(start))
  return parts
}

function parseAttrSelector(inner) {
  const match = /^\s*([^\s~|^$*=\]]+)\s*(?:([*^$|~]?=)\s*(?:"([^"]*)"|'([^']*)'|([^\s\]]+))(?:\s+([iIsS]))?\s*)?$/.exec(inner)
  if (!match) return null
  let value = match[3] !== undefined ? match[3] : match[4] !== undefined ? match[4] : match[5]
  if (value === undefined) value = null
  return {
    name: match[1].toLowerCase(),
    op: match[2] || null,
    value,
    caseInsensitive: !!match[6] && match[6].toLowerCase() === 'i'
  }
}

function parseCompound(text) {
  const spec = { tag: null, id: null, classes: [], attrs: [], pseudos: [] }
  let i = 0
  while (i < text.length) {
    const ch = text[i]
    if (ch === '*') {
      spec.tag = '*'
      i += 1
    } else if (ch === '#') {
      const match = /^[\w\u4e00-\u9fa5-]+/.exec(text.slice(i + 1))
      if (!match) return null
      spec.id = match[0]
      i += 1 + match[0].length
    } else if (ch === '.') {
      const match = /^[\w\u4e00-\u9fa5-]+/.exec(text.slice(i + 1))
      if (!match) return null
      spec.classes.push(match[0])
      i += 1 + match[0].length
    } else if (ch === '[') {
      let j = i + 1
      let quote = ''
      while (j < text.length) {
        const c = text[j]
        if (quote) {
          if (c === quote) quote = ''
        } else if (c === '"' || c === "'") quote = c
        else if (c === ']') break
        j += 1
      }
      if (j >= text.length) return null
      const attr = parseAttrSelector(text.slice(i + 1, j))
      if (!attr) return null
      spec.attrs.push(attr)
      i = j + 1
    } else if (ch === ':') {
      const match = /^[a-zA-Z-]+/.exec(text.slice(i + 1))
      if (!match) return null
      const name = match[0].toLowerCase()
      i += 1 + match[0].length
      let arg = ''
      if (text[i] === '(') {
        let depth = 1
        i += 1
        const start = i
        while (i < text.length && depth > 0) {
          if (text[i] === '(') depth += 1
          else if (text[i] === ')') depth -= 1
          if (depth > 0) i += 1
        }
        arg = text.slice(start, i)
        if (text[i] === ')') i += 1
      }
      spec.pseudos.push({ name, arg })
    } else {
      const match = /^[A-Za-z][A-Za-z0-9-]*/.exec(text.slice(i))
      if (!match) return null
      spec.tag = match[0].toLowerCase()
      i += match[0].length
    }
  }
  return spec
}

function parseComplex(selector) {
  const text = String(selector).trim()
  const parts = []
  let i = 0
  while (i < text.length) {
    let sawSpace = false
    while (i < text.length && /\s/.test(text[i])) {
      sawSpace = true
      i += 1
    }
    if (i >= text.length) break
    let combinator = null
    if (text[i] === '>') {
      combinator = '>'
      i += 1
      while (i < text.length && /\s/.test(text[i])) i += 1
    } else if (sawSpace) {
      combinator = ' '
    }
    const start = i
    let bracket = 0
    let paren = 0
    let quote = ''
    while (i < text.length) {
      const ch = text[i]
      if (quote) {
        if (ch === quote) quote = ''
        i += 1
        continue
      }
      if (ch === '"' || ch === "'") quote = ch
      else if (ch === '[') bracket += 1
      else if (ch === ']') bracket -= 1
      else if (ch === '(') paren += 1
      else if (ch === ')') paren -= 1
      else if (bracket === 0 && paren === 0 && (/\s/.test(ch) || ch === '>')) break
      i += 1
    }
    const compound = parseCompound(text.slice(start, i))
    if (!compound) return null
    parts.push({ compound, combinator: parts.length === 0 ? null : combinator || ' ' })
  }
  return parts.length ? parts : null
}

const selectorCache = new Map()

function parseSelectorList(selector) {
  const key = String(selector)
  if (selectorCache.has(key)) return selectorCache.get(key)
  const groups = []
  for (const raw of splitTopLevel(key, ',')) {
    const trimmed = raw.trim()
    if (!trimmed) continue
    const parts = parseComplex(trimmed)
    if (!parts) throw new Error('unsupported selector: ' + key)
    groups.push(parts)
  }
  selectorCache.set(key, groups)
  return groups
}

function matchNth(index, arg) {
  const text = String(arg).replace(/\s+/g, '').toLowerCase()
  if (text === 'odd') return index % 2 === 1
  if (text === 'even') return index % 2 === 0
  if (/^\d+$/.test(text)) return index === parseInt(text, 10)
  const match = /^([+-]?\d*)n([+-]\d+)?$/.exec(text)
  if (!match) return false
  const step = match[1] === '' || match[1] === '+' ? 1 : match[1] === '-' ? -1 : parseInt(match[1], 10)
  const offset = match[2] ? parseInt(match[2], 10) : 0
  if (step === 0) return index === offset
  const diff = index - offset
  return diff * step >= 0 && diff % step === 0
}

function matchAttr(el, attr) {
  if (!el.hasAttribute(attr.name)) return false
  if (!attr.op) return true
  let actual = el.getAttribute(attr.name)
  let expected = attr.value == null ? '' : String(attr.value)
  if (attr.caseInsensitive) {
    actual = actual.toLowerCase()
    expected = expected.toLowerCase()
  }
  switch (attr.op) {
    case '=':
      return actual === expected
    case '*=':
      return expected !== '' && actual.indexOf(expected) >= 0
    case '^=':
      return expected !== '' && actual.indexOf(expected) === 0
    case '$=':
      return expected !== '' && actual.endsWith(expected)
    case '~=':
      return expected !== '' && actual.split(/\s+/).indexOf(expected) >= 0
    case '|=':
      return actual === expected || actual.startsWith(expected + '-')
    default:
      return false
  }
}

function matchPseudo(el, pseudo, groups) {
  if (pseudo.name === 'nth-child' || pseudo.name === 'nth-of-type') {
    const parent = el.parentElement
    if (!parent) return false
    let siblings = parent.children
    if (pseudo.name === 'nth-of-type') siblings = siblings.filter((s) => s.localName === el.localName)
    const index = siblings.indexOf(el) + 1
    return index > 0 && matchNth(index, pseudo.arg)
  }
  if (pseudo.name === 'first-child') {
    const parent = el.parentElement
    return !!parent && parent.children[0] === el
  }
  if (pseudo.name === 'last-child') {
    const parent = el.parentElement
    const kids = parent ? parent.children : []
    return kids.length > 0 && kids[kids.length - 1] === el
  }
  if (pseudo.name === 'first-of-type' || pseudo.name === 'last-of-type') {
    const parent = el.parentElement
    if (!parent) return false
    const same = parent.children.filter((s) => s.localName === el.localName)
    return pseudo.name === 'first-of-type' ? same[0] === el : same[same.length - 1] === el
  }
  if (pseudo.name === 'not') {
    const inner = parseSelectorList(pseudo.arg)
    return !inner.some((parts) => matchesComplex(el, parts, parts.length - 1))
  }
  if (pseudo.name === 'scope') return true
  return false
}

function matchesCompound(el, spec) {
  if (!spec) return false
  if (spec.tag && spec.tag !== '*' && el.localName !== spec.tag) return false
  if (spec.id && el.id !== spec.id) return false
  if (spec.classes.length) {
    const tokens = el.className.split(/\s+/).filter(Boolean)
    for (const name of spec.classes) if (tokens.indexOf(name) < 0) return false
  }
  for (const attr of spec.attrs) if (!matchAttr(el, attr)) return false
  for (const pseudo of spec.pseudos) if (!matchPseudo(el, pseudo)) return false
  return true
}

function matchesComplex(el, parts, index) {
  if (!el || el.nodeType !== 1) return false
  if (!matchesCompound(el, parts[index].compound)) return false
  if (index === 0) return true
  const combinator = parts[index].combinator
  if (combinator === '>') {
    const parent = el.parentElement
    return !!parent && matchesComplex(parent, parts, index - 1)
  }
  let ancestor = el.parentElement
  while (ancestor) {
    if (matchesComplex(ancestor, parts, index - 1)) return true
    ancestor = ancestor.parentElement
  }
  return false
}

function querySelectorAllIn(root, selector) {
  const groups = parseSelectorList(selector)
  const out = []
  const seen = new Set()
  const candidates = walkElements(root)
  for (const el of candidates) {
    for (const parts of groups) {
      if (matchesComplex(el, parts, parts.length - 1)) {
        if (!seen.has(el)) {
          seen.add(el)
          out.push(el)
        }
        break
      }
    }
  }
  return out
}

// ===========================================================================
// 2. 把夹具 HTML 装进 vm 上下文并注入 campus-page.js
// ===========================================================================

let BRIDGE_SOURCE = ''

function createPage(html, url) {
  const parsed = new URL(url)
  const win = {
    location: {
      href: parsed.href,
      protocol: parsed.protocol,
      host: parsed.host,
      hostname: parsed.hostname,
      port: parsed.port,
      pathname: parsed.pathname,
      search: parsed.search,
      hash: parsed.hash,
      origin: parsed.origin,
      toString() {
        return parsed.href
      }
    },
    navigator: { userAgent: 'SciArkCampusFixtures/1' },
    innerWidth: 1280,
    innerHeight: 900,
    __clicks: [],
    __submissions: [],
    __events: [],
    __focused: null,
    URL,
    Event,
    KeyboardEvent,
    HTMLInputElement,
    CSS: {
      escape(value) {
        return String(value).replace(/[^a-zA-Z0-9_\u4e00-\u9fa5-]/g, (ch) => '\\' + ch)
      }
    }
  }
  win.window = win
  win.self = win
  win.top = win
  win.getComputedStyle = (node) => ({
    display: node && typeof node.__hidden === 'function' && node.__hidden() ? 'none' : 'block',
    visibility: 'visible'
  })
  win.addEventListener = function () {}
  win.removeEventListener = function () {}
  win.document = parseDocument(html, url, win)
  const context = vm.createContext(win)
  vm.runInContext(BRIDGE_SOURCE, context, { filename: 'campus-page.js' })
  if (!win.sciarkCampus) throw new Error('campus-page.js 注入了但没有暴露 window.sciarkCampus')
  return { window: win, document: win.document, context, url: parsed.href }
}

function loadFixturePage(file, host, pathname) {
  const html = readFileSync(path.join(FIXTURE_DIR, file), 'utf8')
  const url = 'https://' + host + (pathname || '/')
  return createPage(html, url)
}


// 3. 夹具表：31 个适配器对应的夹具、主机、期望首条题录
// ===========================================================================

/** 每个适配器：夹具文件、真实入口主机、期望适配器 id、首条记录的关键字段。 */
const ADAPTER_CASES = [
  {
    id: 'cnki', fixture: 'cnki.html', host: 'kns.cnki.net', path: '/kns8s/defaultresult/index?kw=test',
    title: '深度 学习在 医学影像中的应用', authors: ['张三', '李四'], year: 2024, venue: '计算机学报', doi: '10.1145/abc.123'
  },
  {
    id: 'webofscience', fixture: 'webofscience.html', host: 'www.webofscience.com', path: '/wos/woscc/basic-search',
    title: 'Single-cell Atlas of the Human Lung', authors: ['A. Smith', 'B. Jones'], year: 2024, venue: 'Nature Communications', doi: '10.1038/s41467-024-1234567'
  },
  {
    id: 'sciencedirect', fixture: 'sciencedirect.html', host: 'www.sciencedirect.com', path: '/search?qs=test',
    title: 'Circular Economy Practices in Urban Waste Management', authors: ['A. Smith', 'B. Jones'], year: 2024, venue: 'Journal of Cleaner Production', doi: '10.1016/j.jclepro.2024.01.001'
  },
  {
    id: 'ieee', fixture: 'ieee.html', host: 'ieeexplore.ieee.org', path: '/search/searchresult.jsp?queryText=test',
    title: 'A Unified Framework for Medical Image Segmentation', authors: ['Wei Zhang', 'Na Li'], year: 2024, venue: 'IEEE Transactions on Medical Imaging', doi: '10.1109/tmi.2024.1234567'
  },
  {
    id: 'scifinder', fixture: 'scifinder.html', host: 'scifinder-n.cas.org', path: '/search',
    title: 'Catalytic Conversion of Carbon Dioxide to Methanol', authors: ['Wei Zhang', 'Na Li'], year: 2024, venue: 'Journal of the American Chemical Society', doi: '10.1021/jacs.4c00001'
  },
  {
    id: 'wiley', fixture: 'wiley.html', host: 'onlinelibrary.wiley.com', path: '/action/doSearch?AllField=test',
    title: 'Fungal Diversity in Urban Soils', authors: ['Wei Zhang', 'Na Li'], year: 2024, venue: 'Journal of Food Science', doi: '10.1111/jfs.12345'
  },
  {
    id: 'wanfang', fixture: 'wanfang.html', host: 's.wanfangdata.com.cn', path: '/paper?q=test',
    title: '慢性病管理中的 数字 健康干预效果分析', authors: ['张三', '李四'], year: 2024, venue: '中华医学杂志', doi: ''
  },
  {
    id: 'acs', fixture: 'acs.html', host: 'pubs.acs.org', path: '/action/doSearch?AllField=test',
    title: 'Electrocatalytic Seawater Splitting on NiFe-LDH', authors: ['Wei Zhang', 'Na Li'], year: 2024, venue: 'ACS Catalysis', doi: '10.1021/acscatal.4c01234'
  },
  {
    id: 'rsc', fixture: 'rsc.html', host: 'pubs.rsc.org', path: '/en/results?searchtext=test',
    title: 'Interface Engineering for Oxygen Evolution Catalysts', authors: ['A. Smith', 'B. Jones'], year: 2024, venue: 'Journal of Materials Chemistry A', doi: '10.1039/d4ta01234a'
  },
  {
    id: 'cqvip', fixture: 'cqvip.html', host: 'qikan.cqvip.com', path: '/Qikan/Search/Index?key=test',
    title: '高校 图书馆 数字资源建设绩效评价', authors: ['李雷', '韩梅梅'], year: 2024, venue: '图书情报工作', doi: ''
  },
  {
    id: 'scholar', fixture: 'scholar.html', host: 'scholar.google.com', path: '/scholar?q=test',
    title: '面向 低资源 场景的 机器翻译方法综述', authors: ['张三', '李四'], year: 2024, venue: '计算机学报', doi: ''
  },
  {
    id: 'guodao-dds', fixture: 'guodao-dds.html', host: 'dds.guodao.cn', path: '/result?fast=test',
    title: '面向 复杂场景的 多模态检索方法研究', authors: ['刘洋', '陈静'], year: 2023, venue: '清华大学', doi: '10.1234/guodao.2023.001'
  },
  {
    id: 'metel', fixture: 'metel.html', host: 'www.metel.cn', path: '/search/fast/course?complex=test',
    title: '材料力学 课程教学视频', authors: ['王建国'], year: 2024, venue: '材料力学', doi: ''
  },
  {
    id: 'chaoxing', fixture: 'chaoxing.html', host: 'www.sslibrary.com', path: '/book/search?sw=test&Field=1',
    title: '图书馆学概论 修订版', authors: ['吴慰慈', '董焱'], year: 2019, venue: '国家图书馆出版社', doi: ''
  },
  {
    id: 'apabi', fixture: 'apabi.html', host: 'www.apabi.com', path: '/',
    title: '电子图书 元数据规范与应用', authors: ['陈源蒸', '张建勇'], year: 2020, venue: '北京大学出版社', doi: ''
  },
  {
    id: 'drcnet', fixture: 'drcnet.html', host: 'www.drcnet.com.cn', path: '/',
    title: '数字经济 驱动 制造业转型升级研究', authors: ['王伟'], year: 2024, venue: '宏观经济研究', doi: ''
  },
  {
    id: 'bjinfobank', fixture: 'bjinfobank.html', host: 'www.bjinfobank.com', path: '/indexShow.do?method=index',
    title: '中国 上市公司 财务绩效分析', authors: ['赵敏'], year: 2023, venue: '财经研究', doi: ''
  },
  {
    id: 'pkulaw', fixture: 'pkulaw.html', host: 'www.pkulaw.com', path: '/',
    title: '中华人民共和国 民法典 合同编解读', authors: ['王利明'], year: 2020, venue: '中国人民大学出版社', doi: ''
  },
  {
    id: 'zhiyuebook', fixture: 'zhiyuebook.html', host: 'www.zhiyuebook.com', path: '/result?k=test&type=keyword',
    title: '人工智能 基础 与应用', authors: ['刘伟', '陈晨'], year: 2022, venue: '电子工业出版社', doi: ''
  },
  {
    id: 'yanzhi', fixture: 'yanzhi.html', host: 'yanzhi.kingbooks.com.cn', path: '/paper/zs.py?k=test',
    title: '碳纳米管 复合材料 力学性能研究', authors: ['陈刚', '李雪'], year: 2024, venue: '材料工程学报', doi: '10.1234/yanzhi.2024.001'
  },
  {
    id: 'jd-reading', fixture: 'jd-reading.html', host: 'm-tob.jd.com', path: '/search_dosearch?serch=test',
    title: '数据科学 导论 与实践', authors: ['周涛', '刘芳'], year: 2022, venue: '电子工业出版社', doi: ''
  },
  {
    id: 'qq-reading', fixture: 'qq-reading.html', host: 'jinghecx.com', path: '/responsive/list?keyword=test',
    title: '现代 软件工程 方法与实践', authors: ['李强', '王敏'], year: 2020, venue: '清华大学出版社', doi: ''
  },
  {
    id: 'chineseall', fixture: 'chineseall.html', host: 'www.chineseall.cn', path: '/search/keyword?keyword=test',
    title: '中国 传统文化 经典导读', authors: ['王蒙', '李辉'], year: 2023, venue: '中华书局', doi: ''
  },
  {
    id: 'zhangyue', fixture: 'zhangyue.html', host: 'se.zhangyue.com', path: '/channel/index',
    title: '现代 经济学 原理', authors: ['林毅'], year: 2022, venue: '北京大学出版社', doi: ''
  },
  {
    id: 'zhibo', fixture: 'zhibo.html', host: 'www.zbscholar.cn', path: '/',
    title: 'Graph Neural Networks for Molecular Property Prediction', authors: ['Wei Zhang', 'Na Li'], year: 2024, venue: 'Journal of Chemical Information and Modeling', doi: '10.1021/acs.jcim.4c00123'
  },
  {
    id: 'zhixin-psy', fixture: 'zhixin-psy.html', host: 'www.zxpsy.net', path: '/',
    title: '大学生 焦虑情绪 干预策略研究', authors: ['刘芳', '张敏'], year: 2023, venue: '心理科学进展', doi: ''
  },
  {
    id: 'iresearchbook', fixture: 'iresearchbook.html', host: 'www.iresearchbook.cn', path: '/',
    title: 'Principles of Organic Chemistry', authors: ['John Smith', 'Mary Jones'], year: 2021, venue: 'Wiley', doi: ''
  },
  {
    id: 'traditional-culture', fixture: 'traditional-culture.html', host: 'www.hnhzjcm.com', path: '/huazhijie_pc/',
    title: '中国 古建筑 营造技艺', authors: ['梁思成'], year: 2022, venue: '建筑文化', doi: ''
  },
  {
    id: 'cipread', fixture: 'cipread.html', host: 'www.cipread.cn', path: '/',
    title: '化工 原理 与工艺', authors: ['张宏伟'], year: 2023, venue: '化学工业出版社', doi: ''
  },
  {
    id: 'lrts', fixture: 'lrts.html', host: 'www.lrts.me', path: '/',
    title: '三国 演义 有声版', authors: ['罗贯中'], year: 2020, venue: '人民文学出版社', doi: ''
  },
  {
    id: 'zhishi-shijie', fixture: 'zhishi-shijie.html', host: 'zk.libvideo.com', path: '/',
    title: '宇宙 起源 与演化纪录片', authors: ['BBC 自然历史部'], year: 2022, venue: '天文科普', doi: ''
  }
]

// ===========================================================================
// 4. 断言与行为测试
// ===========================================================================

function validateRecord(where, record, index) {
  const problems = []
  const label = where + ' 第' + (index + 1) + '条'
  if (!record || typeof record !== 'object') return [label + ' 不是对象']
  const keys = Object.keys(record).sort().join(',')
  if (keys !== RECORD_FIELDS.slice().sort().join(',')) problems.push(label + ' 字段集合异常：[' + keys + ']')
  if (typeof record.title !== 'string' || record.title.length === 0) problems.push(label + ' title 为空')
  else {
    if (/\s{2,}/.test(record.title)) problems.push(label + ' title 空白未压缩：' + JSON.stringify(record.title))
    if (record.title !== record.title.trim()) problems.push(label + ' title 首尾有空白')
    if (record.title.length > 400) problems.push(label + ' title 超过 400 字符')
  }
  if (!Array.isArray(record.authors) || record.authors.length === 0) problems.push(label + ' authors 为空')
  else {
    const seen = new Set()
    for (const author of record.authors) {
      if (typeof author !== 'string' || author.length === 0) problems.push(label + ' authors 含空项')
      else if (author !== author.trim()) problems.push(label + ' 作者首尾有空白：' + JSON.stringify(author))
      else {
        const key = author.toLowerCase()
        if (seen.has(key)) problems.push(label + ' 作者重复：' + author)
        seen.add(key)
      }
    }
  }
  if (!Number.isInteger(record.year)) problems.push(label + ' year 必须是整数，实际 ' + JSON.stringify(record.year))
  else if (record.year < 1900 || record.year > 2100) problems.push(label + ' year 超出合理范围：' + record.year)
  if (typeof record.venue !== 'string' || record.venue.length === 0) problems.push(label + ' venue 为空')
  else {
    if (/(?:Year|Volume|Issue|Pages|DOI)\s*:/i.test(record.venue)) problems.push(label + ' venue 混进卷期页码：' + JSON.stringify(record.venue))
    if (record.venue !== record.venue.trim()) problems.push(label + ' venue 首尾有空白')
  }
  if (typeof record.doi !== 'string') problems.push(label + ' doi 必须是字符串')
  else if (record.doi !== '') {
    if (!/^10\.\d{4,9}\/\S+$/.test(record.doi)) problems.push(label + ' doi 格式不对：' + JSON.stringify(record.doi))
    if (/[A-Z]/.test(record.doi)) problems.push(label + ' doi 未转小写：' + record.doi)
    if (/[.,;:]$/.test(record.doi)) problems.push(label + ' doi 尾部仍有标点：' + record.doi)
  }
  if (typeof record.abstract !== 'string') problems.push(label + ' abstract 必须是字符串')
  if (typeof record.url !== 'string' || record.url === '') problems.push(label + ' url 为空')
  else if (!/^https?:\/\//i.test(record.url)) problems.push(label + ' url 不是绝对 http(s) 地址：' + JSON.stringify(record.url))
  return problems
}

function validateProbe(where, probe, expectedUrl, expectedAdapter) {
  const problems = []
  if (!probe || typeof probe !== 'object') return [where + ' probe() 未返回对象']
  if (probe.url !== expectedUrl) problems.push(where + ' probe().url 应为 ' + expectedUrl + '，实际 ' + JSON.stringify(probe.url))
  if (typeof probe.title !== 'string') problems.push(where + ' probe().title 不是字符串')
  if (typeof probe.loginWall !== 'boolean') problems.push(where + ' probe().loginWall 不是布尔值')
  if (typeof probe.captcha !== 'boolean') problems.push(where + ' probe().captcha 不是布尔值')
  if (typeof probe.adapter !== 'string' || probe.adapter.length === 0) problems.push(where + ' probe().adapter 不是非空字符串')
  else if (expectedAdapter && probe.adapter !== expectedAdapter) problems.push(where + ' probe().adapter 应为 ' + expectedAdapter + '，实际 ' + JSON.stringify(probe.adapter))
  if (!Array.isArray(probe.forms)) problems.push(where + ' probe().forms 不是数组')
  if (!Array.isArray(probe.candidates)) problems.push(where + ' probe().candidates 不是数组')
  if (typeof probe.text !== 'string' || probe.text.length === 0) problems.push(where + ' probe().text 为空')
  return problems
}

function formatDiff(expected, actual) {
  return '应为 ' + JSON.stringify(expected) + '，实际 ' + JSON.stringify(actual)
}

function testAdapterCase(item) {
  const problems = []
  const where = item.id
  const page = loadFixturePage(item.fixture, item.host, item.path)
  const api = page.window.sciarkCampus
  const result = api.extract(10)
  const probe = api.probe()

  if (api.version !== EXPECTED_VERSION) problems.push(where + ' version ' + formatDiff(EXPECTED_VERSION, api.version))
  if (result.extraction !== 'dom') problems.push(where + ' extraction ' + formatDiff('dom', result.extraction))
  if (result.adapter !== item.id) problems.push(where + ' extract().adapter ' + formatDiff(item.id, result.adapter))
  problems.push(...validateProbe(where, probe, result.url, item.id))
  if (probe.loginWall !== false) problems.push(where + ' probe().loginWall 应为 false')
  if (probe.captcha !== false) problems.push(where + ' probe().captcha 应为 false')
  if (!Array.isArray(result.records) || result.records.length !== 2) {
    problems.push(where + ' 应恰好提取 2 条记录，实际 ' + (result.records ? result.records.length : '非数组'))
    if (!Array.isArray(result.records) || result.records.length === 0) return { id: item.id, problems }
  }
  result.records.forEach((record, index) => {
    problems.push(...validateRecord(where, record, index))
    const again = api.normalizeRecord(record)
    if (JSON.stringify(again) !== JSON.stringify(record)) problems.push(where + ' 第' + (index + 1) + '条 再次 normalizeRecord 不一致（未走归一化）')
  })
  const first = result.records[0]
  if (first.title !== item.title) problems.push(where + ' 首条 title ' + formatDiff(item.title, first.title))
  if (JSON.stringify(first.authors) !== JSON.stringify(item.authors)) problems.push(where + ' 首条 authors ' + formatDiff(item.authors, first.authors))
  if (first.year !== item.year) problems.push(where + ' 首条 year ' + formatDiff(item.year, first.year))
  if (first.venue !== item.venue) problems.push(where + ' 首条 venue ' + formatDiff(item.venue, first.venue))
  if (first.doi !== item.doi) problems.push(where + ' 首条 doi ' + formatDiff(item.doi, first.doi))
  if (!first.url.startsWith('https://' + item.host + '/')) problems.push(where + ' 首条 url 应基于当前主机，实际 ' + JSON.stringify(first.url))
  if (result.warning !== '') problems.push(where + ' 有记录时 warning 应为空字符串，实际 ' + JSON.stringify(result.warning))
  return { id: item.id, problems, records: result.records, adapter: result.adapter }
}

// ---- 行为用例：登录墙 / 验证码 / 入口检索 / iframe / 无检索框 ----

function testLoginWallFixture() {
  const problems = []
  const page = loadFixturePage('login-wall.html', 'wvpn.example.edu.cn', '/cas/login')
  const api = page.window.sciarkCampus
  const probe = api.probe()
  const result = api.extract(10)
  problems.push(...validateProbe('login-wall', probe, result.url, 'generic'))
  if (probe.loginWall !== true) problems.push('login-wall probe().loginWall 应为 true')
  if (probe.captcha !== false) problems.push('login-wall probe().captcha 应为 false')
  if (result.extraction !== 'none') problems.push('login-wall extract().extraction 应为 none，实际 ' + JSON.stringify(result.extraction))
  if (result.records.length !== 0) problems.push('login-wall 不应提取到记录')
  if (!result.warning || !result.warning.includes('登录页')) problems.push('login-wall warning 应提示登录页，实际 ' + JSON.stringify(result.warning))
  const auto = api.autoSearch('数字图书馆')
  if (auto.submitted !== false) problems.push('login-wall autoSearch().submitted 应为 false')
  if (auto.reason !== 'login-wall') problems.push('login-wall autoSearch().reason 应为 login-wall，实际 ' + JSON.stringify(auto.reason))
  if (auto.adapter !== 'generic') problems.push('login-wall autoSearch().adapter 应为 generic，实际 ' + JSON.stringify(auto.adapter))
  if (page.window.__submissions.length !== 0 || page.window.__clicks.length !== 0) problems.push('login-wall autoSearch 绝不能提交表单或点击按钮')
  if (page.window.__focused) problems.push('login-wall autoSearch 绝不能聚焦登录输入框')
  return problems
}

function testCaptchaFixture() {
  const problems = []
  const page = loadFixturePage('captcha.html', 'www.example.edu', '/search')
  const api = page.window.sciarkCampus
  const probe = api.probe()
  const result = api.extract(10)
  problems.push(...validateProbe('captcha', probe, result.url, 'generic'))
  if (probe.captcha !== true) problems.push('captcha probe().captcha 应为 true')
  if (probe.loginWall !== false) problems.push('captcha probe().loginWall 应为 false')
  if (result.extraction !== 'none') problems.push('captcha extract().extraction 应为 none')
  const auto = api.autoSearch('machine learning')
  if (auto.submitted !== false) problems.push('captcha autoSearch().submitted 应为 false')
  if (auto.reason !== 'captcha') problems.push('captcha autoSearch().reason 应为 captcha，实际 ' + JSON.stringify(auto.reason))
  if (page.window.__submissions.length !== 0 || page.window.__clicks.length !== 0) problems.push('captcha autoSearch 绝不能提交表单或点击按钮')
  return problems
}

function testEntrySearchFixture() {
  const problems = []
  const page = loadFixturePage('entry-search.html', 'qikan.cqvip.com', '/')
  const api = page.window.sciarkCampus
  const auto = api.autoSearch('数字图书馆')
  if (auto.submitted !== true) problems.push('entry-search autoSearch().submitted 应为 true，实际 ' + JSON.stringify(auto))
  if (auto.reason !== 'clicked') problems.push('entry-search autoSearch().reason 应为 clicked，实际 ' + JSON.stringify(auto.reason))
  if (auto.adapter !== 'cqvip') problems.push('entry-search autoSearch().adapter 应为 cqvip，实际 ' + JSON.stringify(auto.adapter))
  if (auto.selector !== '#search-input') problems.push('entry-search autoSearch().selector 应为 #search-input，实际 ' + JSON.stringify(auto.selector))
  const input = page.document.querySelector('#search-input')
  if (input.value !== '数字图书馆') problems.push('entry-search 检索框应填入查询词，实际 ' + JSON.stringify(input.value))
  if (page.window.__clicks.length !== 1) problems.push('entry-search 应点击提交按钮一次，实际 ' + page.window.__clicks.length)
  if (page.window.__submissions.length !== 0) problems.push('entry-search 点了按钮就不应再 submit 表单')
  const events = page.window.__events.map((e) => e.type)
  if (!events.includes('input') || !events.includes('change')) problems.push('entry-search 应派发 input 与 change 事件，实际 ' + JSON.stringify(events))
  const empty = api.autoSearch('   ')
  if (empty.submitted !== false || empty.reason !== 'empty-query') problems.push('空查询词应返回 empty-query')
  return problems
}

function testIframeSearchFixture() {
  const problems = []
  const page = loadFixturePage('iframe-search.html', 'lib.example.edu.cn', '/portal')
  const api = page.window.sciarkCampus
  const probe = api.probe()
  if (probe.adapter !== 'generic') problems.push('iframe-search probe().adapter 应为 generic，实际 ' + JSON.stringify(probe.adapter))
  const auto = api.autoSearch('图书馆藏')
  if (auto.submitted !== true) problems.push('iframe-search autoSearch().submitted 应为 true，实际 ' + JSON.stringify(auto))
  if (!['form-submit', 'frame-form-submit', 'enter-key'].includes(auto.reason)) {
    problems.push('iframe-search autoSearch().reason 应为表单提交/回车，实际 ' + JSON.stringify(auto.reason))
  }
  const frameDoc = page.document.querySelector('iframe').contentDocument
  const input = frameDoc.querySelector('#frame-q')
  if (!input || input.value !== '图书馆藏') problems.push('iframe 内检索框应填入查询词')
  if (page.window.__submissions.length !== 1) problems.push('iframe-search 应提交 iframe 表单一次，实际 ' + page.window.__submissions.length)
  if (page.window.__submissions[0] && page.window.__submissions[0].form.getAttribute('action') !== '/search') problems.push('iframe-search 提交的表单 action 不对')
  return problems
}

function testNoSearchFixture() {
  const problems = []
  const page = loadFixturePage('no-search-input.html', 'www.example.edu', '/notice')
  const api = page.window.sciarkCampus
  const probe = api.probe()
  if (probe.loginWall !== false) problems.push('no-search-input probe().loginWall 应为 false')
  if (probe.captcha !== false) problems.push('no-search-input probe().captcha 应为 false')
  const auto = api.autoSearch('anything')
  if (auto.submitted !== false) problems.push('no-search-input autoSearch().submitted 应为 false')
  if (auto.reason !== 'no-search-input') problems.push('no-search-input autoSearch().reason 应为 no-search-input，实际 ' + JSON.stringify(auto.reason))
  if (page.window.__submissions.length !== 0 || page.window.__clicks.length !== 0) problems.push('no-search-input 不应提交或点击任何东西')
  return problems
}

// ---- 会话失效文案：扩展后的 detectLoginWall 文本正则 ----

function testSessionExpiryPhrases() {
  const problems = []
  const cases = [
    ['登录已过期，请重新登录', true],
    ['您的会话超时，请返回首页重新登录', true],
    ['请重新登录', true],
    ['Session expired, please sign in again', true],
    ['Your session has expired', true],
    ['Sign in again to continue', true],
    ['欢迎访问图书馆门户，请使用上方检索框', false]
  ]
  for (const [text, expected] of cases) {
    const html = '<!doctype html><html><head><title>图书馆门户</title></head><body><main><p>' + text + '</p></main></body></html>'
    const page = createPage(html, 'https://lib.example.edu.cn/portal')
    const probe = page.window.sciarkCampus.probe()
    if (probe.loginWall !== expected) {
      problems.push('会话文案 ' + JSON.stringify(text) + ' 期望 loginWall=' + expected + '，实际 ' + probe.loginWall)
    }
  }
  // 有结果条目时，即使正文出现登录提示文案也不应误判为登录墙（IEEE 等门户页的常见情况）。
  const resultHtml = '<!doctype html><html><head><title>IEEE Xplore</title></head><body>' +
    '<p>Session expired notices appear on public pages.</p>' +
    '<xpl-results-item><h3><a href="/x/1">A Long Enough Result Title Here</a></h3><div class="author">A. Smith</div></xpl-results-item>' +
    '</body></html>'
  const resultPage = createPage(resultHtml, 'https://ieeexplore.ieee.org/search/searchresult.jsp')
  const auto = resultPage.window.sciarkCampus.autoSearch('test')
  if (auto.reason === 'login-wall') problems.push('已有结果条目时不应返回 login-wall')
  return problems
}

// ---- WebVPN 代理路径：主域是 wvpn.*，要靠 DOM 探针 / candidateUrl / 路径提示 ----

function testWebVpnRouting() {
  const problems = []

  // (1) 代理主机 + CNKI 结果表结构：只能靠 probe 选择器命中 cnki。
  {
    const page = loadFixturePage('cnki.html', 'wvpn.example.edu.cn', '/webvpn/result')
    const result = page.window.sciarkCampus.extract(10)
    if (result.adapter !== 'cnki') problems.push('WebVPN + CNKI 结构表：adapter 应为 cnki，实际 ' + JSON.stringify(result.adapter))
    if (result.records.length !== 2) problems.push('WebVPN + CNKI 结构表：应提取 2 条记录')
    if (result.records[0] && result.records[0].url !== 'https://wvpn.example.edu.cn/paper/cnki-1') {
      problems.push('WebVPN + CNKI：相对链接应按代理地址转绝对 URL，实际 ' + JSON.stringify(result.records[0] && result.records[0].url))
    }
  }

  // (2) 代理主机 + 无结构探针（例如纯列表页）：用 candidateUrl 里的原始主机选适配器。
  {
    const html = '<!doctype html><html><head><title>检索结果</title></head><body>' +
      '<ul class="search-results-list"><li><a class="title" href="/article/1">Interface Engineering for Oxygen Evolution</a>' +
      '<span class="authors">A. Smith</span><span class="date">2024</span></li></ul></body></html>'
    const page = createPage(html, 'https://wvpn.example.edu.cn/https/pubs.rsc.org/en/results')
    const result = page.window.sciarkCampus.extract(10, 'https://pubs.rsc.org/en/results?searchtext=test')
    if (result.adapter !== 'rsc') problems.push('WebVPN + candidateUrl：adapter 应为 rsc，实际 ' + JSON.stringify(result.adapter))
    if (result.records.length !== 1) problems.push('WebVPN + candidateUrl：应提取 1 条记录')
  }

  // (3) 代理主机 + 原始 URL 路径出现在 location.pathname 里（/https/pubs.rsc.org/en/results?...）。
  {
    const html = '<!doctype html><html><head><title>检索结果</title></head><body>' +
      '<div class="search-result-item"><a href="/article/2">Stable Seawater Electrolysis under Alkaline Conditions</a>' +
      '<span class="authors">C. White</span><span class="year">2023</span></div></body></html>'
    const page = createPage(html, 'https://wvpn.example.edu.cn/https/pubs.rsc.org/en/results?searchtext=test')
    const result = page.window.sciarkCampus.extract(10)
    if (result.adapter !== 'rsc') problems.push('WebVPN + 代理路径：adapter 应为 rsc，实际 ' + JSON.stringify(result.adapter))
  }

  // (4) 无适配器命中时回退 generic，并真正走 genericExtract。
  {
    const html = '<!doctype html><html><head><title>某高校机构知识库</title></head><body><main><ul class="feed-list">' +
      '<li><div class="entry"><a href="/item/1">Urban Heat Island Mitigation Strategies</a><p class="author">Li Wei</p></div></li>' +
      '<li><div class="entry"><a href="/item/2">Low Carbon Transportation Planning</a><p class="author">Chen Yu</p></div></li>' +
      '</ul></main></body></html>'
    const page = createPage(html, 'https://repo.example.edu.cn/search?q=test')
    const probe = page.window.sciarkCampus.probe()
    const result = page.window.sciarkCampus.extract(10)
    if (probe.adapter !== 'generic') problems.push('generic：probe().adapter 应为 generic，实际 ' + JSON.stringify(probe.adapter))
    if (result.adapter !== 'generic') problems.push('generic：extract().adapter 应为 generic，实际 ' + JSON.stringify(result.adapter))
    if (result.records.length !== 2) problems.push('generic：应提取 2 条记录，实际 ' + result.records.length)
    if (result.records[0] && result.records[0].venue !== '') problems.push('generic：没有出处节点时 venue 应为空')
  }

  // (5) 通用兜底 + 作者/出处/年份/DOI 抽取。
  {
    const html = '<!doctype html><html><head><title>Repository</title></head><body><main><ul class="feed-list">' +
      '<li><div class="entry"><a href="/item/1">A Study on Renewable Energy Integration</a><span class="author">Li Wei; Chen Yu</span>' +
      '<span class="source">Energy Journal</span><span class="date">2024</span><span class="doi">10.1000/ABC.1.</span></div></li>' +
      '<li><div class="entry"><a href="/item/2">Advances in Grid Storage Technologies</a><span class="authors">Wang Fang</span>' +
      '<span class="journal">Power Systems</span><span class="date">2022</span></div></li>' +
      '</ul></main></body></html>'
    const page = createPage(html, 'https://repo.example.edu.cn/search?q=test')
    const result = page.window.sciarkCampus.extract(10)
    const first = result.records[0] || {}
    if (first.title !== 'A Study on Renewable Energy Integration') problems.push('generic 抽取：title 不对，实际 ' + JSON.stringify(first.title))
    if (JSON.stringify(first.authors) !== JSON.stringify(['Li Wei', 'Chen Yu'])) problems.push('generic 抽取：authors 不对，实际 ' + JSON.stringify(first.authors))
    if (first.venue !== 'Energy Journal') problems.push('generic 抽取：venue 不对，实际 ' + JSON.stringify(first.venue))
    if (first.year !== 2024) problems.push('generic 抽取：year 不对，实际 ' + JSON.stringify(first.year))
    if (first.doi !== '10.1000/abc.1') problems.push('generic 抽取：doi 不对，实际 ' + JSON.stringify(first.doi))
  }

  // (6) 登录表单里的输入框（form action 带 login / 含 password）绝不能当检索框。
  {
    const html = '<!doctype html><html><head><title>Portal</title></head><body>' +
      '<form action="/login" method="post"><input type="text" name="search" placeholder="Search" /><input type="password" name="p" />' +
      '<button type="submit">Search</button></form></body></html>'
    const page = createPage(html, 'https://portal.example.edu.cn/')
    const auto = page.window.sciarkCampus.autoSearch('test')
    if (auto.reason === 'clicked' || auto.reason === 'form-submit') problems.push('含密码框的登录表单不应触发自动检索，实际 ' + JSON.stringify(auto))
  }

  // (7) fill / submit 基础行为。
  {
    const page = loadFixturePage('entry-search.html', 'qikan.cqvip.com', '/')
    const api = page.window.sciarkCampus
    if (!api.fill('#search-input', 'abc')) problems.push('fill(#search-input) 应返回 true')
    if (page.document.querySelector('#search-input').value !== 'abc') problems.push('fill 未写入值')
    if (api.fill('#missing', 'abc') !== false) problems.push('fill 不存在的选择器应返回 false')
    if (!api.submit('form.search-form')) problems.push('submit(form.search-form) 应返回 true')
    if (page.window.__submissions.length !== 1) problems.push('submit 应调用 requestSubmit 一次')
    if (api.submit('#missing') !== false) problems.push('submit 不存在的选择器应返回 false')
  }

  // (8) 页面无结果时的 warning 文案与 extraction=none。
  {
    const page = loadFixturePage('no-search-input.html', 'www.example.edu', '/notice')
    const result = page.window.sciarkCampus.extract(10)
    if (result.extraction !== 'none') problems.push('无结果页 extraction 应为 none')
    if (!result.warning || result.warning.includes('登录页')) problems.push('无结果且非登录墙时 warning 不应提示登录页，实际 ' + JSON.stringify(result.warning))
    if (result.adapter !== 'generic') problems.push('无结果页 adapter 应为 generic，实际 ' + JSON.stringify(result.adapter))
  }

  return problems
}

// ---- normalizeRecord 边界用例（历史检查脚本的核心断言，保留）----

function testNormalizeRecordUnit() {
  const problems = []
  const page = createPage('<!doctype html><html><body></body></html>', 'http://127.0.0.1:4321/fixture.html')
  const api = page.window.sciarkCampus
  const expect = (condition, message) => {
    if (!condition) problems.push('normalizeRecord：' + message)
  }
  const dirty = api.normalizeRecord({
    title: '  深度   学习  ',
    authors: [' 张三 ', '张三', '', 'Li Si'],
    year: '2024年',
    venue: ' 计算机学报 ',
    doi: 'DOI: 10.1145/ABC.123.',
    url: '/paper/1'
  })
  expect(dirty.title === '深度 学习', '标题空白未压缩，得到 ' + JSON.stringify(dirty.title))
  expect(JSON.stringify(dirty.authors) === JSON.stringify(['张三', 'Li Si']), '作者未去空/去重，得到 ' + JSON.stringify(dirty.authors))
  expect(dirty.year === 2024, '"2024年" 未归一化为整数，得到 ' + JSON.stringify(dirty.year))
  expect(dirty.venue === '计算机学报', '出处未 trim，得到 ' + JSON.stringify(dirty.venue))
  expect(dirty.doi === '10.1145/abc.123', 'DOI 未小写/去尾标点，得到 ' + JSON.stringify(dirty.doi))
  expect(dirty.url === 'http://127.0.0.1:4321/paper/1', '相对 URL 未转绝对地址，得到 ' + JSON.stringify(dirty.url))
  const missing = api.normalizeRecord({ title: '只说标题', year: '未知' })
  expect(missing.year === 0, '无效年份应归一化为 0，得到 ' + JSON.stringify(missing.year))
  expect(missing.authors.length === 0 && missing.doi === '' && missing.url === '', '缺失字段应为安全空值')
  const empty = api.normalizeRecord(null)
  expect(empty.title === '' && empty.year === 0 && Array.isArray(empty.authors) && empty.authors.length === 0, '传入 null 应返回全空字段且不抛错')
  const unsafe = api.normalizeRecord({ title: 'x', url: 'javascript:alert(1)' })
  expect(unsafe.url === '', 'javascript: URL 应被丢弃，得到 ' + JSON.stringify(unsafe.url))
  const doiVariants = [
    ['https://doi.org/10.1021/ACSCATAL.4C01234', '10.1021/acscatal.4c01234'],
    ['doi: 10.1000/XYZ.456；', '10.1000/xyz.456'],
    ['doi: 10.1038/S41467-024-1234567.', '10.1038/s41467-024-1234567'],
    ['not a doi', '']
  ]
  for (const [input, expected] of doiVariants) {
    const got = api.normalizeRecord({ title: 't', doi: input }).doi
    expect(got === expected, JSON.stringify(input) + ' 应归一化为 ' + JSON.stringify(expected) + '，得到 ' + JSON.stringify(got))
  }
  return problems
}

// ---- siteSearchHints：每个平台在无直接查询的入口页都能拿到提示选择器 ----

function selectorAttributes(selector) {
  let rest = String(selector).replace(/^input/, '')
  const attrs = []
  rest = rest.replace(/#([A-Za-z0-9_-]+)/g, (m, id) => {
    attrs.push('id="' + id + '"')
    return ''
  })
  rest = rest.replace(/\.([A-Za-z0-9_-]+)/g, (m, cls) => {
    attrs.push('class="' + cls + '"')
    return ''
  })
  rest = rest.replace(/\[([A-Za-z0-9_-]+)([*^$]?=)"([^"]*)"(?:\s+i)?\]/g, (m, name, op, value) => {
    if (op === '=') attrs.push(name + '="' + value + '"')
    return ''
  })
  rest = rest.replace(/\[([A-Za-z0-9_-]+)\]/g, (m, name) => {
    attrs.push(name + '=""')
    return ''
  })
  return attrs.join(' ')
}

function buttonMarkup(selector) {
  const text = String(selector)
  let attrs = ''
  let isInput = false
  if (text.startsWith('input')) {
    isInput = true
    attrs = selectorAttributes(text)
  } else {
    const body = text.replace(/^button\.?/, '')
    const rest = selectorAttributes(body.startsWith('[') || body.startsWith('#') || body.startsWith('.') ? 'input' + body : body ? 'input.' + body : 'input')
    attrs = rest
  }
  if (isInput) return '<input type="submit" ' + attrs + ' data-hint-button="1" value="Search" />'
  return '<button type="submit" ' + attrs + ' data-hint-button="1">Search</button>'
}

function testSiteSearchHints() {
  const problems = []
  // [host, 期望 adapter id, 期望命中的输入框 selector, 期望点击的按钮 selector, 输入框标记属性, 按钮标记属性]
  // 每个入口页都同时放一个 type="search" name="zzq" placeholder="Search" 的诱饵输入框，
  // 以及导航区的 "Search" 按钮诱饵；只有 siteSearchHints 平台提示优先生效时，
  // autoSearch 才会选中带 data-hint-input / data-hint-button 标记的真实控件。
  const hosts = [
    ['kns.cnki.net', 'cnki', 'input#txt_SearchText', '#btnSearch'],
    ['scifinder-n.cas.org', 'scifinder', 'input[name="searchTerm"]', 'button[type="submit"]'],
    ['www.webofscience.com', 'webofscience', 'input#searchInput', 'button[data-ta="run-search"]'],
    ['pubs.acs.org', 'acs', 'input[name="AllField"]', '.search-button'],
    ['pubs.rsc.org', 'rsc', 'input[name="searchtext"]', '.search-button'],
    ['qikan.cqvip.com', 'cqvip', 'input[name="key"]', '.search-btn'],
    ['scholar.google.com', 'scholar', 'input[name="q"]', 'button.gs_btn_go'],
    ['dds.guodao.cn', 'guodao-dds', 'input[name="fast"]', '.search-btn'],
    ['www.metel.cn', 'metel', 'input[name="complex"]', '.search-btn'],
    ['www.sslibrary.com', 'chaoxing', 'input[name="sw"]', '.search-btn'],
    ['www.apabi.com', 'apabi', 'input[name="keyword"]', '.search-btn'],
    ['www.drcnet.com.cn', 'drcnet', 'input[name="searchWord"]', '.search-btn'],
    ['www.bjinfobank.com', 'bjinfobank', 'input[name="searchWord"]', '.search-btn'],
    ['www.pkulaw.com', 'pkulaw', 'input[name="keyword"]', '.search-btn'],
    ['www.zhiyuebook.com', 'zhiyuebook', 'input[name="k"]', '.search-btn'],
    ['yanzhi.kingbooks.com.cn', 'yanzhi', 'input[name="k"]', '.search-btn'],
    ['m-tob.jd.com', 'jd-reading', 'input[name="serch"]', '.search-btn'],
    ['jinghecx.com', 'qq-reading', 'input[name="keyword"]', '.search-btn'],
    ['www.chineseall.cn', 'chineseall', 'input[name="keyword"]', '.search-btn'],
    ['se.zhangyue.com', 'zhangyue', 'input[name="keyword"]', '.search-btn'],
    ['www.zbscholar.cn', 'zhibo', 'input[name="keyword"]', '.search-btn'],
    ['www.zxpsy.net', 'zhixin-psy', 'input[name="keyword"]', '.search-btn'],
    ['www.iresearchbook.cn', 'iresearchbook', 'input[name="keyword"]', '.search-btn'],
    ['www.hnhzjcm.com', 'traditional-culture', 'input[name="keyword"]', '.search-btn'],
    ['www.cipread.cn', 'cipread', 'input[name="keyword"]', '.search-btn'],
    ['www.lrts.me', 'lrts', 'input[name="keyword"]', '.search-btn'],
    ['zk.libvideo.com', 'zhishi-shijie', 'input[name="keyword"]', '.search-btn'],
    ['www.sciencedirect.com', 'sciencedirect', 'input#qs', '.search-button'],
    ['ieeexplore.ieee.org', 'ieee', 'input#global-search', '.stats-Search-button'],
    ['onlinelibrary.wiley.com', 'wiley', 'input[name="AllField"]', '.search-button'],
    ['s.wanfangdata.com.cn', 'wanfang', 'input#search-input', '.search-btn'],
    ['pubmed.ncbi.nlm.nih.gov', 'generic', 'input#searchbar', 'button.search']
  ]
  for (const [host, adapterId, inputSelector, buttonSelector] of hosts) {
    const hintedInput = '<input type="text" ' + selectorAttributes(inputSelector) + ' data-hint-input="1" />'
    const buttonTag = buttonMarkup(buttonSelector)
    const html = '<!doctype html><html><head><title>入口</title></head><body>' +
      '<nav><button type="button">Search</button></nav>' +
      '<form action="/entry" method="get">' +
      '<div class="decoy"><input type="search" name="zzq" placeholder="Search" /></div>' +
      hintedInput +
      buttonTag +
      '</form>' +
      '<p>请从上方输入框开始检索。</p></body></html>'
    const page = createPage(html, 'https://' + host + '/')
    const api = page.window.sciarkCampus
    const auto = api.autoSearch('keyword')
    if (!auto.submitted) {
      problems.push(adapterId + ' 入口页 autoSearch 应能提交，实际 ' + JSON.stringify(auto))
      continue
    }
    if (auto.adapter !== adapterId) problems.push(adapterId + ' 入口页 adapter 应为 ' + adapterId + '，实际 ' + JSON.stringify(auto.adapter))
    const hintedInputNode = page.document.querySelector(inputSelector)
    if (!hintedInputNode || hintedInputNode.value !== 'keyword') {
      problems.push(adapterId + ' 提示选择器 ' + inputSelector + ' 对应输入框未被填写，实际选中 ' + JSON.stringify(auto.selector))
    }
    const decoy = page.document.querySelector('input[name="zzq"]')
    if (decoy && decoy.value !== '') problems.push(adapterId + ' 不应填写诱饵输入框')
    const decoyButton = page.document.querySelector('nav button')
    const expectedButton = page.document.querySelector(buttonSelector)
    if (!expectedButton) problems.push(adapterId + ' 测试页面缺少按钮 ' + buttonSelector)
    const clicks = page.window.__clicks
    if (clicks.length !== 1) problems.push(adapterId + ' 应点击一次提示按钮，实际点击 ' + clicks.length + ' 次')
    else {
      if (clicks[0] === decoyButton) problems.push(adapterId + ' 点击了导航区诱饵按钮，而不是提示按钮 ' + buttonSelector)
      if (clicks[0] !== expectedButton) problems.push(adapterId + ' 应点击提示按钮 ' + buttonSelector + '，实际点击 ' + clicks[0].tagName + ':' + clicks[0].className)
      if (clicks[0].getAttribute('data-hint-button') !== '1') problems.push(adapterId + ' 点击的按钮不是带 data-hint-button 标记的提示按钮')
    }
  }
  return problems
}

// ---- 文件与语法：桥接副本逐字节一致、夹具数量、Node 语法检查 ----

function testAssets() {
  const problems = []
  const shared = readFileSync(SHARED_BRIDGE)
  const android = readFileSync(ANDROID_BRIDGE)
  if (!shared.equals(android)) problems.push('platforms/shared/campus-page.js 与 platforms/android/app/src/main/assets/campus-page.js 不是逐字节一致')
  const source = shared.toString('utf8')
  if (source.includes('\r\n')) problems.push('campus-page.js 含 CRLF 换行（仓库要求 LF）')
  if (!source.endsWith('\n')) problems.push('campus-page.js 缺少结尾换行')
  const duplicateForm = (source.match(/var form = safeClosest\(node, 'form'\)/g) || []).length
  if (duplicateForm > 1) problems.push("campus-page.js 出现重复的 var form = safeClosest(node, 'form') 声明（" + duplicateForm + " 次）")
  if (!source.includes("var VERSION = 'sciark-campus-page@1'")) problems.push('campus-page.js VERSION 不是 sciark-campus-page@1')
  const syntax = spawnSync(process.execPath, ['--check', SHARED_BRIDGE], { encoding: 'utf8' })
  if (syntax.status !== 0) problems.push('node --check platforms/shared/campus-page.js 失败：' + (syntax.stderr || syntax.stdout || '').trim())
  const fixtures = readdirSync(FIXTURE_DIR).filter((name) => name.endsWith('.html')).sort()
  if (fixtures.length < 18) problems.push('夹具 HTML 数量应不少于 18，实际 ' + fixtures.length)
  const expectedFixtures = new Set(ADAPTER_CASES.map((item) => item.fixture))
  for (const fixture of expectedFixtures) {
    if (!fixtures.includes(fixture)) problems.push('缺少适配器夹具：' + fixture)
  }
  for (const name of ['login-wall.html', 'captcha.html', 'entry-search.html', 'iframe-search.html', 'no-search-input.html']) {
    if (!fixtures.includes(name)) problems.push('缺少行为夹具：' + name)
  }
  for (const name of fixtures) {
    const html = readFileSync(path.join(FIXTURE_DIR, name), 'utf8')
    if (html.includes('\r\n')) problems.push(name + ' 含 CRLF 换行')
    if (!html.endsWith('\n')) problems.push(name + ' 缺少结尾换行')
  }
  return { problems, fixtureCount: fixtures.length, bridgeBytes: shared.length }
}

// ===========================================================================
// 5. 运行器与输出
// ===========================================================================

function main() {
  const startedAt = Date.now()
  const lines = []
  let failures = 0
  const emit = (line) => lines.push(line)

  emit('')
  emit('campus-page 合成 DOM 夹具检查 · ' + EXPECTED_VERSION)
  emit('  bridge   platforms/shared/campus-page.js + android asset（必须逐字节一致）')
  emit('  fixtures platforms/shared/campus-fixtures/*.html（合成 DOM，不访问真实站点）')
  emit('  node     ' + process.version)
  emit('')

  if (!existsSync(SHARED_BRIDGE) || !existsSync(ANDROID_BRIDGE)) {
    console.error('campus-page.js 缺失：' + SHARED_BRIDGE)
    process.exit(1)
  }
  BRIDGE_SOURCE = readFileSync(SHARED_BRIDGE, 'utf8')

  // 0) 资产与语法
  const assets = testAssets()
  if (assets.problems.length) {
    failures += 1
    emit('[assets] FAIL  (' + assets.fixtureCount + ' fixtures, ' + assets.bridgeBytes + ' B bridge)')
    for (const problem of assets.problems) emit('        ✗ ' + problem)
  } else {
    emit('[assets] PASS  ' + assets.fixtureCount + ' fixtures | bridge ' + assets.bridgeBytes + ' B | android copy byte-identical | syntax ok')
  }
  emit('')

  // 1) 31 个适配器夹具
  const adapterResults = []
  for (let i = 0; i < ADAPTER_CASES.length; i += 1) {
    const item = ADAPTER_CASES[i]
    let outcome
    try {
      outcome = testAdapterCase(item)
    } catch (error) {
      outcome = { id: item.id, problems: ['加载/注入失败：' + (error && error.message ? error.message : String(error))] }
    }
    adapterResults.push(outcome)
    const tag = '[' + String(i + 1).padStart(2, ' ') + '/' + ADAPTER_CASES.length + ']'
    const name = item.id.padEnd(20)
    if (outcome.problems.length) {
      failures += 1
      emit(tag + ' ' + name + ' FAIL')
      for (const problem of outcome.problems) emit('        ✗ ' + problem)
    } else {
      const years = outcome.records.map((record) => record.year).join(',')
      const authors = outcome.records.map((record) => record.authors.length).join(',')
      emit(tag + ' ' + name + ' PASS  adapter=' + outcome.adapter + ' | ' + outcome.records.length + ' 条 | year=' + years + ' | authors=' + authors)
    }
  }
  emit('')

  // 2) 行为用例
  const behaviorCases = [
    ['login-wall', testLoginWallFixture],
    ['captcha', testCaptchaFixture],
    ['entry-search', testEntrySearchFixture],
    ['iframe-search', testIframeSearchFixture],
    ['no-search-input', testNoSearchFixture],
    ['session-expiry-text', testSessionExpiryPhrases],
    ['webvpn-routing/generic/fill/submit', testWebVpnRouting],
    ['normalizeRecord-unit', testNormalizeRecordUnit],
    ['siteSearchHints-all-platforms', testSiteSearchHints]
  ]
  let passedBehaviors = 0
  for (const [name, fn] of behaviorCases) {
    let problems
    try {
      problems = fn()
    } catch (error) {
      problems = ['抛错：' + (error && error.stack ? error.stack : String(error))]
    }
    if (problems.length) {
      failures += 1
      emit('[behavior] ' + name + ' FAIL')
      for (const problem of problems) emit('          ✗ ' + problem)
    } else {
      passedBehaviors += 1
      emit('[behavior] ' + name + ' PASS')
    }
  }
  emit('')

  // 3) 夹具完整性：所有适配器都有夹具，没有孤立夹具
  const knownFixtures = new Set(ADAPTER_CASES.map((item) => item.fixture))
  const behaviorFixtures = ['login-wall.html', 'captcha.html', 'entry-search.html', 'iframe-search.html', 'no-search-input.html']
  const present = readdirSync(FIXTURE_DIR).filter((name) => name.endsWith('.html'))
  const stray = present.filter((name) => !knownFixtures.has(name) && !behaviorFixtures.includes(name))
  if (stray.length) {
    failures += 1
    emit('[coverage] FAIL 存在未登记的夹具：' + stray.join(', '))
  } else {
    emit('[coverage] PASS ' + ADAPTER_CASES.length + ' 个适配器夹具 + ' + behaviorFixtures.length + ' 个行为夹具，共 ' + present.length + ' 个 HTML')
  }

  // 4) 与 resources/campus/database-map.json 的覆盖交叉检查（只读）
  try {
    const mapPath = path.join(ROOT, 'resources', 'campus', 'database-map.json')
    const map = JSON.parse(readFileSync(mapPath, 'utf8'))
    const databases = Array.isArray(map.databases) ? map.databases : []
    const unmapped = []
    for (const entry of databases) {
      const host = String(entry.host || '').toLowerCase()
      const platform = String(entry.platform || '').toLowerCase()
      const matched = ADAPTER_CASES.some((item) => {
        const itemHost = item.host.toLowerCase()
        return itemHost === host || itemHost.endsWith('.' + host) || host.endsWith(itemHost) ||
          item.id.replace(/-/g, '_') === platform || platform.indexOf(item.id.replace(/-/g, '_')) === 0
      })
      if (!matched) unmapped.push((entry.platform || '?') + '@' + (entry.host || '?'))
    }
    if (unmapped.length) {
      failures += 1
      emit('[database-map] FAIL 未覆盖的数据库：' + unmapped.join(', '))
    } else {
      emit('[database-map] PASS ' + databases.length + ' 个数据库条目都能映射到夹具适配器')
    }
  } catch (error) {
    emit('[database-map] SKIP 未能读取 resources/campus/database-map.json：' + (error && error.message ? error.message : String(error)))
  }

  emit('')
  const passedAdapters = adapterResults.filter((item) => item.problems.length === 0).length
  emit('适配器夹具 ' + passedAdapters + '/' + ADAPTER_CASES.length + ' PASS · 行为用例 ' + passedBehaviors + '/' + behaviorCases.length + ' PASS · 用时 ' + ((Date.now() - startedAt) / 1000).toFixed(2) + 's')
  if (failures > 0) {
    emit('失败 ' + failures + ' 项：逐条 ✗ 说明了原因；夹具在 platforms/shared/campus-fixtures/。')
  } else {
    emit('全部通过。注意：这是合成 DOM 夹具回归，不代表真实站点已经过校准。')
  }
  emit('')

  // 逐行输出，避免任何环境下的缓冲截断
  for (const line of lines) console.log(line)
  process.exit(failures > 0 ? 1 : 0)
}

main()
