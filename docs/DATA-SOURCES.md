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
| Semantic Scholar | 题录、摘要、引用、开放 PDF | 部分 OA | 可选 | 共享速率限制严格，默认关闭 |
| Google Scholar | 网页题录 | 取决于来源 | 无需 | 可能要求人机验证；验证时明确提示，不伪造结果 |
| Google Research | Google 机构论文题录 | 链接 | 无需 | 通过 OpenAlex 机构过滤检索，不抓取验证页 |
| 校园订阅来源（30 个） | 校园会话内网页题录 | 取决于学校订阅 | 校园登录 | 需先登录校园通道；CNKI / 万方 / Google Scholar 三个来源由隐藏浏览器自动检索，其余订阅库会提示从学校门户手动进入 |

所有来源都直接由主进程访问，没有 SciArk 代理服务器。

### 全国高校入口库（2.11）

SciArk 内置 `resources/campus/university-wvpn.json`，来自对「WakeUp 唤醒课程表」`base.apk.1`（SHA-256 `D5548A50…1FA00`）内置数据的逆向，并用公开可发现的入口复核：

- 收录 3,278 所学校；835 所有 WebVPN 门户；291 所可预生成 30 个数据库入口（共 8,730 条）；993 所有 CARSI。
- 入口令牌按网瑞达 wengine 方案在本地计算：`token = hex(key) + hex(AES-128-CFB(key, host))`，默认 key `wrdvpnisthebest!`，URL 为 `https://{vpn_host}/https/{token}/{path}`；10 所学校使用自定义密钥。
- 只包含公开可发现的入口元数据，不含账号、密码、Cookie 或会话 token。
- 生成脚本与数据文件都在仓库里：`scripts/import-campus-registry.mjs`、`resources/campus/`。

在「设置 → 校园通道」选择学校后，SciArk 自动填入该校 WebVPN 门户，并为 30 个数据库派生入口；校园检索直接使用派生模板，手动填写的模板优先覆盖。

### 校园隐藏检索通道

1. 在「设置 → 校园通道」搜索并选择学校（或手动填写 WebVPN / 图书馆门户）；选择学校后会自动填入门户地址。
2. 打开校园通道，用学校账号登录；cookie 保存在独立的 `persist:sciark-campus` 分区，SciArk 不读取账号密码。
3. 在文献雷达勾选具体的校园订阅来源并检索。智能检索检测到已登录的校园会话时，会自动把 30 个校园来源全部纳入候选。
4. 三个可自动检索的来源（CNKI / 万方 / Google Scholar）由后台隐藏窗口复用同一登录会话加载检索页：优先提取结果 DOM；页面结构变化时，AI 只从当前可见正文提取题录，不编造记录。
5. 其余订阅库（Web of Science、ScienceDirect、SciFinder、Wiley、ACS、RSC、IEEE、电子书/音视频库等）没有统一公开检索入口，会返回「从学校数据库门户手动进入」的提示，不伪造结果。
6. 若落到登录页、验证码或人机验证页，会返回明确提示；零结果也会说明原因。

校园检索同时注册为 Pi 能力 `literature.campusSearch`，可通过研究代理的 `sciark_call` 调用。

## 其他免费资源（浏览器使用）

以下资源收录在应用帮助与设置中，用户可在系统浏览器或校园窗口中使用：

- bioRxiv / medRxiv / ChemRxiv：预印本。
- SSRN：社会科学工作论文。
- PubMed Central (PMC)：生物医学开放全文。
- CORE：机构库聚合。
- Unpaywall：寻找合法免费版本（本身不存储论文）。
- OATD / NDLTD：开放获取学位论文。

## 需要学校订阅的来源

以下资源不在 SciArk 默认抓取范围内。用户可通过自己的校园 VPN 在浏览器中正常访问：

- 中国知网 CNKI、万方、维普、读秀。
- Web of Science、Scopus。
- ScienceDirect、Wiley Online Library、SpringerLink、JSTOR、EBSCO。
- ProQuest Dissertations & Theses Global (PQDT)。

SciArk 内置全国高校入口库（见上文），可直接选择学校；学校未收录时，也可以在「设置 → 校园通道」手动填写 WebVPN / 图书馆门户地址。无论哪种方式，都是：

1. 打开隔离的校园浏览窗口。
2. 让你登录自己的学校账号。
3. 正常检索与导出 RIS/EndNote 题录。
4. 回到 SciArk 导入题录，进入后续综述与写作。

不提供：绕过登录、自动下载受限 PDF、抓取校园账号密码。

## 开放获取不是“免费全文”的同义词

- 来源显示 OA 表示其元数据声称存在开放版本，仍可能因版本、许可或服务变更而不同。
- 论文的 **Accepted Manuscript** 可能合法开放，但版本与最终发表版不同。
- 使用 Unpaywall、作者主页、机构库或学校订阅获取合法版本。
- 引用页码应以你实际阅读的版本为准。

## API 礼貌与稳定性

- 请求带 `User-Agent: SciArk/1.0`。
- Crossref / OpenAlex / NCBI 支持联系邮箱时，用户可在设置中填写。
- 每个来源有独立超时；错误在检索侧栏显示。
- 单源失败不会导致整体失败。
