import type { ImportRecord } from './types'

export type ImportFormat = 'ris' | 'bibtex' | 'endnote' | 'doi' | 'unknown'

export interface ParsedImport {
  format: ImportFormat
  records: ImportRecord[]
  dois: string[]
  warnings: string[]
}

function clean(value: string): string {
  return value
    .replace(/\\&/g, '&')
    .replace(/\\%/g, '%')
    .replace(/\\_/g, '_')
    .replace(/\\#/g, '#')
    .replace(/\\\$/g, '$')
    .replace(/\\\{/g, '{')
    .replace(/\\\}/g, '}')
    .replace(/\\textendash/g, '–')
    .replace(/\\textemdash/g, '—')
    .replace(/\\[a-zA-Z]+\{([^{}]*)\}/g, '$1')
    .replace(/[{}]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
}

function normalizeDoi(value: string): string | null {
  const cleaned = value
    .trim()
    .replace(/^https?:\/\/(dx\.)?doi\.org\//i, '')
    .replace(/^doi:\s*/i, '')
    .replace(/[.,;]+$/, '')
  return /^10\.\d{4,9}\/\S+/i.test(cleaned) ? cleaned : null
}

function parseYear(value: string): number | null {
  const match = value.match(/(19|20)\d{2}/)
  return match ? Number(match[0]) : null
}

/**
 * CNKI 的网络首发（%J/OL）记录常常没有 %D 年份，但 %U 的 urlid 和 DOI 里带有
 * `…20261020.…` 这样的发布日期。用完整日期而非裸四位数字回填年份，避免把
 * 卷期、页码或 DOI 后缀误读成年份。
 */
function inferYearFromIdentifiers(url: string, doi: string): number | null {
  const source = `${url} ${doi}`
  const exact = source.match(/(?:^|[./\-])((?:19|20)\d{2})(?:0[1-9]|1[0-2])(?:0[1-9]|[12]\d|3[01])(?=[./\-]|$)/)
  if (exact) return Number(exact[1])
  const cnkiUrlId = source.match(/urlid\/[\d.]*?((?:19|20)\d{2})\d{4}/)
  return cnkiUrlId ? Number(cnkiUrlId[1]) : null
}

function authorsFrom(value: string): string[] {
  return value
    .split(/\s+and\s+|;|；/i)
    .map((a) => clean(a))
    .filter(Boolean)
}

export function parseRis(text: string): ImportRecord[] {
  const records: ImportRecord[] = []
  const lines = text.split(/\r\n|\r|\n/)
  let tags = new Map<string, string[]>()
  let lastTag = ''
  const flush = (): void => {
    if (!tags.size) return
    const get = (...keys: string[]): string => {
      for (const key of keys) {
        const values = tags.get(key)
        if (values?.length) return values.join(' ')
      }
      return ''
    }
    const title = get('TI', 'T1', 'CT', 'BT')
    if (title) {
      const start = get('PY', 'Y1', 'DA', 'Y2')
      const end = get('Y2')
      const yearSource = start || get('PY', 'Y1')
      const doi = normalizeDoi(get('DO', 'M3'))
      const type = get('TY').toUpperCase()
      const authorValues = ['AU', 'A1', 'A2', 'A3'].flatMap((key) => tags.get(key) ?? [])
      const accession = get('AN')
      const wos = /^WOS:/i.test(accession)
      const n1 = get('N1')
      const timesCited = n1.match(/Times Cited[^:]*:\s*(\d+)/i)?.[1]
      const citationText = get('TC', 'Z9') || timesCited || ''
      const citationValue = Number.parseInt(citationText.replace(/[^\d]/g, ''), 10)
      records.push({
        title: clean(title),
        authors: authorValues.flatMap((value) => authorsFrom(value)).filter(Boolean),
        year: parseYear(yearSource) ?? parseYear(end),
        venue: clean(get('JO', 'JF', 'T2', 'JA', 'J2')),
        doi,
        abstract: clean(get('AB', 'N2')),
        url: get('UR', 'L2') || null,
        pdfUrl: get('L1', 'L2') || null,
        source: wos ? 'campus-db-1' : 'campus',
        openAccess: false,
        citationCount: Number.isFinite(citationValue) ? citationValue : null,
        tags: wos ? ['WOS'] : [],
        metadata: {
          importFormat: 'ris',
          type,
          volume: get('VL'),
          issue: get('IS'),
          pages: get('SP') && get('EP') ? `${get('SP')}-${get('EP')}` : get('SP'),
          publisher: get('PB'),
          keywords: get('KW', 'K1'),
          institutions: get('C3', 'AD'),
          accession,
          citations: Number.isFinite(citationValue) ? citationValue : null,
          citationCount: Number.isFinite(citationValue) ? citationValue : null
        }
      })
    }
    tags = new Map()
    lastTag = ''
  }
  for (const rawLine of lines) {
    const line = rawLine.replace(/\u00a0/g, ' ')
    if (/^ER\s{2,}-/i.test(line) || line.trim() === 'ER  -') {
      flush()
      continue
    }
    const match = line.match(/^([A-Z][A-Z0-9])\s{2}-(?:\s?)(.*)$/)
    if (match) {
      const tag = match[1]
      const value = match[2] ?? ''
      const existing = tags.get(tag) ?? []
      existing.push(value)
      tags.set(tag, existing)
      lastTag = tag
    } else if (lastTag && line.trim()) {
      const existing = tags.get(lastTag) ?? []
      if (existing.length) existing[existing.length - 1] = `${existing[existing.length - 1]} ${line.trim()}`
      tags.set(lastTag, existing)
    }
  }
  flush()
  return records
}

export function parseEndNote(text: string): ImportRecord[] {
  const records: ImportRecord[] = []
  const blocks = text.replace(/\r\n/g, '\n').split(/\n{2,}/)
  for (const block of blocks) {
    const tags = new Map<string, string[]>()
    for (const line of block.split('\n')) {
      const match = line.match(/^%([A-Z0-9@])\s+(.*)$/)
      if (match) {
        const values = tags.get(match[1]) ?? []
        values.push(match[2].trim())
        tags.set(match[1], values)
      }
    }
    const get = (...keys: string[]): string => {
      for (const key of keys) {
        const values = tags.get(key)
        if (values?.length) return values.join(' ')
      }
      return ''
    }
    const title = get('T')
    if (!title) continue
    const authorLines = tags.get('A') ?? []
    const url = get('U')
    const doi = normalizeDoi(get('R'))
    const year = parseYear(get('D')) ?? inferYearFromIdentifiers(url, get('R'))
    records.push({
      title: clean(title),
      authors: authorLines.map(clean).filter(Boolean),
      year,
      venue: clean(get('J', 'B', '@')),
      doi,
      abstract: clean(get('X')),
      url: url || null,
      pdfUrl: null,
      source: 'campus',
      openAccess: false,
      metadata: { importFormat: 'endnote', type: get('0'), volume: get('V'), issue: get('N'), pages: get('P') }
    })
  }
  return records
}

function parseBibFields(body: string): Record<string, string> {
  const fields: Record<string, string> = {}
  let i = 0
  let key = ''
  let value = ''
  let state: 'key' | 'eq' | 'value' | 'after' = 'key'
  let braceDepth = 0
  let quote = false
  while (i < body.length) {
    const char = body[i]
    if (state === 'key') {
      if (char === '=') {
        state = 'eq'
      } else {
        key += char
      }
    } else if (state === 'eq') {
      if (char === '{' || char === '"') {
        state = 'value'
        braceDepth = char === '{' ? 1 : 0
        quote = char === '"'
        value = ''
      }
    } else if (state === 'value') {
      if (quote) {
        if (char === '"' && body[i - 1] !== '\\') {
          fields[key.trim().toLowerCase()] = value.trim()
          key = ''
          value = ''
          state = 'after'
        } else {
          value += char
        }
      } else {
        if (char === '{') {
          braceDepth++
          value += char
        } else if (char === '}') {
          braceDepth--
          if (braceDepth === 0) {
            fields[key.trim().toLowerCase()] = value.trim()
            key = ''
            value = ''
            state = 'after'
          } else {
            value += char
          }
        } else {
          value += char
        }
      }
    } else {
      if (char === ',') state = 'key'
    }
    i++
  }
  return fields
}

export function parseBibtex(text: string): ImportRecord[] {
  const records: ImportRecord[] = []
  const source = text.replace(/\r\n/g, '\n')
  let cursor = 0
  while (cursor < source.length) {
    const at = source.indexOf('@', cursor)
    if (at < 0) break
    const open = source.indexOf('{', at)
    if (open < 0) break
    let depth = 0
    let end = -1
    for (let i = open; i < source.length; i++) {
      if (source[i] === '{') depth++
      else if (source[i] === '}') {
        depth--
        if (depth === 0) {
          end = i
          break
        }
      }
    }
    if (end < 0) break
    const type = source.slice(at + 1, open).trim()
    const entry = source.slice(open + 1, end)
    const comma = entry.indexOf(',')
    const body = comma >= 0 ? entry.slice(comma + 1) : entry
    const fields = parseBibFields(body)
    const title = fields.title
    if (title) {
      const doi = normalizeDoi(fields.doi ?? '')
      records.push({
        title: clean(title),
        authors: authorsFrom(fields.author ?? ''),
        year: parseYear(fields.year ?? fields.date ?? ''),
        venue: clean(fields.journal ?? fields.booktitle ?? fields.publisher ?? ''),
        doi,
        abstract: clean(fields.abstract ?? ''),
        url: fields.url || (doi ? `https://doi.org/${doi}` : null),
        pdfUrl: null,
        source: 'manual',
        openAccess: false,
        metadata: { importFormat: 'bibtex', type, volume: fields.volume, issue: fields.number, pages: fields.pages }
      })
    }
    cursor = end + 1
  }
  return records
}

export function extractDois(text: string): string[] {
  const found = text.match(/\b10\.\d{4,9}\/[-._;()/:A-Z0-9]+/gi) ?? []
  return Array.from(new Set(found.map((d) => d.replace(/[.,;]+$/, '')))).slice(0, 30)
}

export function detectImportFormat(text: string): ImportFormat {
  if (/^\s*(TY|T1)\s{2,}-/m.test(text) || /^ER\s{2,}-/m.test(text)) return 'ris'
  if (/^\s*@[a-zA-Z]+\s*[{(]/m.test(text)) return 'bibtex'
  if (/^%[0-9A-Z@]\s+/m.test(text)) return 'endnote'
  if (extractDois(text).length) return 'doi'
  return 'unknown'
}

export function parseImportText(text: string): ParsedImport {
  const format = detectImportFormat(text)
  try {
    if (format === 'ris') return { format, records: parseRis(text), dois: [], warnings: [] }
    if (format === 'bibtex') return { format, records: parseBibtex(text), dois: [], warnings: [] }
    if (format === 'endnote') return { format, records: parseEndNote(text), dois: [], warnings: [] }
    if (format === 'doi') return { format, records: [], dois: extractDois(text), warnings: [] }
  } catch (error) {
    return {
      format,
      records: [],
      dois: [],
      warnings: [`解析失败：${(error as Error).message}`]
    }
  }
  return { format: 'unknown', records: [], dois: [], warnings: ['无法识别格式。可粘贴 RIS、BibTeX、EndNote 题录或 DOI 列表。'] }
}
