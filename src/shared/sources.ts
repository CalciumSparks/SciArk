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
  /** Campus-subscription channel; requires an authenticated campus session. */
  campus?: boolean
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
  },
  {
    id: 'google-scholar',
    name: 'Google Scholar',
    shortName: 'Scholar',
    description: '跨出版商与机构库的广泛检索；可能触发人机验证，结果需逐条核对。',
    domain: '多学科',
    access: 'metadata',
    requiresKey: false,
    homepage: 'https://scholar.google.com/',
    coverage: '全球学术网页索引',
    defaultEnabled: false
  },
  {
    id: 'google-research',
    name: 'Google Research',
    shortName: 'GResearch',
    description: 'Google Research 的论文集合；通过开放学术图谱索引检索其机构成果。',
    domain: '计算机 / 交叉学科',
    access: 'metadata',
    requiresKey: false,
    homepage: 'https://research.google/pubs/',
    coverage: 'Google 研究论文',
    defaultEnabled: false
  },
  {
    id: 'campus-cnki',
    campus: true,
    name: '校园 · 知网',
    shortName: '校园 CNKI',
    description: '使用校园登录会话在隐藏浏览器中检索知网，由 AI 提取当前页可见题录；需先在校园通道登录。',
    domain: '中文文献 / 多学科',
    access: 'metadata',
    requiresKey: false,
    homepage: 'https://www.cnki.net/',
    coverage: '知网公开检索结果',
    defaultEnabled: false
  },
  {
    id: 'campus-wanfang',
    campus: true,
    name: '校园 · 万方',
    shortName: '校园 万方',
    description: '使用校园登录会话在隐藏浏览器中检索万方，由 AI 提取当前页可见题录；需先在校园通道登录。',
    domain: '中文文献 / 多学科',
    access: 'metadata',
    requiresKey: false,
    homepage: 'https://www.wanfangdata.com.cn/',
    coverage: '万方公开检索结果',
    defaultEnabled: false
  },
  {
    id: 'campus-scholar',
    campus: true,
    name: '校园 · Google Scholar',
    shortName: '校园 Scholar',
    description: '复用校园浏览器的 Google 登录/验证会话检索 Scholar，降低人机验证概率。',
    domain: '多学科',
    access: 'metadata',
    requiresKey: false,
    homepage: 'https://scholar.google.com/',
    coverage: '全球学术网页索引',
    defaultEnabled: false
  }
]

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

export type CampusDatabaseCategory = 'foreign' | 'chinese' | 'trial'

export interface CampusDatabase {
  name: string
  category: CampusDatabaseCategory
  url: string
  /** Public search URL template; `{q}` is replaced with the encoded query. */
  searchUrl?: string
  /**
   * Lower-case phrases used to recognise a database page that is already open
   * in the campus window. WebVPN URLs hide the target host, so titles matter.
   */
  pagePatterns?: string[]
  note?: string
}

/** School-subscribed channels shown in the campus console. Access still depends on the school licence. */
export const CAMPUS_DATABASES: CampusDatabase[] = [
  {
    name: 'Web of Science',
    category: 'foreign',
    url: 'http://webofscience.clarivate.cn/',
    searchUrl: 'https://www.webofscience.com/wos/woscc/basic-search',
    pagePatterns: ['web of science', 'webofscience', 'clarivate'],
    note: '检索入口需机构登录；输入关键词后可在当前校园窗口读取结果。'
  },
  {
    name: 'ScienceDirect',
    category: 'foreign',
    url: 'https://www.sciencedirect.com/',
    searchUrl: 'https://www.sciencedirect.com/search?qs={q}',
    pagePatterns: ['sciencedirect']
  },
  {
    name: 'SciFinder',
    category: 'foreign',
    url: 'https://scifinder-n.cas.org/',
    searchUrl: 'https://scifinder-n.cas.org/search',
    pagePatterns: ['scifinder'],
    note: '需 CAS 机构账号登录；多会话会触发 Session Update。'
  },
  {
    name: 'WILEY',
    category: 'foreign',
    url: 'https://onlinelibrary.wiley.com/',
    searchUrl: 'https://onlinelibrary.wiley.com/action/doSearch?AllField={q}',
    pagePatterns: ['wiley online library', 'onlinelibrary.wiley', 'wiley']
  },
  {
    name: 'ACS',
    category: 'foreign',
    url: 'https://pubs.acs.org/',
    searchUrl: 'https://pubs.acs.org/action/doSearch?AllField={q}',
    pagePatterns: ['acs publications', 'pubs.acs.org']
  },
  {
    name: 'RSC',
    category: 'foreign',
    url: 'https://pubs.rsc.org/',
    searchUrl: 'https://pubs.rsc.org/en/results?searchtext={q}',
    pagePatterns: ['rsc publishing', 'pubs.rsc.org'],
    note: '自动化访问可能触发 Cloudflare 安全验证，请在校园窗口中人工完成验证。'
  },
  {
    name: 'IEEE Electronic Library (IEL)',
    category: 'foreign',
    url: 'https://ieeexplore.ieee.org/',
    searchUrl: 'https://ieeexplore.ieee.org/search/searchresult.jsp?queryText={q}',
    pagePatterns: ['ieee xplore', 'ieeexplore'],
    note: '自动化连续访问可能触发 IEEE 限流，请人工打开校园窗口。'
  },
  {
    name: '国道博硕论文库 DDS',
    category: 'foreign',
    url: 'http://www.oadds.cn/',
    searchUrl: 'https://dds.guodao.cn/result?fast={q}',
    pagePatterns: ['国道博硕', 'oadds', 'dds.guodao']
  },
  {
    name: 'Metel 国道教学资源库',
    category: 'foreign',
    url: 'http://www.metel.cn/',
    searchUrl: 'https://www.metel.cn/search/fast/course?complex={q}',
    pagePatterns: ['metel', '国道教学']
  },
  {
    name: '外文电子图书',
    category: 'foreign',
    url: 'http://211.87.158.73/',
    searchUrl: 'http://211.87.158.73/',
    pagePatterns: ['外文电子图书', '211.87.158.73'],
    note: '校园网内地址；WebVPN 直连可能失败，请从图书馆门户进入。'
  },
  {
    name: '优秀传统文化视频库',
    category: 'chinese',
    url: 'https://www.hnhzjcm.com/huazhijie_pc/#/',
    searchUrl: 'https://www.hnhzjcm.com/huazhijie_pc/#/searchResult/{q}',
    pagePatterns: ['优秀传统文化', 'hnhzjcm']
  },
  {
    name: '研知科研支持数据库',
    category: 'chinese',
    url: 'https://yanzhi.kingbooks.com.cn/index.py',
    searchUrl: 'https://yanzhi.kingbooks.com.cn/paper/zs.py?k=TI%3A{q}&co=0&zh=&m=1',
    pagePatterns: ['研知', 'kingbooks']
  },
  {
    name: 'CNKI 中国知网',
    category: 'chinese',
    url: 'https://www.cnki.net/',
    searchUrl: 'https://kns.cnki.net/kns8s/defaultresult/index?kw={q}&korder=SU',
    pagePatterns: ['中国知网', '知网', 'cnki']
  },
  {
    name: '国研网',
    category: 'chinese',
    url: 'http://www.drcnet.com.cn/',
    searchUrl: 'https://www.drcnet.com.cn/',
    pagePatterns: ['国研网', 'drcnet'],
    note: '检索在首页表单内提交；打开后输入关键词检索。'
  },
  {
    name: '高校财经数据库',
    category: 'chinese',
    url: 'http://www.bjinfobank.com/indexShow.do?method=index',
    searchUrl: 'http://www.bjinfobank.com/indexShow.do?method=index',
    pagePatterns: ['高校财经', 'bjinfobank'],
    note: '仅校园网访问；检索在站内表单完成。'
  },
  {
    name: '北大法宝',
    category: 'chinese',
    url: 'https://www.pkulaw.com/',
    searchUrl: 'https://www.pkulaw.com/',
    pagePatterns: ['北大法宝', 'pkulaw'],
    note: '可能触发访问安全验证；请在校园窗口人工完成。'
  },
  {
    name: '维普期刊',
    category: 'chinese',
    url: 'https://qikan.cqvip.com/',
    searchUrl: 'https://qikan.cqvip.com/Qikan/Search/Index?key={q}',
    pagePatterns: ['维普', 'cqvip']
  },
  {
    name: '万方数据',
    category: 'chinese',
    url: 'http://211.87.158.7/',
    searchUrl: 'https://s.wanfangdata.com.cn/paper?q={q}',
    pagePatterns: ['万方', 'wanfangdata'],
    note: '校园镜像地址；公网检索模板可能需机构登录。'
  },
  {
    name: '超星图书',
    category: 'chinese',
    url: 'http://www.sslibrary.com/',
    searchUrl: 'http://www.sslibrary.com/book/search?sw={q}&Field=1',
    pagePatterns: ['超星', '汇雅', 'sslibrary']
  },
  {
    name: '方正图书',
    category: 'chinese',
    url: 'http://211.87.158.70/Usp',
    searchUrl: 'http://211.87.158.70/Usp',
    pagePatterns: ['方正', 'apabi'],
    note: 'Apabi 登录页；自动化访问会跳转机构登录。'
  },
  {
    name: '知心心理资源平台',
    category: 'trial',
    url: 'https://zxpsy.net/',
    searchUrl: 'https://zxpsy.net/',
    pagePatterns: ['知心', 'zxpsy'],
    note: '检索在首页表单提交；结果页由脚本渲染。'
  },
  {
    name: '智博（外文学术·科研服务）平台',
    category: 'trial',
    url: 'https://library.qust.edu.cn/info/1041/3320.htm',
    searchUrl: 'https://library.qust.edu.cn/info/1041/3320.htm',
    pagePatterns: ['智博', 'zbscholar', '1041/3320'],
    note: '图书馆试用公告页；平台入口 en.zbscholar.net / zbscholar.cn，需人工进入。'
  },
  {
    name: '掌阅精选数字图书馆',
    category: 'trial',
    url: 'https://se.zhangyue.com/channel/index?appId=da19d331',
    searchUrl: 'https://se.zhangyue.com/channel/index?appId=da19d331',
    pagePatterns: ['掌阅', 'zhangyue'],
    note: '机构入口页；检索需登录机构账号。'
  },
  {
    name: '京东读书专业版',
    category: 'trial',
    url: 'https://m-tob.jd.com/',
    searchUrl: 'https://m-tob.jd.com/search_dosearch?serch={q}',
    pagePatterns: ['京东读书', 'm-tob.jd.com']
  },
  {
    name: '书香中国',
    category: 'trial',
    url: 'http://sxqust.chineseall.cn/',
    searchUrl: 'https://sxqust.chineseall.cn/search/keyword',
    pagePatterns: ['书香中国', 'chineseall'],
    note: '机构搜索页；关键词由站内表单提交。'
  },
  {
    name: 'QQ阅读',
    category: 'trial',
    url: 'https://jinghecx.com/responsive/?org=qusttsg',
    searchUrl: 'https://jinghecx.com/responsive/list?keyword={q}',
    pagePatterns: ['qq阅读', 'jinghecx']
  },
  {
    name: '化学工业出版社电子图书馆',
    category: 'trial',
    url: 'https://www.cipread.cn/#/index',
    searchUrl: 'https://www.cipread.cn/#/classify',
    pagePatterns: ['化学工业出版社', 'cipread'],
    note: '检索页由前端路由控制；打开后输入关键词检索。'
  },
  {
    name: '电子工业出版社（知阅）在线电子书',
    category: 'trial',
    url: 'https://www.zhiyuebook.com/',
    searchUrl: 'https://www.zhiyuebook.com/result?k={q}&type=keyword',
    pagePatterns: ['电子工业出版社', '知阅', 'zhiyuebook']
  },
  {
    name: '懒人听书线上资源',
    category: 'trial',
    url: 'https://library2.lrts.me/lrts/home?org=qusttsg',
    searchUrl: 'https://library2.lrts.me/lrts/home?org=qusttsg',
    pagePatterns: ['懒人听书', 'lrts.me'],
    note: '检索在首页搜索框内提交。'
  },
  {
    name: '软件通',
    category: 'trial',
    url: 'https://rjt.softtone.cn/index',
    searchUrl: 'https://rjt.softtone.cn/index/search/{q}',
    pagePatterns: ['软件通', 'softtone']
  }
]

export const CAMPUS_CATEGORY_LABEL: Record<CampusDatabaseCategory, string> = {
  foreign: '外文数据库',
  chinese: '中文数据库',
  trial: '试用数据库'
}

/** Stable id for a campus database card. The index is part of the public source id. */
export function campusDatabaseSourceId(index: number): LiteratureSourceId {
  return `campus-db-${index + 1}` as LiteratureSourceId
}

/**
 * Every subscribed database is also a first-class literature source. Only the
 * channels below have a public search endpoint; the rest return an explicit
 * "open the campus portal" warning instead of fabricated records.
 */
export const CAMPUS_LITERATURE_SOURCES: SourceMeta[] = CAMPUS_DATABASES.map((database, index) => ({
  id: campusDatabaseSourceId(index),
  name: `校园 · ${database.name}`,
  shortName: database.name.length > 12 ? `${database.name.slice(0, 11)}…` : database.name,
  description: `使用校园登录会话检索 ${database.name}；该库可能需要从学校数据库门户进入。`,
  domain: CAMPUS_CATEGORY_LABEL[database.category],
  access: 'metadata',
  requiresKey: false,
  homepage: database.url || 'https://www.cnki.net/',
  coverage: '校园订阅资源',
  defaultEnabled: false,
  campus: true
}))

LITERATURE_SOURCES.push(...CAMPUS_LITERATURE_SOURCES)

export const SOURCE_BY_ID = Object.fromEntries(LITERATURE_SOURCES.map((s) => [s.id, s])) as Partial<
  Record<LiteratureSourceId, SourceMeta>
>

