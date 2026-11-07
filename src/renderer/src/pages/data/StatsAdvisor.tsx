import { useMemo, useState } from 'react'
import { CheckCircle, Copy, Flask, Spinner, Warning, XCircle } from '@phosphor-icons/react'
import type { AnalysisKind, AnalysisResults, Dataset, Project, StatsAdvice, StatsSpec, StatsVerification } from '@shared/types'
import { describeColumn, groupCompare } from '@shared/statistics'
import { buildStatsAdviceMessages } from '@shared/prompts'
import { parseStatsAdvice } from '@shared/validation'
import { getAPI, readableError } from '@/lib/api'
import { runAI } from '@/lib/ai'
import { useAppStore } from '@/store/app'
import { Button } from '@/components/ui/Button'
import { AgentBadge } from '@/components/ui/AgentBadge'
import { cx } from '@/lib/format'
import { toast } from '@/store/toast'

interface StatsAdvisorProps {
  dataset: Dataset
  project: Project
  kind: AnalysisKind
  groupField: string
  valueField: string
  correlationFields: string[]
  method: 'pearson' | 'spearman'
  regressionY: string
  regressionX: string[]
  result: AnalysisResults | null
}

const STATUS_META = {
  met: { label: '满足', icon: <CheckCircle size={13} />, tone: 'ok' },
  violated: { label: '不满足', icon: <XCircle size={13} />, tone: 'bad' },
  unknown: { label: '未验证', icon: <Warning size={13} />, tone: 'warn' }
} as const

function buildSpec(props: StatsAdvisorProps): StatsSpec {
  if (props.kind === 'group-compare') {
    return { kind: 'group-compare', groupField: props.groupField, valueField: props.valueField }
  }
  if (props.kind === 'correlation') {
    return { kind: 'correlation', fields: props.correlationFields, method: props.method }
  }
  if (props.kind === 'regression') {
    return { kind: 'regression', y: props.regressionY, xs: props.regressionX }
  }
  return {
    kind: 'descriptive',
    fields: props.dataset.columns.filter((column) => column.type === 'number').map((column) => column.key)
  }
}

export function StatsAdvisor(props: StatsAdvisorProps): React.JSX.Element {
  const hasKey = useAppStore((state) => Boolean(state.settings?.ai.hasApiKey))
  const [advice, setAdvice] = useState<StatsAdvice | null>(null)
  const [adviceError, setAdviceError] = useState('')
  const [adviceBusy, setAdviceBusy] = useState(false)
  const [verification, setVerification] = useState<StatsVerification | null>(null)
  const [verifyBusy, setVerifyBusy] = useState(false)
  const [verifyError, setVerifyError] = useState('')
  const [scriptOpen, setScriptOpen] = useState(false)

  const spec = useMemo(() => buildSpec(props), [props])
  const numericColumns = useMemo(
    () => props.dataset.columns.filter((column) => column.type === 'number'),
    [props.dataset]
  )

  const expected = useMemo(() => {
    if (!props.result) return {}
    if (props.kind === 'group-compare') {
      const test = props.result.tests?.[0]
      return test ? { statistic: test.statistic, p: test.p } : {}
    }
    if (props.kind === 'correlation') {
      const pair = props.result.correlations?.[0]
      return pair ? { statistic: pair.r, p: pair.p } : {}
    }
    if (props.kind === 'regression' && props.result.regression) {
      return { statistic: props.result.regression.r2, p: props.result.regression.p }
    }
    return {}
  }, [props.kind, props.result])

  const askAdvice = async (): Promise<void> => {
    setAdviceBusy(true)
    setAdviceError('')
    setAdvice(null)
    try {
      const profile = numericColumns.slice(0, 12).map((column) => {
        const descriptor = describeColumn(column.key, column.name, props.dataset.rows)
        return {
          name: column.name,
          type: column.type,
          n: descriptor.n,
          missing: descriptor.missing,
          unique: column.unique,
          mean: descriptor.mean,
          sd: descriptor.sd,
          skewness: descriptor.skewness ?? null
        }
      })
      const extraColumns = props.dataset.columns
        .filter((column) => column.type !== 'number')
        .slice(0, 8)
        .map((column) => ({ name: column.name, type: column.type, n: props.dataset.rowCount, missing: 0, unique: column.unique }))
      const groups =
        props.kind === 'group-compare' && props.groupField && props.valueField
          ? groupCompare(props.dataset.rows, props.groupField, props.valueField).groups.map((group) => ({
              group: group.name,
              n: group.n,
              mean: group.mean,
              sd: group.sd
            }))
          : []
      const raw = await runAI({
        messages: buildStatsAdviceMessages({
          question: props.project.question,
          datasetName: props.dataset.name,
          columns: [...extraColumns, ...profile],
          focus:
            props.kind === 'group-compare'
              ? `比较 ${props.dataset.columns.find((c) => c.key === props.valueField)?.name ?? props.valueField} 在不同 ${props.dataset.columns.find((c) => c.key === props.groupField)?.name ?? props.groupField} 间`
              : props.kind === 'correlation'
                ? `相关分析：${props.correlationFields.join('、')}`
                : props.kind === 'regression'
                  ? `回归：Y=${props.regressionY}；X=${props.regressionX.join('、')}`
                  : '描述统计与数据质量',
          groupSummary: groups,
          sampleRows: props.dataset.rows.slice(0, 6),
          designNotes:
            props.kind === 'group-compare'
              ? '请判断是独立样本还是配对/重复测量；当前数据表未提供配对信息，不确定时请标 unknown。'
              : ''
        }),
        agentId: 'statistician',
        json: true
      })
      const parsed = parseStatsAdvice(raw)
      if (!parsed) {
        setAdviceError('模型的判定无法解析为结构化建议。原始输出可在下方查看。')
        setAdviceError((previous) => `${previous}\n${raw.slice(0, 600)}`)
        return
      }
      setAdvice(parsed)
    } catch (error) {
      setAdviceError(readableError(error))
    } finally {
      setAdviceBusy(false)
    }
  }

  const runVerification = async (): Promise<void> => {
    setVerifyBusy(true)
    setVerifyError('')
    setVerification(null)
    try {
      const outcome = await getAPI().stats.verify({
        columns: props.dataset.columns,
        rows: props.dataset.rows,
        spec,
        expected
      })
      setVerification(outcome)
      setScriptOpen(outcome.agreement === 'mismatch')
      if (outcome.agreement === 'match') toast.success('Python 复核与本机结果一致。')
      else if (outcome.agreement === 'mismatch') toast.error('复核结果与本机结果不一致，请检查脚本与数据。')
    } catch (error) {
      setVerifyError(readableError(error))
    } finally {
      setVerifyBusy(false)
    }
  }

  const copyScript = async (text: string, label: string): Promise<void> => {
    try {
      await getAPI().app.clipboardWrite(text)
      toast.success(`${label}已复制。`)
    } catch {
      toast.error('复制失败。')
    }
  }

  return (
    <div className="stats-advisor">
      <div className="stats-advisor__head">
        <div className="row" style={{ gap: 8 }}>
          <AgentBadge agentId="statistician" />
          <span className="eyebrow">METHOD ADJUDICATION / 统计判定</span>
        </div>
        <span className="hint">AI 只判定方法与假设；数字仍由本地引擎计算，再由 Python/R/SPSS 复核。</span>
      </div>

      <div className="stats-advisor__actions">
        <Button
          size="sm"
          variant="primary"
          disabled={!hasKey && !adviceBusy}
          loading={adviceBusy}
          icon={<Flask size={14} />}
          onClick={() => {
            if (!hasKey) {
              toast.info('统计顾问需要连接 AI 引擎。')
              return
            }
            void askAdvice()
          }}
        >
          请统计顾问判定
        </Button>
        <Button size="sm" loading={verifyBusy} onClick={() => void runVerification()}>
          生成脚本并复核
        </Button>
        {advice ? (
          <span className="tag tag--signal">{advice.recommendedTest || '已给出判定'}</span>
        ) : null}
      </div>

      {adviceError ? <div className="inline-error" style={{ marginTop: 8 }}>{adviceError}</div> : null}

      {advice ? (
        <div className="stats-advice">
          <p className="stats-advice__summary">{advice.summary}</p>
          <p className="stats-advice__reason">{advice.reason}</p>
          <div className="stats-assumptions">
            {advice.assumptions.map((assumption, index) => {
              const meta = STATUS_META[assumption.status]
              return (
                <div key={`${assumption.name}-${index}`} className={cx('stats-assumption', `is-${meta.tone}`)}>
                  <span className="stats-assumption__name">{meta.icon} {assumption.name}</span>
                  <span className="stats-assumption__status">{meta.label}</span>
                  <span className="stats-assumption__evidence">{assumption.evidence}</span>
                </div>
              )
            })}
          </div>
          <div className="stats-advice__grid">
            <div><span className="label">退路</span><p>{advice.fallback || '—'}</p></div>
            <div><span className="label">报告模板</span><p>{advice.reporting || '—'}</p></div>
          </div>
          {advice.warnings.length ? (
            <ul className="stats-warnings">
              {advice.warnings.map((warning) => <li key={warning}>{warning}</li>)}
            </ul>
          ) : null}
        </div>
      ) : null}

      {verification ? (
        <div className="stats-verify">
          <div className="stats-verify__head">
            <span className="eyebrow">CROSS-CHECK / 跨工具复核</span>
            <span className={cx('tag', verification.agreement === 'match' ? 'tag--signal' : verification.agreement === 'mismatch' ? 'tag--danger' : '')}>
              {verification.agreement === 'match'
                ? '一致'
                : verification.agreement === 'mismatch'
                  ? '不一致'
                  : verification.agreement === 'no-reference'
                    ? '已运行（无本地参照）'
                    : '未运行'}
            </span>
          </div>
          <table className="stats-verify__table">
            <thead>
              <tr><th>工具</th><th>状态</th><th>统计量</th><th>p</th><th>说明</th></tr>
            </thead>
            <tbody>
              <tr>
                <td>SciArk 本地</td><td>已计算</td>
                <td>{fmt(expected.statistic)}</td><td>{fmt(expected.p)}</td>
                <td>TypeScript 统计引擎</td>
              </tr>
              <tr>
                <td>Python</td>
                <td>{verification.python.ran ? '已运行' : verification.python.available ? '失败' : '未安装'}</td>
                <td>{fmt(verification.python.statistic)}</td>
                <td>{fmt(verification.python.p)}</td>
                <td>{verification.python.interpreter ?? verification.python.error ?? '—'}</td>
              </tr>
              <tr>
                <td>R</td>
                <td>{verification.r.ran ? '已运行' : verification.r.available ? '失败' : '未安装'}</td>
                <td>{fmt(verification.r.statistic)}</td>
                <td>{fmt(verification.r.p)}</td>
                <td>{verification.r.interpreter ?? verification.r.error ?? '—'}</td>
              </tr>
            </tbody>
          </table>
          {verification.notes.length ? (
            <ul className="stats-verify__notes">
              {verification.notes.map((note) => <li key={note}>{note}</li>)}
            </ul>
          ) : null}
          <div className="stats-verify__actions">
            <Button size="sm" variant="ghost" onClick={() => setScriptOpen((open) => !open)}>
              {scriptOpen ? '收起脚本' : '查看 / 复制脚本'}
            </Button>
            <Button size="sm" variant="ghost" icon={<Copy size={13} />} onClick={() => void copyScript(verification.spssSyntax, 'SPSS 语法')}>
              复制 SPSS
            </Button>
          </div>
          {scriptOpen ? (
            <>
              <div className="stats-script">
                <div className="stats-script__head"><span>SPSS · sciark_export.sps</span></div>
                <pre>{verification.spssSyntax}</pre>
              </div>
              <div className="stats-script">
                <div className="stats-script__head">
                  <span>Python 复核输出</span>
                  <button type="button" className="link-btn" onClick={() => void copyScript(verification.python.stdout ?? '', 'Python 输出')}>复制</button>
                </div>
                <pre>{(verification.python.stdout ?? '（无输出）').slice(-2000)}</pre>
              </div>
            </>
          ) : null}
        </div>
      ) : null}

      {verifyError ? <div className="inline-error" style={{ marginTop: 8 }}>{verifyError}</div> : null}
      {verifyBusy ? (
        <p className="analysis-note"><Spinner size={13} className="spin" /> 正在生成 CSV 与脚本，并调用 Python / R 复核…</p>
      ) : null}
    </div>
  )
}

function fmt(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—'
  return Math.abs(value) >= 0.001 ? value.toFixed(4) : value.toExponential(2)
}
