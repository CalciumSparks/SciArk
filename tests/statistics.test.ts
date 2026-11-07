import { describe, expect, it } from 'vitest'
import {
  correlation,
  fPValue,
  linearRegression,
  oneWayAnova,
  powerForTwoMeans,
  sampleSizeCorrelation,
  sampleSizePaired,
  sampleSizeTwoMeans,
  tTwoSidedP,
  welchTTest
} from '../src/shared/statistics'
import type { DataRow } from '../src/shared/types'

describe('distribution helpers', () => {
  it('computes two-sided t p-values', () => {
    expect(tTwoSidedP(2, 10)).toBeCloseTo(0.073388, 5)
    expect(tTwoSidedP(2.321, 41.4)).toBeCloseTo(0.025287, 5)
    expect(tTwoSidedP(0, 10)).toBeCloseTo(1, 8)
    expect(tTwoSidedP(1.959964, 1000)).toBeCloseTo(0.05027, 4)
  })

  it('computes F distribution tails', () => {
    expect(fPValue(3.0, 2, 30)).toBeCloseTo(0.0649, 3)
    expect(fPValue(1, 1, 1)).toBeCloseTo(0.5, 5)
  })

  it('returns sample sizes consistent with conventional power examples', () => {
    expect(sampleSizeTwoMeans(0.5, 0.05, 0.8)).toBe(63)
    expect(sampleSizeTwoMeans(0.8, 0.05, 0.8)).toBe(25)
    expect(sampleSizePaired(0.5, 0.05, 0.8)).toBe(32)
    expect(sampleSizeCorrelation(0.3, 0.05, 0.8)).toBe(85)
    expect(powerForTwoMeans(64, 0.5, 0.05)).toBeGreaterThan(0.79)
    expect(powerForTwoMeans(64, 0.5, 0.05)).toBeLessThan(0.83)
  })
})

describe('inferential statistics', () => {
  it('runs Welch t test and effect size', () => {
    const result = welchTTest([10, 12, 11, 13, 12], [8, 9, 7, 10, 8])
    expect(result).not.toBeNull()
    expect(result!.statistic).toBeCloseTo(4.4376, 3)
    expect(result!.p).toBeCloseTo(0.002175, 4)
    expect(result!.effectSize).toBeCloseTo(2.81, 1)
  })

  it('runs one-way ANOVA', () => {
    const result = oneWayAnova([
      [1, 2, 3, 4, 5],
      [3, 4, 5, 6, 7],
      [6, 7, 8, 9, 10]
    ])
    expect(result).not.toBeNull()
    expect(result!.statistic).toBeCloseTo(12.6667, 3)
    expect(result!.p).toBeCloseTo(0.00110, 4)
    expect(result!.effectSize).toBeGreaterThan(0.6)
  })

  it('computes Pearson and Spearman correlation with p-value', () => {
    const pearson = correlation([1, 2, 3, 4, 5, 6], [2, 4, 6, 8, 10, 12])
    expect(pearson.r).toBeCloseTo(1, 8)
    expect(pearson.p).toBeLessThan(0.001)
    const spearman = correlation([1, 2, 3, 4, 5, 6], [2, 4, 6, 8, 10, 30], 'spearman')
    expect(spearman.r).toBeCloseTo(1, 8)
  })

  it('fits a linear regression', () => {
    const rows: DataRow[] = [
      { x1: 1, x2: 2, y: 5 },
      { x1: 2, x2: 1, y: 7 },
      { x1: 3, x2: 4, y: 9 },
      { x1: 4, x2: 3, y: 11 },
      { x1: 5, x2: 6, y: 13 },
      { x1: 6, x2: 5, y: 15 }
    ]
    const { result, warnings } = linearRegression(rows, 'y', ['x1'])
    expect(warnings).toEqual([])
    expect(result).toBeDefined()
    expect(result!.r2).toBeCloseTo(1, 5)
    expect(result!.coefficients[1].estimate).toBeCloseTo(2, 5)
    expect(result!.n).toBe(6)
  })
})

