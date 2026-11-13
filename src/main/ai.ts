import { randomUUID } from 'node:crypto'
import { app } from 'electron'
import type { AIRequest, AIStreamEvent, AITestResult } from '../shared/types'
import { IPC } from '../shared/ipc'
import { AGENT_BY_ID } from '../shared/agents'
import { buildAIHeaders, isOpenCodeEndpoint, normalizeChatEndpoint, normalizeModelsEndpoint, parseModelsResponse, type AIModelInfo } from '../shared/aiProvider'
import { readCompletion, type CompletionPayload } from '../shared/aiResponse'
import { estimateTextTokens, readCachedTokens, readReasoningTokens } from '../shared/usage'
import type { ContextBreakdown } from '../shared/usage'
import type { SettingsStore } from './settings'
import type { UsageLedger } from './usage'
import type { WebContents } from 'electron'

interface ActiveRequest {
  controller: AbortController
  sender: WebContents | null
  startedAt: number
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
  private ledger: UsageLedger | null
  private resolveProjectId: (() => string | null) | null

  constructor(
    settings: SettingsStore,
    ledger: UsageLedger | null = null,
    resolveProjectId: (() => string | null) | null = null
  ) {
    this.settings = settings
    this.ledger = ledger
    this.resolveProjectId = resolveProjectId
  }

  /** Estimated cost so far this month, for the "budget nearly used" warning. */
  budgetState(): { budgetUsd: number; costUsd: number; used: number } {
    const projectId = this.resolveProjectId?.() ?? ''
    if (!projectId) return { budgetUsd: 0, costUsd: 0, used: 0 }
    const summary = this.ledger?.summary(projectId, 30)
    return {
      budgetUsd: summary?.budgetUsd ?? 0,
      costUsd: summary?.costUsd ?? 0,
      used: summary?.budgetUsed ?? 0
    }
  }

  private contextBreakdown(
    request: AIRequest,
    usage: AIStreamEvent['usage'] | undefined,
    model: string
  ): ContextBreakdown | undefined {
    if (!usage || !usage.promptTokens) return undefined
    let system = 0
    let user = 0
    let toolResults = 0
    for (const message of request.messages) {
      const tokens = estimateTextTokens(message.content)
      const role = (message as { role?: string }).role
      if (role === 'system') system += tokens
      else if (role === 'tool') toolResults += tokens
      else user += tokens
    }
    // tool definitions are not sent through AIService; Pi has its own token stats.
    const tools = 0
    const injected = 0
    const estimated = system + user + toolResults + tools + injected
    const scale = estimated > 0 ? Math.max(0, usage.promptTokens ?? 0) / estimated : 1
    const prompt = Math.max(0, Math.round(usage.promptTokens ?? 0))
    const completion = Math.max(0, Math.round(usage.completionTokens ?? 0))
    const window = /1m|1000000|128k/i.test(model) ? (/1m|1000000/i.test(model) ? 1_000_000 : 128_000) : 128_000
    return {
      system: Math.round(system * scale),
      tools,
      user: Math.round(user * scale),
      injected: Math.round(injected * scale),
      toolResults: Math.round(toolResults * scale),
      assistant: completion,
      reserved: Math.max(0, window - prompt - completion),
      window
    }
  }

  private recordUsage(
    request: AIRequest,
    usage: AIStreamEvent['usage'] | undefined,
    rawUsage: unknown,
    model: string,
    startedAt: number
  ): AIStreamEvent['usage'] | undefined {
    if (!usage) return usage
    const projectId =
      (typeof request.metadata?.projectId === 'string' ? request.metadata.projectId : '') ||
      this.resolveProjectId?.() ||
      ''
    if (projectId && this.ledger) {
      this.ledger.record({
        projectId,
        feature: typeof request.metadata?.feature === 'string' ? request.metadata.feature : 'chat',
        model,
        usage,
        rawUsage,
        durationMs: Date.now() - startedAt,
        breakdown: this.contextBreakdown(request, usage, model)
      })
    }
    return usage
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

  /** Non-streaming completion for features that need the whole answer (paper Q&A). */
  async complete(request: AIRequest): Promise<{
    content: string
    usage?: AIStreamEvent['usage']
    model: string
  }> {
    const settings = this.settings.getAll()
    const apiKey = this.settings.getApiKey()
    if (!apiKey) throw new Error('尚未配置 AI 引擎。请到「设置 → AI 引擎」填写 API Key。')
    const agent = request.agentId ? AGENT_BY_ID[request.agentId] : null
    const messages = request.messages
      .filter((m) => m && typeof m.content === 'string' && m.content.trim())
      .map((m) => ({ role: m.role, content: m.content }))
    if (messages.length === 0) throw new Error('请求内容为空。')
    if (agent && !messages.some((m) => m.role === 'system')) {
      messages.unshift({ role: 'system', content: agent.systemPrompt })
    }
    const controller = new AbortController()
    const timer = setTimeout(() => controller.abort(), 120_000)
    const startedAt = Date.now()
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
          messages,
          temperature: request.temperature ?? settings.ai.temperature ?? 0.35,
          max_tokens: request.maxTokens ?? settings.ai.maxTokens ?? 4096,
          stream: false
        })
      })
      if (!response.ok) {
        const body = await response.text()
        throw new Error(normalizeError(response.status, body, settings.ai.baseUrl, settings.ai.provider).message)
      }
      const payload = (await response.json()) as CompletionPayload
      const completion = readCompletion(payload)
      if (!completion.content.trim()) throw new Error('模型没有返回正文。请提高输出 Token 或更换模型后重试。')
      const usage = payload.usage
        ? {
            promptTokens: payload.usage.prompt_tokens,
            completionTokens: payload.usage.completion_tokens,
            totalTokens: payload.usage.total_tokens,
            cachedTokens: readCachedTokens(payload.usage),
            reasoningTokens: readReasoningTokens(payload.usage)
          }
        : undefined
      this.recordUsage(request, usage, payload.usage, settings.ai.model, startedAt)
      return { content: completion.content, usage, model: settings.ai.model }
    } catch (error) {
      if (controller.signal.aborted) throw new Error('模型响应超时（120 秒）。可缩小问题范围后重试。')
      throw error instanceof Error ? error : new Error(String(error))
    } finally {
      clearTimeout(timer)
    }
  }

  start(request: AIRequest, sender: WebContents | null): string {
    const requestId = request.requestId || randomUUID()
    if (this.active.has(requestId)) this.cancel(requestId)
    const controller = new AbortController()
    this.active.set(requestId, { controller, sender, startedAt: Date.now() })
    void this.run(requestId, request, sender, controller).finally(() => {
      this.active.delete(requestId)
    })
    return requestId
  }

  private emitEmptyContent(
    sender: WebContents | null,
    requestId: string,
    agentId: AIRequest['agentId'],
    info: { finishReason?: string; reasoningChars?: number }
  ): void {
    const finish = (info.finishReason ?? '').toLowerCase()
    const reasoningChars = info.reasoningChars ?? 0
    let error = '模型没有返回正文文本。'
    let code = 'NO_CONTENT'
    if (finish === 'length') {
      error = '模型输出达到单次 Token 上限，正文被截断或尚未开始。请在设置里提高「单次最大输出 Token」，或减少本次文献数量后重试。'
      code = 'LENGTH'
    } else if (finish === 'content_filter') {
      error = '内容被模型服务商的安全策略拦截，没有返回正文。可调整措辞或更换模型。'
      code = 'FILTERED'
    } else if (reasoningChars > 0) {
      error = `模型只返回了推理过程（约 ${reasoningChars} 字），没有最终正文。通常是推理占满了输出预算；请提高「单次最大输出 Token」后重试。`
      code = 'REASONING_ONLY'
    } else if (finish) {
      error = `模型没有返回正文（finish_reason=${finish}）。`
    }
    this.emit(sender, { requestId, type: 'error', error, code, agentId })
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
    const startedAt = this.active.get(requestId)?.startedAt ?? Date.now()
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
    if (totalChars > 800_000) {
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

      const contentType = response.headers.get('content-type') ?? ''
      if (/application\/json/i.test(contentType)) {
        const payload = (await response.json()) as CompletionPayload
        const completion = readCompletion(payload)
        if (!completion.content.trim()) {
          this.emitEmptyContent(sender, requestId, request.agentId, {
            finishReason: completion.finishReason,
            reasoningChars: completion.reasoning.length
          })
          return
        }
        this.emit(sender, { requestId, type: 'delta', content: completion.content, agentId: request.agentId })
        const usage = payload.usage
          ? {
              promptTokens: payload.usage.prompt_tokens,
              completionTokens: payload.usage.completion_tokens,
              totalTokens: payload.usage.total_tokens,
              cachedTokens: readCachedTokens(payload.usage),
              reasoningTokens: readReasoningTokens(payload.usage)
            }
          : undefined
        this.emit(sender, {
          requestId,
          type: 'done',
          content: completion.content,
          usage: this.recordUsage(request, usage, payload.usage, settings.ai.model, startedAt),
          model: settings.ai.model,
          agentId: request.agentId
        })
        return
      }

      const reader = response.body.getReader()
      const decoder = new TextDecoder()
      let buffer = ''
      let eventData = ''
      let full = ''
      let finishReason = ''
      let reasoningChars = 0
      let usage: AIStreamEvent['usage']

      const dispatch = (): void => {
        if (!eventData) return
        const data = eventData.trim()
        eventData = ''
        if (!data || data === '[DONE]') return
        try {
          const parsed = JSON.parse(data) as CompletionPayload & { error?: { message?: string } }
          if (parsed.error?.message) throw new Error(parsed.error.message)
          const completion = readCompletion(parsed)
          if (completion.finishReason) finishReason = completion.finishReason
          if (completion.reasoning) {
            reasoningChars += completion.reasoning.length
            this.emit(sender, {
              requestId,
              type: 'reasoning',
              content: completion.reasoning,
              agentId: request.agentId
            })
          }
          if (completion.content) {
            full += completion.content
            this.emit(sender, { requestId, type: 'delta', content: completion.content, agentId: request.agentId })
          }
          if (parsed.usage) {
            usage = {
              promptTokens: parsed.usage.prompt_tokens,
              completionTokens: parsed.usage.completion_tokens,
              totalTokens: parsed.usage.total_tokens,
              cachedTokens: readCachedTokens(parsed.usage),
              reasoningTokens: readReasoningTokens(parsed.usage)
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
        this.emitEmptyContent(sender, requestId, request.agentId, { finishReason, reasoningChars })
        return
      }
      this.emit(sender, {
        requestId,
        type: 'done',
        content: full,
        usage: this.recordUsage(request, usage, undefined, settings.ai.model, startedAt),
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

