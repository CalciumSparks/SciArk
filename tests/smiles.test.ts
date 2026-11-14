import { describe, expect, it } from 'vitest'
import { parseSmiles } from '../src/shared/smiles'
import { estimateMolecularFormula } from '../src/shared/molecule'

function formula(smiles: string): string {
  const { molecule, error } = parseSmiles(smiles)
  expect(error).toBeUndefined()
  return estimateMolecularFormula(molecule)
}

describe('SMILES parser', () => {
  it('parses water and adds implicit hydrogens', () => {
    expect(formula('O')).toBe('H2O')
    const { molecule, atomCount, bondCount } = parseSmiles('O')
    expect(atomCount).toBe(3)
    expect(bondCount).toBe(2)
    expect(molecule.metadata?.smiles).toBe('O')
  })

  it('parses ethanol with branches and hydrogens', () => {
    expect(formula('CCO')).toBe('C2H6O')
    expect(parseSmiles('CCO').atomCount).toBe(9)
  })

  it('parses aromatic benzene', () => {
    expect(formula('c1ccccc1')).toBe('C6H6')
    const { bondCount } = parseSmiles('c1ccccc1')
    expect(bondCount).toBe(12) // 6 环键 + 6 C-H
  })

  it('parses charged bracket atoms', () => {
    expect(formula('CC(=O)[O-]')).toBe('C2H3O2')
    const { molecule } = parseSmiles('CC(=O)[O-]')
    expect(molecule.charge).toBe(-1)
  })

  it('parses aspirin', () => {
    expect(formula('CC(=O)Oc1ccccc1C(=O)O')).toBe('C9H8O4')
  })

  it('parses ring closures with %nn', () => {
    expect(formula('C%12CCCCC%12')).toBe('C6H12')
  })

  it('reports malformed input without throwing', () => {
    const { molecule, error } = parseSmiles('C(((')
    expect(error).toBeTruthy()
    expect(molecule.atoms).toHaveLength(0)
    expect(molecule.metadata?.error).toBeTruthy()
  })
})
