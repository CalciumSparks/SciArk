import { describe, expect, it } from 'vitest'
import { detectImportFormat, extractDois, parseBibtex, parseEndNote, parseImportText, parseRis } from '../src/shared/importers'

const RIS = `TY  - JOUR
TI  - Sleep restriction and inhibitory control
AU  - Zhang, Ming
AU  - Li, Hua
JO  - Journal of Example Sleep
PY  - 2024
DO  - 10.1234/example.2024.001
AB  - A test abstract.
UR  - https://example.org/article
ER  -

TY  - JOUR
TI  - A second paper
AU  - Wang, Wei
PY  - 2023
ER  -
`

describe('reference importers', () => {
  it('parses RIS records', () => {
    expect(detectImportFormat(RIS)).toBe('ris')
    const records = parseRis(RIS)
    expect(records).toHaveLength(2)
    expect(records[0].title).toBe('Sleep restriction and inhibitory control')
    expect(records[0].authors).toContain('Zhang, Ming')
    expect(records[0].doi).toBe('10.1234/example.2024.001')
    expect(records[0].year).toBe(2024)
    expect(records[1].title).toBe('A second paper')
  })

  it('parses WOS RIS with bare CR line endings, institutions and citation counts', () => {
    const wos = [
      'TY  - JOUR',
      'TI  - A WOS indexed paper',
      'AU  - Zhang, Ming',
      'AU  - Li, Hua',
      'JO  - Journal of Example',
      'PY  - 2024',
      'DO  - 10.1234/wos.2024.001',
      'C3  - Qingdao University of Science and Technology',
      'C3  - Chinese Academy of Sciences',
      'TC  - 37',
      'AN  - WOS:001234567800001',
      'ER  -'
    ].join('\r')
    const records = parseRis(wos)
    expect(records).toHaveLength(1)
    expect(records[0].title).toBe('A WOS indexed paper')
    expect(records[0].metadata.institutions).toContain('Qingdao University')
    expect(records[0].metadata.citations).toBe(37)
    expect(records[0].citationCount).toBe(37)
    expect(records[0].source).toBe('campus-db-1')
    expect(records[0].tags).toContain('WOS')
    expect(records[0].metadata.accession).toBe('WOS:001234567800001')
  })

  it('reads Times Cited from the N1 line when WOS omits TC/Z9', () => {
    const wos = [
      'TY  - JOUR',
      'TI  - A WOS N1 paper',
      'PY  - 2024',
      'AN  - WOS:009999999900001',
      'N1  - Times Cited in Web of Science Core Collection:  23',
      'N1  - Total Times Cited: 24',
      'ER  -'
    ].join('\r')
    const records = parseRis(wos)
    expect(records[0].citationCount).toBe(23)
    expect(records[0].source).toBe('campus-db-1')
  })

  it('parses BibTeX records including braces and escaped ampersands', () => {
    const bib = `@article{demo2024,
      title = {Sleep {R}estriction and {I}nhibitory {C}ontrol},
      author = {Zhang, Ming and Li, Hua},
      journal = {Journal of Sleep},
      year = {2024},
      doi = {10.1234/example.2024.001},
      abstract = {An abstract with \\& symbols.}
    }`
    const records = parseBibtex(bib)
    expect(records).toHaveLength(1)
    expect(records[0].title).toContain('Sleep Restriction and Inhibitory Control')
    expect(records[0].authors).toEqual(['Zhang, Ming', 'Li, Hua'])
    expect(records[0].abstract).toContain('&')
  })

  it('extracts DOI lists and auto-detects them', () => {
    const text = 'See 10.1000/xyz123 and https://doi.org/10.1016/j.example.2024.01.001.'
    expect(extractDois(text)).toEqual(['10.1000/xyz123', '10.1016/j.example.2024.01.001'])
    expect(detectImportFormat(text)).toBe('doi')
    const parsed = parseImportText(text)
    expect(parsed.dois).toHaveLength(2)
  })

  it('handles malformed input without throwing', () => {
    const parsed = parseImportText('not a citation at all')
    expect(parsed.format).toBe('unknown')
    expect(parsed.warnings.length).toBeGreaterThan(0)
  })

  it('infers CNKI online-first years from urlid and DOI release dates', () => {
    const text = `%0 Journal Article
%A 金贤锐
%T 宽温域钠离子电池铋基负极研究进展
%J 现代化工
%P 1-14
%U https://link.cnki.net/urlid/11.2172.TQ.20261020.1350.002

%0 Journal Article
%A 张焱
%T 原位共沉淀制备共价结合型碳包覆复合材料
%J 复合材料学报
%R 10.13801/j.cnki.fhclxb.20261020.002

%0 Journal Article
%A 无日期
%T 没有发布日期的记录
%J 电池工业
%V 41
%N 5
%P 1276-1287`

    const records = parseEndNote(text)
    expect(records).toHaveLength(3)
    expect(records[0].year).toBe(2026)
    expect(records[1].year).toBe(2026)
    expect(records[1].doi).toBe('10.13801/j.cnki.fhclxb.20261020.002')
    expect(records[2].year).toBeNull()
  })
})
