import type { DraftSection } from './types'

export type LongformKind = 'thesis' | 'book' | 'report' | 'review'
export type LongformChapterStatus = 'planned' | 'drafted' | 'audited'
export type LongformFindingSeverity = 'error' | 'warning' | 'info'

export interface LongformSpec {
  kind: LongformKind
  language: 'zh' | 'en'
  targetChars: number
  audience: string
  thesis: string
  scope: string
  styleRules: string[]
}

export interface LongformCenter {
  id: string
  title: string
  question: string
  claim: string
}

export interface LongformPart {
  id: string
  title: string
  purpose: string
}

export interface LongformChapter {
  id: string
  partId: string
  title: string
  purpose: string
  centerIds: string[]
  keyPoints: string[]
  paperIds: string[]
  targetChars: number
  status: LongformChapterStatus
  sectionKey: string
  chars: number
  digest?: string
  updatedAt?: string
}

export interface LongformGlossaryItem {
  term: string
  definition: string
}

export interface LongformPlan {
  schema: 'sciark-longform/v1'
  id: string
  projectId: string
  draftId: string
  title: string
  subtitle: string
  spec: LongformSpec
  centers: LongformCenter[]
  parts: LongformPart[]
  chapters: LongformChapter[]
  glossary: LongformGlossaryItem[]
  warnings: string[]
  createdAt: string
  updatedAt: string
}

export interface LongformPlanInput {
  kind?: LongformKind
  targetChars?: number
  centersHint?: string
  audience?: string
  language?: 'zh' | 'en'
  extra?: string
}

export interface LongformProgress {
  totalChapters: number
  draftedChapters: number
  auditedChapters: number
  chars: number
  targetChars: number
  ratio: number
  nextChapterId: string | null
}

export interface LongformStatus {
  plan: LongformPlan | null
  progress: LongformProgress
}

export interface LongformFinding {
  id: string
  severity: LongformFindingSeverity
  title: string
  detail: string
  chapterId?: string
  fix?: string
}

export interface LongformAuditResult {
  findings: LongformFinding[]
  summary: string
  checkedAt: string
}

export interface LongformChapterResult {
  chapterId: string
  title: string
  chars: number
  remaining: number
  plan: LongformPlan
}

export const LONGFORM_KINDS: { id: LongformKind; label: string; detail: string }[] = [
  { id: 'thesis', label: '学位论文', detail: '问题—文献—方法—证据—讨论，章数多、论证链长' },
  { id: 'book', label: '学术专著', detail: '多中心主题、部/章结构、概念递进与交叉呼应' },
  { id: 'report', label: '研究报告', detail: '背景—框架—证据—建议，强调可执行结论' },
  { id: 'review', label: '长篇综述', detail: '以问题与争论组织文献，而不是逐篇罗列' }
]

export function clampLongformChars(value: unknown, fallback = 60_000): number {
  const n = typeof value === 'number' ? value : Number(value)
  if (!Number.isFinite(n)) return fallback
  return Math.max(8_000, Math.min(500_000, Math.round(n)))
}

export function longformChapterSectionKey(id: string): string {
  return `lf-${id}`
}

/**
 * Models occasionally write evidence IDs as bare `P12` instead of `[P12]`.
 * Convert only IDs that are explicitly allocated to this chapter, leaving
 * already-bracketed citations and unknown/out-of-range IDs untouched.
 */
export function normalizeLongformCitations(text: string, allowedIds: string[]): string {
  const allowed = new Set(allowedIds)
  if (!allowed.size) return text
  return text.replace(/(^|[^[A-Za-z0-9_])P(\d+)(?![A-Za-z0-9_\]])/g, (match, prefix: string, digits: string) => {
    const id = `P${digits}`
    return allowed.has(id) ? `${prefix}[${id}]` : match
  })
}

export const MAX_LONGFORM_CHAPTER_CHARS = 6_000

export function clampLongformChapterChars(value: unknown, fallback = 4_000): number {
  const n = typeof value === 'number' ? value : Number(value)
  if (!Number.isFinite(n)) return fallback
  return Math.max(800, Math.min(MAX_LONGFORM_CHAPTER_CHARS, Math.round(n)))
}

export function longformPlanId(projectId: string, draftId: string): string {
  return `lf-${projectId.slice(0, 8)}-${draftId.slice(0, 8)}`
}

function cleanText(value: unknown, max: number): string {
  return typeof value === 'string' ? value.trim().replace(/\s+/g, ' ').slice(0, max) : ''
}

function cleanStringList(value: unknown, maxItems: number, maxChars: number): string[] {
  if (!Array.isArray(value)) return []
  return value
    .map((item) => cleanText(item, maxChars))
    .filter(Boolean)
    .slice(0, maxItems)
}

function cleanId(value: unknown, fallback: string): string {
  const text = cleanText(value, 60).replace(/[^a-zA-Z0-9_-]/g, '')
  return text || fallback
}

function paperId(value: unknown): string | null {
  const text = cleanText(value, 20).toUpperCase().replace(/^\[|\]$/g, '')
  const match = /^P(\d+)$/.exec(text)
  return match ? `P${Number(match[1])}` : null
}

function numericPaperId(value: unknown): string | null {
  if (typeof value === 'number' && Number.isInteger(value) && value > 0) return `P${value}`
  return paperId(value)
}

function normalizeKind(value: unknown): LongformKind {
  return value === 'book' || value === 'report' || value === 'review' ? value : 'thesis'
}

function centeredTarget(target: number, centers: number): number {
  return Math.max(1_000, Math.round(target / Math.max(1, centers)))
}

/**
 * Convert an AI-produced outline (parts -> chapters) into the canonical plan.
 * The normalizer is deliberately strict: a plan that cannot be budgeted,
 * sequenced, or traced to at least one center is rejected instead of being
 * silently written as a pile of disconnected chapters.
 */
export function normalizeLongformPlan(
  raw: unknown,
  context: {
    projectId: string
    draftId: string
    input: LongformPlanInput
    paperCount: number
  }
): LongformPlan {
  if (!raw || typeof raw !== 'object') throw new Error('长文架构为空，模型没有返回有效结构。')
  const record = raw as Record<string, unknown>
  const specRaw = (record.spec && typeof record.spec === 'object' ? record.spec : {}) as Record<string, unknown>
  const targetChars = clampLongformChars(
    specRaw.targetChars ?? record.targetChars ?? context.input.targetChars,
    60_000
  )
  const language = (specRaw.language ?? context.input.language) === 'en' ? 'en' : 'zh'
  const title = cleanText(record.title, 180) || '未命名长文'
  const subtitle = cleanText(record.subtitle, 220)
  const thesis = cleanText(specRaw.thesis ?? record.thesis, 1600)
  const scope = cleanText(specRaw.scope, 1200)
  const audience = cleanText(specRaw.audience ?? context.input.audience, 400)
  const styleRules = cleanStringList(specRaw.styleRules, 12, 220)

  const centersRaw = Array.isArray(record.centers) ? record.centers : []
  const centers: LongformCenter[] = []
  const centerByTitle = new Map<string, string>()
  for (const [index, item] of centersRaw.entries()) {
    if (!item || typeof item !== 'object') continue
    const row = item as Record<string, unknown>
    const centerTitle = cleanText(row.title, 120)
    if (!centerTitle) continue
    const id = cleanId(row.id, `center-${index + 1}`)
    if (centers.some((center) => center.id === id)) continue
    const center: LongformCenter = {
      id,
      title: centerTitle,
      question: cleanText(row.question, 600),
      claim: cleanText(row.claim, 700)
    }
    centers.push(center)
    centerByTitle.set(centerTitle.toLowerCase(), id)
  }
  if (!centers.length) {
    centers.push({
      id: 'center-1',
      title: '核心论证',
      question: cleanText(context.input.centersHint, 500) || '本文要回答的核心问题是什么？',
      claim: thesis || '围绕主题形成一个可被证据检验的中心主张。'
    })
    centerByTitle.set('核心论证', 'center-1')
  }
  if (centers.length > 8) throw new Error('长文中心主题超过 8 个；请先收敛，否则各章会失去主线。')

  const warnings: string[] = []
  const partsRaw = Array.isArray(record.parts) ? record.parts : []
  const parts: LongformPart[] = []
  const chapters: LongformChapter[] = []
  const seenParts = new Set<string>()
  const seenChapters = new Set<string>()
  let partIndex = 0
  for (const item of partsRaw) {
    if (!item || typeof item !== 'object') continue
    const row = item as Record<string, unknown>
    const partTitle = cleanText(row.title, 140)
    const chapterRows = Array.isArray(row.chapters) ? row.chapters : []
    if (!partTitle || !chapterRows.length) continue
    const partId = cleanId(row.id, `part-${partIndex + 1}`)
    if (seenParts.has(partId)) continue
    seenParts.add(partId)
    parts.push({ id: partId, title: partTitle, purpose: cleanText(row.purpose, 800) })
    for (const chapterItem of chapterRows) {
      if (!chapterItem || typeof chapterItem !== 'object') continue
      const chapter = chapterItem as Record<string, unknown>
      const chapterTitle = cleanText(chapter.title, 160)
      if (!chapterTitle) continue
      const id = cleanId(chapter.id, `chapter-${chapters.length + 1}`)
      if (seenChapters.has(id)) continue
      const rawCenters = Array.isArray(chapter.centerIds)
        ? chapter.centerIds
        : Array.isArray(chapter.centerIndexes)
          ? chapter.centerIndexes.map((value) => centers[Number(value)]?.id)
          : []
      const centerIds = rawCenters
        .map((value) => {
          if (typeof value === 'number') return centers[value]?.id ?? null
          const text = cleanText(value, 80)
          if (centerByTitle.has(text.toLowerCase())) return centerByTitle.get(text.toLowerCase())!
          return centers.find((center) => center.id === text)?.id ?? null
        })
        .filter((value): value is string => Boolean(value))
      if (!centerIds.length) {
        // A chapter that belongs to no center is a structural failure for a
        // multi-center document; attach it to the nearest (first) center and
        // surface the decision instead of silently losing it.
        centerIds.push(centers[0]!.id)
        warnings.push(`章节「${chapterTitle}」没有标注所属中心，已归入「${centers[0]!.title}」。`)
      }
      const rawPaperIds = Array.isArray(chapter.paperIds)
        ? chapter.paperIds
        : Array.isArray(chapter.papers)
          ? chapter.papers
          : []
      const paperIds = rawPaperIds
        .map(numericPaperId)
        .filter((value): value is string => Boolean(value))
        .filter((value, idx, all) => all.indexOf(value) === idx)
        .filter((value) => {
          const index = Number(value.slice(1))
          return index >= 1 && (context.paperCount <= 0 || index <= context.paperCount)
        })
        .slice(0, 24)
      if (rawPaperIds.length && !paperIds.length) {
        warnings.push(`章节「${chapterTitle}」引用的文献编号均越界，已清空；起草时只能从文献库取证据。`)
      }
      const chapterTarget = clampLongformChapterChars(chapter.targetChars, centeredTarget(targetChars, 12))
      chapters.push({
        id,
        partId,
        title: chapterTitle,
        purpose: cleanText(chapter.purpose, 1200),
        centerIds,
        keyPoints: cleanStringList(chapter.keyPoints, 8, 260),
        paperIds,
        targetChars: chapterTarget,
        status: 'planned',
        sectionKey: longformChapterSectionKey(id),
        chars: 0
      })
      seenChapters.add(id)
      if (chapters.length >= 90) break
    }
    partIndex += 1
    if (chapters.length >= 90) break
  }
  if (parts.length < 2 || chapters.length < 3) {
    throw new Error('长文架构至少需要 2 个部/篇和 3 章；当前结构不足以支撑长篇写作。')
  }

  // Re-budget chapters proportionally so the requested total is the target,
  // while never shrinking a chapter below a usable minimum.
  if (chapters.length * 800 > targetChars) {
    throw new Error(
      `目标总字数 ${targetChars} 无法支撑 ${chapters.length} 章（每章至少 800 字）。请提高目标字数或减少章数。`
    )
  }
  if (targetChars / chapters.length > MAX_LONGFORM_CHAPTER_CHARS) {
    throw new Error(
      `目标总字数 ${targetChars} 至少需要 ${Math.ceil(targetChars / MAX_LONGFORM_CHAPTER_CHARS)} 章（单章不超过 ${MAX_LONGFORM_CHAPTER_CHARS} 字）；当前仅 ${chapters.length} 章。请增加章节后重试。`
    )
  }
  const rawTotal = chapters.reduce((sum, chapter) => sum + chapter.targetChars, 0)
  if (rawTotal <= 0) throw new Error('长文架构没有可用的章节字数预算。')
  const scale = targetChars / rawTotal
  let remaining = targetChars
  for (const [index, chapter] of chapters.entries()) {
    const rest = chapters.length - index - 1
    if (index === chapters.length - 1) {
      chapter.targetChars = remaining
      break
    }
    let value = Math.max(800, Math.min(MAX_LONGFORM_CHAPTER_CHARS, Math.round(chapter.targetChars * scale)))
    value = Math.min(value, remaining - 800 * rest)
    value = Math.max(value, remaining - MAX_LONGFORM_CHAPTER_CHARS * rest)
    chapter.targetChars = value
    remaining -= value
  }

  const mappedCenters = new Set(chapters.flatMap((chapter) => chapter.centerIds))
  for (const center of centers) {
    if (!mappedCenters.has(center.id)) {
      warnings.push(`中心主题「${center.title}」没有对应章节，请在架构中补一章或删除该中心。`)
    }
  }

  const glossaryRaw = Array.isArray(record.glossary) ? record.glossary : []
  const glossary: LongformGlossaryItem[] = []
  for (const item of glossaryRaw) {
    if (!item || typeof item !== 'object') continue
    const row = item as Record<string, unknown>
    const term = cleanText(row.term, 80)
    const definition = cleanText(row.definition, 500)
    if (term && definition) glossary.push({ term, definition })
  }

  const stamp = new Date().toISOString()
  return {
    schema: 'sciark-longform/v1',
    id: longformPlanId(context.projectId, context.draftId),
    projectId: context.projectId,
    draftId: context.draftId,
    title,
    subtitle,
    spec: { kind: normalizeKind(specRaw.kind ?? context.input.kind), language, targetChars, audience, thesis, scope, styleRules },
    centers,
    parts,
    chapters,
    glossary: glossary.slice(0, 40),
    warnings: warnings.slice(0, 20),
    createdAt: stamp,
    updatedAt: stamp
  }
}

export function longformProgress(plan: LongformPlan | null, sections: DraftSection[] = []): LongformProgress {
  if (!plan) {
    return {
      totalChapters: 0,
      draftedChapters: 0,
      auditedChapters: 0,
      chars: 0,
      targetChars: 0,
      ratio: 0,
      nextChapterId: null
    }
  }
  const sectionByKey = new Map(sections.map((section) => [section.key, section]))
  let chars = 0
  let drafted = 0
  let audited = 0
  for (const chapter of plan.chapters) {
    const section = sectionByKey.get(chapter.sectionKey)
    const count = section ? section.wordCount || section.content.replace(/\s+/g, '').length : chapter.chars
    if (count > 0) drafted += 1
    if (chapter.status === 'audited') audited += 1
    chars += count
  }
  const next =
    plan.chapters.find((chapter) => {
      const section = sectionByKey.get(chapter.sectionKey)
      return chapter.status === 'planned' && !(section?.content.trim().length)
    }) ?? null
  return {
    totalChapters: plan.chapters.length,
    draftedChapters: drafted,
    auditedChapters: audited,
    chars,
    targetChars: plan.spec.targetChars,
    ratio: plan.spec.targetChars ? Math.min(1.5, chars / plan.spec.targetChars) : 0,
    nextChapterId: next?.id ?? null
  }
}

export function nextLongformChapter(plan: LongformPlan, chapterId?: string): LongformChapter | null {
  if (chapterId) return plan.chapters.find((chapter) => chapter.id === chapterId) ?? null
  return plan.chapters.find((chapter) => chapter.status === 'planned') ?? null
}

export function heuristicDigest(content: string, maxChars = 240): string {
  const cleaned = content
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/[#>*_`~]/g, ' ')
    .replace(/\[P\d+\]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
  if (!cleaned) return ''
  const sentences = cleaned.split(/(?<=[。！？.!?])\s*/).filter(Boolean)
  return sentences.slice(0, 3).join(' ').slice(0, maxChars)
}

export function longformChapterInstruction(plan: LongformPlan, chapter: LongformChapter): string {
  const centers = chapter.centerIds
    .map((id) => plan.centers.find((center) => center.id === id))
    .filter((center): center is LongformCenter => Boolean(center))
  const part = plan.parts.find((item) => item.id === chapter.partId)
  return [
    `文档：${plan.title}`,
    `总字数目标：${plan.spec.targetChars}`,
    `部/篇：${part?.title ?? '未分篇'}${part?.purpose ? `（${part.purpose}）` : ''}`,
    `本章：${chapter.title}`,
    `本章目标字数：${chapter.targetChars}`,
    `本章目的：${chapter.purpose || '围绕核心论证推进一个可检验的论点。'}`,
    centers.length ? `本章负责的中心主题：\n${centers.map((center) => `- ${center.title}：${center.claim}`).join('\n')}` : '',
    chapter.keyPoints.length ? `必须覆盖的要点：\n${chapter.keyPoints.map((point) => `- ${point}`).join('\n')}` : ''
  ]
    .filter(Boolean)
    .join('\n')
}

export function longformFindings(
  plan: LongformPlan,
  sections: DraftSection[],
  paperCount: number
): LongformFinding[] {
  const findings: LongformFinding[] = []
  const byKey = new Map(sections.map((section) => [section.key, section]))
  const known = new Set(Array.from({ length: Math.max(0, paperCount) }, (_, i) => `P${i + 1}`))
  const paragraphSeen = new Map<string, string>()
  for (const chapter of plan.chapters) {
    const section = byKey.get(chapter.sectionKey)
    if (!section?.content.trim()) {
      findings.push({
        id: `missing-${chapter.id}`,
        severity: 'warning',
        chapterId: chapter.id,
        title: `「${chapter.title}」尚未起草`,
        detail: `目标 ${chapter.targetChars} 字；计划状态 ${chapter.status}。`,
        fix: '先起草本章，或在架构中删除/合并该章。'
      })
      continue
    }
    const chars = section.content.replace(/\s+/g, '').length
    if (chars < chapter.targetChars * 0.55) {
      findings.push({
        id: `short-${chapter.id}`,
        severity: 'warning',
        chapterId: chapter.id,
        title: `「${chapter.title}」篇幅不足`,
        detail: `${chars}/${chapter.targetChars} 字，可能只写了提纲或引言。`,
        fix: '继续展开证据、反例、机制与边界，不要靠重复凑字。'
      })
    }
    if (chars > chapter.targetChars * 1.8) {
      findings.push({
        id: `long-${chapter.id}`,
        severity: 'info',
        chapterId: chapter.id,
        title: `「${chapter.title}」明显超预算`,
        detail: `${chars}/${chapter.targetChars} 字，可能需要拆章或压缩。`
      })
    }
    const citations = Array.from(section.content.matchAll(/\[P(\d+)\]/g)).map((match) => `P${match[1]}`)
    if (chapter.paperIds.length && !citations.length) {
      findings.push({
        id: `uncited-${chapter.id}`,
        severity: 'error',
        chapterId: chapter.id,
        title: `「${chapter.title}」没有引用证据`,
        detail: `本章配置了 ${chapter.paperIds.length} 篇证据，但正文没有 [P#] 引用。`,
        fix: '把关键主张绑定到具体文献；无证据的主张应标注为推断或删去。'
      })
    }
    for (const citation of citations) {
      if (known.size && !known.has(citation)) {
        findings.push({
          id: `unknown-${chapter.id}-${citation}`,
          severity: 'error',
          chapterId: chapter.id,
          title: `未知引用 ${citation}`,
          detail: `文献库只有 ${paperCount} 篇，${citation} 越界或编号错误。`
        })
      }
    }
    for (const paragraph of section.content.split(/\n{2,}/)) {
      const normalized = paragraph.replace(/\[P\d+\]/g, '').replace(/\s+/g, '').trim()
      if (normalized.length < 60) continue
      const previous = paragraphSeen.get(normalized)
      if (previous) {
        findings.push({
          id: `duplicate-${chapter.id}-${findings.length}`,
          severity: 'warning',
          chapterId: chapter.id,
          title: '疑似跨章重复段落',
          detail: `同一段落在「${previous}」与「${chapter.title}」重复出现。`,
          fix: '删除一处，或把重复内容改为交叉引用与递进论证。'
        })
      } else {
        paragraphSeen.set(normalized, chapter.title)
      }
    }
  }
  const draftedCenters = new Set(
    plan.chapters
      .filter((chapter) => (byKey.get(chapter.sectionKey)?.content.trim().length ?? 0) > 0)
      .flatMap((chapter) => chapter.centerIds)
  )
  for (const center of plan.centers) {
    if (!draftedCenters.has(center.id)) {
      findings.push({
        id: `center-${center.id}`,
        severity: 'warning',
        title: `中心主题「${center.title}」还没有落笔`,
        detail: '多中心长文若某个中心没有对应正文，整体会出现结构性缺口。'
      })
    }
  }
  return findings
}
