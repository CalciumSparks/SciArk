import type { AIService } from './ai'
import type { SciArkDB } from './db'
import { buildProjectEvidence } from './researchContext'
import type { ClusterResult, ClusterRoleResult } from '../shared/research'

interface RoleSpec {
  role: string
  label: string
  instruction: string
}

const ROLES: RoleSpec[] = [
  {
    role: 'scout',
    label: '文献侦察员',
    instruction:
      '梳理课题相关文献的脉络：关键问题、代表性路线、时间演进、最值得追踪的 3 篇工作。只写有证据的内容，用 [P#] 标注。'
  },
  {
    role: 'methodologist',
    label: '方法审读员',
    instruction:
      '审读研究方法：设计类型、样本与测量、对照与偏倚、可复现性。指出方法上最容易被审稿人攻击的 3 点，并给出可执行的补救建议。用 [P#] 标注。'
  },
  {
    role: 'evidence',
    label: '证据核对员',
    instruction:
      '核对证据链：哪些结论有直接证据、哪些只是推测、哪些文献彼此冲突、还缺什么关键证据。输出“已证实 / 有争议 / 未知”三栏。用 [P#] 标注。'
  },
  {
    role: 'editor',
    label: '综合主编',
    instruction:
      '从论文写作角度提出结构建议：如何把现有证据组织成一条论证线、每节应回答什么问题、图表的叙事顺序、最需要补的实验或分析。'
  }
]

export class ClusterService {
  constructor(
    private db: SciArkDB,
    private ai: AIService
  ) {}

  async run(projectId: string, question: string): Promise<ClusterResult> {
    const project = this.db.getProject(projectId)
    if (!project) throw new Error('当前没有打开的课题。')
    const topic = question.trim() || `围绕「${project.title}」给出下一步研究判断。`
    const evidence = buildProjectEvidence(this.db, projectId, { maxChars: 24_000 })
    const base = `课题：${project.title}\n研究问题：${project.question || '未填写'}\n\n研究任务：${topic}\n\n以下是项目证据包：\n${evidence}`

    const settled = await Promise.allSettled(
      ROLES.map(async (spec) => {
        const result = await this.ai.complete({
          messages: [
            {
              role: 'system',
              content:
                '你是 SciArk 多智能体集群中的一名研究专家。只依据提供的项目证据作答；证据不足时明确写“证据不足”，禁止编造文献、样本量或统计值。用简洁的中文 Markdown，控制在 900 字以内。引用文献时使用 [P#]。'
            },
            { role: 'user', content: `${base}\n\n你的角色：${spec.label}。${spec.instruction}` }
          ],
          temperature: 0.35,
          maxTokens: 2400,
          metadata: { feature: 'cluster', projectId, role: spec.role }
        })
        return {
          role: spec.role,
          label: spec.label,
          content: result.content.trim() || '（没有返回内容）'
        } satisfies ClusterRoleResult
      })
    )

    const roles = settled
      .filter((item): item is PromiseFulfilledResult<ClusterRoleResult> => item.status === 'fulfilled')
      .map((item) => item.value)
    if (!roles.length) {
      const first = settled.find((item): item is PromiseRejectedResult => item.status === 'rejected')
      throw new Error(first ? `集群成员全部失败：${String(first.reason)}` : '集群没有返回结果。')
    }

    const contributions = roles
      .map((item) => `## ${item.label}\n${item.content}`)
      .join('\n\n')
    const synthesis = await this.ai.complete({
      messages: [
        {
          role: 'system',
          content:
            '你是多智能体集群的综合主编。把各角色意见合并成一份可执行的研究判断：先给结论，再列证据强度、主要分歧、缺口和下一步动作。禁止编造证据；引用使用 [P#]。中文 Markdown，1200 字以内。'
        },
        {
          role: 'user',
          content: `课题：${project.title}\n研究任务：${topic}\n\n各角色意见：\n${contributions}`
        }
      ],
      temperature: 0.3,
      maxTokens: 3600,
      metadata: { feature: 'cluster', projectId, role: 'synthesis' }
    })

    return {
      question: topic,
      roles,
      synthesis: synthesis.content.trim(),
      model: synthesis.model
    }
  }
}
