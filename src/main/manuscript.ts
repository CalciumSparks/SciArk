import { randomUUID } from 'node:crypto'
import type { AIService } from './ai'
import type { SciArkDB } from './db'
import { buildProjectEvidence } from './researchContext'
import { extractJson } from '../shared/validation'
import type { Draft, DraftSection } from '../shared/types'
import type { ManuscriptResult } from '../shared/research'

interface OutlineSection {
  key: string
  title: string
  brief: string
}

const FALLBACK: OutlineSection[] = [
  { key: 'abstract', title: '摘要', brief: '用 250–350 字概括问题、方法、主要发现与意义，不引用文献。' },
  { key: 'introduction', title: '引言', brief: '说明研究背景、知识缺口、研究问题与本文贡献。' },
  { key: 'methods', title: '方法', brief: '写清设计、数据/材料、测量、分析策略与可复现性。' },
  { key: 'results', title: '结果', brief: '按论证顺序呈现主要发现，标注证据来源与不确定性。' },
  { key: 'discussion', title: '讨论', brief: '解释发现、与文献对话、限制、下一步工作。' }
]

function normalizeOutline(raw: unknown): OutlineSection[] | null {
  if (!Array.isArray(raw)) return null
  const sections = raw
    .map((item): OutlineSection | null => {
      if (!item || typeof item !== 'object') return null
      const record = item as Record<string, unknown>
      const title = typeof record.title === 'string' ? record.title.trim() : ''
      if (!title) return null
      const key =
        typeof record.key === 'string' && record.key.trim()
          ? record.key.trim().replace(/[^a-zA-Z0-9_-]/g, '').slice(0, 32)
          : `section-${title.slice(0, 8)}`
      return {
        key,
        title: title.slice(0, 80),
        brief: typeof record.brief === 'string' ? record.brief.trim().slice(0, 500) : ''
      }
    })
    .filter((item): item is OutlineSection => Boolean(item))
  return sections.length >= 3 ? sections.slice(0, 7) : null
}

function charCount(text: string): number {
  return text.replace(/\s+/g, '').length
}

export class ManuscriptService {
  constructor(
    private db: SciArkDB,
    private ai: AIService
  ) {}

  async run(projectId: string, title?: string, focus?: string): Promise<ManuscriptResult> {
    const project = this.db.getProject(projectId)
    if (!project) throw new Error('当前没有打开的课题。')
    const evidence = buildProjectEvidence(this.db, projectId, { maxChars: 28_000 })
    const draftTitle = (title ?? '').trim() || `${project.title}（研究初稿）`
    const emphasis = (focus ?? '').trim()

    let outline: OutlineSection[] = FALLBACK
    try {
      const plan = await this.ai.complete({
        messages: [
          {
            role: 'system',
            content:
              '你是资深学术编辑。只输出一个 JSON 数组，不要解释、不要 Markdown 代码围栏。数组元素为 {"key":"英文短键","title":"中文章节名","brief":"本节要回答的问题与证据要求"}，4–6 节，顺序符合论文逻辑；综述类用“问题—方法—证据—讨论”结构。'
          },
          {
            role: 'user',
            content: `课题：${project.title}\n研究问题：${project.question || '未填写'}\n类型：${project.researchType || '未设置'}\n${emphasis ? `额外重点：${emphasis}\n` : ''}\n证据包：\n${evidence}`
          }
        ],
        temperature: 0.25,
        maxTokens: 1600,
        json: true,
        metadata: { feature: 'manuscript', projectId, phase: 'outline' }
      })
      const parsed = normalizeOutline(extractJson(plan.content))
      if (parsed) outline = parsed
    } catch {
      // Outline failure should not block the draft; fall back to IMRaD.
    }

    const sections: DraftSection[] = []
    let lastModel = '未知模型'
    for (const section of outline) {
      const previous = sections.map((item) => `${item.title}：${item.content.slice(0, 220)}`).join('\n')
      const messages = [
        {
          role: 'system' as const,
          content:
            '你是严谨的学术写作助手。只依据项目证据写当前章节，不编造文献、样本量、统计值或结论强度；证据不足写“证据不足/待补充”。引用文献用 [P#]。不要重复章节标题，不要输出“以下是”。中文 Markdown，必要时用小标题/列表。'
        },
        {
          role: 'user' as const,
          content: `课题：${project.title}\n研究问题：${project.question || '未填写'}\n文稿标题：${draftTitle}\n${emphasis ? `写作重点：${emphasis}\n` : ''}\n章节：${section.title}\n本节要求：${section.brief}\n\n前文章节摘要：\n${previous || '（本节为第一节）'}\n\n项目证据包：\n${evidence}`
        }
      ]
      let content = ''
      let model = '未知模型'
      for (const maxTokens of [8192, 16384]) {
        try {
          const generated = await this.ai.complete({
            messages,
            temperature: 0.4,
            maxTokens,
            metadata: { feature: 'manuscript', projectId, section: section.key }
          })
          content = generated.content.trim()
          model = generated.model
          break
        } catch {
          // Reasoning models can exhaust the output budget; retry once with a larger budget.
        }
      }
      if (!content) {
        content = `【本节生成未完成】模型未在输出预算内返回正文。可在写作舱重新生成「${section.title}」，或先在设置中提高单次最大输出 Token。`
      }
      lastModel = model
      sections.push({
        key: section.key,
        title: section.title,
        content,
        wordCount: charCount(content)
      })
    }

    const draft: Draft = {
      id: randomUUID(),
      projectId,
      title: draftTitle,
      sections,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString()
    }
    const saved = this.db.saveDraft(projectId, draft)
    return {
      draftId: saved.id,
      title: saved.title,
      sections: saved.sections.map((section) => ({
        key: section.key,
        title: section.title,
        chars: section.wordCount
      })),
      chars: saved.sections.reduce((sum, section) => sum + section.wordCount, 0),
      model: lastModel
    }
  }
}

