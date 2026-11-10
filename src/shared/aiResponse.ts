export interface CompletionPayload {
  choices?: {
    finish_reason?: string | null
    delta?: { content?: string | null; reasoning_content?: string | null; reasoning?: string | null }
    message?: { content?: string | null; reasoning_content?: string | null; reasoning?: string | null }
  }[]
  usage?: { prompt_tokens?: number; completion_tokens?: number; total_tokens?: number }
}

export interface CompletionText {
  content: string
  reasoning: string
  finishReason: string
}

/**
 * Extract text from either an SSE `delta` chunk or a plain chat-completion
 * response. Some OpenAI-compatible gateways ignore `stream: true` and return a
 * full JSON body; treating that as "no content" was the cause of the
 * "模型没有返回文本" false alarm in review workflows.
 */
export function readCompletion(payload: CompletionPayload | null | undefined): CompletionText {
  const choice = payload?.choices?.[0]
  const content =
    choice?.delta?.content ??
    choice?.message?.content ??
    ''
  const reasoning =
    choice?.delta?.reasoning_content ??
    choice?.delta?.reasoning ??
    choice?.message?.reasoning_content ??
    choice?.message?.reasoning ??
    ''
  return {
    content: typeof content === 'string' ? content : '',
    reasoning: typeof reasoning === 'string' ? reasoning : '',
    finishReason: typeof choice?.finish_reason === 'string' ? choice.finish_reason : ''
  }
}
