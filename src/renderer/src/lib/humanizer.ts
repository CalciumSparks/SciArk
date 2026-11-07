import type { HumanizerTrace } from '@shared/types'
import {
  analyzeProse,
  buildHumanizerMessages,
  fallbackLesson,
  findMissingProtectedTokens,
  parseHumanizerOutput,
  type ProseStyleReport
} from '@shared/humanizer'
import { startAI } from './ai'

export interface HumanizeInput {
  text: string
  style?: string
  sample?: string
  experience?: string
}

export interface HumanizeResult {
  text: string
  issues: string[]
  lesson: string
  before: ProseStyleReport
  after: ProseStyleReport
  guard: 'passed' | 'fallback'
  note?: string
  meta: HumanizerTrace
}

export interface HumanizeHandle {
  promise: Promise<HumanizeResult>
  cancel: () => void
}

function traceFor(result: Omit<HumanizeResult, 'meta'>): HumanizerTrace {
  return {
    checkedAt: new Date().toISOString(),
    issues: result.issues,
    lesson: result.lesson,
    beforeHits: result.before.templateCount,
    afterHits: result.after.templateCount,
    beforeAvgSentence: result.before.avgSentence,
    afterAvgSentence: result.after.avgSentence,
    guard: result.guard,
    note: result.note
  }
}

/**
 * Second editorial pass. The first model call creates content; this pass checks
 * the actual output against the humanizer-zh constraints, and is guarded by a
 * deterministic fact/number/citation preservation check.
 */
export function startHumanize(input: HumanizeInput): HumanizeHandle {
  const before = analyzeProse(input.text)
  const handle = startAI({
    messages: buildHumanizerMessages(input),
    agentId: 'editor',
    temperature: 0.18,
    maxTokens: Math.min(8192, Math.max(1600, Math.ceil(input.text.length * 1.25))),
    metadata: { purpose: 'humanizer-zh-check' }
  })
  const promise = handle.promise.then((raw) => {
    const parsed = parseHumanizerOutput(raw, input.text)
    const missing = findMissingProtectedTokens(input.text, parsed.text)
    const guard = missing.length ? 'fallback' : 'passed'
    const finalText = guard === 'passed' ? parsed.text : input.text
    const after = analyzeProse(finalText)
    const issues = parsed.issues.length
      ? parsed.issues
      : after.templateCount < before.templateCount
        ? ['收紧模板化衔接与空泛评价']
        : []
    const lesson =
      parsed.lesson ||
      (issues.length || after.templateCount < before.templateCount ? fallbackLesson(before) : '')
    const note = missing.length
      ? `文体检查未通过保真校验（缺少：${missing.join('、')}）。已保留第一版建议。`
      : undefined
    const result: Omit<HumanizeResult, 'meta'> = {
      text: finalText,
      issues,
      lesson,
      before,
      after,
      guard,
      note
    }
    return { ...result, meta: traceFor(result) }
  })
  return { promise, cancel: handle.cancel }
}
