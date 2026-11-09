import { describe, expect, it } from 'vitest'
import {
  RESEARCH_TYPES,
  defaultSkippedStages,
  effectiveStage,
  enabledRoute,
  normalizeSkippedStages,
  normalizeResearchType,
  researchTypePreset,
  stageEnabled,
  stageEnglish,
  stageSkippedReason,
  stageTitle
} from '../src/shared/researchRoute'
import type { Project } from '../src/shared/types'

const base = { stage: 'literature', researchType: 'review', skippedStages: ['design', 'data'] } as Pick<
  Project,
  'stage' | 'researchType' | 'skippedStages'
>

describe('research types', () => {
  it('exposes five study types with sensible default routes', () => {
    expect(RESEARCH_TYPES.map((type) => type.id)).toEqual(['review', 'empirical', 'theoretical', 'secondary', 'case'])
    expect(defaultSkippedStages('review')).toEqual(['design', 'data'])
    expect(defaultSkippedStages('empirical')).toEqual([])
    expect(defaultSkippedStages('theoretical')).toEqual(['data'])
    expect(defaultSkippedStages('secondary')).toEqual(['design'])
  })

  it('normalizes unknown types and filters skipped stages to optional ones', () => {
    expect(normalizeResearchType('nope')).toBe('empirical')
    expect(normalizeResearchType('review')).toBe('review')
    expect(normalizeSkippedStages(['design', 'writing', 'data', 'bogus'])).toEqual(['design', 'data'])
    expect(normalizeSkippedStages('design')).toEqual([])
  })

  it('keeps question/literature/writing always enabled', () => {
    const project = { skippedStages: ['design', 'data', 'writing' as never] }
    expect(stageEnabled(project, 'question')).toBe(true)
    expect(stageEnabled(project, 'literature')).toBe(true)
    expect(stageEnabled(project, 'writing')).toBe(true)
    expect(stageEnabled(project, 'design')).toBe(false)
  })

  it('builds a review route without experiment or data stages', () => {
    expect(enabledRoute(base)).toEqual(['question', 'literature', 'writing'])
    expect(enabledRoute({ skippedStages: [] })).toEqual(['question', 'literature', 'design', 'data', 'writing'])
  })

  it('advances past a skipped stage instead of stalling', () => {
    expect(effectiveStage({ ...base, stage: 'design' })).toBe('writing')
    expect(effectiveStage({ ...base, stage: 'data' })).toBe('writing')
    expect(effectiveStage({ ...base, stage: 'literature' })).toBe('literature')
    expect(effectiveStage({ ...base, stage: 'done' })).toBe('done')
  })

  it('labels stages per research type', () => {
    expect(stageTitle({ researchType: 'review' }, 'design')).toBe('综述设计')
    expect(stageTitle({ researchType: 'theoretical' }, 'design')).toBe('论证')
    expect(stageTitle({ researchType: 'empirical' }, 'design')).toBe('研究设计')
    expect(stageTitle({ researchType: 'case' }, 'data')).toBe('资料')
    expect(stageEnglish({ researchType: 'theoretical' }, 'design')).toBe('ARGUMENT')
    expect(stageEnglish({ researchType: 'empirical' }, 'data')).toBe('ANALYSIS')
  })

  it('explains why a stage is skipped', () => {
    expect(stageSkippedReason({ researchType: 'review' }, 'design')).toContain('文献综述')
    expect(stageSkippedReason({ researchType: 'secondary' }, 'design')).toContain('既有数据')
    expect(stageSkippedReason({ researchType: 'theoretical' }, 'data')).toContain('论证')
  })

  it('falls back to the empirical preset for unknown research types', () => {
    expect(researchTypePreset('unknown').id).toBe('empirical')
  })
})
