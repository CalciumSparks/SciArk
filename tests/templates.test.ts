import { describe, expect, it } from 'vitest'
import { buildTemplateFromBlocks, parseMarkdownTemplate, parseTexTemplate, parseTypstTemplate } from '../src/shared/templates'
import { buildRuleTemplatePlan, enforceTemplateSectionOutput, figurePlaceholder, parseTemplatePlan } from '../src/shared/templatePlan'
import { parseDocxTemplate } from '../src/renderer/src/lib/templateImport'
import JSZip from 'jszip'
import type { ChartArtifact, Dataset, PaperTemplate, Project } from '../src/shared/types'

describe('paper template parsers', () => {
  it('parses a Markdown journal template into title and sections', () => {
    const parsed = parseMarkdownTemplate(
      `# 睡眠与认知\n\n## 摘要\n\n这里是摘要示例。\n\n## 引言\n\n研究背景。\n\n## 方法\n\n### 被试\n\n48 名大学生。\n\n## 参考文献\n\n[1] 示例。`,
      'journal.md'
    )
    expect(parsed.title).toBe('睡眠与认知')
    expect(parsed.format).toBe('md')
    expect(parsed.sections.map((s) => s.key)).toEqual(['abstract', 'introduction', 'methods', 'references'])
    expect(parsed.sections[2].content).toContain('### 被试')
  })

  it('parses LaTeX title, abstract and section commands', () => {
    const parsed = parseTexTemplate(
      String.raw`\documentclass{article}
\title{睡眠限制与抑制控制}
\begin{document}
\begin{abstract}
本研究报告一个示例摘要。
\end{abstract}
\section{引言}
研究背景与问题。
\subsection{假设}
主要假设。
\section{方法}
被试与流程。
\section{结果}
统计结果。
\end{document}`,
      'paper.tex'
    )
    expect(parsed.title).toBe('睡眠限制与抑制控制')
    expect(parsed.sections.map((s) => s.key)).toEqual(['abstract', 'introduction', 'methods', 'results'])
    expect(parsed.sections[1].content).toContain('假设')
  })

  it('parses Typst headings and document metadata', () => {
    const parsed = parseTypstTemplate(
      `#set document(title: "实验报告模板")
= 摘要
示例摘要。
= 引言
研究背景。
== 子标题
子内容。
= 方法
流程。`,
      'report.typ'
    )
    expect(parsed.title).toBe('实验报告模板')
    expect(parsed.sections.map((s) => s.title)).toEqual(['摘要', '引言', '方法'])
    expect(parsed.sections[1].content).toContain('子标题')
  })

  it('keeps arbitrary headings and falls back to a single body', () => {
    const custom = buildTemplateFromBlocks({
      fileName: 'custom.md',
      format: 'md',
      fallbackTitle: '自定义模板',
      blocks: [
        { text: '研究问题', level: 1 },
        { text: '问题描述', level: null },
        { text: '分析计划', level: 1 },
        { text: '计划内容', level: null }
      ]
    })
    expect(custom.title).toBe('自定义模板')
    expect(custom.sections).toHaveLength(2)

    const single = parseMarkdownTemplate('只有一段正文，没有任何标题。', 'plain.md')
    expect(single.sections).toHaveLength(1)
    expect(single.sections[0].title).toBe('正文')
  })

  it('detects figure/table placeholders without double-counting the same image', () => {
    const parsed = parseMarkdownTemplate(
      `# 论文模板

## 方法

![图 1 研究流程](figure-1.png)

补充说明。

## 结果

**图 2** 主要结局比较

| 表 1 | 描述统计 |
| --- | --- |
| 组别 | 均值 |`,
      'figures.md'
    )
    expect(parsed.slots.map((slot) => `${slot.kind}:${slot.caption}`)).toEqual([
      'figure:图 1 研究流程',
      'figure:主要结局比较'
    ])
  })

  it('builds a rule plan and maps existing charts to template slots', () => {
    const template: PaperTemplate = {
      id: 'tpl-1',
      projectId: 'p-1',
      name: '图表模板',
      fileName: 'figures.md',
      format: 'md',
      title: '图表模板',
      sections: [{ key: 'results', title: '结果', level: 1, content: '![图 1 主要结局](f.png)' }],
      createdAt: '',
      updatedAt: ''
    }
    const project: Project = {
      id: 'p-1', title: '研究', field: '心理学', question: '睡眠限制是否影响抑制控制？', summary: '', stage: 'writing', color: '', archived: false, createdAt: '', updatedAt: ''
    }
    const dataset: Dataset = {
      id: 'd-1', projectId: 'p-1', name: '数据', fileName: 'd.csv', rowCount: 10, columns: [{ key: '组别', name: '组别', type: 'string', missing: 0, unique: 2 }], rows: [], createdAt: '', updatedAt: ''
    }
    const chart: ChartArtifact = {
      id: 'c-1', projectId: 'p-1', datasetId: 'd-1', title: '主要结局', chartType: 'bar', spec: {} as ChartArtifact['spec'], caption: '主图', createdAt: '', updatedAt: ''
    }
    const plan = buildRuleTemplatePlan({
      template,
      project,
      papers: [],
      datasets: [dataset],
      charts: [chart],
      analyses: [],
      experiments: []
    })
    expect(plan.figureSlots[0].chartId).toBe('c-1')
    expect(plan.figureSlots[0].chartTitle).toBe('主要结局')
    expect(plan.sections[0].figureSlotIds).toEqual([plan.figureSlots[0].id])
    expect(figurePlaceholder(plan.figureSlots[0])).toContain('主要结局')

    const parsed = parseTemplatePlan(
      JSON.stringify({
        summary: '按模板写',
        writingRules: ['结果节先写统计结果。'],
        sections: [{ key: 'results', title: '结果', purpose: '报告结果。', evidenceHint: '本地统计。', lengthTarget: 500, figureSlotIds: [plan.figureSlots[0].id] }],
        figureSlots: [{ id: plan.figureSlots[0].id, chartId: 'c-1', datasetId: 'd-1', chartType: 'bar', note: '核对图注。' }]
      }),
      plan,
      new Set(['c-1']),
      new Set(['d-1']),
      new Map([['c-1', '主要结局']])
    )
    expect(parsed.source).toBe('agent')
    expect(parsed.sections[0].purpose).toBe('报告结果。')
    expect(parsed.sections[0].lengthTarget).toBe(500)
    expect(parsed.figureSlots[0].chartTitle).toBe('主要结局')
  })

  it('strictly trims foreign top-level sections and injects missing template slots', () => {
    const plan = {
      templateId: 't', templateName: 'T', generatedAt: '', source: 'rules' as const,
      summary: '', writingRules: [],
      sections: [
        { key: 'methods', title: '方法', purpose: '', evidenceHint: '', lengthTarget: null, figureSlotIds: ['slot-1'] },
        { key: 'results', title: '结果', purpose: '', evidenceHint: '', lengthTarget: null, figureSlotIds: [] }
      ],
      figureSlots: [{
        id: 'slot-1', sectionKey: 'methods', sectionTitle: '方法', kind: 'figure' as const,
        marker: '图 1 流程', caption: '研究流程', note: '待补流程图'
      }]
    }
    const output = '### 方法\n\n方法正文。\n\n## 结果\n\n不应出现在方法节的结果内容。'
    const result = enforceTemplateSectionOutput(output, { key: 'methods', title: '方法' }, plan)
    expect(result.text).toContain('方法正文。')
    expect(result.text).not.toContain('不应出现')
    expect(result.droppedForeignSections).toBe(true)
    expect(result.addedSlots).toBe(1)
    expect(result.text).toContain('**图｜研究流程**')
  })

  it('extracts headings and paragraphs from a DOCX archive', async () => {
    const zip = new JSZip()
    zip.file(
      'word/styles.xml',
      `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/></w:style>
  <w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/></w:style>
  <w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/></w:style>
</w:styles>`
    )
    zip.file(
      'word/document.xml',
      `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
  <w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>DOCX 模板标题</w:t></w:r></w:p>
  <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>摘要</w:t></w:r></w:p>
  <w:p><w:r><w:t>摘要正文示例。</w:t></w:r></w:p>
  <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>方法</w:t></w:r></w:p>
  <w:p><w:r><w:t>方法正文。</w:t></w:r><w:r><w:br/></w:r><w:r><w:t>第二行。</w:t></w:r></w:p>
</w:body></w:document>`
    )
    const bytes = await zip.generateAsync({ type: 'uint8array' })
    const file = new File([bytes], 'paper.docx', { type: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document' })
    const parsed = await parseDocxTemplate(file)
    expect(parsed.title).toBe('DOCX 模板标题')
    expect(parsed.sections.map((s) => s.title)).toEqual(['摘要', '方法'])
    expect(parsed.sections[1].content).toContain('第二行')
  })
})
