import { randomUUID } from 'node:crypto'
import { existsSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { app } from 'electron'
import type { AgentSession, ToolDefinition } from '@earendil-works/pi-coding-agent'
import type { SciArkDB } from './db'
import type { ProjectStore } from './projectStore'
import type { SettingsStore } from './settings'
import { isOpenCodeEndpoint } from '../shared/aiProvider'
import type {
  AgentCreateInput,
  AgentEvent,
  AgentMessage,
  AgentSessionDetail,
  AgentSessionInfo,
  AgentStatus,
  AgentToolCall,
  AgentUsage
} from '../shared/agentKernel'

interface Runtime {
  projectId: string
  sessionId: string
  cwd: string
  pi: AgentSession
  assistant: AgentMessage | null
  toolCalls: Map<string, AgentToolCall>
  unsubscribe: () => void
}

import type { CapabilityRegistry } from './capabilities'
import type { ClusterRoleResult, ManuscriptSectionResult, ResearchCapability } from '../shared/research'
import type { ClusterService } from './cluster'
import type { ManuscriptService } from './manuscript'

type PiModule = typeof import('@earendil-works/pi-coding-agent')

function defineTool(definition: any): ToolDefinition {
  return definition as ToolDefinition
}

const ZERO_USAGE: AgentUsage = { promptTokens: 0, completionTokens: 0, totalTokens: 0, costUsd: 0 }

function now(): string {
  return new Date().toISOString()
}

function piBaseUrl(baseUrl: string): string {
  let value = baseUrl.trim().replace(/\/+$/, '')
  value = value.replace(/\/chat\/completions$/i, '')
  if (!/\/v\d+[a-z]*$/i.test(value)) value += '/v1'
  return value
}

function safeTitle(text: string): string {
  const line = text.replace(/\s+/g, ' ').trim()
  return (line.slice(0, 42) || '新的研究对话').trim()
}

function assistantText(message: any): string {
  if (!message) return ''
  if (typeof message.content === 'string') return message.content
  if (Array.isArray(message.content)) {
    return message.content
      .filter((part: any) => part?.type === 'text' && typeof part.text === 'string')
      .map((part: any) => part.text)
      .join('')
  }
  return ''
}

function reasoningText(message: any): string {
  if (!Array.isArray(message?.content)) return ''
  return message.content
    .filter((part: any) => part?.type === 'thinking' && typeof part.thinking === 'string')
    .map((part: any) => part.thinking)
    .join('')
}

function readUsage(message: any): AgentUsage | null {
  const usage = message?.usage
  if (!usage) return null
  const prompt = Number(usage.input ?? usage.promptTokens ?? usage.prompt_tokens ?? 0) || 0
  const completion = Number(usage.output ?? usage.completionTokens ?? usage.completion_tokens ?? 0) || 0
  const total = Number(usage.totalTokens ?? usage.total_tokens ?? prompt + completion) || prompt + completion
  const cost = Number(usage.cost?.total ?? usage.costUsd ?? 0) || 0
  if (!prompt && !completion && !total && !cost) return null
  return { promptTokens: prompt, completionTokens: completion, totalTokens: total, costUsd: cost }
}

export class PiKernel {
  private db: SciArkDB
  private projects: ProjectStore
  private settings: SettingsStore
  private emit: (event: AgentEvent) => void
  private runtimes = new Map<string, Runtime>()
  private statuses = new Map<string, AgentStatus>()
  private reconciledProjects = new Set<string>()
  private piModule: Promise<PiModule> | null = null
  private capabilities: CapabilityRegistry | null = null
  private cluster: ClusterService | null = null
  private manuscript: ManuscriptService | null = null

  constructor(
    db: SciArkDB,
    projects: ProjectStore,
    settings: SettingsStore,
    emit: (event: AgentEvent) => void,
    extras: {
      capabilities?: CapabilityRegistry | null
      cluster?: ClusterService | null
      manuscript?: ManuscriptService | null
    } = {}
  ) {
    this.db = db
    this.projects = projects
    this.settings = settings
    this.emit = emit
    this.capabilities = extras.capabilities ?? null
    this.cluster = extras.cluster ?? null
    this.manuscript = extras.manuscript ?? null
  }

  list(projectId: string): AgentSessionInfo[] {
    // 启动时没有打开的课题，不能在这里直接访问项目库；等某个课题第一次被列会话时，
    // 再把上次异常退出遗留的 running 状态收敛成 idle。
    if (!this.reconciledProjects.has(projectId)) {
      this.db.markRunningAgentSessionsInterrupted()
      this.reconciledProjects.add(projectId)
    }
    return this.db.listAgentSessions(projectId).map((session) => ({
      ...session,
      status: this.statuses.get(session.id) ?? session.status
    }))
  }

  get(projectId: string, sessionId: string): AgentSessionDetail {
    const detail = this.db.getAgentSession(projectId, sessionId)
    if (!detail) throw new Error('对话不存在。')
    return {
      session: { ...detail.session, status: this.statuses.get(sessionId) ?? detail.session.status },
      messages: detail.messages
    }
  }

  create(projectId: string, input: AgentCreateInput = {}): AgentSessionInfo {
    const project = this.db.getProject(projectId)
    if (!project) throw new Error('课题不存在。')
    const stamp = now()
    const session: AgentSessionInfo = {
      id: randomUUID(),
      projectId,
      title: input.title?.trim() || '新的研究对话',
      status: 'idle',
      model: this.settings.getAll().ai.model,
      messageCount: 0,
      usage: ZERO_USAGE,
      createdAt: stamp,
      updatedAt: stamp,
      piSessionPath: null
    }
    this.db.saveAgentSession(projectId, session, [])
    return session
  }

  async open(projectId: string, sessionId: string): Promise<AgentSessionDetail> {
    try {
      await this.ensureRuntime(projectId, sessionId)
    } catch (error) {
      // 没有配置 Key、或 Web 端无法解密本机凭据时，仍允许查看历史对话；
      // 真正发送消息时 prompt() 会再次校验并给出明确提示。
      const message = error instanceof Error ? error.message : String(error)
      if (!message.includes('API Key')) throw error
    }
    return this.get(projectId, sessionId)
  }

  async prompt(projectId: string, sessionId: string, text: string): Promise<{ queued: boolean }> {
    const value = text.trim()
    if (!value) throw new Error('请输入指令。')
    const detail = this.get(projectId, sessionId)
    if (detail.session.status === 'running') throw new Error('这个对话正在运行，请先停止或等待完成。')
    const runtime = await this.ensureRuntime(projectId, sessionId)

    const user: AgentMessage = {
      id: randomUUID(),
      role: 'user',
      content: value,
      createdAt: now()
    }
    const messages = [...detail.messages, user]
    const info: AgentSessionInfo = {
      ...detail.session,
      title: detail.messages.length === 0 ? safeTitle(value) : detail.session.title,
      messageCount: messages.length,
      status: 'running',
      updatedAt: now()
    }
    this.db.saveAgentSession(projectId, info, messages)
    this.statuses.set(sessionId, 'running')
    this.emit({ type: 'message', sessionId, message: user })
    this.emit({ type: 'status', sessionId, status: 'running' })

    const assistant: AgentMessage = {
      id: randomUUID(),
      role: 'assistant',
      content: '',
      createdAt: now(),
      pending: true,
      toolCalls: []
    }
    runtime.assistant = assistant
    runtime.toolCalls.clear()
    this.emit({ type: 'message', sessionId, message: assistant })

    void runtime.pi
      .prompt(value, { streamingBehavior: 'followUp' })
      .catch((error: unknown) => {
        const message = error instanceof Error ? error.message : String(error)
        this.statuses.set(sessionId, 'error')
        this.emit({ type: 'error', sessionId, message })
        this.emit({ type: 'status', sessionId, status: 'error', message })
      })
      .finally(() => {
        this.finishAssistant(projectId, sessionId, runtime)
      })

    return { queued: true }
  }

  async abort(projectId: string, sessionId: string): Promise<void> {
    const runtime = this.runtimes.get(this.key(projectId, sessionId))
    if (runtime) {
      await runtime.pi.abort()
      this.finishAssistant(projectId, sessionId, runtime)
    }
    this.statuses.set(sessionId, 'idle')
    this.emit({ type: 'status', sessionId, status: 'idle' })
  }

  async dispose(projectId: string, sessionId: string): Promise<void> {
    const key = this.key(projectId, sessionId)
    const runtime = this.runtimes.get(key)
    if (!runtime) return
    runtime.unsubscribe()
    await runtime.pi.dispose()
    this.runtimes.delete(key)
  }

  async disposeProject(projectId: string): Promise<void> {
    for (const [key, runtime] of this.runtimes) {
      if (runtime.projectId !== projectId) continue
      runtime.unsubscribe()
      await runtime.pi.dispose()
      this.runtimes.delete(key)
    }
  }

  async disposeAll(): Promise<void> {
    for (const runtime of this.runtimes.values()) {
      runtime.unsubscribe()
      await runtime.pi.dispose()
    }
    this.runtimes.clear()
  }

  private key(projectId: string, sessionId: string): string {
    return `${projectId}:${sessionId}`
  }

  private loadPi(): Promise<PiModule> {
    if (!this.piModule) this.piModule = import('@earendil-works/pi-coding-agent')
    return this.piModule
  }

  private async ensureRuntime(projectId: string, sessionId: string): Promise<Runtime> {
    const key = this.key(projectId, sessionId)
    const existing = this.runtimes.get(key)
    if (existing) return existing

    const detail = this.db.getAgentSession(projectId, sessionId)
    if (!detail) throw new Error('对话不存在。')
    const folder = this.projects.folderOf(projectId)
    if (!folder) throw new Error('课题文件夹不存在，无法启动研究代理。')
    const agentDir = join(folder, '.sciark', 'agent')
    const sessionDir = join(agentDir, 'sessions')
    mkdirSync(sessionDir, { recursive: true })

    const settings = this.settings.getAll()
    const apiKey = this.settings.getApiKey()
    if (!apiKey) throw new Error('还没有配置 API Key。请到设置 → AI 引擎连接模型后再使用研究代理。')
    const modelId = settings.ai.model.trim()
    if (!modelId) throw new Error('还没有选择模型。请到设置 → AI 引擎选择模型。')

    const pi = await this.loadPi()
    const modelRuntime = await pi.ModelRuntime.create({ modelsPath: null, allowModelNetwork: false })
    const headers: Record<string, string> = {
      'User-Agent': `SciArk/${app.getVersion()} (research-agent; Electron)`
    }
    const baseUrl = piBaseUrl(settings.ai.baseUrl)
    if (settings.ai.provider === 'opencode-go' || isOpenCodeEndpoint(settings.ai.baseUrl)) {
      headers['x-opencode-session'] = this.settings.getAISessionId()
    }
    modelRuntime.registerProvider('sciark', {
      name: 'SciArk',
      baseUrl,
      api: 'openai-completions',
      apiKey,
      headers,
      models: [
        {
          type: 'chat',
          id: modelId,
          name: modelId,
          reasoning: /reason|think|r1|v4/i.test(modelId),
          input: ['text'],
          cost: {
            input: settings.usage.inputPerM,
            output: settings.usage.outputPerM,
            cacheRead: settings.usage.cacheReadPerM,
            cacheWrite: 0
          },
          contextWindow: 128_000,
          maxTokens: Math.min(16_384, Math.max(2048, settings.ai.maxTokens))
        }
      ]
    })
    const model = modelRuntime.getModel('sciark', modelId)
    if (!model) throw new Error(`模型 ${modelId} 无法注册到研究代理。请检查模型名称后重试。`)

    const sessionManager =
      detail.session.piSessionPath && existsSync(detail.session.piSessionPath)
        ? pi.SessionManager.open(detail.session.piSessionPath, sessionDir, folder)
        : pi.SessionManager.create(folder, sessionDir)

    const loader = new pi.DefaultResourceLoader({
      cwd: folder,
      agentDir,
      appendSystemPromptOverride: (base) => [
        ...base,
        [
          '## SciArk 研究代理',
          '你运行在本地科研工作台里，服务对象是研究者本人。',
          '- 默认用中文回答。涉及英文术语时保留原文并给中文解释。',
          '- 只依据项目资料、工具输出和可核验的公开事实作答；不确定就说不确定，禁止编造论文、样本量、统计值或页码。',
          '- 引用文献时写清 [P编号] 或作者+年份；引用 PDF 页码用 [p.N]。',
          '- 先读项目文件和文献摘要，再给结论；需要跨步骤时说明依据。',
          '- 你只能读项目文件，不能修改或删除；需要改动时给出具体建议，由用户确认。'
        ].join('\n')
      ]
    })
    await loader.reload()

    const customTools = this.buildTools(projectId)
    const { session, modelFallbackMessage } = await pi.createAgentSession({
      cwd: folder,
      agentDir,
      model,
      modelRuntime,
      resourceLoader: loader,
      sessionManager,
      settingsManager: pi.SettingsManager.inMemory({ cacheWarming: 'off' }),
      tools: ['read', 'grep', 'find', 'ls', ...customTools.map((tool) => tool.name)],
      customTools
    })
    if (modelFallbackMessage) {
      this.emit({ type: 'status', sessionId, status: 'idle', message: modelFallbackMessage })
    }

    const runtime: Runtime = {
      projectId,
      sessionId,
      cwd: folder,
      pi: session,
      assistant: null,
      toolCalls: new Map(),
      unsubscribe: () => {}
    }

    runtime.unsubscribe = session.subscribe((event: any) => {
      this.handleEvent(projectId, sessionId, runtime, event)
    })

    const path = session.sessionFile ?? null
    if (path && path !== detail.session.piSessionPath) {
      const info: AgentSessionInfo = { ...detail.session, piSessionPath: path, updatedAt: now() }
      this.db.saveAgentSession(projectId, info, detail.messages)
    }
    this.runtimes.set(key, runtime)
    return runtime
  }

  private handleEvent(projectId: string, sessionId: string, runtime: Runtime, event: any): void {
    if (event.type === 'message_update' && event.assistantMessageEvent?.type === 'text_delta') {
      const delta = String(event.assistantMessageEvent.delta ?? '')
      if (!delta || !runtime.assistant) return
      runtime.assistant.content += delta
      this.emit({ type: 'delta', sessionId, messageId: runtime.assistant.id, delta })
      return
    }
    if (event.type === 'message_update' && event.assistantMessageEvent?.type === 'thinking_delta') {
      const delta = String(event.assistantMessageEvent.delta ?? '')
      if (!delta || !runtime.assistant) return
      runtime.assistant.reasoning = (runtime.assistant.reasoning ?? '') + delta
      this.emit({ type: 'reasoning', sessionId, messageId: runtime.assistant.id, delta })
      return
    }
    if (event.type === 'tool_execution_start') {
      const call: AgentToolCall = {
        id: String(event.toolCallId ?? randomUUID()),
        name: String(event.toolName ?? 'tool'),
        label: String(event.toolName ?? 'tool'),
        status: 'running',
        input: event.args,
        startedAt: now()
      }
      runtime.toolCalls.set(call.id, call)
      runtime.assistant?.toolCalls?.push(call)
      this.emit({ type: 'tool', sessionId, toolCall: call })
      return
    }
    if (event.type === 'tool_execution_end') {
      const id = String(event.toolCallId ?? '')
      const call = runtime.toolCalls.get(id)
      if (!call) return
      call.status = event.isError ? 'error' : 'done'
      call.output = typeof event.result === 'string' ? event.result.slice(0, 4000) : undefined
      call.finishedAt = now()
      this.emit({ type: 'tool', sessionId, toolCall: call })
      return
    }
    if (event.type === 'message_end' && event.message?.role === 'assistant') {
      const usage = readUsage(event.message)
      if (usage) this.emit({ type: 'usage', sessionId, usage })
      if (runtime.assistant && !runtime.assistant.content.trim()) {
        const text = assistantText(event.message)
        if (text) runtime.assistant.content = text
        const reasoning = reasoningText(event.message)
        if (reasoning) runtime.assistant.reasoning = reasoning
      }
      return
    }
    if (event.type === 'compaction_end' || event.type === 'compaction') {
      this.emit({
        type: 'compaction',
        sessionId,
        summary: String(event.summary ?? event.result?.summary ?? '上下文已压缩'),
        tokensBefore: event.tokensBefore,
        tokensAfter: event.tokensAfter
      })
      return
    }
    if (event.type === 'agent_settled') {
      this.finishAssistant(projectId, sessionId, runtime)
      this.statuses.set(sessionId, 'idle')
      this.emit({ type: 'status', sessionId, status: 'idle' })
    }
  }

  private finishAssistant(projectId: string, sessionId: string, runtime: Runtime): void {
    const assistant = runtime.assistant
    if (!assistant) return
    assistant.pending = false
    runtime.assistant = null
    const detail = this.db.getAgentSession(projectId, sessionId)
    if (!detail) return
    const messages = detail.messages.map((item) => (item.id === assistant.id ? assistant : item))
    if (!messages.some((item) => item.id === assistant.id)) messages.push(assistant)
    const usage = messages.reduce<AgentUsage>(
      (acc, item) => acc,
      detail.session.usage ?? { ...ZERO_USAGE }
    )
    const info: AgentSessionInfo = {
      ...detail.session,
      status: this.statuses.get(sessionId) ?? 'idle',
      messageCount: messages.length,
      usage,
      updatedAt: now()
    }
    this.db.saveAgentSession(projectId, info, messages)
  }

  private buildTools(projectId: string): ToolDefinition[] {
    const db = this.db
    const capabilities = this.capabilities
    const cluster = this.cluster
    const manuscript = this.manuscript
    const projectBrief = defineTool({
      name: 'sciark_project',
      label: '读取课题概况',
      description: '读取当前课题的标题、研究问题、研究类型、阶段和资料数量。开始规划前先调用。',
      parameters: { type: 'object', properties: {}, additionalProperties: false },
      async execute() {
        const project = db.getProject(projectId)
        if (!project) return { content: [{ type: 'text' as const, text: '当前没有打开的课题。' }], details: {} }
        const papers = db.listPapers(projectId)
        const notes = db.listNotes(projectId)
        const datasets = db.listDatasets(projectId)
        const drafts = db.listDrafts(projectId)
        return {
          content: [
            {
              type: 'text' as const,
              text: [
                `课题：${project.title}`,
                `领域：${project.field || '未填写'}`,
                `研究问题：${project.question || '未填写'}`,
                `研究类型：${project.researchType}`,
                `当前阶段：${project.stage}`,
                `资料：${papers.length} 篇文献，${notes.length} 条笔记，${datasets.length} 个数据集，${drafts.length} 份文稿。`
              ].join('\n')
            }
          ],
          details: {}
        }
      }
    })

    const searchPapers = defineTool({
      name: 'sciark_search_papers',
      label: '检索项目文献',
      description: '在当前课题的文献库中按关键词检索标题、摘要、作者和期刊，返回带 P 编号的摘要片段。',
      parameters: {
        type: 'object',
        properties: {
          query: { type: 'string', description: '关键词；留空返回最近的文献' },
          limit: { type: 'number', description: '最多返回几篇，默认 8，最多 20' }
        },
        additionalProperties: false
      },
      async execute(_id: string, params: any) {
        const query = String(params.query ?? '').trim().toLowerCase()
        const limit = Math.min(20, Math.max(1, Number(params.limit) || 8))
        const papers = db
          .listPapers(projectId)
          .filter((paper) => {
            if (!query) return true
            return [paper.title, paper.abstract, paper.authors.join(' '), paper.venue, paper.year]
              .join(' ')
              .toLowerCase()
              .includes(query)
          })
          .slice(0, limit)
        if (papers.length === 0) {
          return { content: [{ type: 'text' as const, text: '没有匹配的文献。' }], details: {} }
        }
        const text = papers
          .map((paper, index) => {
            const id = index + 1
            return `[P${id}] ${paper.title} (${paper.year || '年份未知'}) ${paper.venue || ''}\n来源：${paper.source}${paper.doi ? ` · DOI ${paper.doi}` : ''}\n摘要：${(paper.abstract || '无摘要').slice(0, 700)}`
          })
          .join('\n\n')
        return { content: [{ type: 'text' as const, text }], details: {} }
      }
    })

    const listNotes = defineTool({
      name: 'sciark_list_notes',
      label: '读取项目笔记',
      description: '读取当前课题的知识库笔记标题与正文片段，用于复用已有判断。',
      parameters: { type: 'object', properties: {}, additionalProperties: false },
      async execute() {
        const notes = db.listNotes(projectId).slice(0, 20)
        if (notes.length === 0) {
          return { content: [{ type: 'text' as const, text: '还没有笔记。' }], details: {} }
        }
        const text = notes
          .map((note) => `## ${note.title}\n${(note.content || '').slice(0, 1200)}`)
          .join('\n\n')
        return { content: [{ type: 'text' as const, text }], details: {} }
      }
    })

    const listCapabilities = defineTool({
      name: 'sciark_capabilities',
      label: '列出研究能力 API',
      description:
        '列出 SciArk 当前可调用的科研能力 API（研究航程、文献、RAG、笔记、分析、图表、写作、计算、运行、协作、设置）。需要操作系统功能前先调用它确认能力 id。',
      parameters: { type: 'object', properties: {}, additionalProperties: false },
      async execute() {
        if (!capabilities) {
          return { content: [{ type: 'text' as const, text: '能力注册表尚未接入。' }], details: {} }
        }
        const list = capabilities.list()
        const text = list
          .map((item: ResearchCapability) => `- ${item.id}（${item.label}）${item.dangerous ? ' [需用户确认]' : ''}：${item.description}${item.argumentsHint ? ` 参数例：${item.argumentsHint}` : ''}`)
          .join('\n')
        return {
          content: [{ type: 'text' as const, text: `可用科研能力（${list.length}）：\n${text}` }],
          details: { count: list.length }
        }
      }
    })

    const callCapability = defineTool({
      name: 'sciark_call',
      label: '调用科研能力 API',
      description:
        '调用一个 SciArk 科研能力 API。参数 capability 必须是 sciark_capabilities 返回的 id；args 是 JSON 对象。危险能力（如 jobs.create）必须先向用户确认再调用。返回 JSON 结果。',
      parameters: {
        type: 'object',
        properties: {
          capability: { type: 'string', description: '能力 id，例如 rag.search' },
          args: { type: 'object', description: '能力参数对象', additionalProperties: true }
        },
        required: ['capability'],
        additionalProperties: false
      },
      async execute(_id: string, params: { capability?: string; args?: Record<string, unknown> }) {
        if (!capabilities) {
          return { content: [{ type: 'text' as const, text: '能力注册表尚未接入。' }], details: {} }
        }
        const capability = (params.capability ?? '').trim()
        if (!capability) throw new Error('缺少 capability。')
        const result = await capabilities.invoke(projectId, capability, params.args ?? {})
        const serialized = JSON.stringify(result.data, null, 2)
        const clipped = serialized.length > 18_000 ? `${serialized.slice(0, 18_000)}\n…（结果已截断）` : serialized
        return {
          content: [{ type: 'text' as const, text: `${result.summary}\n\n${clipped}` }],
          details: { capability, summary: result.summary }
        }
      }
    })

    const runCluster = defineTool({
      name: 'sciark_cluster',
      label: '启动多智能体集群',
      description:
        '围绕一个问题并行调用文献侦察、方法审读、证据核对、综合主编四个研究角色，返回分角色意见与综合判断。适合需要多角度审查的复杂问题。',
      parameters: {
        type: 'object',
        properties: {
          question: { type: 'string', description: '要集群研究的问题；留空则围绕课题给出总判断' }
        },
        additionalProperties: false
      },
      async execute(_id: string, params: { question?: string }) {
        if (!cluster) {
          return { content: [{ type: 'text' as const, text: '多智能体集群尚未接入。' }], details: {} }
        }
        const result = await cluster.run(projectId, params.question ?? '')
        const text = [
          `# 集群结论\n${result.synthesis}`,
          ...result.roles.map((role: ClusterRoleResult) => `\n## ${role.label}\n${role.content}`)
        ].join('\n')
        return {
          content: [{ type: 'text' as const, text: text.slice(0, 24_000) }],
          details: { model: result.model, roles: result.roles.length }
        }
      }
    })

    const oneClickManuscript = defineTool({
      name: 'sciark_manuscript',
      label: '一键成稿',
      description:
        '基于当前课题的文献、笔记、分析、图表和已有文稿，生成大纲并逐节起草一份新文稿，保存到写作舱。适合用户明确要求“一键成稿/写初稿”时调用。',
      parameters: {
        type: 'object',
        properties: {
          title: { type: 'string', description: '文稿标题；留空用课题名' },
          focus: { type: 'string', description: '写作重点或目标期刊/读者' }
        },
        additionalProperties: false
      },
      async execute(_id: string, params: { title?: string; focus?: string }) {
        if (!manuscript) {
          return { content: [{ type: 'text' as const, text: '一键成稿服务尚未接入。' }], details: {} }
        }
        const result = await manuscript.run(projectId, params.title, params.focus)
        return {
          content: [
            {
              type: 'text' as const,
              text: `已生成文稿「${result.title}」，共 ${result.sections.length} 节、约 ${result.chars} 字。\n章节：${result.sections.map((section: ManuscriptSectionResult) => section.title).join('、')}\n文稿 id：${result.draftId}`
            }
          ],
          details: { draftId: result.draftId, chars: result.chars }
        }
      }
    })

    const tools = [projectBrief, searchPapers, listNotes]
    if (capabilities) tools.push(listCapabilities, callCapability)
    if (cluster) tools.push(runCluster)
    if (manuscript) tools.push(oneClickManuscript)
    return tools as unknown as ToolDefinition[]
  }
}



