import { describe, expect, it } from 'vitest'
import {
  longformFindings,
  longformProgress,
  normalizeLongformCitations,
  normalizeLongformPlan
} from '../src/shared/longform'
import type { DraftSection } from '../src/shared/types'

const context = { projectId: 'project-1', draftId: 'draft-1' }

function rawPlan(chapterCount = 3): Record<string, unknown> {
  const chapters = Array.from({ length: chapterCount }, (_, index) => ({
    id: `chapter-${index + 1}`,
    title: `第 ${index + 1} 章`,
    purpose: '推进一个可检验的论证任务',
    centerIndexes: [index % 2],
    keyPoints: ['要点一', '要点二'],
    paperIds: [`P${index + 1}`, `P${index + 99}`],
    targetChars: 2_000
  }))
  return {
    title: '一部复杂长文',
    spec: {
      thesis: '中心主张',
      scope: '范围',
      styleRules: ['术语统一'],
      targetChars: 12_000
    },
    centers: [
      { title: '中心甲', question: '问题甲', claim: '主张甲' },
      { title: '中心乙', question: '问题乙', claim: '主张乙' }
    ],
    parts: [
      { title: '第一部', purpose: '提出问题', chapters: chapters.slice(0, 2) },
      { title: '第二部', purpose: '展开论证', chapters: chapters.slice(2) }
    ],
    glossary: [{ term: '术语', definition: '定义' }]
  }
}

describe('longform plan normalization', () => {
  it('maps center indexes, bounds paper ids and budgets the requested total', () => {
    const plan = normalizeLongformPlan(rawPlan(3), { ...context, input: { targetChars: 12_000 }, paperCount: 10 })
    expect(plan.centers).toHaveLength(2)
    expect(plan.chapters).toHaveLength(3)
    expect(plan.chapters[0]!.centerIds).toEqual(['center-1'])
    expect(plan.chapters[0]!.paperIds).toEqual(['P1'])
    expect(plan.chapters.map((chapter) => chapter.targetChars).reduce((sum, value) => sum + value, 0)).toBe(12_000)
    expect(plan.chapters.every((chapter) => chapter.targetChars >= 800)).toBe(true)
    expect(plan.chapters.every((chapter) => chapter.sectionKey.startsWith('lf-'))).toBe(true)
  })

  it('rejects a plan that cannot be budgeted or has too many centers', () => {
    expect(() =>
      normalizeLongformPlan(rawPlan(20), { ...context, input: { targetChars: 8_000 }, paperCount: 10 })
    ).toThrow(/无法支撑/)
    const tooMany = rawPlan(3)
    tooMany.centers = Array.from({ length: 9 }, (_, index) => ({ title: `中心${index}` }))
    expect(() =>
      normalizeLongformPlan(tooMany, { ...context, input: { targetChars: 12_000 }, paperCount: 10 })
    ).toThrow(/超过 8 个/)
  })

  it('rejects a structure without two parts and three chapters', () => {
    const raw = rawPlan(2)
    expect(() =>
      normalizeLongformPlan(raw, { ...context, input: { targetChars: 12_000 }, paperCount: 10 })
    ).toThrow(/至少需要/)
  })

  it('requires enough chapters for long targets and keeps every chapter within the cap', () => {
    const tooFew = rawPlan(3)
    tooFew.spec.targetChars = 60_000
    expect(() =>
      normalizeLongformPlan(tooFew, { ...context, input: { targetChars: 60_000 }, paperCount: 10 })
    ).toThrow(/至少需要 10 章/)

    const enough = rawPlan(10)
    enough.spec.targetChars = 60_000
    const plan = normalizeLongformPlan(enough, { ...context, input: { targetChars: 60_000 }, paperCount: 10 })
    expect(plan.chapters).toHaveLength(10)
    expect(plan.chapters.every((chapter) => chapter.targetChars === 6_000)).toBe(true)
    expect(plan.chapters.reduce((sum, chapter) => sum + chapter.targetChars, 0)).toBe(60_000)
  })
})

describe('longform citations and audit', () => {
  it('wraps only bare allocated evidence ids', () => {
    expect(normalizeLongformCitations('见 P3、[P4]，不知 P99。', ['P3', 'P4'])).toBe('见 [P3]、[P4]，不知 P99。')
    expect(normalizeLongformCitations('已写 [P3] 不应重复加括号', ['P3'])).toBe('已写 [P3] 不应重复加括号')
  })

  it('computes progress and reports missing/uncited chapters', () => {
    const plan = normalizeLongformPlan(rawPlan(3), { ...context, input: { targetChars: 12_000 }, paperCount: 10 })
    const sections: DraftSection[] = [
      { key: 'lf-chapter-1', title: '第 1 章', content: '正文 [P1] 的证据。', wordCount: 10 }
    ]
    const progress = longformProgress(plan, sections)
    expect(progress.draftedChapters).toBe(1)
    expect(progress.nextChapterId).toBe('chapter-2')
    const findings = longformFindings({ ...plan, chapters: plan.chapters.map((chapter, index) => index === 0 ? { ...chapter, paperIds: ['P1'] } : chapter) }, sections, 10)
    expect(findings.some((finding) => finding.id === 'missing-chapter-2')).toBe(true)
    expect(findings.some((finding) => finding.severity === 'error')).toBe(false)
  })
})
