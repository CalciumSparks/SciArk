import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { electronApi } from './electronFacade'
import type {
  AgentId,
  EvolvedSkillDocument,
  EvolutionContext,
  EvolutionLearnInput,
  EvolutionSnapshot,
  LearnedExperience
} from '../shared/types'
import { AGENT_BY_ID } from '../shared/agents'
import { sanitizeLesson } from '../shared/humanizer'
import type { SciArkDB } from './db'

const MANAGED_START = '<!-- SCIARK:EVOLUTION:START -->'
const MANAGED_END = '<!-- SCIARK:EVOLUTION:END -->'
const MAX_LESSONS = 24
const DEFAULT_MANUAL = `## 我的补充

这一节由你维护。SciArk 在更新经验时不会覆盖 ` + '`EVOLUTION:START/END`' + ` 之外的内容。

- 在这里写下你希望 ${'{agent}'} 长期遵循的写作偏好。
`

function lessonKey(lesson: string): string {
  return lesson
    .toLowerCase()
    .replace(/[\s\p{P}\p{S}]+/gu, '')
    .slice(0, 100)
}

function cleanManualTail(previous: string | null): string {
  if (!previous) return DEFAULT_MANUAL
  const index = previous.indexOf(MANAGED_END)
  if (index < 0) return previous.trim() ? previous.trim() : DEFAULT_MANUAL
  return previous.slice(index + MANAGED_END.length).trim() || DEFAULT_MANUAL
}

function buildSkillMarkdown(agentId: AgentId, previous: string | null, accepted: LearnedExperience[]): string {
  const agent = AGENT_BY_ID[agentId]
  const stamp = new Date().toISOString()
  const totalAccepted = accepted.reduce((sum, item) => sum + item.acceptedCount, 0)
  const managedLessons = accepted
    .filter((item) => item.acceptedCount > 0)
    .slice(0, MAX_LESSONS)
    .map((item) => `- ${item.acceptedCount > 1 ? `（采用 ${item.acceptedCount} 次）` : ''}${item.lesson}`)
  const lessonText = managedLessons.length
    ? managedLessons.join('\n')
    : '- 尚未从采纳记录中提炼出经验。采纳一条 AI 建议后，这里会自动出现第一条规则。'

  return `---
name: sciark-${agentId}-evolved
description: 从 SciArk 本地使用记录中沉淀的${agent.name}写作经验；由用户采纳行为驱动，可审计、可清空。
agent: ${agentId}
source: self-evolution
version: 1.0.${totalAccepted}
updated: ${stamp}
lessons: ${managedLessons.length}
---

# ${agent.name} · 经验沉淀

> 本文件由 SciArk 的本地自学习机制维护。它只保存“表达偏好”，不保存论文原文、研究数据或引文正文。
> 你可以直接编辑本文件；SciArk 只会替换 \`EVOLUTION:START/END\` 之间的内容。

${MANAGED_START}
## 从使用中学习

${lessonText}

## 使用边界

- 经验只影响表达方式，不改变事实、数字、引文、结论强度、伦理边界或研究设计。
- 没有足够证据时，宁可保留“材料不足 / 待补充”，不要用经验补造内容。
- 不把“降低 AI 检测率”当作目标；目标是具体、自然、可核验的中文学术表达。
- 这些条目来自采纳记录，不是对研究主题的事实判断。

## 统计

- 采纳使用累计：${totalAccepted}
- 已沉淀的可复用经验：${managedLessons.length}
- 最后更新：${stamp}
${MANAGED_END}

${cleanManualTail(previous).replace(/\{agent\}/g, agent.name)}
`
}

export class EvolutionService {
  private readonly db: SciArkDB
  private readonly skillsDir: string

  constructor(db: SciArkDB, userDataDir: string) {
    this.db = db
    this.skillsDir = join(userDataDir, 'skills')
    this.ensureDir()
  }

  private ensureDir(): void {
    if (!existsSync(this.skillsDir)) mkdirSync(this.skillsDir, { recursive: true })
  }

  private ensureAgent(agentId: string): AgentId {
    if (!(agentId in AGENT_BY_ID)) throw new Error('未知的智能体角色。')
    return agentId as AgentId
  }

  private skillDir(agentId: AgentId): string {
    return join(this.skillsDir, `sciark-${agentId}`)
  }

  private skillPath(agentId: AgentId): string {
    return join(this.skillDir(agentId), 'SKILL.md')
  }

  private readSkill(agentId: AgentId): string {
    const path = this.skillPath(agentId)
    return existsSync(path) ? readFileSync(path, 'utf8') : ''
  }

  private rebuild(agentId: AgentId): EvolvedSkillDocument {
    const dir = this.skillDir(agentId)
    if (!existsSync(dir)) mkdirSync(dir, { recursive: true })
    const path = this.skillPath(agentId)
    const previous = existsSync(path) ? readFileSync(path, 'utf8') : null
    const accepted = this.db.listExperiences(agentId).filter((item) => item.acceptedCount > 0)
    writeFileSync(path, buildSkillMarkdown(agentId, previous, accepted), 'utf8')
    return {
      agentId,
      name: AGENT_BY_ID[agentId].name,
      path,
      content: readFileSync(path, 'utf8'),
      updatedAt: new Date().toISOString(),
      acceptedCount: accepted.reduce((sum, item) => sum + item.acceptedCount, 0)
    }
  }

  learn(input: EvolutionLearnInput): EvolutionSnapshot {
    const agentId = this.ensureAgent(input.agentId)
    const lesson = sanitizeLesson(input.lesson).replace(/[<>]/g, '').trim()
    if (lesson.length < 6) {
      return this.snapshot()
    }
    const context = (input.context ?? '').replace(/\s+/g, ' ').slice(0, 220)
    this.db.upsertExperience({
      agentId,
      lesson,
      lessonKey: lessonKey(lesson),
      context,
      signal: input.signal === 'discarded' ? 'discarded' : 'accepted',
      beforeHits: typeof input.beforeHits === 'number' ? input.beforeHits : null,
      afterHits: typeof input.afterHits === 'number' ? input.afterHits : null
    })
    this.rebuild(agentId)
    return this.snapshot()
  }

  contextFor(agentId: string): EvolutionContext {
    const id = this.ensureAgent(agentId)
    const path = this.skillPath(id)
    const content = this.readSkill(id)
    const lessons = this.db.listExperiences(id).filter((item) => item.acceptedCount > 0)
    return {
      agentId: id,
      path,
      content: content.slice(0, 3200),
      lessonCount: lessons.length,
      updatedAt: content ? this.statUpdatedAt(path) : null
    }
  }

  private statUpdatedAt(path: string): string | null {
    try {
      return readFileSync(path, 'utf8').match(/^updated:\s*(.+)$/m)?.[1]?.trim() ?? null
    } catch {
      return null
    }
  }

  snapshot(): EvolutionSnapshot {
    const experiences = this.db.listExperiences()
    const agents = Object.keys(AGENT_BY_ID) as AgentId[]
    const documents: EvolvedSkillDocument[] = []
    for (const agentId of agents) {
      const path = this.skillPath(agentId)
      if (!existsSync(path)) continue
      const content = readFileSync(path, 'utf8')
      const accepted = experiences
        .filter((item) => item.agentId === agentId && item.acceptedCount > 0)
        .reduce((sum, item) => sum + item.acceptedCount, 0)
      documents.push({
        agentId,
        name: AGENT_BY_ID[agentId].name,
        path,
        content,
        updatedAt: this.statUpdatedAt(path) ?? new Date().toISOString(),
        acceptedCount: accepted
      })
    }
    const accepted = experiences.reduce((sum, item) => sum + item.acceptedCount, 0)
    const rejected = experiences.reduce((sum, item) => sum + item.rejectedCount, 0)
    return {
      experiences,
      documents,
      stats: {
        accepted,
        rejected,
        lessons: experiences.filter((item) => item.acceptedCount > 0).length,
        agents: documents.length
      },
      skillsDir: this.skillsDir
    }
  }

  clear(agentId?: string): EvolutionSnapshot {
    const target = agentId ? this.ensureAgent(agentId) : null
    this.db.clearExperiences(target ?? undefined)
    if (target) {
      this.rebuild(target)
    } else {
      const dirs = existsSync(this.skillsDir) ? readdirSync(this.skillsDir, { withFileTypes: true }) : []
      for (const entry of dirs) {
        if (!entry.isDirectory() || !entry.name.startsWith('sciark-')) continue
        const id = entry.name.replace(/^sciark-/, '')
        if (id in AGENT_BY_ID) this.rebuild(id as AgentId)
      }
    }
    return this.snapshot()
  }

  openFolder(): Promise<string> {
    this.ensureDir()
    return electronApi()?.shell.openPath(this.skillsDir) ?? Promise.resolve('网页端不支持打开本地文件夹。')
  }
}

