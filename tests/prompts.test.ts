import { describe, expect, it } from 'vitest'
import { buildPolishMessages } from '../src/shared/prompts'

function contentOf(messages: ReturnType<typeof buildPolishMessages>): string {
  return messages.map((message) => message.content).join('\n')
}

describe('buildPolishMessages', () => {
  it('includes the custom instruction and source text', () => {
    const text = contentOf(
      buildPolishMessages({ text: '原始段落', mode: 'custom', instruction: '先给结论，再解释机制' })
    )
    expect(text).toContain('先给结论，再解释机制')
    expect(text).toContain('原始段落')
  })

  it('omits the variation hint on the first attempt', () => {
    const text = contentOf(buildPolishMessages({ text: 'a', mode: 'custom', variation: 1 }))
    expect(text).not.toContain('第 1 次改写')
  })

  it('adds an explicit variation instruction on retries', () => {
    const text = contentOf(buildPolishMessages({ text: 'a', mode: 'custom', variation: 3 }))
    expect(text).toContain('第 3 次改写')
    expect(text).toContain('与上一版不同')
    expect(text).toContain('不得改变事实、数字、引文与结论强度')
  })
})
