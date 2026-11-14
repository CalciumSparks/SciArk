import { describe, expect, it } from 'vitest'
import { createDefaultStudioSettings, normalizeStudioSettings } from '../src/shared/studioDefaults'

describe('studio settings normalization', () => {
  it('fills missing review and notification sections', () => {
    const value = normalizeStudioSettings({
      notifications: { enabled: false },
      review: { alternatives: 9, defaultView: 'unknown' }
    })
    expect(value.notifications.enabled).toBe(false)
    expect(value.notifications.sound).toBe(true)
    expect(value.notifications.scenarios.review).toBe('push')
    expect(value.review.alternatives).toBe(3)
    expect(value.review.defaultView).toBe('changes')
    expect(value.review.verifyReferences).toBe(true)
    expect(value.annotations).toHaveLength(5)
    expect(value.skills).toHaveLength(8)
  })

  it('keeps valid custom entries and rejects broken ones', () => {
    const value = normalizeStudioSettings({
      annotations: [{ id: 'custom', label: '我的批注', prompt: '只改这一句' }, { id: 'broken' }],
      skills: [{ id: 'custom-skill', name: '整理术语', prompt: '统一术语', builtin: false, enabled: true, scope: 'paper' }]
    })
    expect(value.annotations).toHaveLength(1)
    expect(value.annotations[0]).toMatchObject({ id: 'custom', label: '我的批注' })
    expect(value.skills).toHaveLength(1)
    expect(value.skills[0]).toMatchObject({ id: 'custom-skill', scope: 'paper', enabled: true })
  })

  it('returns defaults for null and non-object values', () => {
    expect(normalizeStudioSettings(null)).toEqual(createDefaultStudioSettings())
    expect(normalizeStudioSettings('broken')).toEqual(createDefaultStudioSettings())
  })
})
