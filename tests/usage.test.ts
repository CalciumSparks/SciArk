import { describe, expect, it } from 'vitest'
import {
  DEFAULT_USAGE_SETTINGS,
  estimateCost,
  readCachedTokens,
  readReasoningTokens
} from '../src/shared/usage'

describe('readCachedTokens', () => {
  it('reads the nested OpenAI prompt details shape', () => {
    expect(readCachedTokens({ prompt_tokens: 1000, prompt_tokens_details: { cached_tokens: 640 } })).toBe(640)
  })

  it('reads DeepSeek prompt_cache_hit_tokens', () => {
    expect(readCachedTokens({ prompt_tokens: 900, prompt_cache_hit_tokens: 512 })).toBe(512)
  })

  it('reads Anthropic cache_read_input_tokens and falls back to zero', () => {
    expect(readCachedTokens({ cache_read_input_tokens: 256 })).toBe(256)
    expect(readCachedTokens({ prompt_tokens: 10 })).toBe(0)
    expect(readCachedTokens(null)).toBe(0)
  })
})

describe('readReasoningTokens', () => {
  it('reads completion details with a top-level fallback', () => {
    expect(readReasoningTokens({ completion_tokens_details: { reasoning_tokens: 320 } })).toBe(320)
    expect(readReasoningTokens({ reasoning_tokens: 12 })).toBe(12)
    expect(readReasoningTokens({ completion_tokens: 8 })).toBe(0)
  })
})

describe('estimateCost', () => {
  it('charges cached prompt tokens at the cache rate', () => {
    const cost = estimateCost(
      { promptTokens: 1_000_000, completionTokens: 0, cachedTokens: 1_000_000 },
      { ...DEFAULT_USAGE_SETTINGS, inputPerM: 1, cacheReadPerM: 0.1 }
    )
    expect(cost).toBeCloseTo(0.1, 6)
  })

  it('splits cached and uncached input and rounds to six decimals', () => {
    const cost = estimateCost(
      { promptTokens: 1_000_000, completionTokens: 1_000_000, cachedTokens: 400_000 },
      { inputPerM: 0.28, outputPerM: 0.42, cacheReadPerM: 0.028, budgetUsd: 0 }
    )
    expect(cost).toBeCloseTo(0.6 * 0.28 + 0.4 * 0.028 + 0.42, 5)
  })

  it('never lets cached tokens exceed the prompt count', () => {
    const cost = estimateCost(
      { promptTokens: 1000, completionTokens: 0, cachedTokens: 9999 },
      { inputPerM: 1, outputPerM: 1, cacheReadPerM: 0.1, budgetUsd: 0 }
    )
    expect(cost).toBeCloseTo(0.0001, 6)
  })
})
