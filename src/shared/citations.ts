/**
 * Section drafts must share one citation namespace with the evidence matrix and
 * the global reference list. Models sometimes fall back to `[3]` (the library
 * index used by the writing prompt) and sometimes append a per-section
 * reference list. Both break the manuscript, so normalize here:
 *
 * - `[3]` / `[p3]` → `[P3]` for indexes that exist in the project library;
 * - strip a trailing block of reference entries and a `参考文献` heading,
 *   because the draft has a dedicated references section;
 * - keep adjacent citations (`[P2][P5]`) untouched.
 */
export function normalizeSectionCitations(text: string, paperCount: number): string {
  if (!text) return ''
  let out = text.replace(/\r\n/g, '\n')

  out = out.replace(/\n#{1,6}\s*(参考文献|引用文献|References)\s*\n[\s\S]*$/i, '\n')

  const lines = out.split('\n')
  let citationTail = 0
  for (let i = lines.length - 1; i >= 0; i--) {
    const line = lines[i].trim()
    if (!line) continue
    if (/^\[(?:P?\d{1,3})\]\s+\S/.test(line)) {
      citationTail++
      continue
    }
    break
  }
  if (citationTail >= 2) {
    let removed = 0
    while (lines.length && removed < citationTail) {
      const line = lines[lines.length - 1]
      if (!line.trim()) {
        lines.pop()
        continue
      }
      lines.pop()
      removed++
    }
  }

  out = lines.join('\n').trim()
  out = out.replace(/\[p(\d{1,3})\]/g, '[P$1]')
  out = out.replace(/\[(\d{1,3})\]/g, (match, digits: string) => {
    const index = Number(digits)
    return index >= 1 && index <= paperCount ? `[P${index}]` : match
  })
  return out.replace(/\n{3,}/g, '\n\n').trim()
}

/** Collect canonical citation ids in order of first appearance. */
export function citationOrder(text: string): string[] {
  const seen: string[] = []
  for (const match of text.matchAll(/\[P(\d{1,3})\]/g)) {
    const id = `P${match[1]}`
    if (!seen.includes(id)) seen.push(id)
  }
  return seen
}

/** Citations that do not resolve to a paper in the project library. */
export function danglingCitations(text: string, paperCount: number): string[] {
  return citationOrder(text).filter((id) => Number(id.slice(1)) > paperCount)
}

/**
 * Journal abstracts normally carry no bracketed evidence ids. The editor may
 * still copy them from the review text, so strip them for the abstract section
 * while keeping the rest of the sentence intact.
 */
export function stripAbstractCitations(text: string): string {
  return text
    .replace(/\s*(?:\[P\d+\])+/g, '')
    .replace(/[ \t]+([，。；：、])/g, '$1')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
}

/**
 * The manuscript uses [Pn] internally, while the references section is ordered
 * [1]..[n]. Export paths must translate, never drop, the in-text citations.
 * Pass `paperCount` to leave dangling references visible instead of silently
 * converting them to an out-of-range bibliography number.
 */
export function citationsToReferenceNumbers(text: string, paperCount = Number.POSITIVE_INFINITY): string {
  return text.replace(/\[P(\d{1,3})\]/g, (match, digits: string) => {
    const index = Number(digits)
    return index >= 1 && index <= paperCount ? `[${digits}]` : match
  })
}
