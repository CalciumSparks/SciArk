export type DiffKind = 'same' | 'removed' | 'added'

export interface DiffSegment {
  text: string
  kind: DiffKind
}

function tokenize(text: string): string[] {
  if (!text) return []
  const Segmenter = (Intl as unknown as { Segmenter?: new (locale?: string, options?: { granularity: string }) => { segment: (input: string) => Iterable<{ segment: string }> } }).Segmenter
  if (Segmenter) {
    try {
      const segmenter = new Segmenter('zh', { granularity: 'word' })
      return Array.from(segmenter.segment(text), (part) => part.segment)
    } catch {
      // fall through to the deterministic fallback
    }
  }
  return text.split(/(\s+|[,.;:!?，。；：！？、()[\]{}“”"'‘’])/g).filter(Boolean)
}

function push(segments: DiffSegment[], text: string, kind: DiffKind): void {
  if (!text) return
  const last = segments[segments.length - 1]
  if (last && last.kind === kind) last.text += text
  else segments.push({ text, kind })
}

function coarseDiff(before: string, after: string): DiffSegment[] {
  const a = tokenize(before)
  const b = tokenize(after)
  let prefix = 0
  while (prefix < a.length && prefix < b.length && a[prefix] === b[prefix]) prefix++
  let suffix = 0
  while (
    suffix < a.length - prefix &&
    suffix < b.length - prefix &&
    a[a.length - 1 - suffix] === b[b.length - 1 - suffix]
  ) {
    suffix++
  }
  const segments: DiffSegment[] = []
  push(segments, a.slice(0, prefix).join(''), 'same')
  push(segments, a.slice(prefix, a.length - suffix).join(''), 'removed')
  push(segments, b.slice(prefix, b.length - suffix).join(''), 'added')
  push(segments, a.slice(a.length - suffix).join(''), 'same')
  return segments
}

/**
 * Word-level diff for the manuscript review cards.
 *
 * The LaTeX review viewer highlights individual glyphs. SciArk edits plain
 * text, so tokens are a good approximation: LCS keeps the unchanged words in
 * order and marks every inserted/removed run. Very large paragraphs fall back
 * to a prefix/suffix diff to keep the UI responsive.
 */
export function diffWords(before: string, after: string): DiffSegment[] {
  if (before === after) return before ? [{ text: before, kind: 'same' }] : []
  const a = tokenize(before)
  const b = tokenize(after)
  if (!a.length) return b.length ? [{ text: after, kind: 'added' }] : []
  if (!b.length) return a.length ? [{ text: before, kind: 'removed' }] : []
  if (a.length * b.length > 250_000) return coarseDiff(before, after)

  const rows = a.length + 1
  const cols = b.length + 1
  const table = new Uint16Array(rows * cols)
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      table[i * cols + j] = a[i] === b[j]
        ? table[(i + 1) * cols + j + 1] + 1
        : Math.max(table[(i + 1) * cols + j], table[i * cols + j + 1])
    }
  }

  const segments: DiffSegment[] = []
  let i = 0
  let j = 0
  while (i < a.length && j < b.length) {
    if (a[i] === b[j]) {
      push(segments, a[i], 'same')
      i++
      j++
    } else if (table[(i + 1) * cols + j] >= table[i * cols + j + 1]) {
      push(segments, a[i], 'removed')
      i++
    } else {
      push(segments, b[j], 'added')
      j++
    }
  }
  while (i < a.length) push(segments, a[i++], 'removed')
  while (j < b.length) push(segments, b[j++], 'added')
  return segments
}

export function beforeSegments(before: string, after: string): DiffSegment[] {
  return diffWords(before, after)
    .filter((segment) => segment.kind !== 'added')
    .map((segment) => ({ ...segment, kind: segment.kind === 'removed' ? 'removed' : 'same' }))
}

export function afterSegments(before: string, after: string): DiffSegment[] {
  return diffWords(before, after)
    .filter((segment) => segment.kind !== 'removed')
    .map((segment) => ({ ...segment, kind: segment.kind === 'added' ? 'added' : 'same' }))
}

export function countChangedWords(before: string, after: string): number {
  return diffWords(before, after).filter((segment) => segment.kind !== 'same').length
}
