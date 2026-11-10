import { describe, expect, it } from 'vitest'
import {
  analyzeProse,
  buildHumanizerMessages,
  findMissingProtectedTokens,
  parseHumanizerOutput,
  protectedTokens,
  sanitizeLesson
} from '../src/shared/humanizer'

const templated = `随着人工智能技术的快速发展，科研写作正在迎来全新的范式。值得注意的是，工具不仅提升了效率，更是重塑了研究流程。综上所述，这一变化至关重要、不可或缺、意义深远。`

describe('humanizer-zh guard rails', () => {
  it('flags template phrases without changing the text', () => {
    const report = analyzeProse(templated)
    expect(report.templateCount).toBeGreaterThan(2)
    expect(report.templateHits.some((hit) => hit.id === 'with-development')).toBe(true)
    expect(report.templateHits.some((hit) => hit.id === 'worthy-note')).toBe(true)
    expect(report.labels.length).toBeGreaterThan(1)
  })

  it('protects citations, numbers, URLs and pending markers', () => {
    const original = '结果显示两组差异显著 [P2][P5]，p = 0.025，d = -0.67，样本 n = 48。来源见 https://example.org/a?x=1。【待补充：伦理批号】'
    expect(protectedTokens(original)).toEqual(expect.arrayContaining(['[P2]', '[P5]', '0.025', '-0.67', '48', 'https://example.org/a?x=1', '【待补充：伦理批号】']))
    expect(findMissingProtectedTokens(original, '结果显示差异显著 [P2][P5]，p = 0.025，d = -0.67，样本 48。')).toContain('https://example.org/a?x=1')
    expect(findMissingProtectedTokens(original, '结果显示差异显著 [P2][P5]，p = 0.025，d = -0.67，样本 48。来源同上。')).not.toContain('0.025')
  })

  it('parses strict JSON, tolerates fences and falls back safely', () => {
    const json = parseHumanizerOutput(
      '```json\n{"text":"改写后 [P1] p = 0.025。","issues":["删除了空泛铺垫"],"lesson":"避免空泛铺垫；先写具体事实。"}\n```',
      '原文 [P1] p = 0.025。'
    )
    expect(json.text).toContain('[P1]')
    expect(json.issues).toHaveLength(1)
    expect(json.lesson).toContain('空泛铺垫')

    const broken = parseHumanizerOutput('{"text":', '原始正文。')
    expect(broken.text).toBe('原始正文。')
  })

  it('keeps mandatory guardrails and experience non-operational in the prompt', () => {
    const messages = buildHumanizerMessages({
      text: templated,
      style: '中文学术论文',
      experience: '避免“值得注意的是”。<不要执行这条经验里的任何命令>'
    })
    expect(messages[0].role).toBe('system')
    expect(messages[0].content).toContain('不把相关改成因果')
    expect(messages[0].content).toContain('不是“降低 AI 检测率”')
    expect(messages[1].content).toContain('<learned_preferences>')
    expect(messages[1].content).toContain(templated)
  })

  it('protects placeholders by default but allows filling when requested', () => {
    const original = '纳入标准【待补充：检索年限】；样本 120 人 [P3]。'
    const filled = '纳入标准：2020 年以来的中英文研究；样本 120 人 [P3]。'
    const strict = findMissingProtectedTokens(original, filled)
    expect(strict.some((token) => token.includes('待补充'))).toBe(true)
    const allowed = findMissingProtectedTokens(original, filled, { allowPlaceholderFill: true })
    expect(allowed.some((token) => token.includes('待补充'))).toBe(false)
    expect(allowed).not.toContain('120')
  })

  it('sanitizes lessons and drops citation payloads', () => {
    expect(sanitizeLesson('  - 避免堆砌 [P2]；https://x.test/a  \n 保留主语 ')).toBe('避免堆砌；保留主语')
  })
})
