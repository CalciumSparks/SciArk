import { describe, expect, it } from 'vitest'
import {
  AI_PROVIDERS,
  buildAIHeaders,
  isOpenCodeEndpoint,
  normalizeChatEndpoint,
  normalizeModelsEndpoint,
  parseModelsResponse,
  providerPreset,
  rememberModel
} from '../src/shared/aiProvider'

describe('normalizeChatEndpoint', () => {
  it('appends /chat/completions to a bare host', () => {
    expect(normalizeChatEndpoint('https://api.deepseek.com')).toBe('https://api.deepseek.com/chat/completions')
  })

  it('keeps a base URL that already ends with /v1', () => {
    expect(normalizeChatEndpoint('https://opencode.ai/inference/go/openai/v1')).toBe(
      'https://opencode.ai/inference/go/openai/v1/chat/completions'
    )
  })

  it('keeps a full chat completions endpoint untouched', () => {
    expect(normalizeChatEndpoint('https://example.com/v1/chat/completions')).toBe(
      'https://example.com/v1/chat/completions'
    )
  })

  it('trims trailing slashes and adds a protocol when missing', () => {
    expect(normalizeChatEndpoint(' example.com/v1/ ')).toBe('https://example.com/v1/chat/completions')
  })

  it('falls back to DeepSeek for an empty base URL', () => {
    expect(normalizeChatEndpoint('')).toBe('https://api.deepseek.com/chat/completions')
  })
})

describe('buildAIHeaders', () => {
  it('sends auth and a stream-friendly Accept header for DeepSeek', () => {
    const headers = buildAIHeaders({
      provider: 'deepseek',
      baseUrl: 'https://api.deepseek.com',
      apiKey: 'sk-test',
      userAgent: 'SciArk/1.1.1'
    })
    expect(headers.Authorization).toBe('Bearer sk-test')
    expect(headers.Accept).toBe('text/event-stream')
    expect(headers['User-Agent']).toBe('SciArk/1.1.1')
    expect(headers['x-opencode-session']).toBeUndefined()
  })

  it('attaches a stable OpenCode session header for the Go provider', () => {
    const headers = buildAIHeaders({
      provider: 'opencode-go',
      baseUrl: 'https://opencode.ai/inference/go/openai/v1',
      apiKey: 'go-key',
      sessionId: 'session-123',
      userAgent: 'SciArk/1.1.1'
    })
    expect(headers['x-opencode-session']).toBe('session-123')
    expect(headers.Accept).toBe('text/event-stream')
  })

  it('detects OpenCode by endpoint even when the provider is generic', () => {
    const headers = buildAIHeaders({
      provider: 'openai-compatible',
      baseUrl: 'https://opencode.ai/inference/go/openai/v1',
      apiKey: 'go-key',
      sessionId: 'session-abc'
    })
    expect(headers['x-opencode-session']).toBe('session-abc')
  })

  it('uses a JSON Accept header for non-streaming test calls', () => {
    const headers = buildAIHeaders({
      provider: 'opencode-go',
      baseUrl: 'https://opencode.ai/inference/go/openai/v1',
      apiKey: 'go-key',
      sessionId: 's',
      stream: false
    })
    expect(headers.Accept).toBe('application/json')
  })

  it('never emits an empty session header', () => {
    const headers = buildAIHeaders({
      provider: 'opencode-go',
      baseUrl: 'https://opencode.ai/inference/go/openai/v1',
      apiKey: 'go-key'
    })
    expect(headers['x-opencode-session']).toBe('sciark-session')
  })
})

describe('provider presets', () => {
  it('exposes a DeepSeek, OpenCode Go and generic provider card', () => {
    expect(AI_PROVIDERS.map((preset) => preset.id)).toEqual(['deepseek', 'opencode-go', 'openai-compatible'])
  })

  it('points OpenCode Go at the documented chat endpoint and models', () => {
    const preset = providerPreset('opencode-go')
    expect(preset.baseUrl).toBe('https://opencode.ai/inference/go/openai/v1')
    expect(preset.models).toContain('deepseek-v4.1-flash')
    expect(preset.note).toContain('x-opencode-session')
  })

  it('falls back to the first preset for unknown providers', () => {
    expect(providerPreset('nope').id).toBe('deepseek')
  })

  it('recognises OpenCode hosted base URLs', () => {
    expect(isOpenCodeEndpoint('https://opencode.ai/inference/go/openai/v1')).toBe(true)
    expect(isOpenCodeEndpoint('https://api.deepseek.com')).toBe(false)
  })
})

describe('provider model listing', () => {
  it('derives the /models endpoint from any chat base URL', () => {
    expect(normalizeModelsEndpoint('https://opencode.ai/inference/go/openai/v1')).toBe(
      'https://opencode.ai/inference/go/openai/v1/models'
    )
    expect(normalizeModelsEndpoint('https://api.deepseek.com')).toBe('https://api.deepseek.com/models')
    expect(normalizeModelsEndpoint('https://example.com/v1/chat/completions')).toBe('https://example.com/v1/models')
  })

  it('parses OpenAI-style model lists and sorts them', () => {
    const models = parseModelsResponse({
      object: 'list',
      data: [
        { id: 'deepseek-v4.1-flash', owned_by: 'deepseek' },
        { id: 'crouton-alpha-free', owned_by: 'opencode' },
        { id: 'deepseek-v4.1-flash', owned_by: 'duplicate' }
      ]
    })
    expect(models.map((model) => model.id)).toEqual(['crouton-alpha-free', 'deepseek-v4.1-flash'])
    expect(models[0].free).toBe(true)
    expect(models[1].ownedBy).toBe('deepseek')
  })

  it('accepts a bare array and ignores malformed rows', () => {
    const models = parseModelsResponse([{ id: 'a' }, { id: '' }, null, { name: 'b' }])
    expect(models.map((model) => model.id)).toEqual(['a', 'b'])
  })

  it('returns an empty list for unknown payloads', () => {
    expect(parseModelsResponse(null)).toEqual([])
    expect(parseModelsResponse({ data: 'nope' })).toEqual([])
    expect(parseModelsResponse({})).toEqual([])
  })
})

describe('rememberModel', () => {
  it('prepends the latest model and de-duplicates', () => {
    expect(rememberModel(['a', 'b'], 'b')).toEqual(['b', 'a'])
    expect(rememberModel(undefined, 'x')).toEqual(['x'])
  })

  it('ignores blank input and keeps the existing list', () => {
    expect(rememberModel(['a'], '  ')).toEqual(['a'])
    expect(rememberModel(['a'], '')).toEqual(['a'])
  })

  it('caps the history length', () => {
    const list = Array.from({ length: 12 }, (_, i) => `m${i}`)
    expect(rememberModel(list, 'new')).toHaveLength(12)
    expect(rememberModel(list, 'new')[0]).toBe('new')
  })
})
