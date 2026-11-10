import type { HumanizerTrace } from '@shared/types'
import {
  analyzeProse,
  buildHumanizerMessages,
  fallbackLesson,
  findMissingProtectedTokens,
  parseHumanizerOutput,
  type ProseStyleReport
} from '@shared/humanizer'
import { AIRequestError, isAborted, startAI } from './ai'

export interface HumanizeInput {
  text: string
  style?: string
  sample?: string
  experience?: string
  /** Allow 【待补充】 placeholders to be replaced (used by the fill-placeholders pass). */
  allowPlaceholderFill?: boolean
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

/** Reasoning models burn output budget before writing the rewrite; start generous. */
function humanizerBudget(textLength: number): number {
  return Math.min(16384, Math.max(4096, Math.ceil(textLength * 2) + 2000))
}

const RETRYABLE = new Set(['LENGTH', 'REASONING_ONLY', 'NO_CONTENT', 'EMPTY_RESPONSE'])

/**
 * Second editorial pass. The first model call creates content; this pass checks
 * the actual output against the humanizer-zh constraints, and is guarded by a
 * deterministic fact/number/citation preservation check.
 */
export function startHumanize(input: HumanizeInput): HumanizeHandle {
  const before = analyzeProse(input.text)
  const run = (maxTokens: number) =>
    startAI({
      messages: buildHumanizerMessages(input),
      agentId: 'editor',
      temperature: 0.18,
      maxTokens,
      metadata: { purpose: 'humanizer-zh-check' }
    })
  let handle = run(humanizerBudget(input.text.length))

  const promise = handle.promise
    .catch(async (error: unknown) => {
      if (isAborted(error)) throw error
      if (!(error instanceof AIRequestError) || !RETRYABLE.has(error.code)) throw error
      // One retry with the largest practical budget; a second failure degrades
      // to the first draft instead of turning the whole generation into an error.
      handle = run(16384)
      try {
        return await handle.promise
      } catch (second) {
        if (isAborted(second)) throw second
        if (second instanceof AIRequestError && RETRYABLE.has(second.code)) return null
        throw second
      }
    })
    .then((raw) => {
      if (raw === null) {
        const note =
          'humanizer-zh 文体检查未完成（模型输出达到单次 Token 上限），已保留初稿。可在设置里提高「单次最大输出 Token」后重试。'
        return {
          text: input.text,
          issues: [],
          lesson: '',
          before,
          after: before,
          guard: 'fallback' as const,
          note,
          meta: traceFor({
            text: input.text,
            issues: [],
            lesson: '',
            before,
            after: before,
            guard: 'fallback',
            note
          })
        }
      }
      const parsed = parseHumanizerOutput(raw, input.text)
      const missing = findMissingProtectedTokens(input.text, parsed.text, {
        allowPlaceholderFill: input.allowPlaceholderFill
      })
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
  return { promise, cancel: () => handle.cancel() }
}
