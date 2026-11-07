#!/usr/bin/env node
/**
 * Local, loopback-only OpenAI-compatible mock used for SciArk end-to-end tests.
 * It never makes outbound requests. Start: node scripts/mock-ai-server.mjs
 */
import http from 'node:http'

const PORT = Number(process.env.MOCK_AI_PORT || 8787)

function extractTag(text, tag) {
  const match = text.match(new RegExp(`<${tag}>([\\s\\S]*?)</${tag}>`, 'i'))
  return match?.[1]?.trim() ?? ''
}

function extractJsonArray(text, marker) {
  const idx = text.indexOf(marker)
  if (idx < 0) return null
  const start = text.indexOf('[', idx)
  if (start < 0) return null
  let depth = 0
  for (let i = start; i < text.length; i++) {
    if (text[i] === '[') depth++
    else if (text[i] === ']') {
      depth--
      if (depth === 0) {
        try {
          return JSON.parse(text.slice(start, i + 1))
        } catch {
          return null
        }
      }
    }
  }
  return null
}

function chartSpec(user) {
  const columns = extractJsonArray(user, '数据列：') || []
  const numeric = columns.filter((c) => c.type === 'number')
  const categorical = columns.filter((c) => c.type !== 'number' && c.unique > 1 && c.unique <= 20)
  const outcome =
    numeric.find((c) => /后测|正确率|反应时|VAS|得分|outcome|accuracy/i.test(c.name) && /后测|正确率|VAS|得分|outcome|accuracy/i.test(c.name) && !/年龄|编号|基线/i.test(c.name)) ||
    numeric.find((c) => /反应时|inhibitory|stroop/i.test(c.name)) ||
    numeric[0] || { name: '' }
  const group =
    categorical.find((c) => /组别|分组|条件|处理|group|condition/i.test(c.name)) ||
    categorical[0] || { name: '' }
  return {
    chartType: 'bar',
    title: `${outcome.name} 按 ${group.name}`,
    subtitle: '均值比较 · 演示工作流生成的图表配置',
    xField: group.name,
    yField: outcome.name,
    groupField: '',
    aggregate: 'mean',
    palette: 'field',
    showGrid: true,
    showLegend: false,
    xLabel: group.name,
    yLabel: outcome.name,
    sort: 'none',
    bins: 20,
    reason: '分类变量配合数值结局，柱状图适合直接比较组均值。',
    caption: `图注（演示输出）：不同${group.name}的${outcome.name}均值。误差线未展示；该图注由本地模拟服务生成，仅用于测试界面流程。`,
    accessibility: ['使用高对比度配色', '在图注中说明样本量与聚合方式']
  }
}

function pickAnswer({ system, user, json }) {
  if (/只回复这两个字母|reply with the letters/i.test(user)) return 'OK'
  if (/humanizer-zh/i.test(system)) {
    const source = extractTag(user, 'text') || ''
    const rewritten = source
      .replace(/值得注意的是[，,]?/g, '')
      .replace(/综上所述[，,]?/g, '')
      .replace(/随着[^。！？\n]{1,30}?(?:发展|进步|推进|普及)[，,]?/g, '')
      .replace(/至关重要、不可或缺、意义深远/g, '需要进一步核验')
      .replace(/不是([^。！？\n]{1,30})而是/g, '$1的边界仍待核验；')
      .trim()
    const issues = []
    if (/值得注意的是/.test(source)) issues.push('删除“值得注意的是”式衔接')
    if (/综上所述/.test(source)) issues.push('删除“综上所述”式套话收尾')
    if (/随着[\s\S]{0,30}?(发展|进步|推进|普及)/.test(source)) issues.push('删除空泛时代铺垫')
    if (/至关重要、不可或缺、意义深远/.test(source)) issues.push('压缩同义堆叠评价')
    if (rewritten !== source && !issues.length) issues.push('收紧空泛表达')
    return JSON.stringify({
      text: rewritten || source,
      issues,
      lesson: '先写具体事实和限定，再决定是否需要过渡句；不为了气势补排比。'
    })
  }
  if (json && /论文结构规划|figureSlotIds/.test(system + user)) {
    const purposeMap = {
      摘要: ['用一段话说明研究问题、方法、主要发现与结论，不引用图表。', '项目问题、统计分析、图表图注'],
      引言: ['说明背景、已知与未知，并把研究问题落到可检验的假设。', '项目问题、文献综述、研究笔记'],
      文献综述: ['按任务、样本与边界条件综合证据，指出冲突和研究空白。', '项目文献、证据矩阵、综述正文'],
      方法: ['说明参与者、条件、材料、流程、伦理与分析计划，使研究可复现。', '实验方案、变量表、流程、伦理说明'],
      结果: ['报告主要结局的描述统计、检验、效应量与图表位置，不解释机制。', '本地统计、数据剖面、图表'],
      讨论: ['回答问题、与文献对话，并说明设计、任务和样本的边界。', '综述、结果、方案限制、笔记'],
      结论: ['只写证据支持的结论和下一步，不重复全文。', '结果、讨论、项目问题'],
      参考文献: ['按目标模板或期刊格式列出正文实际引用的文献。', '文献库与正文引用']
    }
    const sections = []
    const sectionRegex = /^\d+\. \[([^\]]+)\] (.+)$/gm
    for (const match of user.matchAll(sectionRegex)) {
      const key = match[1].trim()
      const title = match[2].trim()
      const purpose = purposeMap[title] ?? [`按模板要求完成“${title}”的论证功能。`, '与研究问题直接相关的项目材料']
      sections.push({
        key,
        title,
        purpose: purpose[0],
        evidenceHint: purpose[1],
        lengthTarget: null,
        figureSlotIds: [...user.matchAll(/^- (slot-[\w-]+) \| (?:figure|table) \| 位于 ([^|]+)/gm)]
          .filter((slot) => slot[2].trim() === title)
          .map((slot) => slot[1])
      })
    }
    return JSON.stringify({
      summary: `按模板的 ${sections.length} 个章节组织；图表位优先映射到已有图表，没有的保留待补。`,
      writingRules: [
        '严格保持模板章节顺序，不新增模板之外的章节。',
        '结果节先报告统计量，再放主要结局图表位。',
        '方法节的流程/设计图表位不要用统计图替代；没有就保留待补说明。',
        '每一节只承担一个主要论证功能。'
      ],
      sections
    })
  }
  if (json && /检索策略|检索式设计|booleanQuery/i.test(system + user)) {
    return JSON.stringify({
      concepts: [
        { label: '睡眠限制', terms: ['sleep restriction', 'partial sleep deprivation', 'sleep loss'], mesh: ['Sleep Deprivation'] },
        { label: '抑制控制', terms: ['inhibitory control', 'response inhibition', 'executive function'], mesh: ['Executive Function'] }
      ],
      booleanQuery: '("sleep restriction" OR "partial sleep deprivation") AND ("inhibitory control" OR "response inhibition")',
      chineseQuery: '睡眠限制 AND 抑制控制',
      inclusion: ['健康成年或大学生样本', '包含睡眠限制/剥夺操纵', '报告抑制控制或执行功能指标'],
      exclusion: ['仅临床失眠治疗研究', '无行为结局的纯综述'],
      sourceSuggestions: ['crossref', 'europepmc', 'pubmed', 'arxiv'],
      warnings: ['本输出由本地模拟服务生成，仅用于界面测试；真实检索式需要结合学科词表人工确认。']
    })
  }
  if (json && /"themes"/.test(system) || /证据矩阵|综述编纂/.test(system) && json) {
    return JSON.stringify({
      scope: '本批文献能提示睡眠限制与抑制控制之间存在关联，但任务、样本和限制时长不一致，不能据此作因果结论。',
      themes: [
        {
          title: '任务异质性与结果不一致',
          claim: '不同研究在 Stroop、Go/NoGo 与持续注意任务上得到方向相近但强度不一的效应，提示结局指标会改变结论。',
          evidence: [
            { paper: 'P1', finding: '睡眠时长与执行功能的关系在横断面证据中方向较一致，但效应量受测量方式影响。' },
            { paper: 'P3', finding: '睡眠限制后抑制控制指标出现下降，但样本与任务较为特定。' }
          ],
          tension: '部分研究使用短时睡眠限制，效应集中在反应时而非正确率。'
        },
        {
          title: '样本与边界条件',
          claim: '大学生与成人样本中的结果不宜直接外推到青少年或临床人群。',
          evidence: [{ paper: 'P2', finding: '青少年在连续睡眠限制后出现注意与警觉下降。' }],
          tension: '基线睡眠质量与动机可能调节任务表现。'
        }
      ],
      methods: [
        { paper: 'P1', design: '横断面/综述', sample: '成人', measures: '执行功能任务', analysis: '叙述性综合', limitations: '无法推断因果' },
        { paper: 'P3', design: '随机睡眠限制', sample: '健康成人', measures: '抑制控制任务', analysis: '组间比较', limitations: '干预时长较短' }
      ],
      qualityNotes: ['多数研究未充分报告任务信度与被试依从性。'],
      gaps: [
        {
          gap: '缺乏对基线睡眠质量的系统调节分析',
          why: '现有研究多将其作为描述变量而非预先设定调节变量。',
          opportunity: '在固定睡眠窗口的实验中预设 PSQI 分层和交互项。'
        }
      ],
      caveats: ['本矩阵由本地模拟服务生成，仅用于测试，不能作为真实综述证据。']
    })
  }
  if (json && /"designType"/.test(system) || /方法学家/.test(system) && json && !/排除/.test(system)) {
    return JSON.stringify({
      title: '睡眠限制与抑制控制的对照实验（模拟输出）',
      summary: '以睡眠条件为组间因素、测量时点为组内因素，比较抑制控制表现，并预设基线睡眠质量作为协变量。',
      designType: '2×2 混合设计（组间：对照/睡眠限制；组内：前测/后测）',
      hypothesis: '睡眠限制组在后测中的抑制控制表现下降幅度大于对照组。',
      variables: [
        { name: '睡眠条件', role: '自变量（组间）', levels: '对照组（7–9h）/睡眠限制组（≤6h）' },
        { name: '测量时点', role: '自变量（组内）', levels: '基线/干预后' },
        { name: 'Stroop 反应时', role: '因变量', levels: '不一致试次正确反应时中位数' },
        { name: 'PSQI', role: '协变量', levels: '连续得分' }
      ],
      groups: [
        { name: '对照组', description: '保持习惯睡眠', n: 24 },
        { name: '睡眠限制组', description: '连续 5 晚限制睡眠窗口', n: 24 }
      ],
      sampleSize: {
        total: 48,
        perGroup: 24,
        rationale: '按 d = 0.65、α = .05、power = .80 的近似估算，并考虑 20% 脱落。',
        power: 0.8,
        alpha: 0.05,
        effectSize: 'Cohen’s d = 0.65（待预实验确认）'
      },
      materials: ['Stroop 任务程序', 'PSQI', '睡眠日记', '疲劳 VAS'],
      protocol: [
        { step: 1, title: '筛查与知情同意', detail: '筛查睡眠和神经精神疾病，取得书面知情同意。', duration: '第 -7 天' },
        { step: 2, title: '前测', detail: '固定时段完成 Stroop 前测与问卷。', duration: '第 1 天' },
        { step: 3, title: '干预', detail: '连续 5 晚执行睡眠条件，记录依从性。', duration: '5 晚' },
        { step: 4, title: '后测', detail: '同一时段完成后测与疲劳评估。', duration: '第 6 天' }
      ],
      outcomes: [{ name: '抑制控制', measure: 'Stroop 反应时与正确率', timepoint: '前测/后测' }],
      analysisPlan: ['线性混合模型检验组别×时间交互。', '报告效应量与 95% CI。', '将 PSQI 作为协变量做敏感性分析。'],
      risks: [
        { risk: '依从性不足稀释效应', mitigation: '睡眠日记与腕表双重核查，预设排除规则。' },
        { risk: '睡眠限制引起不适', mitigation: '设置中止标准和转介路径。' }
      ],
      checklist: ['伦理审批已归档', '知情同意已签署', '任务程序已锁定', '分析规则已预注册'],
      sections: [
        { key: 'background', title: '研究背景', content: '睡眠限制可能影响执行功能，但现有研究的任务和样本差异较大。' },
        { key: 'methods', title: '方法', content: '采用 2×2 混合设计，将睡眠条件与测量时点结合。' }
      ]
    })
  }
  if (json && /"chartType"/.test(system)) {
    return JSON.stringify(chartSpec(user))
  }
  if (/审读|同行评审|审稿/.test(system)) {
    return `## 总体判断

这是一份**模拟的同行审读意见**，用于验证界面流程，不代表真实审稿结论。

## 关键问题（必须修改）

1. 当前草稿多处使用了“有效改善”“证明”等强断言，但项目材料只提供相关证据。
2. 需要补充样本量依据与缺失数据处理规则。
3. [P1] 与 [P3] 的证据方向存在差异，正文未讨论测量任务差异。

## 建议

- 将因果表述改为“与……相关”或“提示……”。
- 在方法部分报告伦理审批、纳入排除和依从性。
- 将研究空白写成有证据支持的空白，而不是“尚无人研究”。`
  }
  if (/数据|结果解释|统计/.test(system) && /关键发现/.test(system)) {
    return `### 关键发现

- 本次计算显示，睡眠限制组的后测反应时均值高于对照组，但需要结合方差与置信区间解释。
- **p 值不提供效应大小**；请同时报告 Cohen's d 或均值差。
- 当前为**模拟生成的分析解读**，不能用于真实论文。

### 假设检查

- 组间独立性与正态性尚未自动检验。
- 缺失值处理方式需要在方法中写明。

### 可写入 Results 的段落（模拟）

睡眠限制组与对照组在后测反应时上的差异需要按实际统计量报告。由于本段由测试服务器生成，不应直接写入任何真实稿件。

### 限制

单次测量无法推断长期效应，且任务练习效应可能混淆组间比较。`
  }
  if (/综述|文献综合|证据矩阵/.test(system)) {
    return `## 睡眠限制与抑制控制：证据的范围与不一致

现有证据提示睡眠限制可能影响抑制控制，但任务、样本与干预时长差异使结论无法简单合并 [P1][P2][P3]。**本文为本地模拟服务生成的界面测试文本，不构成真实综述。**

### 任务与结局的异质性

Stroop 任务与 Go/NoGo 任务测量的是抑制控制的不同侧面，反应时与正确率也可能给出不同结论 [P1][P3]。因此，将某一任务的发现直接外推到“执行功能整体”并不稳妥。

### 样本与边界条件

大学生、青少年与临床样本的反应可能受基线睡眠质量、动机和昼夜节律影响 [P2]。现有研究往往缺乏对依从性的客观核查，这会稀释干预效应。

### 研究空白

本批文献提示，基线睡眠质量作为预设调节变量的系统检验仍然不足。未来研究可在固定睡眠窗口的基础上，按 PSQI 分层并预注册交互项 [P2]。

> 待补证据：真实全文中的样本量、效应量与测量信度。`
  }
  if (/知识馆员|知识片段/.test(system)) {
    return `根据项目材料，可以提取以下要点：

1. 现有文献提示睡眠限制与抑制控制之间可能存在关联，但任务与样本差异较大 [K1]。
2. 项目方案已预设计样本量依据与风险清单，但伦理审批仍需补充 [K2]。
3. 当前统计结果只是分析输出，尚未形成可发表的因果结论。

**注意：** 本回答来自本地模拟服务，仅用于验证检索与引用流程。`
  }
  if (/<text>[\s\S]*<\/text>/.test(user) || /润色|改写|压缩|翻译/.test(user) && /<text>/.test(user)) {
    const source = extractTag(user, 'text') || user
    return `（模拟润色结果）${source
      .replace(/非常|十分|显著地/g, '')
      .replace(/本文献综述旨在/g, '本综述关注')
      .slice(0, 1800)}`
  }
  if (/## 任务/.test(user) && /论文模板写作规划/.test(user)) {
    const target = user.match(/「([^」]+)」/)?.[1] || '本节'
    return `### ${target}

值得注意的是，这一段由本地模拟服务生成，用来验证模板规划是否被带入写作。模板要求本节说明参与者、条件、材料、流程与伦理审批，并把研究流程图放在方法论证附近。

参与者为 48 名大学生，随机分为对照与睡眠限制两组。流程包括筛查、知情同意、基线测量、连续五晚睡眠条件与后测。具体样本特征与依从性【待补充】。

> **图｜图 1 实验流程**
> 数据/图表：待补实验流程图；导出前核对流程、伦理审批与样本量。`
  }
  if (/## 任务/.test(user) && /为以下研究撰写论文|目标风格/.test(user)) {
    const target = user.match(/「([^」]+)」/)?.[1] || '本节'
    return `### ${target}（模拟草稿）

本段由 SciArk 的本地模拟模型生成，只用于验证写作工作流、自动保存与导出功能，不能作为真实论文内容。

睡眠限制与执行功能的关系在既有研究中并不一致。现有证据提示，任务类型、样本特征与干预时长可能改变观察到的效应方向与强度 [P1][P2]。因此，本研究将测量时点与任务指标分开分析，并将基线睡眠质量作为预先设定的协变量。

【待补充：伦理审批编号、真实样本量、纳入排除标准】`
  }
  if (/## 写作要求/.test(user) || /综述正文/.test(user) || /证据矩阵/.test(user) && /文献综述|写作/.test(user)) {
    return `## 睡眠限制与抑制控制：证据的范围与不一致

现有证据提示睡眠限制可能影响抑制控制，但任务、样本与干预时长差异使结论无法简单合并 [P1][P2][P3]。**本文为本地模拟服务生成的界面测试文本，不构成真实综述。**

### 任务与结局的异质性

Stroop 任务与 Go/NoGo 任务测量的是抑制控制的不同侧面，反应时与正确率也可能给出不同结论 [P1][P3]。因此，将某一任务的发现直接外推到“执行功能整体”并不稳妥。

### 样本与边界条件

大学生、青少年与临床样本的反应可能受基线睡眠质量、动机和昼夜节律影响 [P2]。现有研究往往缺乏对依从性的客观核查，这会稀释干预效应。

### 研究空白

本批文献提示，基线睡眠质量作为预设调节变量的系统检验仍然不足。未来研究可在固定睡眠窗口的基础上，按 PSQI 分层并预注册交互项 [P2]。

> 待补证据：真实全文中的样本量、效应量与测量信度。`
  }
  if (/## 证据矩阵/.test(user) || /综述/.test(system) && /睡眠|抑制控制/.test(user)) {
    return `## 睡眠限制与抑制控制：证据的范围与不一致

现有证据提示睡眠限制可能影响抑制控制，但任务、样本与干预时长差异使结论无法简单合并 [P1][P2][P3]。**本文为本地模拟服务生成的界面测试文本，不构成真实综述。**

### 任务与结局的异质性

Stroop 任务与 Go/NoGo 任务测量的是抑制控制的不同侧面，反应时与正确率也可能给出不同结论 [P1][P3]。

### 样本与边界条件

大学生、青少年与临床样本的反应可能受基线睡眠质量、动机和昼夜节律影响 [P2]。

### 研究空白

本批文献提示，基线睡眠质量作为预设调节变量的系统检验仍然不足。`
  }
  return `这是 SciArk 本地模拟服务的响应。你的请求已成功到达回环服务器，说明流式 IPC 与界面渲染流程可用。`
}

function buildResponse(body) {
  const messages = Array.isArray(body.messages) ? body.messages : []
  const system = messages.filter((m) => m.role === 'system').map((m) => m.content).join('\n')
  const user = messages.filter((m) => m.role === 'user').map((m) => m.content).join('\n')
  const content = pickAnswer({ system, user, json: Boolean(body.response_format) })
  return content
}

const server = http.createServer(async (req, res) => {
  if (req.method === 'GET' && req.url === '/health') {
    res.writeHead(200, { 'Content-Type': 'application/json' })
    res.end(JSON.stringify({ ok: true, service: 'sciark-mock-ai' }))
    return
  }
  if (req.method !== 'POST' || !req.url?.includes('/chat/completions')) {
    res.writeHead(404, { 'Content-Type': 'application/json' })
    res.end(JSON.stringify({ error: { message: 'not found' } }))
    return
  }
  let raw = ''
  for await (const chunk of req) raw += chunk
  let body = {}
  try {
    body = JSON.parse(raw)
  } catch {
    res.writeHead(400, { 'Content-Type': 'application/json' })
    res.end(JSON.stringify({ error: { message: 'invalid json' } }))
    return
  }
  const content = buildResponse(body)
  console.log(`[mock-ai] model=${body.model} stream=${Boolean(body.stream)} chars=${content.length}`)
  if (!body.stream) {
    res.writeHead(200, { 'Content-Type': 'application/json' })
    res.end(
      JSON.stringify({
        id: `mock-${Date.now()}`,
        object: 'chat.completion',
        model: body.model || 'mock-model',
        choices: [{ index: 0, message: { role: 'assistant', content }, finish_reason: 'stop' }],
        usage: { prompt_tokens: 100, completion_tokens: Math.ceil(content.length / 4), total_tokens: 100 + Math.ceil(content.length / 4) }
      })
    )
    return
  }
  res.writeHead(200, {
    'Content-Type': 'text/event-stream; charset=utf-8',
    'Cache-Control': 'no-cache',
    Connection: 'keep-alive',
    'X-Accel-Buffering': 'no'
  })
  res.write(`data: ${JSON.stringify({ id: 'mock', object: 'chat.completion.chunk', choices: [{ index: 0, delta: { role: 'assistant' } }] })}\n\n`)
  const chunks = []
  for (let i = 0; i < content.length; i += 48) chunks.push(content.slice(i, i + 48))
  for (const chunk of chunks) {
    const payload = {
      id: 'mock',
      object: 'chat.completion.chunk',
      model: body.model || 'mock-model',
      choices: [{ index: 0, delta: { content: chunk }, finish_reason: null }]
    }
    res.write(`data: ${JSON.stringify(payload)}\n\n`)
    await new Promise((resolve) => setTimeout(resolve, 12))
  }
  res.write(
    `data: ${JSON.stringify({
      id: 'mock',
      object: 'chat.completion.chunk',
      choices: [],
      usage: { prompt_tokens: 100, completion_tokens: Math.ceil(content.length / 4), total_tokens: 100 + Math.ceil(content.length / 4) }
    })}\n\n`
  )
  res.write('data: [DONE]\n\n')
  res.end()
})

server.listen(PORT, '127.0.0.1', () => {
  console.log(`SciArk mock AI listening on http://127.0.0.1:${PORT}/v1 (loopback only)`)
})
