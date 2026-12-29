# 校园平台校准与夹具说明

本文记录 `platforms/shared/campus-page.js`（`sciark-campus-page@1`）的 31 个适配器、
`platforms/shared/campus-fixtures/*.html` 夹具与 `scripts/campus-fixtures.mjs` 的检查方式。
桥接脚本是唯一来源，**Windows (Tauri 2)** 通过 `sciark-campus-core` 的 `include_str!` 编译期内嵌，
**Android** 使用 `platforms/android/app/src/main/assets/campus-page.js`；两份副本必须逐字节一致
（CI 的 `diff -q` 与检查脚本都会校验）。

## 如何运行

```bash
node scripts/campus-fixtures.mjs
```

脚本零外部依赖，只需要 Node（CI 的 `ubuntu-latest` 与本地 Node 26 均可运行）；
失败时逐条打印 ✗ 并以非零退出码结束。检查内容：

- **31 个适配器夹具**：按主机名（`https://<host><path>`）加载对应夹具，调用
  `window.sciarkCampus.extract(10)` 与 `probe()`，断言 `extraction === 'dom'`、
  `adapter` 命中预期适配器、恰好 2 条记录、字段集合固定为 7 个
  `{ title, authors, year, venue, doi, abstract, url }`；标题空白压缩、作者去重、
  年份为整数、出处非空且不带卷期页码、DOI 小写且无尾部标点、URL 为绝对 http(s)，
  并验证再次 `normalizeRecord` 幂等。
- **行为夹具**：`login-wall.html`（`probe().loginWall === true`，
  `autoSearch` 返回 `reason: 'login-wall'` 且不触碰表单）、`captcha.html`
  （`reason: 'captcha'`）、`entry-search.html`（平台提示选择器优先于通用启发式，点击提交按钮）、
  `iframe-search.html`（同源 iframe 内检索框）、`no-search-input.html`
  （`reason: 'no-search-input'`）。
- **会话失效文案**：`登录已过期`、`会话超时`、`重新登录`/`请重新登录`、
  `session expired`、`sign in again` 按登录墙处理；已有结果条目时不会误判。
- **WebVPN 代理路由**：代理主机 `wvpn.*` 下靠 DOM 探针、`candidateUrl`、
  `location.pathname/search` 中的原始路径选适配器；都未命中时回退 `generic`。
- **`siteSearchHints`**：30 个数据库平台 + PubMed 的入口页提示选择器（输入框与按钮）
  逐个验证优先于通用启发式生效。
- **资产检查**：两份桥接脚本逐字节一致、LF 换行、`node --check` 语法检查通过，
  夹具数量与 `resources/campus/database-map.json` 的覆盖交叉检查。

## 诚实的边界

这是**基于夹具的合成 DOM 回归测试，不是真实站点的校准**。夹具是按各适配器的
`rows` / `map` / `probe` 选择器手写的理想化 HTML，只能证明：

1. 选择器与适配器代码彼此一致，归一化与去重逻辑按预期工作；
2. 入口页提示、登录墙、验证码、iframe、WebVPN 路由等桥接行为在合成 DOM 上正确。

它**不能**证明真实站点当前的 DOM 结构与夹具相同，也不能证明自动检索在真实页面上
一定成功。真实校园入口常带学校 WebVPN、CARSI/Shibboleth 跳转、动态渲染与登录态，
需要在有授权的真实环境中逐校、逐库人工核对选择器；发现偏差时先更新对应
`*.html` 夹具的 `rows`/`map` 期望，再修正适配器代码并重跑本脚本。

另外，`autoSearch` 只做普通用户会话内的检索：不提交登录表单、不读取密码框或 Cookie、
不绕过验证码；遇到登录墙或验证码如实返回原因。

## 适配器 / 夹具 / 入口方式

入口方式取自 `resources/campus/database-map.json`：`query` 含 `{q}` 的为
`template`（直接用 URL 模板检索），否则为 `entry-only`（先打开入口页再由
`autoSearch` 填写页面检索框）。表中 `index` 为 database-map 序号。

| # | 适配器 id | 夹具 | 主机（路径） | 入口方式 | 查询模板 |
| --- | --- | --- | --- | --- | --- |
| 1 | `webofscience` | `webofscience.html` | `www.webofscience.com/wos/woscc/basic-search` | entry-only | — |
| 2 | `sciencedirect` | `sciencedirect.html` | `www.sciencedirect.com/search` | template | `qs={q}` |
| 3 | `scifinder` | `scifinder.html` | `scifinder-n.cas.org/search` | entry-only | — |
| 4 | `wiley` | `wiley.html` | `onlinelibrary.wiley.com/action/doSearch` | template | `AllField={q}` |
| 5 | `acs` | `acs.html` | `pubs.acs.org/action/doSearch` | template | `AllField={q}` |
| 6 | `rsc` | `rsc.html` | `pubs.rsc.org/en/results` | template | `searchtext={q}` |
| 7 | `ieee` | `ieee.html` | `ieeexplore.ieee.org/search/searchresult.jsp` | template | `queryText={q}` |
| 8 | `guodao-dds` | `guodao-dds.html` | `dds.guodao.cn/result` | template | `fast={q}` |
| 9 | `metel` | `metel.html` | `www.metel.cn/search/fast/course` | template | `complex={q}` |
| 10 | `iresearchbook` | `iresearchbook.html` | `www.iresearchbook.cn/` | entry-only | — |
| 11 | `traditional-culture` | `traditional-culture.html` | `www.hnhzjcm.com/huazhijie_pc` | entry-only | — |
| 12 | `yanzhi` | `yanzhi.html` | `yanzhi.kingbooks.com.cn/paper/zs.py` | template | `k=TI%3A{q}&co=0&zh=&m=1` |
| 13 | `cnki` | `cnki.html` | `kns.cnki.net/kns8s/defaultresult/index` | template | `kw={q}&korder=SU` |
| 14 | `drcnet` | `drcnet.html` | `www.drcnet.com.cn/` | entry-only | — |
| 15 | `bjinfobank` | `bjinfobank.html` | `www.bjinfobank.com/indexShow.do` | entry-only | `method=index`（无 `{q}`） |
| 16 | `pkulaw` | `pkulaw.html` | `www.pkulaw.com/` | entry-only | — |
| 17 | `cqvip` | `cqvip.html` | `qikan.cqvip.com/Qikan/Search/Index` | template | `key={q}` |
| 18 | `wanfang` | `wanfang.html` | `s.wanfangdata.com.cn/paper` | template | `q={q}` |
| 19 | `chaoxing` | `chaoxing.html` | `www.sslibrary.com/book/search` | template | `sw={q}&Field=1` |
| 20 | `apabi` | `apabi.html` | `www.apabi.com/` | entry-only | — |
| 21 | `zhixin-psy` | `zhixin-psy.html` | `zxpsy.net/` | entry-only | — |
| 22 | `zhibo` | `zhibo.html` | `www.zbscholar.cn/` | entry-only | — |
| 23 | `zhangyue` | `zhangyue.html` | `se.zhangyue.com/channel/index` | entry-only | — |
| 24 | `jd-reading` | `jd-reading.html` | `m-tob.jd.com/search_dosearch` | template | `serch={q}` |
| 25 | `chineseall` | `chineseall.html` | `www.chineseall.cn/search/keyword` | entry-only | — |
| 26 | `qq-reading` | `qq-reading.html` | `jinghecx.com/responsive/list` | template | `keyword={q}` |
| 27 | `cipread` | `cipread.html` | `www.cipread.cn/` | entry-only | — |
| 28 | `zhiyuebook` | `zhiyuebook.html` | `www.zhiyuebook.com/result` | template | `k={q}&type=keyword` |
| 29 | `lrts` | `lrts.html` | `www.lrts.me/` | entry-only | — |
| 30 | `zhishi-shijie` | `zhishi-shijie.html` | `zk.libvideo.com/` | entry-only | — |

`resources/campus/database-map.json` 共 30 个数据库条目，全部映射到上表适配器；
第 31 个适配器 `scholar`（Google Scholar，`scholar.google.com`）不在该校内数据库
清单里，但保留适配器与 `scholar.html` 夹具。除 31 个适配器夹具外，
`campus-fixtures/` 另有 5 个行为夹具：`login-wall.html`、`captcha.html`、
`entry-search.html`、`iframe-search.html`、`no-search-input.html`。

## 桥接脚本的增量字段

- `extract(limit, candidateUrl)` 结果新增 `adapter`：命中的适配器 id，未命中为 `"generic"`。
- `probe()` 结果新增 `adapter`（同样为适配器 id 或 `"generic"`）。
- `autoSearch(query)` 结果在原有 `submitted` / `reason` / `selector` 之外附带 `adapter`；
  客户端 JSON 解析忽略未知字段，`version` 保持 `sciark-campus-page@1` 不变。
- 登录墙文本检测扩展为：`请先登录`、`登录后查看`、`会话已过期`、`登录已过期`、
  `会话超时`、`重新登录`、`请重新登录`、`session (has) expired`、`sign in again`（不区分大小写）。
- `siteSearchHints()` 为全部 31 个平台适配器中的数据库平台（含 `scholar`）及 PubMed
  提供入口页输入框/按钮选择器，仅在页面没有直接查询参数时作为 `autoSearch` 的优先提示。
