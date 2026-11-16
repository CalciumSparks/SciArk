import { randomUUID } from 'node:crypto'
import type { AIService } from './ai'
import type { SciArkDB } from './db'
import { extractJson } from '../shared/validation'
import { defaultLatexSource } from '../shared/latexTemplates'
import {
  clampLongformChars,
  heuristicDigest,
  longformChapterInstruction,
  longformFindings,
  longformProgress,
  longformChapterSectionKey,
  nextLongformChapter,
  normalizeLongformCitations,
  normalizeLongformPlan,
  type LongformAuditResult,
  type LongformChapter,
  type LongformChapterResult,
  type LongformFinding,
  type LongformPlan,
  type LongformPlanInput,
  type LongformStatus
} from '../shared/longform'
import type { Draft, DraftSection, Paper } from '../shared/types'

function cleanText(value: unknown, max: number): string {
  return typeof value === 'string' ? value.trim().replace(/\s+/g, ' ').slice(0, max) : ''
}

function clip(text: string, max: number): string {
  const clean = text.replace(/\s+/g, ' ').trim()
  return clean.length > max ? `${clean.slice(0, max)}…` : clean
}

function chars(text: string): number {
  return text.replace(/\s+/g, '').length
}

function paperTag(index: number): string {
  return `P${index + 1}`
}

function normalizeFindings(raw: unknown): LongformFinding[] {
  if (!raw || typeof raw !== 'object') return []
  const record = raw as Record<string, unknown>
  const rows = Array.isArray(record.findings) ? record.findings : Array.isArray(raw) ? raw : []
  const findings: LongformFinding[] = []
  for (const [index, item] of rows.entries()) {
    if (!item || typeof item !== 'object') continue
    const row = item as Record<string, unknown>
    const title = cleanText(row.title, 160)
    const detail = cleanText(row.detail, 900)
    if (!title || !detail) continue
    const severity = row.severity === 'error' || row.severity === 'info' ? row.severity : 'warning'
    findings.push({
      id: cleanText(row.id, 80) || `ai-${index + 1}`,
      severity,
      title,
      detail,
      chapterId: cleanText(row.chapterId, 80) || undefined,
      fix: cleanText(row.fix, 500) || undefined
    })
    if (findings.length >= 12) break
  }
  return findings
}

export class LongformService {
  private busy = new Set<string>()

  constructor(
    private db: SciArkDB,
    private ai: AIService
  ) {}

  status(projectId: string, draftId: string): LongformStatus {
    const draft = this.requireDraft(projectId, draftId)
    const plan = draft.longform ?? null
    return { plan, progress: longformProgress(plan, draft.sections) }
  }

  async plan(projectId: string, draftId: string, input: LongformPlanInput = {}): Promise<LongformStatus> {
    const draft = this.requireDraft(projectId, draftId)
    const project = this.db.getProject(projectId)
    if (!project) throw new Error('当前没有打开的课题。')
    const papers = this.db.listPapers(projectId)
    const targetChars = clampLongformChars(input.targetChars, 60_000)
    const chapterCount = Math.max(6, Math.min(90, Math.round(targetChars / (targetChars > 120_000 ? 6_000 : 5_000))))
    const corpus = this.buildCorpus(projectId, papers, draft)
    const kind = input.kind ?? 'thesis'
    const system = [
      '你是学术专著/学位论文的总架构师。你的任务不是直接写正文，而是设计一个可执行的多章写作蓝图。',
      '只输出一个 JSON 对象，不要 Markdown 代码围栏，不要解释。',
      '蓝图必须围绕 2–6 个中心主题组织，而不是把文献逐篇排成章节。每个中心主题都要有可检验的中心主张。',
      '章节按部/篇分组，每章承担一个明确的论证任务，并说明它如何推进中心主题。',
      '不得编造文献；paperIds 只能从提供的 [P#] 文献目录中选择。',
      '总目标字数必须分配到各章；章节字数不得小于 800 字。'
    ].join('\n')
    const user = [
      `# 课题`,
      `标题：${project.title}`,
      `研究问题：${project.question || '未填写'}`,
      `领域：${project.field || '未填写'}；类型：${project.researchType || '未设置'}`,
      `目标体裁：${kind}；目标总字数：${targetChars} 字；语言：${input.language === 'en' ? '英文' : '中文'}`,
      `目标读者：${input.audience || '同行研究者与研究生'}`,
      input.centersHint ? `作者希望覆盖的中心/主题提示：${input.centersHint}` : '',
      input.extra ? `额外要求：${input.extra}` : '',
      `建议章节数：${chapterCount}（可按论证需要增减，但不得低于 6 章）`,
      '',
      '# 现有文稿（只用于识别已经写过的内容，不要照抄）',
      draft.sections.length
        ? draft.sections
            .slice(0, 12)
            .map((section) => `- ${section.title}：${clip(section.content, 180) || '（空）'}`)
            .join('\n')
        : '（尚无文稿）',
      '',
      '# 文献目录',
      corpus,
      '',
      '# 输出 JSON 形状',
      JSON.stringify(
        {
          title: '书名/论文题名',
          subtitle: '副标题，可空',
          spec: {
            kind,
            language: input.language === 'en' ? 'en' : 'zh',
            targetChars,
            audience: '目标读者',
            thesis: '全文中心主张（一句话）',
            scope: '范围与边界',
            styleRules: ['术语统一规则', '论证风格']
          },
          centers: [{ title: '中心主题', question: '它要回答的问题', claim: '该主题的中心主张' }],
          parts: [
            {
              title: '第一部/篇',
              purpose: '这一部在全书中的功能',
              chapters: [
                {
                  title: '章标题',
                  purpose: '本章要推进的论证',
                  centerIndexes: [0],
                  keyPoints: ['必须覆盖的要点'],
                  paperIds: ['P1', 'P7'],
                  targetChars: 5000
                }
              ]
            }
          ],
          glossary: [{ term: '核心术语', definition: '本文定义' }]
        },
        null,
        2
      ),
      '',
      '硬性要求：',
      '- 每个 chapter 必须有 purpose、至少 2 个 keyPoints、centerIndexes；不得只有标题。',
      '- 章节之间必须有递进关系；同一中心主题可以在多章反复出现，但每章必须新增论证。',
      '- 如果文献不足，明确写“证据不足”，不要虚构文献编号或研究结论。',
      '- 输出前自检：所有 centerIndexes 是否越界、所有章节 targetChars 之和是否接近目标总字数。',
      '- 长文必须拆成足够多的章：每章 800–6000 字；总字数越大，章数越多（最多 90 章），禁止用少数超长章节硬撑。'
    ]
      .filter(Boolean)
      .join('\n')

    const result = await this.ai.complete({
      messages: [
        { role: 'system', content: system },
        { role: 'user', content: user }
      ],
      temperature: 0.25,
      maxTokens: 12_000,
      json: true,
      metadata: { feature: 'longform-plan', projectId, phase: 'plan' }
    })
    const plan = normalizeLongformPlan(extractJson(result.content), {
      projectId,
      draftId,
      input: { ...input, targetChars },
      paperCount: papers.length
    })
    if (draft.sections.length || draft.longform) {
      this.db.createDraftVersion(projectId, draftId, '长文规划前')
    }
    const saved = this.db.saveDraft(projectId, { ...draft, longform: plan })
    this.db.addActivity(projectId, 'writing', `生成长文架构：${plan.title}`, `${plan.chapters.length} 章 / ${plan.spec.targetChars} 字`)
    return { plan: saved.longform ?? plan, progress: longformProgress(plan, saved.sections) }
  }

  async draftChapter(
    projectId: string,
    draftId: string,
    chapterId?: string,
    force = false
  ): Promise<LongformChapterResult> {
    const key = `${projectId}:${draftId}`
    if (this.busy.has(key)) throw new Error('这一份长文正在起草另一章，请等待当前调用完成。')
    this.busy.add(key)
    try {
      return await this.draftChapterInternal(projectId, draftId, chapterId, force)
    } finally {
      this.busy.delete(key)
    }
  }

  private async draftChapterInternal(
    projectId: string,
    draftId: string,
    chapterId?: string,
    force = false
  ): Promise<LongformChapterResult> {
    const draft = this.requireDraft(projectId, draftId)
    const plan = draft.longform
    if (!plan) throw new Error('还没有长文架构。请先生成架构，再起草章节。')
    const chapter = nextLongformChapter(plan, chapterId)
    if (!chapter) throw new Error('没有待起草的章节；所有章节都已完成。')
    if (!force && chapter.status !== 'planned' && chapter.chars > 0) {
      throw new Error(`「${chapter.title}」已经起草过；如需重写，请使用重新生成。`)
    }
    const papers = this.db.listPapers(projectId)
    const chapterIndex = plan.chapters.indexOf(chapter)
    const previousDigests = plan.chapters
      .slice(0, Math.max(0, chapterIndex))
      .filter((item) => item.digest)
      .slice(-2)
      .map((item) => `「${item.title}」：${item.digest}`)
    const next = plan.chapters[plan.chapters.indexOf(chapter) + 1]
    const evidence = this.paperCards(papers, chapter.paperIds)
    const glossary = plan.glossary
      .slice(0, 18)
      .map((item) => `- ${item.term}：${item.definition}`)
      .join('\n')
    const styleSample = draft.sections
      .filter((section) => section.content.trim() && !section.key.startsWith('lf-'))
      .slice(0, 1)
      .map((section) => clip(section.content, 600))
      .join('')
    const system = [
      '你是长篇学术著作的章节作者。你只写当前这一章，必须服从全书架构与证据边界。',
      '只输出本章正文 Markdown，不要输出“以下是”、不要输出字数说明、不要输出书名或章标题重复。',
      '必须把关键主张绑定到 [P#] 证据；只能使用给定的可引用文献编号，不得编造文献、样本量、统计值或结论。引用必须带方括号，禁止写裸 P# 或自行重编号。',
      '如果证据不足，明确写“证据不足/待补充”，不要用修辞掩盖。',
      '本章必须与前后章节形成递进：开头接住上一章的结论，结尾留下下一章要处理的问题。',
      '不要整段重复其他章节；需要呼应时用交叉引用和一句概括。',
      '术语必须使用术语表定义；首次出现时给出定义，后续保持一致。'
    ].join('\n')
    const user = [
      `# 全书规格`,
      `书名：${plan.title}${plan.subtitle ? `（${plan.subtitle}）` : ''}`,
      `体裁：${plan.spec.kind}；目标总字数：${plan.spec.targetChars}`,
      `中心主张：${plan.spec.thesis || '（未填写）'}`,
      `范围与边界：${plan.spec.scope || '（未填写）'}`,
      plan.spec.styleRules.length ? `风格规则：\n${plan.spec.styleRules.map((rule) => `- ${rule}`).join('\n')}` : '',
      '',
      `# 本章合同`,
      longformChapterInstruction(plan, chapter),
      '',
      `# 前文摘要`,
      previousDigests.length ? previousDigests.join('\n') : '（本章是第一部分/第一篇）',
      next ? `# 下一章要接住的问题\n「${next.title}」：${next.purpose}` : '# 本章是全书最后一章，请收束中心主张。',
      '',
      glossary ? `# 术语表\n${glossary}` : '',
      styleSample ? `# 现有文风样本（只学语气，不抄内容）\n${styleSample}` : '',
      '',
      `# 可引用证据（只能使用这些编号）`,
      evidence || '（没有分配文献证据。不要编造引用；无证据的主张必须明确标注为推断或证据不足。）',
      '',
      `# 写作要求`,
      `- 目标长度：约 ${chapter.targetChars} 个汉字；允许 ±20%，但不得用重复、空话或无关背景凑字。`,
      `- 以论证推进为单位组织段落；必要时使用 ## 小标题，但不要写成条目堆砌。`,
      `- 至少处理一个反例、替代解释或边界条件；不要把相关性写成因果。`,
      `- 结尾用 2–4 句说明本章新增了什么、还未解决什么。`
    ]
      .filter(Boolean)
      .join('\n')

    let content = ''
    let model = '未知模型'
    for (const maxTokens of [8192, 16384, 20000]) {
      try {
        const generated = await this.ai.complete({
          messages: [
            { role: 'system', content: system },
            { role: 'user', content: user }
          ],
          temperature: 0.4,
          maxTokens,
          metadata: { feature: 'longform-draft', projectId, chapter: chapter.id }
        })
        content = generated.content.trim()
        model = generated.model
        break
      } catch {
        // A reasoning model can exhaust the output budget; retry larger once/twice.
      }
    }
    if (!content) throw new Error('模型未在输出预算内返回本章正文。请重试或提高单次最大输出 Token。')
    content = this.stripLeadingTitle(content, chapter.title)

    if (chars(content) < chapter.targetChars * 0.55) {
      try {
        const expanded = await this.ai.complete({
          messages: [
            {
              role: 'system',
              content:
                '你是章节扩写编辑。保留原文全部有效内容与引用，补足论证缺口、反例、边界和机制解释，使章节达到目标长度。不得编造文献或数据；只输出完整修订后的正文 Markdown。'
            },
            {
              role: 'user',
              content: `本章目标 ${chapter.targetChars} 字；现有正文只有 ${chars(content)} 字。\n\n本章合同：\n${longformChapterInstruction(plan, chapter)}\n\n可引用证据：\n${evidence || '（无）'}\n\n现有正文：\n${content}`
            }
          ],
          temperature: 0.35,
          maxTokens: Math.min(20_000, Math.max(8_192, Math.round(chapter.targetChars * 1.6))),
          metadata: { feature: 'longform-expand', projectId, chapter: chapter.id }
        })
        if (chars(expanded.content) > chars(content)) content = expanded.content.trim()
        model = expanded.model
      } catch {
        // Keep the shorter chapter; the audit will flag it.
      }
    }
    content = normalizeLongformCitations(content, chapter.paperIds)

    let digest = ''
    try {
      const summarised = await this.ai.complete({
        messages: [
          {
            role: 'system',
            content:
              '你是长篇写作的记忆压缩器。用 160–240 个汉字概括本章：核心主张、使用的关键证据、与前文的递进、留给后文的问题。只输出摘要，不要标题、不要 Markdown。'
          },
          { role: 'user', content: `${clip(content, 9000)}\n\n${clip(content.slice(-1200), 1200)}` }
        ],
        temperature: 0.2,
        maxTokens: 500,
        metadata: { feature: 'longform-digest', projectId, chapter: chapter.id }
      })
      digest = clip(summarised.content, 300)
    } catch {
      digest = heuristicDigest(content)
    }

    const nextPlan: LongformPlan = {
      ...plan,
      chapters: plan.chapters.map((item) =>
        item.id === chapter.id
          ? {
              ...item,
              status: 'drafted',
              chars: chars(content),
              digest,
              updatedAt: new Date().toISOString()
            }
          : item
      ),
      updatedAt: new Date().toISOString()
    }
    const sections = this.mergeSections(draft.sections, nextPlan, chapter, content)
    const updatedDraft: Draft = {
      ...draft,
      sections,
      longform: nextPlan,
      latexSource: defaultLatexSource({ ...draft, sections }, draft.templateId, papers.length),
      updatedAt: new Date().toISOString()
    }
    if (draft.sections.length) {
      this.db.createDraftVersion(projectId, draftId, `长文 · ${chapter.title}`)
    }
    this.db.saveDraft(projectId, updatedDraft)
    this.db.addActivity(
      projectId,
      'writing',
      `长文章节：${chapter.title}`,
      `${chars(content)} 字 · ${model}${digest ? ' · 已生成摘要' : ''}`
    )
    return {
      chapterId: chapter.id,
      title: chapter.title,
      chars: chars(content),
      remaining: nextPlan.chapters.filter((item) => item.status === 'planned').length,
      plan: nextPlan
    }
  }

  async audit(projectId: string, draftId: string): Promise<LongformAuditResult> {
    const draft = this.requireDraft(projectId, draftId)
    const plan = draft.longform
    if (!plan) throw new Error('还没有长文架构，无法审计。')
    const papers = this.db.listPapers(projectId)
    const findings = longformFindings(plan, draft.sections, papers.length)
    const drafted = plan.chapters.filter((chapter) => chapter.digest)
    if (drafted.length >= 2) {
      try {
        const result = await this.ai.complete({
          messages: [
            {
              role: 'system',
              content:
                '你是长篇学术著作的主编。只根据全书架构、各章摘要和结构检查结果，审计全局逻辑，不要逐字改写。只输出 JSON：{"findings":[{"severity":"error|warning|info","title":"问题","detail":"为什么是问题","chapterId":"可选","fix":"怎么改"}]}。最多 8 条，按严重度排序。'
            },
            {
              role: 'user',
              content: [
                `书名：${plan.title}`,
                `中心主张：${plan.spec.thesis}`,
                `目标字数：${plan.spec.targetChars}`,
                `中心主题：\n${plan.centers.map((center) => `- ${center.title}：${center.claim}`).join('\n')}`,
                `章节摘要：\n${drafted
                  .map((chapter) => `【${chapter.title}】${chapter.digest}`)
                  .join('\n')}`,
                findings.length
                  ? `结构检查已发现：\n${findings
                      .slice(0, 20)
                      .map((finding) => `- [${finding.severity}] ${finding.title}：${finding.detail}`)
                      .join('\n')}`
                  : ''
              ].join('\n\n')
            }
          ],
          temperature: 0.2,
          maxTokens: 3_000,
          json: true,
          metadata: { feature: 'longform-audit', projectId }
        })
        const aiFindings = normalizeFindings(extractJson(result.content))
        const seen = new Set(findings.map((finding) => `${finding.title}|${finding.detail}`))
        for (const finding of aiFindings) {
          const signature = `${finding.title}|${finding.detail}`
          if (!seen.has(signature)) {
            seen.add(signature)
            findings.push(finding)
          }
        }
      } catch {
        // A failed global audit should not hide the deterministic checks.
      }
    }
    const errors = findings.filter((finding) => finding.severity === 'error').length
    const warnings = findings.filter((finding) => finding.severity === 'warning').length
    return {
      findings: findings.slice(0, 40),
      summary: `结构检查 ${findings.length} 项（错误 ${errors} / 提醒 ${warnings}）；已起草 ${drafted.length}/${plan.chapters.length} 章。`,
      checkedAt: new Date().toISOString()
    }
  }

  private requireDraft(projectId: string, draftId: string): Draft {
    const draft = this.db.getDraft(projectId, draftId)
    if (!draft) throw new Error('找不到这份文稿。')
    return draft
  }

  private mergeSections(
    sections: DraftSection[],
    plan: LongformPlan,
    chapter: LongformChapter,
    content: string
  ): DraftSection[] {
    const reference = sections.find((section) => section.key === 'references')
    const abstract = sections.find((section) => section.key === 'abstract' && section.content.trim())
    const longform = plan.chapters
      .filter((item) => item.chars > 0)
      .map((item) => {
        const existing = sections.find((section) => section.key === item.sectionKey)
        return {
          key: item.sectionKey,
          title: item.title,
          content: item.id === chapter.id ? content : existing?.content ?? '',
          wordCount:
            item.id === chapter.id ? chars(content) : existing?.wordCount ?? existing?.content.replace(/\s+/g, '').length ?? 0
        }
      })
      .filter((section) => section.content.trim().length > 0)
    return [
      ...(abstract ? [abstract] : []),
      ...longform,
      ...(reference ? [reference] : [])
    ]
  }

  private stripLeadingTitle(content: string, title: string): string {
    const escaped = title.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
    return content
      .replace(new RegExp(`^\\s*#{1,3}\\s*${escaped}\\s*\\n+`, 'i'), '')
      .replace(new RegExp(`^\\s*${escaped}\\s*\\n+`, 'i'), '')
      .trim()
  }

  private buildCorpus(projectId: string, papers: Paper[], draft: Draft): string {
    const lines: string[] = []
    lines.push(`项目文献共 ${papers.length} 篇。`)
    for (const [index, paper] of papers.slice(0, 100).entries()) {
      const source = paper.source ? ` · ${paper.source}` : ''
      lines.push(
        `[${paperTag(index)}] ${clip(paper.title, 220)}（${paper.year ?? 'n.d.'}）${paper.venue ? ` · ${clip(paper.venue, 80)}` : ''}${source}\n${clip(paper.abstract || paper.notes || '（无摘要）', paperIndexLimit(paper) ? 420 : 220)}`
      )
    }
    const notes = this.db.listNotes(projectId).slice(0, 10)
    if (notes.length) {
      lines.push('', '# 研究笔记')
      for (const note of notes) lines.push(`- ${clip(note.title, 100)}：${clip(note.content, 220)}`)
    }
    return clip(lines.join('\n'), 34_000)
  }

  private paperCards(papers: Paper[], ids: string[]): string {
    const selected = ids.length
      ? ids
          .map((id) => {
            const index = Number(id.slice(1)) - 1
            return { paper: papers[index], index }
          })
          .filter((item): item is { paper: Paper; index: number } => Boolean(item.paper))
      : papers.slice(0, 8).map((paper, index) => ({ paper, index }))
    const cards = selected.map(({ paper, index }) => {
      return `[${paperTag(index)}] ${paper.title}（${paper.year ?? 'n.d.'}）${paper.venue ? ` · ${paper.venue}` : ''}\n${clip(paper.abstract || paper.notes || '（无摘要）', 900)}`
    })
    return clip(cards.join('\n\n'), 18_000)
  }
}

function paperIndexLimit(paper: Paper): boolean {
  return Boolean(paper.abstract && paper.abstract.length > 0)
}
