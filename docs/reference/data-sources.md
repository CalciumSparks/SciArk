# 文献来源 / Literature sources

## 默认免费来源

| 来源 | 接入内容 | 全文 | Key | 备注 |
| --- | --- | --- | --- | --- |
| Crossref | 题录、作者、期刊、DOI、引用数、许可链接 | 否 | 无需 | 使用 polite pool email 更稳定 |
| Europe PMC | 题录、摘要、PMC 开放全文链接、预印本 | 部分 OA | 无需 | 生命科学/医学优先 |
| arXiv | 题录、摘要、PDF 链接 | 是 | 无需 | 数理/计算机/统计等预印本 |
| PubMed | 题录、摘要、PMC 链接 | 部分 OA | 无需 | 使用 NCBI E-utilities |
| OpenAlex | 题录、摘要倒排索引、OA 状态、主题 | 链接 | 无需 | 服务偶尔 503，客户端会单源降级 |
| DOAJ | 开放获取期刊文章题录 | 部分 OA | 无需 | 经 DOAJ 收录筛选 |
| Semantic Scholar | 题录、摘要、引用、开放 PDF | 部分 OA | 无需 | 默认开启；共享速率限制严格，429 会显示为单源失败 |
| Google Scholar | 网页题录 | 取决于来源 | 无需 | 公开结果 HTML；遇到人机验证/CAPTCHA 明确提示并停止该源，不绕过、不伪造结果 |
| Google Research | Google 机构论文题录 | 链接 | 无需 | 通过 OpenAlex 机构过滤检索 Google 机构论文，不抓取验证页 |
| 校园订阅来源（30 个） | 校园会话内网页题录 | 取决于学校订阅 | 校园登录 | 需在隔离校园窗口登录；客户端按学校 WebVPN 模板打开入口，19 个带 `{q}` 的源直接加载检索结果，14 个纯入口页通过共享页面桥在站点自己的检索框内提交检索；登录墙/验证码会暂停并交由用户手动完成 |

所有来源都直接由主进程访问，没有 SciArk 代理服务器。

### 全国高校入口库（2.11）

SciArk 内置 `resources/campus/university-wvpn.json`，来自对「WakeUp 唤醒课程表」`base.apk.1`（SHA-256 `D5548A50…1FA00`）内置数据的逆向，并用公开可发现的入口复核：

- 收录 3,278 所学校；835 所有 WebVPN 门户；291 所可预生成 30 个数据库入口（共 8,730 条）；993 所有 CARSI。
- 入口令牌按网瑞达 wengine 方案在本地计算：`token = hex(key) + hex(AES-128-CFB(key, host))`，默认 key `wrdvpnisthebest!`，URL 为 `https://{vpn_host}/https/{token}/{path}`；10 所学校使用自定义密钥。
- 只包含公开可发现的入口元数据，不含账号、密码、Cookie 或会话 token。
- 生成脚本与数据文件都在仓库里：`scripts/import-campus-registry.mjs`、`resources/campus/`。

在「设置 → 校园通道」选择学校后，SciArk 自动填入该校 WebVPN 门户，并为 30 个数据库派生入口；校园检索直接使用派生模板，手动填写的模板优先覆盖。

### 校园网登录与聚合检索

1. 在 Windows「发现」或 Android「发现 → 校园认证」选择学校（或使用工作区中的校园入口）。内核用全国高校入口库的 WebVPN 模板为 30 个数据库派生入口，默认地址来自 `resources/campus/database-map.json`。
2. 点击「校园网登录 / 在应用内登录」，在隔离的 WebView 配置目录中完成学校 SSO/MFA。SciArk 不读取账号、密码、Cookie 或令牌；客户端只记录状态、来源与确认时间（`campus-session.json`）。
3. 在校园源列表中勾选需要的数据库：
   - 带 `{q}` 的 19 个来源（CNKI、万方、ScienceDirect、Wiley、ACS、RSC、IEEE、维普、超星等）直接把 URL 编码后的检索词代入模板并加载结果页；
   - 14 个纯入口来源（Web of Science、SciFinder、国研网、北大法宝、方正图书、知识视界智库系统等）打开入口页后，由共享页面桥 `platforms/shared/campus-page.js` 的 `autoSearch(query)` 填写站点自己的可见检索框并触发其搜索控件；
   - 共享页面桥为全部 30 个订阅数据库及 3 个渠道提供专属适配器与通用结构提取，只读取当前页公开题录；若识别到登录页、验证码或没有检索框，会停止并提示用户手动完成，不绕过访问控制，也不编造记录。`campus.calibration` 列出每个适配器的合成夹具、入口模式与 `calibrated:false`（真实站点仍待核验）；夹具回归见 `platforms/shared/CAMPUS-CALIBRATION.md` 与 `node scripts/campus-fixtures.mjs`。
4. 聚合检索会把免费来源（9 个）与勾选的校园数据库结果合并、按 DOI/题名去重，并展示逐源报告（`rateLimited`、中文处理建议、每个来源去重前后贡献与 `totalUnique`）；Windows 与 Android 的校园窗口都按来源顺序打开，遇到登录/验证码或超时暂停并保留队列，完成手动验证后可点「继续自动检索」从当前来源续跑。每次聚合检索可导出本地 JSON 来源报告（`discover.report.save`）。
5. AI 智能检索由共享内核的 `literature.expand` / `literature.rank` 任务契约生成提示词并做确定性校验：模型把研究问题改写为中英文检索式，聚合结果最多 30 篇候选的标题/摘要参与相关度排序与中文理由分析；模型调用、密钥存储和出站确认留在 Windows/Android 客户端。未配置模型、调用失败或契约校验不通过时明确标记并使用本地关键词回退（同分按来源可信度、年份、开放获取链接确定性排序），并展示 `ai.verify` 的修复建议与候选截断说明，不伪造 AI 结果。

## 其他免费资源（浏览器使用）

以下资源收录在应用帮助与设置中，用户可在系统浏览器或校园窗口中使用：

- bioRxiv / medRxiv / ChemRxiv：预印本。
- SSRN：社会科学工作论文。
- PubMed Central (PMC)：生物医学开放全文。
- CORE：机构库聚合。
- Unpaywall：寻找合法免费版本（本身不存储论文）。
- OATD / NDLTD：开放获取学位论文。

## 需要学校订阅的来源

校园网可访问的来源已纳入 `literature.campusSources` 与客户端的聚合检索（见上文清单：Web of Science、知识视界智库系统、优秀传统文化视频库、ScienceDirect、知心心理资源平台、研知科研支持数据库、SciFinder、CNKI、智博平台、WILEY、掌阅精选、国研网、ACS、京东读书专业版、高校财经数据库、RSC、北大法宝、书香中国、IEEE Electronic Library (IEL)、维普期刊、QQ阅读、万方数据、化学工业出版社电子图书馆、国道博硕论文库--DDS、超星图书、Metel国道教学资源库、电子工业出版社（知阅）在线电子书、外文电子图书、懒人听书线上资源、方正图书）。此外 Scopus、SpringerLink、JSTOR、EBSCO、PQDT 等未内置适配的订阅资源仍可在校园窗口中手动打开。

SciArk 内置全国高校入口库（见上文），可直接选择学校；学校未收录时，也可以在「设置 → 校园通道」手动填写 WebVPN / 图书馆门户地址。无论哪种方式，都是：

1. 打开隔离的校园浏览窗口并显示真实地址。
2. 由你完成学校账号登录（含 SSO/MFA）。
3. 通过站点自己的检索页读取公开题录、手动提取或导出 RIS/EndNote。
4. 回到 SciArk 核验并导入题录，进入后续综述与写作。

不提供：绕过登录、处理验证码、自动下载受限 PDF、抓取校园账号密码或 Cookie。

## 开放获取不是“免费全文”的同义词

- 来源显示 OA 表示其元数据声称存在开放版本，仍可能因版本、许可或服务变更而不同。
- 论文的 **Accepted Manuscript** 可能合法开放，但版本与最终发表版不同。
- 使用 Unpaywall、作者主页、机构库或学校订阅获取合法版本。
- 引用页码应以你实际阅读的版本为准。

## API 礼貌与稳定性

- 请求带 `User-Agent: SciArk/1.0`。
- Crossref / OpenAlex / NCBI 支持联系邮箱时，用户可在设置中填写。
- 免费来源（Crossref、Europe PMC、arXiv、PubMed、OpenAlex、DOAJ、Semantic Scholar、Google Scholar、Google Research）与校园数据库在客户端聚合检索中并行/依次查询，单源报错或人机验证不会阻断其他来源。
- 每个来源有独立超时；错误在检索侧栏显示。
- 单源失败不会导致整体失败。
