import type { LiteratureSourceId } from './types'

export interface SourceMeta {
  id: LiteratureSourceId
  name: string
  shortName: string
  description: string
  domain: string
  access: 'full' | 'metadata' | 'hybrid'
  requiresKey: boolean
  keyLabel?: string
  homepage: string
  coverage: string
  defaultEnabled: boolean
}

export const LITERATURE_SOURCES: SourceMeta[] = [
  {
    id: 'crossref',
    name: 'Crossref',
    shortName: 'Crossref',
    description: '全球 DOI 注册库，覆盖几乎所有学科的题录与引用元数据。',
    domain: '多学科',
    access: 'metadata',
    requiresKey: false,
    homepage: 'https://www.crossref.org/',
    coverage: '1.5 亿+ 条 DOI 记录',
    defaultEnabled: true
  },
  {
    id: 'europepmc',
    name: 'Europe PMC',
    shortName: 'EPMC',
    description: '欧洲生命科学开放文献库，包含 PubMed、预印本与开放全文链接。',
    domain: '生命科学 / 医学',
    access: 'hybrid',
    requiresKey: false,
    homepage: 'https://europepmc.org/',
    coverage: '4,000 万+ 摘要，开放全文',
    defaultEnabled: true
  },
  {
    id: 'arxiv',
    name: 'arXiv',
    shortName: 'arXiv',
    description: '物理、数学、计算机、统计等领域的完全开放预印本平台。',
    domain: '数理 / 计算机',
    access: 'full',
    requiresKey: false,
    homepage: 'https://arxiv.org/',
    coverage: '240 万+ 预印本全文',
    defaultEnabled: true
  },
  {
    id: 'pubmed',
    name: 'PubMed',
    shortName: 'PubMed',
    description: '美国国立医学图书馆书目数据库，与 Europe PMC 互补检索。',
    domain: '生物医学',
    access: 'metadata',
    requiresKey: false,
    homepage: 'https://pubmed.ncbi.nlm.nih.gov/',
    coverage: '3,700 万+ 文献题录',
    defaultEnabled: true
  },
  {
    id: 'openalex',
    name: 'OpenAlex',
    shortName: 'OpenAlex',
    description: '开放的全球学术图谱，提供开放获取状态、引用与主题信息。',
    domain: '多学科',
    access: 'metadata',
    requiresKey: false,
    homepage: 'https://openalex.org/',
    coverage: '2.5 亿+ 学术作品',
    defaultEnabled: true
  },
  {
    id: 'doaj',
    name: 'DOAJ',
    shortName: 'DOAJ',
    description: '经质量筛选的完全开放获取期刊索引，文章可免费阅读。',
    domain: '多学科 OA',
    access: 'full',
    requiresKey: false,
    homepage: 'https://doaj.org/',
    coverage: '2 万+ 开放获取期刊',
    defaultEnabled: true
  },
  {
    id: 'semanticscholar',
    name: 'Semantic Scholar',
    shortName: 'S2',
    description: 'AI 辅助的学术检索引擎，提供引用与开放 PDF 信息；共享速率有限。',
    domain: '多学科',
    access: 'metadata',
    requiresKey: false,
    keyLabel: '可选 API Key 提升速率',
    homepage: 'https://www.semanticscholar.org/',
    coverage: '2 亿+ 论文',
    defaultEnabled: false
  }
]

export const SOURCE_BY_ID = Object.fromEntries(LITERATURE_SOURCES.map((s) => [s.id, s])) as Record<
  LiteratureSourceId,
  SourceMeta
>

export interface FreeLibrary {
  name: string
  url: string
  description: string
  kind: 'preprint' | 'fulltext' | 'index' | 'thesis' | 'tool'
  access: 'free' | 'search-free' | 'school'
}

export const FREE_LIBRARIES: FreeLibrary[] = [
  { name: 'arXiv', url: 'https://arxiv.org/', description: '物理、数学、计算机等预印本全文', kind: 'preprint', access: 'free' },
  { name: 'bioRxiv', url: 'https://www.biorxiv.org/', description: '生物学预印本全文', kind: 'preprint', access: 'free' },
  { name: 'medRxiv', url: 'https://www.medrxiv.org/', description: '医学与健康科学预印本全文', kind: 'preprint', access: 'free' },
  { name: 'ChemRxiv', url: 'https://chemrxiv.org/', description: '化学预印本全文', kind: 'preprint', access: 'free' },
  { name: 'SSRN', url: 'https://www.ssrn.com/', description: '社会科学预印本与工作论文', kind: 'preprint', access: 'free' },
  { name: 'PubMed Central', url: 'https://www.ncbi.nlm.nih.gov/pmc/', description: '生物医学开放全文库', kind: 'fulltext', access: 'free' },
  { name: 'CORE', url: 'https://core.ac.uk/', description: '聚合全球机构库的开放获取论文', kind: 'index', access: 'free' },
  { name: 'DOAJ', url: 'https://doaj.org/', description: '开放获取期刊索引', kind: 'index', access: 'free' },
  { name: 'Unpaywall', url: 'https://unpaywall.org/', description: '寻找论文的合法免费版本', kind: 'tool', access: 'free' },
  { name: 'OATD', url: 'https://oatd.org/', description: '全球开放获取学位论文', kind: 'thesis', access: 'free' },
  { name: 'NDLTD', url: 'https://ndltd.org/', description: '学位论文文摘与开放全文链接', kind: 'thesis', access: 'free' },
  { name: 'Google Scholar', url: 'https://scholar.google.com/', description: '广泛检索；全文是否免费取决于来源', kind: 'index', access: 'search-free' },
  { name: '中国知网 CNKI', url: 'https://www.cnki.net/', description: '检索与摘要免费；全文需学校或机构订阅，可通过校园 VPN 访问', kind: 'index', access: 'school' }
]

export const DEFAULT_CAMPUS_URL =
  'https://wvpn.qust.edu.cn/https/77726476706e69737468656265737421fcfe438e2622711e6f1d9ab8d6502720771750/'
