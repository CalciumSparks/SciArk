import type { AgentId, AIMessage, AIStreamEvent } from '@shared/types'
import { getAPI } from './api'

export interface AIStreamOptions {
  messages: AIMessage[]
  agentId?: AgentId
  temperature?: number
  maxTokens?: number
  json?: boolean
  metadata?: Record<string, unknown>
  onDelta?: (chunk: string, full: string) => void
  onReasoning?: (chunk: string, full: string) => void
  onStart?: (requestId: string) => void
  signal?: AbortSignal
}

export interface AIStreamHandle {
  requestId: string
  promise: Promise<string>
  cancel: () => void
}

export class AIRequestError extends Error {
  code: string
  constructor(message: string, code = 'UNKNOWN') {
    super(message)
    this.name = 'AIRequestError'
    this.code = code
  }
}

export function startAI(options: AIStreamOptions): AIStreamHandle {
  const api = getAPI()
  const requestId = crypto.randomUUID()
  let full = ''
  let reasoning = ''
  let aborted = false
  let settled = false
  let cleanup = (): void => {}

  const promise = new Promise<string>((resolve, reject) => {
    const finish = (fn: () => void): void => {
      if (settled) return
      settled = true
      cleanup()
      fn()
    }

    const listener = (event: AIStreamEvent): void => {
      if (event.requestId !== requestId) return
      if (event.type === 'start') {
        options.onStart?.(requestId)
      } else if (event.type === 'delta') {
        full += event.content ?? ''
        options.onDelta?.(event.content ?? '', full)
      } else if (event.type === 'reasoning') {
        reasoning += event.content ?? ''
        options.onReasoning?.(event.content ?? '', reasoning)
      } else if (event.type === 'done') {
        if (!full) full = event.content ?? ''
        finish(() => resolve(full))
      } else if (event.type === 'error') {
        const abortedByUser = aborted || event.code === 'ABORTED'
        finish(() =>
          reject(
            abortedByUser
              ? new AIRequestError('已停止生成。', 'ABORTED')
              : new AIRequestError(event.error ?? 'AI 请求失败。', event.code ?? 'UNKNOWN')
          )
        )
      }
    }

    cleanup = api.ai.onEvent(listener)

    if (options.signal) {
      if (options.signal.aborted) {
        aborted = true
        finish(() => reject(new AIRequestError('已停止生成。', 'ABORTED')))
        return
      }
      options.signal.addEventListener(
        'abort',
        () => {
          aborted = true
          void api.ai.cancel(requestId)
        },
        { once: true }
      )
    }

    void api.ai
      .stream({
        requestId,
        messages: options.messages,
        agentId: options.agentId,
        temperature: options.temperature,
        maxTokens: options.maxTokens,
        json: options.json,
        metadata: options.metadata
      })
      .catch((error: Error) => {
        finish(() => reject(new AIRequestError(error.message, 'IPC')))
      })
  })

  return {
    requestId,
    promise,
    cancel: () => {
      aborted = true
      void api.ai.cancel(requestId)
    }
  }
}

export async function runAI(options: AIStreamOptions): Promise<string> {
  return startAI(options).promise
}

export async function collectAI(options: Omit<AIStreamOptions, 'onDelta' | 'onStart'>): Promise<string> {
  return startAI(options).promise
}

export function isAborted(error: unknown): boolean {
  return error instanceof AIRequestError && error.code === 'ABORTED'
}

export function joinText(parts: string[]): string {
  return parts.join('')
}
