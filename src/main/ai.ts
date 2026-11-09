import { randomUUID } from 'node:crypto'
import { app } from 'electron'
import type { AIRequest, AIStreamEvent, AITestResult } from '../shared/types'
import { IPC } from '../shared/ipc'
import { AGENT_BY_ID } from '../shared/agents'
import { buildAIHeaders, isOpenCodeEndpoint, normalizeChatEndpoint, normalizeModelsEndpoint, parseModelsResponse, type AIModelInfo } from '../shared/aiProvider'
import type { SettingsStore } from './settings'
import type { WebContents } from 'electron'

interface ActiveRequest {
  controller: AbortController
  sender: WebContents | null
}

function clientUserAgent(): string {
  return `SciArk/${app.getVersion()} (research-workbench; Electron)`
}

function isOpenCodeContext(baseUrl: string, provider: string): boolean {
  return provider === 'opencode-go' || isOpenCodeEndpoint(baseUrl)
}

function normalizeError(status: number, detail: string, baseUrl = '', provider = ''): { message: string; code: string } {
  const snippet = detail.replace(/\s+/g, ' ').slice(0, 600)
  const openCode = isOpenCodeContext(baseUrl, provider)
  if (openCode && status === 400 && /MissingSessionID|x-opencode-session/i.test(detail)) {
    return {
      message:
        'OpenCode Go 拒绝了请求：缺少 x-opencode-session 会话标识。SciArk 1.1.1 已自动附加该请求头；若仍出现，请确认 Base URL 为 https://opencode.ai/inference/go/openai/v1 并重启应用。',
      code: 'OPENCODE_SESSION'
    }
  }
  if (openCode && (status === 403 || status === 400) && /region|privacy|restricted|not available in/i.test(detail)) {
    return {
      message:
        'OpenCode Go 限制了当前区域或隐私设置。请到 OpenCode Console → Settings → Privacy，把 Regions 设为 Global（DeepSeek V4 系列需要），然后重试。',
      code: 'OPENCODE_REGION'
    }
  }
  if ((status === 400 || status === 404) && /model[^\n]{0,40}(unavailable|not found|does not exist)|model_not_found|invalid model/i.test(detail)) {
    return {
      message:
        '当前模型在服务端不可用：可能已下线、套餐不包含，或是仅对 OpenCode 客户端开放的免费模型。可点「获取模型列表」选择公开可用的模型；仍要尝试的模型 id 可以手动填写并测试。',
      code: 'MODEL_UNAVAILABLE'
    }
  }
  if (status === 401 || status === 403) {
    return { message: 'API Key 无效或没有访问该模型的权限。请到设置中检查 Key、Base URL 与模型名称。', code: 'AUTH' }
  }
  if (status === 402) {
    return { message: '账户余额不足。请到模型服务商控制台充值后重试。', code: 'BALANCE' }
  }
  if (status === 404) {
    return { message: `接口或模型不存在。请检查 Base URL 与模型名是否正确。${snippet ? `服务端：${snippet}` : ''}`, code: 'NOT_FOUND' }
  }
  if (status === 429) {
    return { message: '请求过于频繁或额度受限。等待片刻后重试；若使用共享来源，可配置自己的 API Key。', code: 'RATE_LIMIT' }
  }
  if (status >= 500) {
    return { message: `模型服务暂时不可用（HTTP ${status}）。稍后重试即可，当前输入已保留。`, code: 'UPSTREAM' }
  }
  return { message: `AI 请求失败（HTTP ${status}）。${snippet}`, code: 'HTTP' }
}

export class AIService {
  private active = new Map<string, ActiveRequest>()
  private settings: SettingsStore

  constructor(settings: SettingsStore) {
    this.settings = settings
  }

  cancel(requestId: string): void {
    const entry = this.active.get(requestId)
    if (entry) {
      entry.controller.abort()
      this.active.delete(requestId)
    }
  }

  cancelAll(): void {
    for (const [, entry] of this.active) entry.controller.abort()
    this.active.clear()
  }

  /** Reads the provider's own /models endpoint so the UI never has to guess. */
  async listModels(): Promise<AIModelInfo[]> {
    const settings = this.settings.getAll()
    const apiKey = this.settings.getApiKey()
    if (!apiKey) throw new Error('请先保存 API Key，再获取模型列表。')
    const controller = new AbortController()
    const timer = setTimeout(() => controller.abort(), 20000)
    try {
      const headers = buildAIHeaders({
        provider: settings.ai.provider,
        baseUrl: settings.ai.baseUrl,
        apiKey,
        sessionId: this.settings.getAISessionId(),
        userAgent: clientUserAgent(),
        stream: false
      })
      delete headers['Content-Type']
      const response = await fetch(normalizeModelsEndpoint(settings.ai.baseUrl), {
        method: 'GET',
        signal: controller.signal,
        headers
      })
      if (!response.ok) {
        const body = await response.text()
        throw new Error(normalizeError(response.status, body, settings.ai.baseUrl, settings.ai.provider).message)
      }
      return parseModelsResponse(await response.json())
    } catch (error) {
      if (controller.signal.aborted) throw new Error('获取模型列表超时（20 秒）。请检查网络或 Base URL。')
      throw error instanceof Error ? error : new Error(String(error))
    } finally {
      clearTimeout(timer)
    }
  }

  async test(): Promise<AITestResult> {
    const settings = this.settings.getAll()
    const apiKey = this.settings.getApiKey()
    if (!apiKey) {
      return { ok: false, message: '尚未填写 API Key。' }
    }
    if (!settings.ai.baseUrl || !settings.ai.model) {
      return { ok: false, message: 'Base URL 或模型名称为空。' }
    }
    const started = Date.now()
    const controller = new AbortController()
    const timer = setTimeout(() => controller.abort(), 30000)
    try {
      const response = await fetch(normalizeChatEndpoint(settings.ai.baseUrl), {
        method: 'POST',
        signal: controller.signal,
        headers: buildAIHeaders({
          provider: settings.ai.provider,
          baseUrl: settings.ai.baseUrl,
          apiKey,
          sessionId: this.settings.getAISessionId(),
          userAgent: clientUserAgent(),
          stream: false
        }),
        body: JSON.stringify({
          model: settings.ai.model,
          messages: [{ role: 'user', content: '只回复这两个字母：OK' }],
          max_tokens: 8,
          temperature: 0,
          stream: false
        })
      })
      if (!response.ok) {
        const body = await response.text()
        const err = normalizeError(response.status, body, settings.ai.baseUrl, settings.ai.provider)
        return { ok: false, message: err.message }
      }
      const data = (await response.json()) as {
        choices?: { message?: { content?: string } }[]
        model?: string
      }
      const sample = data.choices?.[0]?.message?.content?.trim() ?? ''
      return {
        ok: true,
        message: '连接成功，模型已响应。Key 只保存在本机系统加密存储中。',
        model: data.model || settings.ai.model,
        latencyMs: Date.now() - started,
        sample: sample.slice(0, 60)
      }
    } catch (error) {
      if (controller.signal.aborted) return { ok: false, message: '连接超时（30 秒）。请检查网络或 Base URL。' }
      return { ok: false, message: `无法连接到模型服务：${(error as Error).message}` }
    } finally {
      clearTimeout(timer)
    }
  }

  start(request: AIRequest, sender: WebContents | null): string {
    const requestId = request.requestId || randomUUID()
    if (this.active.has(requestId)) this.cancel(requestId)
    const controller = new AbortController()
    this.active.set(requestId, { controller, sender })
    void this.run(requestId, request, sender, controller).finally(() => {
      this.active.delete(requestId)
    })
    return requestId
  }

  private emit(sender: WebContents | null, event: AIStreamEvent): void {
    if (sender && !sender.isDestroyed()) {
      sender.send(IPC.aiEvent, event)
    }
  }

  private async run(
    requestId: string,
    request: AIRequest,
    sender: WebContents | null,
    controller: AbortController
  ): Promise<void> {
    const settings = this.settings.getAll()
    const apiKey = this.settings.getApiKey()
    const agent = request.agentId ? AGENT_BY_ID[request.agentId] : null
    if (!apiKey) {
      this.emit(sender, {
        requestId,
        type: 'error',
        error: '尚未配置 AI 引擎。请到「设置 → AI 引擎」填写 API Key。文献检索、数据处理与图表仍可离线使用。',
        code: 'NO_KEY',
        agentId: request.agentId
      })
      return
    }
    const messages = request.messages
      .filter((m) => m && typeof m.content === 'string' && m.content.trim())
      .map((m) => ({ role: m.role, content: m.content }))
    if (messages.length === 0) {
      this.emit(sender, { requestId, type: 'error', error: '请求内容为空。', code: 'EMPTY', agentId: request.agentId })
      return
    }
    if (agent && !messages.some((m) => m.role === 'system')) {
      messages.unshift({ role: 'system', content: agent.systemPrompt })
    }
    const totalChars = messages.reduce((s, m) => s + m.content.length, 0)
    if (totalChars > 220_000) {
      this.emit(sender, {
        requestId,
        type: 'error',
        error: '本次上下文过长。请减少选中的文献或产物后重试。',
        code: 'CONTEXT',
        agentId: request.agentId
      })
      return
    }

    this.emit(sender, { requestId, type: 'start', agentId: request.agentId, model: settings.ai.model })

    let inactivity: NodeJS.Timeout | null = null
    const resetTimer = (): void => {
      if (inactivity) clearTimeout(inactivity)
      inactivity = setTimeout(() => controller.abort(), 120_000)
    }
    resetTimer()

    try {
      const response = await fetch(normalizeChatEndpoint(settings.ai.baseUrl), {
        method: 'POST',
        signal: controller.signal,
        headers: buildAIHeaders({
          provider: settings.ai.provider,
          baseUrl: settings.ai.baseUrl,
          apiKey,
          sessionId: this.settings.getAISessionId(),
          userAgent: clientUserAgent(),
          stream: true
        }),
        body: JSON.stringify({
          model: settings.ai.model,
          messages,
          temperature: request.temperature ?? settings.ai.temperature ?? 0.35,
          max_tokens: request.maxTokens ?? settings.ai.maxTokens ?? 4096,
          stream: true,
          stream_options: { include_usage: true },
          ...(request.json ? { response_format: { type: 'json_object' } } : {})
        })
      })

      if (!response.ok) {
        const body = await response.text()
        const { message, code } = normalizeError(response.status, body, settings.ai.baseUrl, settings.ai.provider)
        this.emit(sender, { requestId, type: 'error', error: message, code, agentId: request.agentId })
        return
      }
      if (!response.body) {
        this.emit(sender, {
          requestId,
          type: 'error',
          error: '模型服务返回了空响应。',
          code: 'EMPTY_RESPONSE',
          agentId: request.agentId
        })
        return
      }

      const reader = response.body.getReader()
      const decoder = new TextDecoder()
      let buffer = ''
      let eventData = ''
      let full = ''
      let usage: AIStreamEvent['usage']

      const dispatch = (): void => {
        if (!eventData) return
        const data = eventData.trim()
        eventData = ''
        if (!data || data === '[DONE]') return
        try {
          const parsed = JSON.parse(data) as {
            choices?: {
              delta?: { content?: string; reasoning_content?: string }
              finish_reason?: string
            }[]
            usage?: { prompt_tokens?: number; completion_tokens?: number; total_tokens?: number }
            error?: { message?: string }
          }
          if (parsed.error?.message) throw new Error(parsed.error.message)
          const delta = parsed.choices?.[0]?.delta
          if (delta?.reasoning_content) {
            this.emit(sender, {
              requestId,
              type: 'reasoning',
              content: delta.reasoning_content,
              agentId: request.agentId
            })
          }
          if (delta?.content) {
            full += delta.content
            this.emit(sender, { requestId, type: 'delta', content: delta.content, agentId: request.agentId })
          }
          if (parsed.usage) {
            usage = {
              promptTokens: parsed.usage.prompt_tokens,
              completionTokens: parsed.usage.completion_tokens,
              totalTokens: parsed.usage.total_tokens
            }
          }
        } catch (error) {
          this.emit(sender, {
            requestId,
            type: 'error',
            error: `解析模型响应失败：${(error as Error).message}`,
            code: 'PARSE',
            agentId: request.agentId
          })
          controller.abort()
        }
      }

      while (true) {
        const { done, value } = await reader.read()
        if (done) break
        resetTimer()
        buffer += decoder.decode(value, { stream: true })
        const lines = buffer.split(/\r?\n/)
        buffer = lines.pop() ?? ''
        for (const line of lines) {
          if (line.startsWith('data:')) {
            eventData += line.slice(5).trimStart()
          } else if (line.trim() === '') {
            dispatch()
          } else if (line.startsWith(':')) {
            // SSE comment/keep-alive
          } else if (line.startsWith('{') && !eventData) {
            eventData = line
          }
        }
      }
      if (buffer.trim().startsWith('data:')) {
        eventData += buffer.trim().slice(5).trimStart()
      }
      dispatch()

      if (!full.trim()) {
        this.emit(sender, {
          requestId,
          type: 'error',
          error: '模型没有返回文本。可能是模型不支持当前接口，或内容被安全策略拦截。',
          code: 'NO_CONTENT',
          agentId: request.agentId
        })
        return
      }
      this.emit(sender, {
        requestId,
        type: 'done',
        content: full,
        usage,
        model: settings.ai.model,
        agentId: request.agentId
      })
    } catch (error) {
      if (controller.signal.aborted) {
        this.emit(sender, {
          requestId,
          type: 'error',
          error: '已停止生成。已生成的部分内容仍可查看。',
          code: 'ABORTED',
          agentId: request.agentId
        })
      } else {
        this.emit(sender, {
          requestId,
          type: 'error',
          error: `网络或模型服务异常：${(error as Error).message}`,
          code: 'NETWORK',
          agentId: request.agentId
        })
      }
    } finally {
      if (inactivity) clearTimeout(inactivity)
    }
  }
}
