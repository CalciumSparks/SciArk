import { describe, expect, it } from 'vitest'
import type { DatasetColumn } from '../src/shared/types'
import { generatePythonScript, generateRScript, generateSpssSyntax, resolveStatsSpec } from '../src/shared/statsCodegen'

const columns: DatasetColumn[] = [
  { key: 'g', name: '组别', type: 'string', unique: 2, missing: 0 },
  { key: 'score', name: '得分', type: 'number', unique: 40, missing: 2 },
  { key: 'pre', name: '前测', type: 'number', unique: 40, missing: 0 }
]

describe('statistics verification code generation', () => {
  it('resolves dataset keys to readable column names', () => {
    const spec = resolveStatsSpec(columns, { kind: 'group-compare', groupField: 'g', valueField: 'score' })
    expect(spec.groupColumn).toBe('组别')
    expect(spec.valueColumn).toBe('得分')
  })

  it('emits a Welch t-test in Python, R and SPSS', () => {
    const spec = resolveStatsSpec(columns, { kind: 'group-compare', groupField: 'g', valueField: 'score' })
    const python = generatePythonScript(spec)
    expect(python).toContain('ttest_ind')
    expect(python).toContain('equal_var=False')
    expect(python).toContain('"组别"')

    const r = generateRScript(spec)
    expect(r).toContain('t.test')
    expect(r).toContain('var.equal = FALSE')

    const spss = generateSpssSyntax(spec)
    expect(spss).toContain('T-TEST GROUPS=V1')
    expect(spss).toContain('V2')
    expect(spss).toContain("'组别'")
  })

  it('emits OLS and correlation syntax with quoted names', () => {
    const regression = resolveStatsSpec(columns, { kind: 'regression', y: 'score', xs: ['pre'] })
    expect(generatePythonScript(regression)).toContain('sm.OLS')
    expect(generateRScript(regression)).toContain('lm(formula')
    expect(generateSpssSyntax(regression)).toContain('REGRESSION')

    const correlation = resolveStatsSpec(columns, { kind: 'correlation', fields: ['score', 'pre'], method: 'spearman' })
    expect(generatePythonScript(correlation)).toContain('spearmanr')
    expect(generateRScript(correlation)).toContain('cor.test')
    expect(generateRScript(correlation)).toContain('method <- "spearman"')
    expect(generateSpssSyntax(correlation)).toContain('CORRELATIONS')
  })
})
