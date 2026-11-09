import type { AIProviderId } from './types'

export interface AIProviderPreset {
  id: AIProviderId
  name: string
  description: string
  mark: string
  baseUrl: string
  models: string[]
  keyUrl: string
  docsUrl?: string
  note?: string
}

/**
 * Provider presets shared by the settings UI and the main-process client.
 * Keep the OpenCode Go endpoint in sync with
 * https://opencode.ai/docs/console/go/ — the OpenAI-compatible chat endpoint
 * lives under /inference/go/openai/v1.
 */
export const AI_PROVIDERS: AIProviderPreset[] = [
  {
    id: 'deepseek',
    name: 'DeepSeek',
    description: '默认 · 中文写作与推理',
    mark: 'DS',
    baseUrl: 'https://api.deepseek.com',
    models: ['deepseek-chat', 'deepseek-reasoner'],
    keyUrl: 'https://platform.deepseek.com/api_keys',
    docsUrl: 'https://api-docs.deepseek.com/'
  },
  {
    id: 'opencode-go',
    name: 'OpenCode Go',
    description: '订阅制 · 多模型统一网关',
    mark: 'GO',
    baseUrl: 'https://opencode.ai/inference/go/openai/v1',
    models: [
      'deepseek-v4.1-flash',
      'deepseek-v4-pro',
      'kimi-k3',
      'kimi-k2.7-code',
      'qwen3.8-max',
      'glm-5.3',
      'minimax-m3',
      'grok-4.7'
    ],
    keyUrl: 'https://opencode.ai/console',
    docsUrl: 'https://opencode.ai/docs/console/go/',
    note: 'OpenCode Go 要求每个请求携带 x-opencode-session 会话标识和可识别的客户端 UA，SciArk 会自动附加，无需手动配置。模型 id 随套餐和上线情况变化，建议点「获取模型列表」读取当前可用模型。若 DeepSeek V4 系列提示区域受限，请到 OpenCode Console → Settings → Privacy 把 Regions 设为 Global。'
  },
  {
    id: 'openai-compatible',
    name: 'OpenAI 兼容接口',
    description: '自定义网关 / 本地模型',
    mark: 'API',
    baseUrl: '',
    models: [],
    keyUrl: '',
    note: '兼容 /chat/completions 的网关或本地模型（Ollama、vLLM、OneAPI 等）。Base URL 需要包含 /v1 或完整端点。'
  }
]

export function providerPreset(id: AIProviderId | string | undefined): AIProviderPreset {
  return AI_PROVIDERS.find((preset) => preset.id === id) ?? AI_PROVIDERS[0]
}

/** True when the configured base URL is an OpenCode-hosted endpoint. */
export function isOpenCodeEndpoint(baseUrl: string): boolean {
  const value = (baseUrl || '').trim()
  if (!value) return false
  try {
    const url = new URL(/^https?:\/\//i.test(value) ? value : `https://${value}`)
    return /(^|\.)opencode\.ai$/i.test(url.hostname)
  } catch {
    return /opencode\.ai/i.test(value)
  }
}

/** Accepts `https://host`, `https://host/v1` or a full /chat/completions URL. */
export function normalizeChatEndpoint(baseUrl: string): string {
  const fallback = 'https://api.deepseek.com'
  let cleaned = (baseUrl || fallback).trim().replace(/\/+$/, '')
  if (!/^https?:\/\//i.test(cleaned)) cleaned = `https://${cleaned}`
  if (/\/chat\/completions$/i.test(cleaned)) return cleaned
  if (/\/v1$/i.test(cleaned)) return `${cleaned}/chat/completions`
  // Custom gateways sometimes omit /v1; keep the user's path as the API root.
  return `${cleaned}/chat/completions`
}

export interface AIModelInfo {
  id: string
  ownedBy?: string
  created?: number
  free?: boolean
}

/** `.../chat/completions` → `.../models` for OpenAI-compatible services. */
export function normalizeModelsEndpoint(baseUrl: string): string {
  return normalizeChatEndpoint(baseUrl).replace(/\/chat\/completions$/i, '/models')
}

/**
 * Accepts the OpenAI `{ data: [...] }` shape, a bare array, or OpenCode's
 * richer model objects. Unknown shapes degrade to an empty list.
 */
export function parseModelsResponse(payload: unknown): AIModelInfo[] {
  const rows = Array.isArray((payload as { data?: unknown })?.data)
    ? ((payload as { data: unknown[] }).data as unknown[])
    : Array.isArray(payload)
      ? payload
      : []
  const models: AIModelInfo[] = []
  const seen = new Set<string>()
  for (const row of rows) {
    if (!row || typeof row !== 'object') continue
    const record = row as Record<string, unknown>
    const id = typeof record.id === 'string' ? record.id.trim() : typeof record.name === 'string' ? record.name.trim() : ''
    if (!id || seen.has(id)) continue
    seen.add(id)
    models.push({
      id,
      ownedBy: typeof record.owned_by === 'string' ? record.owned_by : typeof record.provider === 'string' ? record.provider : undefined,
      created: typeof record.created === 'number' ? record.created : undefined,
      free: /free/i.test(id)
    })
  }
  return models.sort((a, b) => a.id.localeCompare(b.id))
}

/** Keep a small most-recently-used list so ids absent from /models stay selectable. */
export function rememberModel(list: string[] | undefined, model: string, max = 12): string[] {
  const id = (model || '').trim()
  const current = Array.isArray(list) ? list.filter((item) => typeof item === 'string' && item.trim()) : []
  if (!id) return current
  return [id, ...current.filter((item) => item !== id)].slice(0, max)
}

export interface AIHeaderInput {
  provider: AIProviderId | string
  baseUrl: string
  apiKey: string
  sessionId?: string
  userAgent?: string
  stream?: boolean
}

/**
 * Builds request headers for OpenAI-compatible providers. OpenCode Go expects a
 * stable `x-opencode-session` per conversation plus a descriptive User-Agent so
 * it can route and cache prompts without treating the client as a generic SDK.
 */
export function buildAIHeaders(input: AIHeaderInput): Record<string, string> {
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    Accept: input.stream === false ? 'application/json' : 'text/event-stream',
    Authorization: `Bearer ${input.apiKey}`,
    'User-Agent': input.userAgent?.trim() || 'SciArk'
  }
  if (input.provider === 'opencode-go' || isOpenCodeEndpoint(input.baseUrl)) {
    headers['x-opencode-session'] = (input.sessionId || '').trim() || 'sciark-session'
  }
  return headers
}
