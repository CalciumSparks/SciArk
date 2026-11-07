import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { decodeTextBytes } from '../src/shared/encoding'
import { parseImportText } from '../src/shared/importers'

describe('encoding fallback', () => {
  it('keeps UTF-8 content intact', () => {
    const bytes = new TextEncoder().encode('睡眠限制与抑制控制')
    expect(decodeTextBytes(bytes)).toBe('睡眠限制与抑制控制')
  })

  it('decodes a real GB18030 citation export', () => {
    const path = resolve(process.cwd(), 'tests/fixtures/cnki-gb18030.ris')
    const text = decodeTextBytes(readFileSync(path))
    expect(text).toContain('睡眠限制')
    expect(text).toContain('心理学报')
    const parsed = parseImportText(text)
    expect(parsed.format).toBe('ris')
    expect(parsed.records).toHaveLength(1)
    expect(parsed.records[0].doi).toBe('10.9999/sciark.test.2024.001')
  })
})
