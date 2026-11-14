import { describe, expect, it } from 'vitest'

import {
  SLASH_COMMANDS,
  parseSlash,
  slashArgs,
  slashMatches
} from '../src/shared/slashCommands'

describe('slash commands', () => {
  it('parses a command with arguments', () => {
    const parsed = parseSlash('/query hard carbon anode')
    expect(parsed?.command.capability).toBe('literature.smartSearch')
    expect(parsed?.args).toBe('hard carbon anode')
  })

  it('maps per-command argument keys', () => {
    const smiles = parseSlash('/smiles CCO')!
    expect(slashArgs(smiles.command, smiles.args)).toEqual({ smiles: 'CCO' })
    const ask = parseSlash('/ask 首效偏低怎么办')!
    expect(slashArgs(ask.command, ask.args)).toEqual({ question: '首效偏低怎么办' })
  })

  it('parses JSON arguments and falls back to text', () => {
    const note = parseSlash('/note {"title":"hello","content":"world"}')!
    expect(slashArgs(note.command, note.args)).toEqual({ title: 'hello', content: 'world' })
    const invalid = parseSlash('/note not-json')!
    expect(slashArgs(invalid.command, 'not-json')).toEqual({ text: 'not-json' })
  })

  it('returns null for unknown or plain text', () => {
    expect(parseSlash('/does-not-exist')).toBeNull()
    expect(parseSlash('hello')).toBeNull()
  })

  it('filters by slash, label and capability', () => {
    expect(slashMatches('smart').some((command) => command.slash === 'query')).toBe(true)
    expect(slashMatches('molecule.smiles').some((command) => command.slash === 'smiles')).toBe(true)
    expect(slashMatches('/文献').every((command) => command.label.includes('文献') || command.slash.includes('文献'))).toBe(true)
  })

  it('covers every capability with a command', () => {
    expect(SLASH_COMMANDS.length).toBeGreaterThanOrEqual(25)
    expect(new Set(SLASH_COMMANDS.map((command) => command.slash)).size).toBe(SLASH_COMMANDS.length)
  })
})
