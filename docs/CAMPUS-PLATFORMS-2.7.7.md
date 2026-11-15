# 校园文献平台：内置检索地址与可用性检查（2.7.7）

日期：2026-11-15  
范围：`src/shared/sources.ts` 的 30 个 `CAMPUS_DATABASES` 与 `campusSearchEntryUrl` / `buildCampusSearchUrl`。

## 结论

- **30/30 都有内置 `searchUrl`**，不再有空地址或只靠首页。
- **17 个是查询型地址**，含 `{q}`，可直接由 `campus.search` / 文献雷达构造检索 URL。
- **13 个是入口型地址**，打开平台自己的检索页；没有 `{q}` 的平台在界面上标为「手动进入」，不伪装成自动检索。
- **直连可用性（不带登录态）**：14 个页面可达，5 个跳登录/安全验证，8 个被 403/418/Cloudflare/本地地址拦截，3 个空页或反爬。
- 直连结果**不能替代**校园 WebVPN 登录态。2.7.5 用真实测试账号逐项打开图书馆「数字资源」时得到 25 可用 / 2 需登录 / 3 拦截；本轮没有保留账号、密码、Cookie 或 token，因此没有把 2.7.5 的结果冒充成 2.7.7 的登录态结果。

## 30 个平台

| # | 平台 | 类型 | 检索地址 | 无登录直连 |
|---|---|---|---|---|
| 1 | Web of Science | 入口 | `https://www.webofscience.com/wos/woscc/basic-search` | 登录（Clarivate） |
| 2 | ScienceDirect | 查询 | `https://www.sciencedirect.com/search?qs={q}` | 403（公网反爬） |
| 3 | SciFinder | 入口 | `https://scifinder-n.cas.org/search` | 登录（CAS SSO） |
| 4 | WILEY | 查询 | `https://onlinelibrary.wiley.com/action/doSearch?AllField={q}` | Cloudflare「请稍候」 |
| 5 | ACS | 查询 | `https://pubs.acs.org/action/doSearch?AllField={q}` | Cloudflare「请稍候」 |
| 6 | RSC | 查询 | `https://pubs.rsc.org/en/results?searchtext={q}` | Cloudflare「请稍候」 |
| 7 | IEEE Electronic Library (IEL) | 查询 | `https://ieeexplore.ieee.org/search/searchresult.jsp?queryText={q}` | 418（公网反爬） |
| 8 | 国道博硕论文库 DDS | 查询 | `https://dds.guodao.cn/result?fast={q}` | 可达 |
| 9 | Metel 国道教学资源库 | 查询 | `https://www.metel.cn/search/fast/course?complex={q}` | 可达 |
| 10 | 外文电子图书 | 入口 | `http://211.87.158.73/` | 本地地址被浏览器拦截 |
| 11 | 优秀传统文化视频库 | 查询 | `https://www.hnhzjcm.com/huazhijie_pc/#/searchResult/{q}` | 可达 |
| 12 | 研知科研支持数据库 | 查询 | `https://yanzhi.kingbooks.com.cn/paper/zs.py?k=TI%3A{q}&co=0&zh=&m=1` | 可达 |
| 13 | CNKI 中国知网 | 查询 | `https://kns.cnki.net/kns8s/defaultresult/index?kw={q}&korder=SU` | 安全验证 |
| 14 | 国研网 | 入口 | `https://www.drcnet.com.cn/` | 可达 |
| 15 | 高校财经数据库 | 入口 | `http://www.bjinfobank.com/indexShow.do?method=index` | 本地地址被浏览器拦截 |
| 16 | 北大法宝 | 入口 | `https://www.pkulaw.com/` | 访问安全验证 |
| 17 | 维普期刊 | 查询 | `https://qikan.cqvip.com/Qikan/Search/Index?key={q}` | 412（空页） |
| 18 | 万方数据 | 查询 | `https://s.wanfangdata.com.cn/paper?q={q}` | 404（公网） |
| 19 | 超星图书 | 查询 | `http://www.sslibrary.com/book/search?sw={q}&Field=1` | 跳登录 |
| 20 | 方正图书 | 入口 | `http://211.87.158.70/Usp` | 本地地址被浏览器拦截 |
| 21 | 知心心理资源平台 | 入口 | `https://zxpsy.net/` | 可达 |
| 22 | 智博（外文学术·科研服务）平台 | 入口 | `https://library.qust.edu.cn/info/1041/3320.htm` | 可达（公告/入口页） |
| 23 | 掌阅精选数字图书馆 | 入口 | `https://se.zhangyue.com/channel/index?appId=da19d331` | 可达 |
| 24 | 京东读书专业版 | 查询 | `https://m-tob.jd.com/search_dosearch?serch={q}` | 可达 |
| 25 | 书香中国 | 入口 | `https://sxqust.chineseall.cn/` | 可达（回首页） |
| 26 | QQ阅读 | 查询 | `https://jinghecx.com/responsive/list?keyword={q}` | 可达 |
| 27 | 化学工业出版社电子图书馆 | 入口 | `https://www.cipread.cn/#/classify` | 可达 |
| 28 | 电子工业出版社（知阅）在线电子书 | 查询 | `https://www.zhiyuebook.com/result?k={q}&type=keyword` | 可达 |
| 29 | 懒人听书线上资源 | 入口 | `https://library2.lrts.me/lrts/home?org=qusttsg` | 可达 |
| 30 | 软件通 | 查询 | `https://rjt.softtone.cn/index/search/{q}` | 跳 `valid.html`（反爬） |

## 说明

- 「可达」不等于全文可用：只说明该检索页在当前网络下能打开。全文权限仍取决于学校订阅、数据库许可与登录态。
- 需要登录/被拦截的平台，正确路径是先打开校园通道，从学校图书馆「数字资源」进入；SciArk 不绕过访问控制。
- 2.7.7 修复了模板只替换第一个 `{q}` 的问题；含多个占位符的模板现在会全部替换，并同步替换 `{limit}`。
- 检查脚本只读取公开页面，不写入账号、密码、Cookie 或 WebVPN token；结果文件保留在本地 `.research`，不进入安装包。
