import { useMemo, useState } from 'react'
import { ArrowClockwise, Copy, NotePencil, Plus, Trophy } from '@phosphor-icons/react'
import type { Paper } from '@shared/types'
import { Button } from '@/components/ui/Button'
import { getAPI, readableError } from '@/lib/api'
import { wordCount } from '@/lib/format'
import { toast } from '@/store/toast'

interface DirectionRow {
  id: string
  name: string
  wosCount: number
  avgCitations: number
  institutionShare: number
  note: string
}

interface EvaluatedRow extends DirectionRow {
  localCount: number
  recentShare: number
  venues: string[]
  score: number
  rank: number
}

const DEFAULT_ROWS: DirectionRow[] = [
  { id: 'd1', name: '方向 1 · 光催化海水薄膜', wosCount: 158, avgCitations: 44.1, institutionShare: 32, note: 'WOS 158 条，去重 157；平均被引 44.1；中科院/985 代理 32%' },
  { id: 'd2', name: '方向 2 · NiFe-LDH/IF', wosCount: 0, avgCitations: 0, institutionShare: 0, note: '本地方向，未做 WOS 机构统计' },
  { id: 'd3', name: '方向 3 · RuGa 合金', wosCount: 0, avgCitations: 0, institutionShare: 0, note: '本地方向，未做 WOS 机构统计' },
  { id: 'd4', name: '方向 4 · MOFs', wosCount: 569, avgCitations: 50.6, institutionShare: 38, note: 'WOS 569 条，去重 568；平均被引 50.6；中科院/985 38%' },
  { id: 'd5', name: '方向 5 · Mo₂C 陶瓷电极', wosCount: 0, avgCitations: 0, institutionShare: 0, note: '本地方向，未做 WOS 机构统计' },
  { id: 'd6', name: '方向 6 · NiO', wosCount: 812, avgCitations: 43.3, institutionShare: 30, note: 'WOS 812 条（557 OER + 255 HER），去重 684；平均被引 43.3；中科院/985 30%' }
]

function directionOf(paper: Paper): string {
  const value = paper.metadata?.direction
  if (typeof value === 'string' && value.trim()) return value.trim()
  return paper.tags.find((tag) => tag.startsWith('方向')) ?? ''
}

function matchedPapers(row: DirectionRow, papers: Paper[]): Paper[] {
  const targetNumber = row.name.match(/方向\s*(\d+)/)?.[1]
  const targetLabel = row.name.replace(/^方向\s*\d+\s*·\s*/, '').split(/[\s·]/)[0]
  return papers.filter((paper) => {
    const direction = directionOf(paper)
    if (!direction) return false
    const compact = direction.replace(/\s/g, '')
    if (targetNumber) return compact.includes(`方向${targetNumber}`)
    return Boolean(targetLabel) && direction.includes(targetLabel)
  })
}

function isWosPaper(paper: Paper): boolean {
  return paper.tags.includes('WOS') || Boolean(paper.metadata?.accession)
}

function norm(value: number, max: number): number {
  if (!Number.isFinite(value) || value <= 0) return 0
  return Math.min(1, Math.log10(value + 1) / Math.log10(max + 1))
}

export function DirectionReviewView({
  papers,
  projectId
}: {
  papers: Paper[]
  projectId?: string
}): React.JSX.Element {
  const [rows, setRows] = useState<DirectionRow[]>(DEFAULT_ROWS)
  const [copied, setCopied] = useState(false)
  const [writing, setWriting] = useState(false)

  const evaluated = useMemo<EvaluatedRow[]>(() => {
    const next = rows.map((row) => {
      const matched = matchedPapers(row, papers)
      const years = matched.map((paper) => paper.year).filter((year): year is number => typeof year === 'number')
      const recentShare = years.length ? years.filter((year) => year >= 2021).length / years.length : 0
      const venues = Array.from(
        new Set(matched.map((paper) => paper.venue).filter((venue): venue is string => Boolean(venue)))
      ).slice(0, 3)
      const volume = norm(row.wosCount || matched.length, 1000)
      const citations = norm(row.avgCitations, 1000)
      const institution = Math.min(1, Math.max(0, row.institutionShare / 100))
      const fulltext = Math.min(1, matched.length / 8)
      const score = Math.round((volume * 0.25 + citations * 0.25 + institution * 0.2 + recentShare * 0.15 + fulltext * 0.15) * 100)
      return { ...row, localCount: matched.length, recentShare, venues, score, rank: 0 }
    })
    const sorted = [...next].sort((a, b) => b.score - a.score)
    const ranks = new Map(sorted.map((row, index) => [row.id, index + 1]))
    return next.map((row) => ({ ...row, rank: ranks.get(row.id) ?? 0 }))
  }, [papers, rows])

  const ranking = useMemo(() => [...evaluated].sort((a, b) => a.rank - b.rank), [evaluated])

  const update = (id: string, patch: Partial<DirectionRow>): void => {
    setRows((current) => current.map((row) => (row.id === id ? { ...row, ...patch } : row)))
  }

  const syncWos = (): void => {
    setRows((current) =>
      current.map((row) => {
        const wos = matchedPapers(row, papers).filter(isWosPaper)
        if (!wos.length) return row
        const citations = wos
          .map((paper) => paper.metadata?.wosCitations ?? paper.metadata?.citations ?? paper.citationCount)
          .map((value) => (typeof value === 'number' ? value : Number.NaN))
          .filter((value) => Number.isFinite(value))
        if (!citations.length) {
          return { ...row, wosCount: wos.length, note: `从文献库补全：${wos.length} 条 WOS，被引数据未获取` }
        }
        const average = citations.reduce((sum, value) => sum + value, 0) / citations.length
        return {
          ...row,
          wosCount: wos.length,
          avgCitations: Math.round(average * 10) / 10,
          note: `从文献库自动补全：${wos.length} 条 WOS，平均被引 ${Math.round(average * 10) / 10}`
        }
      })
    )
    toast.success('已从文献库补全 WOS 计数与平均被引')
  }

  const addRow = (): void => {
    setRows((current) => [
      ...current,
      { id: `d${Date.now()}`, name: `方向 ${current.length + 1} · 新方向`, wosCount: 0, avgCitations: 0, institutionShare: 0, note: '' }
    ])
  }

  const markdown = useMemo(() => {
    const lines = [
      '# 研究方向综合评价',
      '',
      `生成日期：${new Date().toISOString().slice(0, 10)}。评分是决策辅助，不是文献计量结论；未获取的 WOS 指标不以估算值代替。`,
      '',
      '## 总览',
      '',
      '| 排名 | 方向 | WOS 条数 | 平均被引 | 中科院/985 占比 | 本地全文 | 近五年占比 | 评分 |',
      '|---:|---|---:|---:|---:|---:|---:|---:|'
    ]
    for (const row of ranking) {
      lines.push(
        `| ${row.rank} | ${row.name} | ${row.wosCount || '—'} | ${row.avgCitations || '—'} | ${row.institutionShare ? `${row.institutionShare}%` : '未统计'} | ${row.localCount} | ${Math.round(row.recentShare * 100)}% | ${row.score} |`
      )
    }
    lines.push('', '## 分方向', '')
    for (const row of ranking) {
      lines.push(`### ${row.rank}. ${row.name}`, '')
      lines.push(
        `- 文献体量：WOS ${row.wosCount || '—'} 条；本地全文 ${row.localCount} 篇；近五年占比 ${Math.round(row.recentShare * 100)}%。`
      )
      lines.push(
        `- 影响力：平均被引 ${row.avgCitations || '未统计'}；中科院/985 占比 ${row.institutionShare ? `${row.institutionShare}%` : '未统计'}。`
      )
      if (row.venues.length) lines.push(`- 常用期刊：${row.venues.join(' / ')}。`)
      if (row.note) lines.push(`- 说明：${row.note}`)
      lines.push('')
    }
    lines.push(
      '评分 = 体量 25% + 平均被引 25% + 中科院/985 占比 20% + 近五年占比 15% + 本地全文 15%。方向 4/6 的 WOS 数据来自 2026-11-20 Web of Science Core Collection RIS 导出；本地方向未做 WOS 机构统计，机构占比留空。'
    )
    return lines.join('\n')
  }, [ranking])

  const writeToDraft = async (): Promise<void> => {
    if (!projectId) {
      toast.error('请先打开一个课题，再写入写作舱')
      return
    }
    setWriting(true)
    try {
      const api = getAPI()
      const drafts = await api.drafts.list(projectId)
      const now = new Date().toISOString()
      const draft = drafts[0] ?? {
        id: crypto.randomUUID(),
        projectId,
        title: '研究方向综合评价',
        sections: [],
        createdAt: now,
        updatedAt: now
      }
      const nextSection = {
        key: 'direction-review',
        title: '研究方向综合评价',
        content: markdown,
        wordCount: wordCount(markdown)
      }
      const sections = draft.sections.some((section) => section.key === 'direction-review')
        ? draft.sections.map((section) => (section.key === 'direction-review' ? nextSection : section))
        : [...draft.sections, nextSection]
      await api.drafts.save(projectId, { ...draft, sections, updatedAt: now })
      toast.success(draft.sections.length ? '已写入写作舱「研究方向综合评价」' : '已创建文稿并写入方向评估')
    } catch (error) {
      toast.error(`写入写作舱失败：${readableError(error)}`)
    } finally {
      setWriting(false)
    }
  }

  return (
    <div className="direction-review">
      <div className="direction-review__intro">
        <div>
          <h3>研究方向综合评价</h3>
          <p>
            用统一维度比较多个方向：文献体量、平均被引、中科院/985 机构占比、近五年占比、本地全文完整度。WOS 条数可手工填写；
            被引与机构占比在 WOS 题录导出后填写，未获得数据时不要用估算值冒充。
          </p>
        </div>
        <div className="direction-review__actions">
          <Button variant="ghost" icon={<Plus size={15} />} onClick={addRow}>添加方向</Button>
          <Button variant="ghost" icon={<ArrowClockwise size={15} />} onClick={syncWos}>从文献库补全</Button>
          <Button variant="ghost" icon={<ArrowClockwise size={15} />} onClick={() => setRows(DEFAULT_ROWS)}>重置</Button>
          <Button
            variant="ghost"
            icon={<NotePencil size={15} />}
            loading={writing}
            onClick={() => void writeToDraft()}
          >
            写入写作舱
          </Button>
          <Button
            icon={<Copy size={15} />}
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(markdown)
                setCopied(true)
                toast.success('评估报告已复制为 Markdown')
                setTimeout(() => setCopied(false), 1600)
              } catch {
                toast.error('复制失败，请手动选择表格')
              }
            }}
          >
            {copied ? '已复制' : '复制报告'}
          </Button>
        </div>
      </div>

      <div className="direction-review__table-wrap">
        <table className="direction-review__table">
          <thead>
            <tr>
              <th>排名</th>
              <th>方向</th>
              <th>WOS 条数</th>
              <th>平均被引</th>
              <th>中科院/985 占比</th>
              <th>本地全文</th>
              <th>近五年</th>
              <th>评分</th>
            </tr>
          </thead>
          <tbody>
            {ranking.map((row) => (
              <tr key={row.id}>
                <td><span className={row.rank <= 3 ? 'direction-rank hot' : 'direction-rank'}>{row.rank}</span></td>
                <td>
                  <input
                    className="direction-name"
                    value={row.name}
                    onChange={(event) => update(row.id, { name: event.currentTarget.value })}
                  />
                  <span className="direction-local">{row.localCount} 篇全文{row.venues.length ? ` · ${row.venues.join(' / ')}` : ''}</span>
                </td>
                <td><input type="number" min={0} value={row.wosCount} onChange={(event) => update(row.id, { wosCount: Number(event.currentTarget.value) || 0 })} /></td>
                <td><input type="number" min={0} value={row.avgCitations} onChange={(event) => update(row.id, { avgCitations: Number(event.currentTarget.value) || 0 })} /></td>
                <td><input type="number" min={0} max={100} value={row.institutionShare} onChange={(event) => update(row.id, { institutionShare: Math.max(0, Math.min(100, Number(event.currentTarget.value) || 0)) })} /></td>
                <td>{row.localCount}</td>
                <td>{Math.round(row.recentShare * 100)}%</td>
                <td><strong>{row.score}</strong></td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <div className="direction-review__summary">
        <h4><Trophy size={16} /> 当前排序</h4>
        <ol>
          {ranking.map((row) => (
            <li key={row.id}>
              <strong>{row.name}</strong>：{row.score} 分
              {row.note ? ` · ${row.note}` : ''}
            </li>
          ))}
        </ol>
        <p className="hint">
          说明：本地全文按论文元数据 direction 字段匹配；未导入全文的方向只能依赖手工 WOS 字段。评分是决策辅助，不是文献计量结论。
        </p>
      </div>
    </div>
  )
}
