import type {
  AnalysisResults,
  CellValue,
  CorrelationPair,
  DataRow,
  Descriptor,
  GroupSummary,
  RegressionCoefficient,
  TestResult
} from './types'

export function toNumeric(value: CellValue): number | null {
  if (value === null || value === undefined || value === '') return null
  if (typeof value === 'number') return Number.isFinite(value) ? value : null
  if (typeof value === 'boolean') return value ? 1 : 0
  const cleaned = String(value)
    .trim()
    .replace(/,/g, '')
    .replace(/%$/, '')
    .replace(/[（(].*?[）)]/g, '')
  if (!cleaned) return null
  const n = Number(cleaned)
  return Number.isFinite(n) ? n : null
}

export function numericValues(rows: DataRow[], key: string): number[] {
  return rows.map((row) => toNumeric(row[key])).filter((v): v is number => v !== null)
}

export function pairsFor(rows: DataRow[], xKey: string, yKey: string): { x: number; y: number }[] {
  const pairs: { x: number; y: number }[] = []
  for (const row of rows) {
    const x = toNumeric(row[xKey])
    const y = toNumeric(row[yKey])
    if (x !== null && y !== null) pairs.push({ x, y })
  }
  return pairs
}

export function mean(values: number[]): number {
  if (!values.length) return NaN
  return values.reduce((a, b) => a + b, 0) / values.length
}

export function variance(values: number[], sample = true): number {
  if (values.length < (sample ? 2 : 1)) return NaN
  const m = mean(values)
  const ss = values.reduce((s, v) => s + (v - m) ** 2, 0)
  return ss / (values.length - (sample ? 1 : 0))
}

export function sd(values: number[], sample = true): number {
  const v = variance(values, sample)
  return Number.isFinite(v) ? Math.sqrt(v) : NaN
}

export function quantile(values: number[], q: number): number {
  if (!values.length) return NaN
  const sorted = [...values].sort((a, b) => a - b)
  const pos = (sorted.length - 1) * Math.min(1, Math.max(0, q))
  const base = Math.floor(pos)
  const rest = pos - base
  if (sorted[base + 1] !== undefined) {
    return sorted[base] + rest * (sorted[base + 1] - sorted[base])
  }
  return sorted[base]
}

export function median(values: number[]): number {
  return quantile(values, 0.5)
}

export function skewness(values: number[]): number {
  const n = values.length
  if (n < 3) return NaN
  const m = mean(values)
  const s = sd(values)
  if (!s) return 0
  const m3 = values.reduce((sum, v) => sum + ((v - m) / s) ** 3, 0)
  return (n / ((n - 1) * (n - 2))) * m3
}

export function kurtosis(values: number[]): number {
  const n = values.length
  if (n < 4) return NaN
  const m = mean(values)
  const s = sd(values)
  if (!s) return 0
  const m4 = values.reduce((sum, v) => sum + ((v - m) / s) ** 4, 0)
  return ((n * (n + 1)) / ((n - 1) * (n - 2) * (n - 3))) * m4 - (3 * (n - 1) ** 2) / ((n - 2) * (n - 3))
}

export function describeColumn(key: string, name: string, rows: DataRow[]): Descriptor {
  const all = rows.map((r) => r[key])
  const values = all.map(toNumeric).filter((v): v is number => v !== null)
  const m = values.length ? mean(values) : NaN
  const s = values.length > 1 ? sd(values) : NaN
  const sem = values.length > 1 ? s / Math.sqrt(values.length) : NaN
  return {
    key,
    name,
    n: values.length,
    missing: rows.length - values.length,
    mean: Number.isFinite(m) ? m : null,
    median: values.length ? median(values) : null,
    sd: Number.isFinite(s) ? s : null,
    sem: Number.isFinite(sem) ? sem : null,
    min: values.length ? Math.min(...values) : null,
    max: values.length ? Math.max(...values) : null,
    q1: values.length ? quantile(values, 0.25) : null,
    q3: values.length ? quantile(values, 0.75) : null,
    skewness: Number.isFinite(skewness(values)) ? skewness(values) : null,
    kurtosis: Number.isFinite(kurtosis(values)) ? kurtosis(values) : null
  }
}

/* ---------- distribution helpers ---------- */

function logGamma(x: number): number {
  const cof = [
    76.18009172947146, -86.50532032941677, 24.01409824083091, -1.231739572450155, 0.1208650973866179e-2,
    -0.5395239384953e-5
  ]
  let y = x
  let tmp = x + 5.5
  tmp -= (x + 0.5) * Math.log(tmp)
  let ser = 1.000000000190015
  for (let j = 0; j < 6; j++) ser += cof[j] / ++y
  return -tmp + Math.log((2.5066282746310005 * ser) / x)
}

function betaContinuedFraction(a: number, b: number, x: number): number {
  const MAXIT = 300
  const EPS = 3e-12
  const FPMIN = 1e-300
  const qab = a + b
  const qap = a + 1
  const qam = a - 1
  let c = 1
  let d = 1 - (qab * x) / qap
  if (Math.abs(d) < FPMIN) d = FPMIN
  d = 1 / d
  let h = d
  for (let m = 1; m <= MAXIT; m++) {
    const m2 = 2 * m
    let aa = (m * (b - m) * x) / ((qam + m2) * (a + m2))
    d = 1 + aa * d
    if (Math.abs(d) < FPMIN) d = FPMIN
    c = 1 + aa / c
    if (Math.abs(c) < FPMIN) c = FPMIN
    d = 1 / d
    h *= d * c
    aa = (-(a + m) * (qab + m) * x) / ((a + m2) * (qap + m2))
    d = 1 + aa * d
    if (Math.abs(d) < FPMIN) d = FPMIN
    c = 1 + aa / c
    if (Math.abs(c) < FPMIN) c = FPMIN
    d = 1 / d
    const del = d * c
    h *= del
    if (Math.abs(del - 1) < EPS) break
  }
  return h
}

export function incompleteBeta(a: number, b: number, x: number): number {
  if (x <= 0) return 0
  if (x >= 1) return 1
  const bt = Math.exp(logGamma(a + b) - logGamma(a) - logGamma(b) + a * Math.log(x) + b * Math.log(1 - x))
  if (x < (a + 1) / (a + b + 2)) {
    return (bt * betaContinuedFraction(a, b, x)) / a
  }
  return 1 - (bt * betaContinuedFraction(b, a, 1 - x)) / b
}

export function tTwoSidedP(t: number, df: number): number {
  if (!Number.isFinite(t) || !Number.isFinite(df) || df <= 0) return NaN
  return incompleteBeta(df / 2, 0.5, df / (df + t * t))
}

export function fPValue(f: number, df1: number, df2: number): number {
  if (!Number.isFinite(f) || f <= 0) return 1
  return incompleteBeta(df2 / 2, df1 / 2, df2 / (df2 + df1 * f))
}

/** Acklam normal inverse CDF approximation. */
export function normalInv(p: number): number {
  if (p <= 0) return -Infinity
  if (p >= 1) return Infinity
  const a = [-39.69683028665376, 220.9460984245205, -275.9285104469687, 138.357751867269, -30.66479806614716, 2.506628277459239]
  const b = [-54.47609879822406, 161.5858368580409, -155.6989798598866, 66.80131188771972, -13.28068155288572]
  const c = [-0.007784894002430293, -0.3223964580411365, -2.400758277161838, -2.549732539343734, 4.374664141464968, 2.938163982698783]
  const d = [0.007784695709041462, 0.3224671290700398, 2.445134137142996, 3.754408661907416]
  const plow = 0.02425
  const phigh = 1 - plow
  if (p < plow) {
    const q = Math.sqrt(-2 * Math.log(p))
    return (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1)
  }
  if (p > phigh) {
    const q = Math.sqrt(-2 * Math.log(1 - p))
    return -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1)
  }
  const q = p - 0.5
  const r = q * q
  return ((((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q) /
    (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1)
}

export function formatP(p: number | null): string {
  if (p === null || !Number.isFinite(p)) return '—'
  if (p < 0.001) return '< .001'
  return p.toFixed(3)
}

/* ---------- tests ---------- */

export function cohenD(a: number[], b: number[]): number {
  const n1 = a.length
  const n2 = b.length
  if (n1 < 2 || n2 < 2) return NaN
  const s1 = variance(a)
  const s2 = variance(b)
  const pooled = Math.sqrt(((n1 - 1) * s1 + (n2 - 1) * s2) / (n1 + n2 - 2))
  if (!pooled) return NaN
  return (mean(a) - mean(b)) / pooled
}

export function effectLabel(d: number): string {
  const abs = Math.abs(d)
  if (!Number.isFinite(abs)) return '无法计算'
  if (abs < 0.2) return '很小'
  if (abs < 0.5) return '小'
  if (abs < 0.8) return '中等'
  return '大'
}

export function welchTTest(a: number[], b: number[]): TestResult | null {
  if (a.length < 2 || b.length < 2) return null
  const m1 = mean(a)
  const m2 = mean(b)
  const v1 = variance(a)
  const v2 = variance(b)
  const n1 = a.length
  const n2 = b.length
  const se = Math.sqrt(v1 / n1 + v2 / n2)
  if (!se) return null
  const t = (m1 - m2) / se
  const df = (v1 / n1 + v2 / n2) ** 2 / ((v1 / n1) ** 2 / (n1 - 1) + (v2 / n2) ** 2 / (n2 - 1))
  const p = tTwoSidedP(t, df)
  const d = cohenD(a, b)
  return {
    label: 'Welch 独立样本 t 检验',
    statistic: t,
    df,
    p,
    effectSize: d,
    effectLabel: `Cohen's d = ${Number.isFinite(d) ? d.toFixed(2) : '—'}（${effectLabel(d)}）`,
    method: 'Welch t-test',
    significant: p < 0.05,
    note: '不假设两组方差相等；显著性阈值 α = .05。'
  }
}

export function pairedTTest(before: number[], after: number[]): TestResult | null {
  const n = Math.min(before.length, after.length)
  if (n < 2) return null
  const diffs: number[] = []
  for (let i = 0; i < n; i++) diffs.push(after[i] - before[i])
  const m = mean(diffs)
  const s = sd(diffs)
  if (!s) return null
  const t = m / (s / Math.sqrt(n))
  const df = n - 1
  const p = tTwoSidedP(t, df)
  const dz = m / s
  return {
    label: '配对样本 t 检验',
    statistic: t,
    df,
    p,
    effectSize: dz,
    effectLabel: `Cohen's dz = ${dz.toFixed(2)}（${effectLabel(dz)}）`,
    method: 'Paired t-test',
    significant: p < 0.05,
    note: `配对差值均值 = ${m.toFixed(3)}，基于 ${n} 对完整观测。`
  }
}

export function oneWayAnova(groups: number[][]): TestResult | null {
  const valid = groups.filter((g) => g.length >= 2)
  if (valid.length < 2) return null
  const all = valid.flat()
  const grand = mean(all)
  const k = valid.length
  const n = all.length
  const ssBetween = valid.reduce((s, g) => s + g.length * (mean(g) - grand) ** 2, 0)
  const ssWithin = valid.reduce((s, g) => s + g.reduce((ss, v) => ss + (v - mean(g)) ** 2, 0), 0)
  const df1 = k - 1
  const df2 = n - k
  if (df2 <= 0 || !ssWithin) return null
  const f = ssBetween / df1 / (ssWithin / df2)
  const p = fPValue(f, df1, df2)
  const eta2 = ssBetween / (ssBetween + ssWithin)
  return {
    label: '单因素方差分析（One-way ANOVA）',
    statistic: f,
    df: `${df1}, ${df2}`,
    p,
    effectSize: eta2,
    effectLabel: `η² = ${eta2.toFixed(3)}`,
    method: 'One-way ANOVA',
    significant: p < 0.05,
    note: '未进行事后多重比较；若显著，可在方法部分预设并报告校正后的两两比较。'
  }
}

export function groupSummary(name: string, values: number[]): GroupSummary {
  return { name, n: values.length, mean: mean(values), sd: values.length > 1 ? sd(values) : 0 }
}

export function groupCompare(
  rows: DataRow[],
  groupKey: string,
  valueKey: string,
  paired = false
): { groups: GroupSummary[]; tests: TestResult[]; warnings: string[] } {
  const warnings: string[] = []
  const labels = Array.from(
    new Set(
      rows
        .map((r) => r[groupKey])
        .filter((v): v is string | number | boolean => v !== null && v !== undefined && v !== '')
        .map((v) => String(v))
    )
  )
  if (labels.length < 2) {
    return { groups: [], tests: [], warnings: ['分组变量至少需要两个非空水平。'] }
  }
  const groups = labels.map((label) => {
    const values = rows
      .filter((r) => String(r[groupKey] ?? '') === label)
      .map((r) => toNumeric(r[valueKey]))
      .filter((v): v is number => v !== null)
    return { label, values }
  })
  const summaries = groups.map((g) => groupSummary(g.label, g.values))
  const tests: TestResult[] = []
  if (paired && groups.length === 2) {
    const minN = Math.min(groups[0].values.length, groups[1].values.length)
    const t = pairedTTest(groups[0].values.slice(0, minN), groups[1].values.slice(0, minN))
    if (t) tests.push(t)
  } else if (groups.length === 2) {
    const t = welchTTest(groups[0].values, groups[1].values)
    if (t) tests.push(t)
    else warnings.push('每组至少需要 2 个有效数值才能进行 t 检验。')
  } else {
    const test = oneWayAnova(groups.map((g) => g.values))
    if (test) tests.push(test)
    else warnings.push('每组至少需要 2 个有效数值才能进行方差分析。')
  }
  for (const g of groups) {
    if (g.values.length < 3) warnings.push(`组“${g.label}”只有 ${g.values.length} 个有效观测，解释需谨慎。`)
  }
  return { groups: summaries, tests, warnings }
}

function rank(values: number[]): number[] {
  const indexed = values.map((v, i) => ({ v, i })).sort((a, b) => a.v - b.v)
  const ranks = new Array(values.length).fill(0)
  let i = 0
  while (i < indexed.length) {
    let j = i
    while (j + 1 < indexed.length && indexed[j + 1].v === indexed[i].v) j++
    const avg = (i + j) / 2 + 1
    for (let k = i; k <= j; k++) ranks[indexed[k].i] = avg
    i = j + 1
  }
  return ranks
}

export function correlation(
  x: number[],
  y: number[],
  method: 'pearson' | 'spearman' = 'pearson'
): { r: number; p: number; n: number } {
  const n = Math.min(x.length, y.length)
  if (n < 3) return { r: NaN, p: NaN, n }
  const xx = method === 'spearman' ? rank(x.slice(0, n)) : x.slice(0, n)
  const yy = method === 'spearman' ? rank(y.slice(0, n)) : y.slice(0, n)
  const mx = mean(xx)
  const my = mean(yy)
  let num = 0
  let dx = 0
  let dy = 0
  for (let i = 0; i < n; i++) {
    num += (xx[i] - mx) * (yy[i] - my)
    dx += (xx[i] - mx) ** 2
    dy += (yy[i] - my) ** 2
  }
  if (!dx || !dy) return { r: NaN, p: NaN, n }
  const r = num / Math.sqrt(dx * dy)
  const t = r * Math.sqrt((n - 2) / Math.max(1e-12, 1 - r * r))
  const p = tTwoSidedP(t, n - 2)
  return { r, p, n }
}

export function correlationMatrix(
  rows: DataRow[],
  keys: { key: string; name: string }[],
  method: 'pearson' | 'spearman' = 'pearson'
): { pairs: CorrelationPair[]; warnings: string[] } {
  const pairs: CorrelationPair[] = []
  const warnings: string[] = []
  for (let i = 0; i < keys.length; i++) {
    for (let j = i; j < keys.length; j++) {
      const p = pairsFor(rows, keys[i].key, keys[j].key)
      if (p.length < 3) {
        if (i !== j) warnings.push(`${keys[i].name} 与 ${keys[j].name} 的完整观测不足 3 对。`)
        continue
      }
      const result = correlation(
        p.map((v) => v.x),
        p.map((v) => v.y),
        method
      )
      if (Number.isFinite(result.r)) {
        pairs.push({
          x: keys[i].name,
          y: keys[j].name,
          r: result.r,
          p: result.p,
          n: result.n,
          method
        })
      }
    }
  }
  return { pairs, warnings }
}

export function detectOutliers(
  rows: DataRow[],
  keys: { key: string; name: string }[],
  threshold = 3
): { column: string; row: number; value: number; z: number; direction: 'high' | 'low' }[] {
  const hits: { column: string; row: number; value: number; z: number; direction: 'high' | 'low' }[] = []
  for (const { key, name } of keys) {
    const values = numericValues(rows, key)
    if (values.length < 4) continue
    const m = mean(values)
    const s = sd(values)
    if (!s) continue
    rows.forEach((row, index) => {
      const value = toNumeric(row[key])
      if (value === null) return
      const z = (value - m) / s
      if (Math.abs(z) > threshold) {
        hits.push({ column: name, row: index + 1, value, z, direction: z > 0 ? 'high' : 'low' })
      }
    })
  }
  return hits
}

function invertMatrix(matrix: number[][]): number[][] | null {
  const n = matrix.length
  const aug = matrix.map((row, i) => [...row, ...Array.from({ length: n }, (_, j) => (i === j ? 1 : 0))])
  for (let col = 0; col < n; col++) {
    let pivot = col
    for (let row = col + 1; row < n; row++) {
      if (Math.abs(aug[row][col]) > Math.abs(aug[pivot][col])) pivot = row
    }
    if (Math.abs(aug[pivot][col]) < 1e-12) return null
    if (pivot !== col) [aug[pivot], aug[col]] = [aug[col], aug[pivot]]
    const div = aug[col][col]
    for (let j = 0; j < 2 * n; j++) aug[col][j] /= div
    for (let row = 0; row < n; row++) {
      if (row === col) continue
      const factor = aug[row][col]
      if (!factor) continue
      for (let j = 0; j < 2 * n; j++) aug[row][j] -= factor * aug[col][j]
    }
  }
  return aug.map((row) => row.slice(n))
}

export function linearRegression(
  rows: DataRow[],
  yKey: string,
  xKeys: string[]
): { result: AnalysisResults['regression']; warnings: string[] } {
  const complete = rows.filter(
    (row) => toNumeric(row[yKey]) !== null && xKeys.every((key) => toNumeric(row[key]) !== null)
  )
  const warnings: string[] = []
  const n = complete.length
  const k = xKeys.length
  if (k === 0) return { result: undefined, warnings: ['至少选择一个预测变量。'] }
  if (n <= k + 1) return { result: undefined, warnings: ['完整观测数不足以估计回归模型（需要大于预测变量数 + 1）。'] }
  const p = k + 1
  const X: number[][] = complete.map((row) => [1, ...xKeys.map((key) => toNumeric(row[key]) as number)])
  const y = complete.map((row) => toNumeric(row[yKey]) as number)
  const Xt = X[0].map((_, j) => X.map((row) => row[j]))
  const XtX = Xt.map((row) => X[0].map((_, j) => row.reduce((s, v, i) => s + v * X[i][j], 0)))
  const Xty = Xt.map((row) => row.reduce((s, v, i) => s + v * y[i], 0))
  const inv = invertMatrix(XtX)
  if (!inv) return { result: undefined, warnings: ['预测变量存在完全共线性，矩阵不可逆。请移除冗余变量。'] }
  const beta = inv.map((row) => row.reduce((s, v, j) => s + v * Xty[j], 0))
  const fitted = X.map((row) => row.reduce((s, v, j) => s + v * beta[j], 0))
  const residuals = y.map((v, i) => v - fitted[i])
  const yMean = mean(y)
  const sse = residuals.reduce((s, r) => s + r * r, 0)
  const sst = y.reduce((s, v) => s + (v - yMean) ** 2, 0)
  const mse = sse / (n - p)
  const r2 = sst ? 1 - sse / sst : NaN
  const adjustedR2 = Number.isFinite(r2) ? 1 - ((1 - r2) * (n - 1)) / (n - p) : NaN
  const f = k && mse ? ((sst - sse) / k) / mse : NaN
  const coefficients: RegressionCoefficient[] = beta.map((estimate, j) => {
    const se = Math.sqrt(Math.max(0, mse * inv[j][j]))
    const t = se ? estimate / se : NaN
    return {
      term: j === 0 ? '截距' : xKeys[j - 1],
      estimate,
      se,
      t,
      p: tTwoSidedP(t, n - p)
    }
  })
  if (Math.abs(r2) < 0.02) warnings.push('模型解释力很低（R² < .02），线性关系可能不足以描述数据。')
  return {
    result: {
      r2,
      adjustedR2,
      f,
      p: fPValue(f, k, n - p),
      n,
      coefficients
    },
    warnings
  }
}

export function buildAnalysisResults(
  rows: DataRow[],
  columns: { key: string; name: string; type: string }[]
): AnalysisResults {
  const numericCols = columns.filter((c) => c.type === 'number')
  const descriptors = numericCols.map((c) => describeColumn(c.key, c.name, rows))
  const outliers = detectOutliers(rows, numericCols)
  return {
    descriptors,
    outliers,
    warnings: numericCols.length ? [] : ['数据中没有识别到数值列；请检查列类型或导入格式。']
  }
}

/* ---------- sample size ---------- */

export function sampleSizeTwoMeans(effectSize: number, alpha = 0.05, power = 0.8): number {
  if (effectSize <= 0) return NaN
  const zAlpha = normalInv(1 - alpha / 2)
  const zBeta = normalInv(power)
  return Math.ceil(2 * ((zAlpha + zBeta) / effectSize) ** 2)
}

export function sampleSizePaired(effectSize: number, alpha = 0.05, power = 0.8): number {
  if (effectSize <= 0) return NaN
  return Math.ceil(((normalInv(1 - alpha / 2) + normalInv(power)) / effectSize) ** 2)
}

export function sampleSizeCorrelation(r: number, alpha = 0.05, power = 0.8): number {
  if (r <= 0 || r >= 1) return NaN
  const zr = 0.5 * Math.log((1 + r) / (1 - r))
  return Math.ceil(((normalInv(1 - alpha / 2) + normalInv(power)) / zr) ** 2 + 3)
}

export function powerForTwoMeans(nPerGroup: number, effectSize: number, alpha = 0.05): number {
  if (nPerGroup <= 1 || effectSize <= 0) return NaN
  const ncp = effectSize * Math.sqrt(nPerGroup / 2)
  const z = ncp - normalInv(1 - alpha / 2)
  // Normal approximation to power.
  return normalCdf(z)
}

function normalCdf(x: number): number {
  // Abramowitz-Stegun approximation.
  const t = 1 / (1 + 0.2316419 * Math.abs(x))
  const d = 0.3989423 * Math.exp((-x * x) / 2)
  const prob =
    d * t * (0.3193815 + t * (-0.3565638 + t * (1.781478 + t * (-1.821256 + t * 1.330274))))
  return x >= 0 ? 1 - prob : prob
}

export function buildDescriptiveSummary(descriptors: Descriptor[]): string {
  if (!descriptors.length) return ''
  const lines = descriptors.map(
    (d) =>
      `${d.name}: M = ${d.mean?.toFixed(2) ?? '—'}, SD = ${d.sd?.toFixed(2) ?? '—'}, n = ${d.n}, 缺失 = ${d.missing}`
  )
  return lines.join('\n')
}
