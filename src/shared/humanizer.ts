import type { AIMessage } from './types'
import { extractJson } from './validation'

/**
 * Humanizer-zh is used here as an editorial quality gate, not as an AI-detector
 * evasion tool. The rewrite must preserve facts, numbers, citations, scope,
 * uncertainty, attribution and author stance.
 */

export interface TemplateHit {
  id: string
  label: string
  count: number
  samples: string[]
}

export interface ProseStyleReport {
  chars: number
  sentences: number
  avgSentence: number
  sentenceLengthSd: number
  templateCount: number
  templateHits: TemplateHit[]
  repeatedOpenings: { opening: string; count: number }[]
  labels: string[]
}

export interface HumanizerOutput {
  text: string
  issues: string[]
  lesson: string
}

interface PatternDefinition {
  id: string
  label: string
  source: string
  flags?: string
}

const PATTERNS: PatternDefinition[] = [
  { id: 'not-but', label: '“不是…而是…”式抬升', source: '不是[^。！？\\n]{1,32}?而是' },
  { id: 'not-only', label: '“不仅…更是/还是…”式拔高', source: '不仅[^。！？\\n]{1,40}?[，,]?\\s*(?:更|还|也)(?:是|在|意味着)' },
  { id: 'with-development', label: '“随着…发展/进步”式空铺垫', source: '随着[^。！？\\n]{1,30}?(?:发展|进步|推进|普及)' },
  { id: 'in-background', label: '“在当今…背景下”式空铺垫', source: '在(?:当今|当前|如今|新时代)[^。！？\\n]{0,20}?(?:背景|时代|环境)下' },
  { id: 'worthy-note', label: '“值得注意的是 / 需要指出的是”', source: '(?:值得(?:注意|强调|一提)的是|需要(?:指出|强调)的是|必须指出的是)' },
  { id: 'summary-cliche', label: '“综上所述 / 总而言之 / 由此可见”', source: '(?:综上所述|总而言之|总的来说|由此可见|简而言之)' },
  { id: 'crucial', label: '“至关重要 / 不可或缺 / 不可忽视”', source: '(?:至关重要|不可或缺|不可忽视|意义重大|影响深远)' },
  { id: 'empower', label: '“赋能 / 闭环 / 深度融合 / 全新范式”', source: '(?:赋能|闭环|深度融合|全新范式|全方位|多维度)' },
  { id: 'new-path', label: '“提供新思路 / 开辟新路径”', source: '(?:提供(?:了)?(?:新的?|全新的?)?(?:思路|路径|可能)|开辟(?:了)?(?:新的?)?(?:路径|方向|空间))' },
  { id: 'grand-claim', label: '“填补空白 / 首次揭示 / 重大突破”', source: '(?:填补(?:了)?(?:研究)?空白|首次(?:揭示|发现|证实)|重大突破)' },
  { id: 'three-beat', label: '三项排比/同义堆叠', source: '[\\u4e00-\\u9fa5]{2,7}、[\\u4e00-\\u9fa5]{2,7}、[\\u4e00-\\u9fa5]{2,7}' },
  { id: 'not-only-and', label: '“既…又…还…”式堆砌', source: '既[^。！？\\n]{1,24}?[，,][^。！？\\n]{1,24}?[，,][^。！？\\n]{1,24}?(?:还|又)' },
  { id: 'customer-voice', label: '客服式开头/收尾', source: '(?:好问题|希望(?:这|以上|对你)|感谢(?:你的)?(?:阅读|提问)|让我们一起|下面让我们)' },
  { id: 'dramatic-fragment', label: '戏剧性短句碎片', source: '(?<![。！？；;\\n])[^。！？；;\\n]{1,12}[。！？](?=[^。！？；;\\n]{1,12}[。！？])' },
  { id: 'empty-intensifier', label: '空泛程度词堆叠', source: '(?:非常|极其|十分|极大地|显著地|充分地|全面地|有效地)(?:提升|促进|推动|改善|增强|体现)' },
  { id: 'de-nominal', label: '“进行 + 动词”冗长表达', source: '进行(?:了|着)?(?:全面|系统|深入)?(?:的)?(?:测试|分析|研究|讨论|优化|调整|检查|评估)' },
  { id: 'passive-pile', label: '被动句堆叠', source: '被[^。！？\\n]{1,20}?所[^。！？\\n]{1,12}?(?:，|,|。)' },
  { id: 'slogan-end', label: '“让我们拭目以待 / 未来可期”式套话', source: '(?:让我们(?:共同)?(?:期待|拭目以待)|未来可期|开启(?:了)?(?:新的?)?(?:篇章|时代|可能))' },
  { id: 'ai-word', label: 'AI 高频空词', source: '(?:深入探讨|无缝衔接|全链路|端到端赋能|智慧化|数智化)' },
  { id: 'exclamation', label: '学术正文中的感叹号/表情', source: '[！!]{2,}|[\\u{1F300}-\\u{1FAFF}\\u{2600}-\\u{27BF}]', flags: 'gu' }
]

const PRINCIPLES = [
  '保留事实、数字、单位、引文、范围、时间、否定、归因与不确定性；不得新增或删除独立信息。',
  '把空泛铺垫、假对比、宣传语、客服腔、公式化衔接和三段式排比改回具体陈述；没有问题的地方保持原样。',
  '正式学术文体不必口语化；被动句、名词化和四字表达在承担实际含义时保留。',
  '不把相关改成因果，不把可能改成确定，不把计划写成已完成，不改变作者立场与结论强度。',
  '只修改表达，不重新组织论证，不添加原文没有的文献、数据、机制或限制。'
]

export const HUMANIZER_SYSTEM_PROMPT = `你是 SciArk 的 humanizer-zh 文体编辑。你的任务不是“降低 AI 检测率”，而是把已有的中文学术正文编辑得清楚、自然、保留作者声音。

## 最高优先级：保真
1. ${PRINCIPLES[0]}
2. ${PRINCIPLES[3]}
3. 原文中的编号引用（如 [1]、[P2]、[K3]）、DOI、URL、数字、百分比、p 值、样本量、单位、表图编号必须原样保留。
4. 原文中的“【待补充：…】”标记必须保留。不能把不确定性改写成事实。
5. 代码块、行内代码、命令、路径、URL、标题层级、表格数据、列表顺序保持原样。

## 编辑原则
- ${PRINCIPLES[1]}
- ${PRINCIPLES[2]}
- 不为了展示工作量而强行修改已经通顺的句子。若原文已经具体、自然，可以原文返回。
- 不输出自评分、检测分数、“AI 味”结论或修改过程说明。
- 不使用“随着……的发展”“值得注意的是”“综上所述”等空泛铺垫来填补逻辑；没有实际关系的句子不要硬加连接词。
- 三个并列项只有各自提供独立信息时才保留；不要为了节奏凑成三项。
- 正式学术语域可以保留被动句、名词化表达和专业术语。

## 输出合同
只输出一个严格 JSON 对象：
{
  "text": "修改后的完整正文（不是摘要，不是 diff）",
  "issues": ["用 2–5 个短语列出实际修改的表达问题；没有修改则为空数组"],
  "lesson": "一条不超过 80 字的可复用中文写作经验，不能包含具体研究主题、数据、引文或人名；没有可复用经验则留空"
}
不要输出 Markdown 代码围栏。不要解释 JSON 之外的内容。JSON 中的 text 若没有改动，必须与输入正文逐字一致。`

const SENTENCE_SPLIT = /[。！？!?；;\n]+|(?<=[a-z0-9])\.\s+/g

function normalizeForCompare(value: string): string {
  return value.replace(/\s+/g, ' ').trim()
}

function collectSamples(text: string, regex: RegExp): string[] {
  const samples: string[] = []
  const local = new RegExp(regex.source, regex.flags.includes('g') ? regex.flags : `${regex.flags}g`)
  for (const match of text.matchAll(local)) {
    const start = Math.max(0, (match.index ?? 0) - 8)
    const end = Math.min(text.length, (match.index ?? 0) + match[0].length + 12)
    const sample = text.slice(start, end).replace(/\s+/g, ' ').trim()
    if (sample && !samples.includes(sample)) samples.push(sample)
    if (samples.length >= 2) break
  }
  return samples
}

export function analyzeProse(text: string): ProseStyleReport {
  const clean = normalizeForCompare(text)
  const sentences = clean
    .split(SENTENCE_SPLIT)
    .map((sentence) => sentence.trim())
    .filter((sentence) => sentence.length >= 3)
  const lengths = sentences.map((sentence) => sentence.length)
  const avgSentence = lengths.length ? lengths.reduce((sum, value) => sum + value, 0) / lengths.length : 0
  const variance = lengths.length
    ? lengths.reduce((sum, value) => sum + (value - avgSentence) ** 2, 0) / lengths.length
    : 0

  const templateHits: TemplateHit[] = []
  for (const pattern of PATTERNS) {
    const flags = pattern.flags ?? 'g'
    const regex = new RegExp(pattern.source, flags.includes('g') ? flags : `${flags}g`)
    const matches = [...clean.matchAll(regex)]
    if (!matches.length) continue
    templateHits.push({
      id: pattern.id,
      label: pattern.label,
      count: matches.length,
      samples: collectSamples(clean, regex)
    })
  }

  const openings = new Map<string, number>()
  for (const sentence of sentences) {
    const opening = sentence.replace(/^[\s“”"'‘’（(【\[]+/, '').slice(0, 8)
    if (opening.length < 4) continue
    openings.set(opening, (openings.get(opening) ?? 0) + 1)
  }
  const repeatedOpenings = [...openings.entries()]
    .filter(([, count]) => count > 1)
    .map(([opening, count]) => ({ opening, count }))
    .sort((a, b) => b.count - a.count)
    .slice(0, 4)

  return {
    chars: clean.length,
    sentences: sentences.length,
    avgSentence: Number(avgSentence.toFixed(1)),
    sentenceLengthSd: Number(Math.sqrt(variance).toFixed(1)),
    templateCount: templateHits.reduce((sum, hit) => sum + hit.count, 0),
    templateHits,
    repeatedOpenings,
    labels: templateHits.map((hit) => hit.label)
  }
}

export function buildHumanizerMessages(input: {
  text: string
  style?: string
  sample?: string
  experience?: string
  allowPlaceholderFill?: boolean
}): AIMessage[] {
  const experience = normalizeForComparisonBlock(input.experience)
  return [
    { role: 'system', content: HUMANIZER_SYSTEM_PROMPT },
    {
      role: 'user',
      content: `请对下面的正文执行 humanizer-zh 检查与必要改写。

## 目标语域
${normalizeForCompare(input.style ?? '') || '严谨、清晰的中文学术写作'}

## 作者声音样本（只参考句长、用词和语气，不要搬用其中的事实）
${normalizeForCompare(input.sample ?? '').slice(0, 1800) || '未提供，保持原文语域。'}

## 本项目已沉淀的写作偏好（只影响表达，不改变事实边界）
${experience ? `<learned_preferences>\n${experience}\n</learned_preferences>` : '暂无。'}

## 拟检查正文
<text>
${input.text.slice(0, 18000)}
</text>
${input.allowPlaceholderFill ? '\n## 本次例外\n本次任务允许把【待补充：…】替换为具体内容（证据由写作舱提供）；除此之外仍不得编造数字、引文、样本量或伦理批号。\n' : ''}
只返回约定的 JSON。text 必须是完整可替换正文，不得返回 diff 或解释。`
    }
  ]
}

function normalizeForComparisonBlock(value?: string): string {
  return (value ?? '').replace(/\r\n/g, '\n').trim().slice(0, 2200)
}

export function protectedTokens(text: string, options: { allowPlaceholderFill?: boolean } = {}): string[] {
  const tokens: string[] = []
  const patterns = [
    /\[(?:P|K)?\d+(?:\s*[-,–]\s*\d+)*\]/gi,
    /\[[0-9,;\s\-–]+\]/g,
    /https?:\/\/[^\s，。；、）】》]+/gi,
    /doi:\s*[^\s，。；、）】》]+/gi,
    ...(options.allowPlaceholderFill ? [] : [/【待补充[：:][^】]*】/g]),
    /(?<![A-Za-z0-9_])[+-]?\d+(?:[.,]\d+)?%?(?![A-Za-z0-9_])/g
  ]
  for (const pattern of patterns) {
    for (const match of text.matchAll(pattern)) {
      const token = match[0].trim()
      if (token) tokens.push(token)
    }
  }
  return [...new Set(tokens)]
}

function normalizeToken(token: string): string {
  return token
    .replace(/[０-９]/g, (char) => String.fromCharCode(char.charCodeAt(0) - 0xfee0))
    .replace(/(?<=\d),(?=\d)/g, '')
    .replace(/^\+/, '')
    .trim()
}

export function findMissingProtectedTokens(
  original: string,
  rewritten: string,
  options: { allowPlaceholderFill?: boolean } = {}
): string[] {
  const rewrittenSet = new Set(protectedTokens(rewritten, options).map(normalizeToken))
  const missing: string[] = []
  for (const token of protectedTokens(original, options)) {
    if (!rewrittenSet.has(normalizeToken(token))) missing.push(token)
  }
  return [...new Set(missing)].slice(0, 12)
}

export function sanitizeLesson(value: unknown, fallback = ''): string {
  if (typeof value !== 'string') return fallback
  return value
    .replace(/^[-*#>\s]+/, '')
    .replace(/[\r\n]+/g, ' ')
    .replace(/\[(?:P|K)?\d+\]/gi, '')
    .replace(/https?:\/\/\S+/gi, '')
    .replace(/\s+/g, ' ')
    .replace(/\s+([，。；：、！？])/g, '$1')
    .replace(/([，。；：、！？])\s*/g, '$1')
    .trim()
    .slice(0, 140)
}

export function fallbackLesson(report: ProseStyleReport): string {
  const first = report.templateHits[0]?.label
  if (first) return `避免${first}；先写具体主语与事实，再决定是否需要连接和评价。`
  if (report.repeatedOpenings.length) return '检查连续句子的开头，合并重复主语，保留真实的动作与时间顺序。'
  return '改写后逐句核对事实、数字、引文与不确定性；没有实际表达问题时保留原文。'
}

function extractJsonObject(raw: string): unknown | null {
  const cleaned = raw
    .replace(/^```(?:json)?\s*/i, '')
    .replace(/\s*```$/i, '')
    .trim()
  const direct = extractJson(cleaned)
  if (direct) return direct
  const first = cleaned.indexOf('{')
  const last = cleaned.lastIndexOf('}')
  if (first >= 0 && last > first) {
    try {
      return JSON.parse(cleaned.slice(first, last + 1)) as unknown
    } catch {
      return null
    }
  }
  return null
}

export function parseHumanizerOutput(raw: string, original: string): HumanizerOutput {
  const parsed = extractJsonObject(raw)
  if (parsed && typeof parsed === 'object') {
    const record = parsed as { text?: unknown; issues?: unknown; lesson?: unknown }
    if (typeof record.text === 'string' && record.text.trim()) {
      const issues = Array.isArray(record.issues)
        ? record.issues.filter((item): item is string => typeof item === 'string').map((item) => item.trim().slice(0, 120)).filter(Boolean).slice(0, 8)
        : []
      return {
        text: record.text.trim(),
        issues,
        lesson: sanitizeLesson(record.lesson)
      }
    }
  }

  // A non-JSON response is still usable only when it is clearly a rewritten text,
  // never when it looks like an error or an explanatory wrapper.
  const fallback = raw.trim()
  if (fallback && !fallback.startsWith('{') && !/^(?:抱歉|无法|不能|I cannot|I can't)/i.test(fallback)) {
    return { text: fallback.replace(/^```(?:markdown|md)?\s*/i, '').replace(/\s*```$/i, '').trim(), issues: [], lesson: '' }
  }
  return { text: original, issues: [], lesson: '' }
}
