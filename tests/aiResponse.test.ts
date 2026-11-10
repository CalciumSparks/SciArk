import { describe, expect, it } from 'vitest'
import { readCompletion } from '../src/shared/aiResponse'

describe('readCompletion', () => {
  it('reads streamed delta chunks', () => {
    expect(
      readCompletion({ choices: [{ delta: { content: 'hello' }, finish_reason: null }] })
    ).toEqual({ content: 'hello', reasoning: '', finishReason: '' })
  })

  it('reads a plain non-streamed chat completion (gateway ignored stream:true)', () => {
    const result = readCompletion({
      choices: [{ message: { content: '完整正文' }, finish_reason: 'stop' }]
    })
    expect(result.content).toBe('完整正文')
    expect(result.finishReason).toBe('stop')
  })

  it('separates reasoning from final content', () => {
    const result = readCompletion({
      choices: [
        {
          delta: { reasoning_content: '先分析…', content: '最终结论' },
          finish_reason: 'stop'
        }
      ]
    })
    expect(result.reasoning).toContain('先分析')
    expect(result.content).toBe('最终结论')
  })

  it('accepts reasoning field aliases used by some gateways', () => {
    const result = readCompletion({
      choices: [{ message: { reasoning: '思考', content: '' }, finish_reason: 'length' }]
    })
    expect(result.reasoning).toBe('思考')
    expect(result.finishReason).toBe('length')
  })

  it('handles empty or malformed payloads', () => {
    expect(readCompletion(null)).toEqual({ content: '', reasoning: '', finishReason: '' })
    expect(readCompletion({})).toEqual({ content: '', reasoning: '', finishReason: '' })
  })
})
