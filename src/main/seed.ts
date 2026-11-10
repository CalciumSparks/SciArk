import type { DataRow, Dataset, ExperimentPlan, Project } from '../shared/types'
import { inferColumns } from '../shared/data'
import type { SciArkDB } from './db'
import { DEMO_PAPERS } from './demo-papers'

function lcg(seedInit: number): () => number {
  let seed = seedInit >>> 0
  return () => {
    seed = (1664525 * seed + 1013904223) >>> 0
    return seed / 0xffffffff
  }
}

function normal(rand: () => number): number {
  const u = Math.max(rand(), 1e-9)
  const v = Math.max(rand(), 1e-9)
  return Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * v)
}

function round(value: number, digits = 1): number {
  const f = 10 ** digits
  return Math.round(value * f) / f
}

function buildDemoRows(): DataRow[] {
  const rand = lcg(20261106)
  const rows: DataRow[] = []
  for (let i = 1; i <= 48; i++) {
    const restricted = i > 24
    const female = (i * 7) % 11 < 6
    const age = Math.max(18, Math.min(28, Math.round(22 + normal(rand) * 2.2)))
    const psqi = round(Math.max(1, Math.min(18, (restricted ? 6.1 : 5.3) + normal(rand) * 2.2)), 1)
    const sleepHours = round(Math.max(3.4, Math.min(9.4, (restricted ? 5.1 : 7.35) + normal(rand) * 0.55)), 1)
    const pre = Math.round(548 + normal(rand) * 42)
    const practice = restricted ? 27 + normal(rand) * 19 : -4 + normal(rand) * 16
    const post = Math.max(420, Math.round(pre + practice + (restricted ? 16 : 0)))
    const accuracy = round(
      Math.max(58, Math.min(100, (restricted ? 86.4 : 92.6) + normal(rand) * 4.4)),
      1
    )
    const fatigue = Math.max(2, Math.min(98, Math.round((restricted ? 61 : 31) + normal(rand) * 17)))
    rows.push({
      被试编号: `S${String(i).padStart(2, '0')}`,
      组别: restricted ? '睡眠限制组' : '对照组',
      性别: female ? '女' : '男',
      年龄: age,
      PSQI基线: psqi,
      周均睡眠时长: sleepHours,
      Stroop反应时前测: pre,
      Stroop反应时后测: post,
      后测正确率: accuracy,
      疲劳VAS: i === 13 || i === 39 ? null : fatigue
    })
  }
  return rows
}

function buildDemoExperiment(projectId: string): ExperimentPlan {
  const stamp = new Date().toISOString()
  return {
    id: `demo-plan-${projectId}`,
    projectId,
    title: '睡眠限制对抑制控制的 2×2 混合设计（演示方案）',
    status: 'draft',
    summary:
      '将 48 名大学生按组间因素（对照/睡眠限制）分配，在连续 5 晚干预前后比较 Stroop 抑制控制表现与主观疲劳，并考察基线睡眠质量的调节作用。',
    designType: '2×2 混合设计（组间：对照组/睡眠限制组；组内：前测/后测）',
    hypothesis:
      '连续 5 晚限制睡眠（≤6 小时/晚）后，睡眠限制组的 Stroop 反应时增幅大于对照组，后测正确率低于对照组；基线睡眠质量较差者差异可能更大。',
    variables: [
      { name: '睡眠条件', role: '自变量（组间）', levels: '对照组（7–9 小时/晚）/ 睡眠限制组（≤6 小时/晚）' },
      { name: '测量时点', role: '自变量（组内）', levels: '基线 / 干预后第 6 天' },
      { name: 'Stroop 反应时与正确率', role: '因变量', levels: '色词不一致试次；正确率的反应时中位数与后测正确率' },
      { name: 'PSQI 基线', role: '调节变量/协变量', levels: '连续得分 0–21' },
      { name: '年龄、性别、咖啡因摄入', role: '控制变量', levels: '问卷采集，必要时纳入模型' }
    ],
    groups: [
      { name: '对照组', description: '保持习惯性睡眠 7–9 小时/晚，连续 5 晚', n: 24 },
      { name: '睡眠限制组', description: '睡眠窗口限制为 6 小时/晚，连续 5 晚，固定起床时间', n: 24 }
    ],
    sampleSize: {
      total: 48,
      perGroup: 24,
      rationale:
        '按独立组均值差异的近似估算（d = 0.65，α = .05，双侧，power = .80）约需每组 20 人；考虑约 20% 脱落与分层需要，目标每组 24 人。正式研究应基于预实验或领域内最接近的效应量重新计算。',
      power: 0.8,
      alpha: 0.05,
      effectSize: 'Cohen’s d ≈ 0.65（待预实验确认）'
    },
    materials: [
      'Stroop 色词任务（PsychoPy 或 E-Prime，统一屏幕与键盘）',
      '匹兹堡睡眠质量指数（PSQI）',
      '睡眠日记 + 腕式活动记录（至少干预期）',
      '疲劳视觉模拟量表（VAS 0–100）',
      '咖啡因、酒精与午睡记录'
    ],
    protocol: [
      { step: 1, title: '筛查与知情同意', detail: '筛查睡眠障碍、精神/神经系统疾病、药物与轮班情况；获得伦理审批与书面知情同意。', duration: '第 −7 至 0 天' },
      { step: 2, title: '基线测量', detail: '采集人口学、PSQI、睡眠日记与 Stroop 前测；固定测试时段以减少昼夜节律影响。', duration: '第 1 天' },
      { step: 3, title: '干预执行', detail: '连续 5 晚按组别执行睡眠窗口；通过睡眠日记/腕表检查依从性，避免白天补觉与咖啡因。', duration: '第 1–5 晚' },
      { step: 4, title: '后测', detail: '第 6 天同一时段完成后测 Stroop、疲劳 VAS 与依从性核查；测试顺序随机化。', duration: '第 6 天上午' },
      { step: 5, title: '数据清理与锁定', detail: '按预先规则处理反应时异常试次；在分析前锁定数据集与模型，记录排除原因。', duration: '第 7 天' }
    ],
    outcomes: [
      { name: '抑制控制', measure: 'Stroop 不一致试次反应时（正确试次中位数）与正确率', timepoint: '基线、干预后' },
      { name: '主观疲劳', measure: '疲劳 VAS（0–100）', timepoint: '基线、干预后' },
      { name: '睡眠质量', measure: 'PSQI、睡眠日记总时长', timepoint: '基线、干预期每日' }
    ],
    analysisPlan: [
      '使用线性混合模型检验组别 × 时点交互，被试作为随机截距。',
      '报告效应量与 95% 置信区间；对显著交互进行预设的简单效应分析。',
      '将 PSQI 基线作为协变量进行敏感性分析，检查调节作用。',
      '对缺失数据报告缺失模式；主分析采用完整病例，并进行多重插补敏感性分析。'
    ],
    risks: [
      { risk: '参与者未遵守睡眠窗口，稀释干预效应', mitigation: '睡眠日记与腕表双重核查；预设依从性排除标准。' },
      { risk: '测试时段或练习效应混淆组间差异', mitigation: '固定测试时段；纳入前测并随机化任务版本顺序。' },
      { risk: '样本以自愿参与的大学生为主，外推受限', mitigation: '明确报告样本特征，不在讨论中过度外推。' },
      { risk: '睡眠限制可能加重情绪不适', mitigation: '设置中止标准与转介路径；由具备资质的研究者监督执行。' }
    ],
    checklist: [
      '伦理审批号与知情同意已归档',
      '睡眠限制安全筛查与中止标准已培训',
      '任务程序的试次、按键与练习模块已锁定',
      '分析代码与排除规则已预注册',
      '数据备份位置与访问权限已确认'
    ],
    sections: [
      {
        key: 'background',
        title: '研究背景',
        content:
          '睡眠不足在大学生中较为普遍。既有研究提示，睡眠限制可能影响注意与执行功能，但不同任务、样本与干预时长下的结果并不一致，且缺少对基线睡眠质量的系统考察。'
      },
      {
        key: 'methods',
        title: '方法',
        content:
          '采用 2×2 混合设计。连续 5 晚实施睡眠条件操纵，前后测在固定时段进行。主要结局为 Stroop 任务不一致试次的反应时与正确率。'
      },
      {
        key: 'analysis',
        title: '分析计划',
        content:
          '主分析使用线性混合模型，固定效应包括组别、时点与组别×时点，受试者为随机截距。报告未标准化与标准化效应量，并检查模型假设。'
      }
    ],
    createdAt: stamp,
    updatedAt: stamp
  }
}

export function createDemoProject(db: SciArkDB, preset?: Project): ReturnType<SciArkDB['getProject']> {
  if (!preset) {
    const existing = db
      .listProjects(true)
      .find((p) => p.summary.includes('演示课题') || p.title.includes('演示课题'))
    if (existing) return existing
  }

  const project = preset ?? db.createProject({
    title: '演示课题｜睡眠限制与大学生抑制控制',
    field: '睡眠科学 / 认知心理学',
    question:
      '连续 5 晚的睡眠限制如何影响大学生的抑制控制表现（Stroop 任务），基线睡眠质量是否调节这一效应？',
    summary:
      '演示课题：用于体验从文献、方案、数据到图表的完整流程。文献元数据来自真实公开题录；数据为程序生成的合成数据，不可用于真实论文。'
  })
  db.updateProject(project.id, { stage: 'literature' })

  const records = DEMO_PAPERS.map((paper) => ({
    ...paper,
    citationCount: null
  }))
  const result = db.addPaperRecords(project.id, records)
  for (let i = 0; i < result.added.length; i++) {
    const source = DEMO_PAPERS[i]
    if (!source) continue
    db.updatePaper(project.id, result.added[i].id, {
      tags: source.tags,
      readingStatus: source.readingStatus,
      starred: source.starred
    })
  }

  const rows = buildDemoRows()
  const columns = inferColumns(rows)
  const dataset = db.saveDataset(project.id, {
    name: '睡眠限制与 Stroop 表现（合成）',
    fileName: 'demo_sleep_stroop.csv',
    columns,
    rows
  })

  db.addSearchHistory(project.id, 'sleep restriction inhibitory control university students', [
    'pubmed',
    'crossref',
    'europepmc'
  ], 10)

  const plan = buildDemoExperiment(project.id)
  db.saveExperiment(project.id, plan)

  db.saveNote(project.id, {
    id: `demo-note-${project.id}`,
    projectId: project.id,
    title: '演示数据说明与预注册要点',
    content: `## 这个演示课题包含什么

- **10 篇真实文献题录与摘要**：来自 PubMed / Europe PMC / Crossref 的公开元数据，用于体验筛选、证据矩阵与综述写作。
- **一份 48 人合成数据集**：变量与效应结构为体验统计和图表而程序化生成，**不是真实被试数据**，不能用于论文或临床判断。
- **一份可编辑的方案与项目笔记**：展示从假设到执行清单的组织方式。

## 预注册前需要确认

1. 主要结局到底是不一致试次反应时还是正确率？只选一个作为主要结局，另一个作为次要结局。
2. 干预依从性如何界定，低于多少晚属于方案偏离？
3. 缺失数据和异常试次的处理规则，需要在查看分组结果前锁定。
4. 样本量计算使用的效应量来自哪里，是否做过预实验？
5. 伦理审批、知情同意与睡眠限制的中止标准。

> 演示方案中的数值与假设仅用于展示结构，正式研究必须依据真实预实验、伦理审查和领域证据重新设计。`,
    tags: ['演示', '预注册', '数据说明'],
    sourceType: 'note',
    sourceId: null,
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString()
  })

  const datasetWithRows: Dataset | null = db.getDataset(project.id, dataset.id)
  void datasetWithRows
  db.updateProject(project.id, { stage: 'literature' })
  return db.getProject(project.id)
}
