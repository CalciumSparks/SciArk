import { useMemo, useState } from 'react'
import { Calculator, Info } from '@phosphor-icons/react'
import {
  powerForTwoMeans,
  sampleSizeCorrelation,
  sampleSizePaired,
  sampleSizeTwoMeans
} from '@shared/statistics'
import { cx } from '@/lib/format'

type Design = 'two-means' | 'paired' | 'correlation'

export function SampleSizeTool(): React.JSX.Element {
  const [design, setDesign] = useState<Design>('two-means')
  const [effect, setEffect] = useState('0.50')
  const [alpha, setAlpha] = useState('0.05')
  const [power, setPower] = useState('0.80')

  const result = useMemo(() => {
    const d = Number(effect)
    const a = Number(alpha)
    const p = Number(power)
    if (!Number.isFinite(d) || d <= 0 || !Number.isFinite(a) || a <= 0 || a >= 1 || !Number.isFinite(p) || p <= 0 || p >= 1) {
      return null
    }
    if (design === 'two-means') {
      const perGroup = sampleSizeTwoMeans(d, a, p)
      return {
        primary: perGroup,
        unit: '每组',
        total: perGroup * 2,
        achieved: powerForTwoMeans(perGroup, d, a)
      }
    }
    if (design === 'paired') {
      const n = sampleSizePaired(d, a, p)
      return { primary: n, unit: '对', total: n, achieved: p }
    }
    const n = sampleSizeCorrelation(d, a, p)
    return { primary: n, unit: '人', total: n, achieved: p }
  }, [design, effect, alpha, power])

  return (
    <section className="panel sample-tool" id="sample-size-tool">
      <div className="panel__head">
        <div className="panel__title"><Calculator size={14} /> 样本量估算</div>
        <span className="mono text-xs muted">近似 · 双侧</span>
      </div>
      <div className="panel__body sample-tool__body">
        <div className="segmented sample-tool__seg">
          {[
            ['two-means', '两组均值'],
            ['paired', '配对'],
            ['correlation', '相关']
          ].map(([value, label]) => (
            <button
              key={value}
              type="button"
              className={cx('segmented__item', design === value && 'is-active')}
              aria-pressed={design === value}
              onClick={() => {
                setDesign(value as Design)
                if (value === 'correlation') setEffect('0.30')
                else setEffect('0.50')
              }}
            >
              {label}
            </button>
          ))}
        </div>
        <div className="field-row" style={{ marginTop: 11 }}>
          <label className="field">
            <span className="label">{design === 'correlation' ? '相关系数 r' : "效应量 Cohen's d"}</span>
            <input className="input" inputMode="decimal" value={effect} onChange={(e) => setEffect(e.currentTarget.value)} />
          </label>
          <label className="field">
            <span className="label">α（双侧）</span>
            <select className="select-native" value={alpha} onChange={(e) => setAlpha(e.currentTarget.value)}>
              <option value="0.05">.05</option>
              <option value="0.01">.01</option>
              <option value="0.10">.10</option>
            </select>
          </label>
        </div>
        <div className="field-row" style={{ marginTop: 8 }}>
          <label className="field">
            <span className="label">检验力 1−β</span>
            <select className="select-native" value={power} onChange={(e) => setPower(e.currentTarget.value)}>
              <option value="0.80">.80</option>
              <option value="0.90">.90</option>
              <option value="0.95">.95</option>
            </select>
          </label>
          <div className="sample-tool__presets">
            <span className="label">效应量参考</span>
            <div className="row" style={{ gap: 3 }}>
              {[
                ['0.20', '小'],
                ['0.50', '中'],
                ['0.80', '大']
              ].map(([value, label]) => (
                <button
                  type="button"
                  key={value}
                  className={cx('sample-preset', effect === value && 'is-active')}
                  onClick={() => setEffect(value)}
                >
                  {label} {value}
                </button>
              ))}
            </div>
          </div>
        </div>
        <div className="sample-result">
          {result ? (
            <>
              <div className="sample-result__main">
                <span className="display">{result.primary}</span>
                <span>{result.unit}所需样本</span>
              </div>
              <div className="sample-result__meta">
                <span>总样本 <b>{result.total}</b></span>
                <span>实际检验力 ≈ <b>{Math.round(result.achieved * 100)}%</b></span>
              </div>
            </>
          ) : (
            <span className="hint">把效应量设为大于 0、α 与检验力设在 0 到 1 之间。</span>
          )}
        </div>
        <div className="sample-tool__note">
          <Info size={13} />
          <span>
            正态近似估算，不含脱落与分层。正式方案应报告效应量来源，并用 G*Power / R 的精确检验力分析复核。
          </span>
        </div>
      </div>
    </section>
  )
}
