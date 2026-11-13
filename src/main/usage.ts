import type { SciArkDB } from './db'
import type { SettingsStore } from './settings'
import {
  estimateCost,
  readCachedTokens,
  readReasoningTokens,
  type ContextBreakdown,
  type UsageFeature,
  type UsageRecord,
  type UsageRecordInput,
  type UsageSummary
} from '../shared/usage'

const FEATURES: UsageFeature[] = [
  'search-strategy',
  'review',
  'draft',
  'polish',
  'humanizer',
  'paper-ask',
  'agent',
  'rag',
  'deep-research',
  'chat',
  'other'
]

/**
 * Local token ledger.
 *
 * Every AI request that reports usage is written to the project database with
 * an estimated cost. Nothing is sent anywhere; the ledger exists so researchers
 * can see what a review or a writing session actually costs.
 */
export class UsageLedger {
  private db: SciArkDB
  private settings: SettingsStore

  constructor(db: SciArkDB, settings: SettingsStore) {
    this.db = db
    this.settings = settings
  }

  record(input: {
    projectId: string
    feature?: string
    model: string
    usage?: {
      promptTokens?: number
      completionTokens?: number
      totalTokens?: number
      cachedTokens?: number
      reasoningTokens?: number
    }
    rawUsage?: unknown
    durationMs?: number
    breakdown?: ContextBreakdown
  }): UsageRecord | null {
    if (!input.projectId) return null
    const feature = FEATURES.includes(input.feature as UsageFeature) ? (input.feature as UsageFeature) : 'other'
    const promptTokens = Math.max(0, Math.round(Number(input.usage?.promptTokens) || 0))
    const completionTokens = Math.max(0, Math.round(Number(input.usage?.completionTokens) || 0))
    const cachedTokens = Math.max(
      0,
      Math.round(Number(input.usage?.cachedTokens) || readCachedTokens(input.rawUsage) || 0)
    )
    const reasoningTokens = Math.max(
      0,
      Math.round(Number(input.usage?.reasoningTokens) || readReasoningTokens(input.rawUsage) || 0)
    )
    const totalTokens = Math.max(
      0,
      Math.round(Number(input.usage?.totalTokens) || promptTokens + completionTokens)
    )
    if (promptTokens + completionTokens + totalTokens === 0) return null
    const rates = this.settings.getAll().usage
    const costUsd = estimateCost({ promptTokens, completionTokens, cachedTokens }, rates)
    const record: UsageRecordInput = {
      feature,
      model: input.model,
      promptTokens,
      completionTokens,
      cachedTokens,
      reasoningTokens,
      totalTokens,
      durationMs: input.durationMs,
      breakdown: input.breakdown
    }
    return this.db.recordUsage(input.projectId, { ...record, costUsd })
  }

  summary(projectId: string, days = 30): UsageSummary {
    return this.db.usageSummary(projectId, days, this.settings.getAll().usage.budgetUsd)
  }

  records(projectId: string, limit = 100): UsageRecord[] {
    return this.db.listUsage(projectId, limit)
  }
}
