/**
 * Token accounting for SciArk 2.0.
 *
 * Every AI request reports its token usage and an estimated cost. The ledger is
 * intentionally local: it lives in the project database and never leaves the
 * machine. Rates are user-configurable because gateways price the same model
 * differently.
 */

export type UsageFeature =
  | 'search-strategy'
  | 'review'
  | 'draft'
  | 'polish'
  | 'humanizer'
  | 'paper-ask'
  | 'rag'
  | 'deep-research'
  | 'cluster'
  | 'manuscript'
  | 'campus-search'
  | 'agent'
  | 'chat'
  | 'other'

export const USAGE_FEATURES: UsageFeature[] = [
  'search-strategy',
  'review',
  'draft',
  'polish',
  'humanizer',
  'paper-ask',
  'rag',
  'deep-research',
  'cluster',
  'manuscript',
  'campus-search',
  'agent',
  'chat',
  'other'
]

export interface UsageSettings {
  /** Monthly budget in USD; 0 disables the budget indicator. */
  budgetUsd: number
  /** USD per 1M input tokens. */
  inputPerM: number
  /** USD per 1M output tokens. */
  outputPerM: number
  /** USD per 1M cached input tokens; used for the cache discount. */
  cacheReadPerM: number
}

/** 一次请求的上下文构成估算，参考 dsh-context 的「当前上下文」堆叠条。 */
export interface ContextBreakdown {
  system: number
  tools: number
  user: number
  injected: number
  assistant: number
  toolResults: number
  /** 模型窗口减去本次 prompt + completion 后的余量。 */
  reserved: number
  /** 估算所用的模型窗口。 */
  window: number
}

export interface UsageTokens {
  promptTokens: number
  completionTokens: number
  cachedTokens: number
  reasoningTokens: number
  totalTokens: number
}

export interface UsageRecord extends UsageTokens {
  id: string
  projectId: string
  feature: UsageFeature
  model: string
  costUsd: number
  durationMs: number
  createdAt: string
  breakdown?: ContextBreakdown
}

export interface UsageRecordInput extends Partial<UsageTokens> {
  feature: UsageFeature
  model: string
  durationMs?: number
  breakdown?: ContextBreakdown
}

export interface UsageFeatureSummary {
  feature: UsageFeature
  requests: number
  tokens: number
  costUsd: number
}

export interface UsageDaySummary {
  date: string
  requests: number
  tokens: number
  costUsd: number
}

export interface UsageSummary {
  days: number
  requests: number
  promptTokens: number
  completionTokens: number
  cachedTokens: number
  reasoningTokens: number
  totalTokens: number
  cacheHitRate: number
  costUsd: number
  budgetUsd: number
  budgetUsed: number
  byFeature: UsageFeatureSummary[]
  byDay: UsageDaySummary[]
}

export const DEFAULT_USAGE_SETTINGS: UsageSettings = {
  // DeepSeek-style list price; users can adjust it in Settings.
  inputPerM: 0.28,
  outputPerM: 0.42,
  cacheReadPerM: 0.028,
  budgetUsd: 0
}

/** Pick the cached prompt token count out of every shape gateways use. */
export function readCachedTokens(usage: unknown): number {
  if (!usage || typeof usage !== 'object') return 0
  const record = usage as Record<string, unknown>
  const details = (record.prompt_tokens_details ?? record.input_tokens_details) as Record<string, unknown> | undefined
  const candidates = [
    details?.cached_tokens,
    record.prompt_cache_hit_tokens,
    record.cached_tokens,
    record.cache_read_input_tokens
  ]
  for (const value of candidates) {
    if (typeof value === 'number' && Number.isFinite(value) && value > 0) return Math.round(value)
  }
  return 0
}

export function readReasoningTokens(usage: unknown): number {
  if (!usage || typeof usage !== 'object') return 0
  const record = usage as Record<string, unknown>
  const details = (record.completion_tokens_details ?? record.output_tokens_details) as Record<string, unknown> | undefined
  const value = details?.reasoning_tokens ?? record.reasoning_tokens
  return typeof value === 'number' && Number.isFinite(value) && value > 0 ? Math.round(value) : 0
}

/**
 * Estimated cost in USD.
 *
 * Cached prompt tokens are billed at cacheReadPerM instead of inputPerM. If a
 * gateway does not report caching, cachedTokens is 0 and this reduces to the
 * ordinary input/output formula.
 */
export function estimateTextTokens(text: string): number {
  if (!text) return 0
  let cjk = 0
  for (const char of text) {
    if (/[\u3000-\u9fff\uf900-\ufaff]/.test(char)) cjk += 1
  }
  const other = text.length - cjk
  return Math.max(0, Math.ceil(cjk / 1.6 + other / 4))
}

export function estimateCost(tokens: Partial<UsageTokens>, rates: UsageSettings): number {
  const prompt = Math.max(0, tokens.promptTokens ?? 0)
  const cached = Math.min(prompt, Math.max(0, tokens.cachedTokens ?? 0))
  const uncached = Math.max(0, prompt - cached)
  const completion = Math.max(0, tokens.completionTokens ?? 0)
  const cost =
    (uncached / 1_000_000) * rates.inputPerM +
    (cached / 1_000_000) * rates.cacheReadPerM +
    (completion / 1_000_000) * rates.outputPerM
  return Number.isFinite(cost) ? Number(cost.toFixed(6)) : 0
}
