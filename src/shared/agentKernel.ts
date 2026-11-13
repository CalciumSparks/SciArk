/**
 * Wire types for the Pi research agent. The renderer only sees these shapes;
 * the Pi session itself stays in the main process.
 */

export type AgentStatus = 'idle' | 'running' | 'error'

export interface AgentToolCall {
  id: string
  name: string
  label: string
  status: 'running' | 'done' | 'error'
  input?: unknown
  output?: string
  error?: string
  startedAt?: string
  finishedAt?: string
}

export interface AgentMessage {
  id: string
  role: 'user' | 'assistant' | 'system'
  content: string
  reasoning?: string
  toolCalls?: AgentToolCall[]
  createdAt: string
  pending?: boolean
}

export interface AgentUsage {
  promptTokens: number
  completionTokens: number
  totalTokens: number
  costUsd: number
}

export interface AgentSessionInfo {
  id: string
  projectId: string
  title: string
  status: AgentStatus
  model: string
  messageCount: number
  usage: AgentUsage
  createdAt: string
  updatedAt: string
  piSessionPath?: string | null
}

export interface AgentSessionDetail {
  session: AgentSessionInfo
  messages: AgentMessage[]
}

export type AgentEvent =
  | { type: 'status'; sessionId: string; status: AgentStatus; message?: string }
  | { type: 'message'; sessionId: string; message: AgentMessage }
  | { type: 'delta'; sessionId: string; messageId: string; delta: string }
  | { type: 'reasoning'; sessionId: string; messageId: string; delta: string }
  | { type: 'tool'; sessionId: string; toolCall: AgentToolCall }
  | { type: 'usage'; sessionId: string; usage: AgentUsage }
  | { type: 'compaction'; sessionId: string; summary: string; tokensBefore?: number; tokensAfter?: number }
  | { type: 'error'; sessionId: string; message: string }

export interface AgentCreateInput {
  title?: string
}
