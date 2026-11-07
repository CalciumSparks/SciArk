# 数据与隐私 / Data & Privacy

## 基本立场

SciArk 是本地优先的桌面应用。项目内容默认只存在于你的电脑上；只有你主动执行的检索和生成请求会离开本机。

## 本地存储

默认目录：`%APPDATA%\SciArk`（由 Windows 用户配置决定）。

| 文件/目录 | 内容 | 是否加密 |
| --- | --- | --- |
| `sciark.db` + WAL | 项目、文献、数据集、分析、图表、方案、文稿、版本、模板、经验信号、活动、工作流 | 否，依赖 Windows 账户与文件权限 |
| `settings.json` | 模型地址、模型名、来源偏好、外观、校园 VPN 地址 | 否 |
| `secrets.bin` | API Key（DeepSeek / Semantic Scholar / OpenAlex 可选） | 是，Electron safeStorage / Windows DPAPI |
| `skills/` | 本地进化技能 `sciark-<agent>/SKILL.md`：表达偏好、采纳统计、用户手写补充 | 否；不含论文原文或研究数据 |
| `Partitions/` | 校园 VPN 与会话 Cookie | 取决于 Chromium/系统 |
| `startup.log` | 生命周期和错误 | 否；不记录用户输入、AI 内容或 Key |

> 本机数据库不是加密数据库。如果多人共用 Windows 账户或设备可能被他人物理接触，应考虑 Windows 磁盘加密和单独的 OS 用户。

## 外部请求

| 功能 | 接收方 | 发送内容 |
| --- | --- | --- |
| 免费文献检索 | Crossref / Europe PMC / arXiv / PubMed / OpenAlex / DOAJ / Semantic Scholar | 检索词、年份筛选、联系邮箱（如填写）、可选 API Key |
| AI 生成 | 你配置的模型提供商 / 网关 | 当前任务所需的项目上下文：问题、选中文献摘要、方案、统计结果、文稿段落、模板标题/章节/图表位、本地表达经验等 |
| DOI 补全 | Crossref | DOI |
| 校园通道 | 学校 WebVPN / 数据库 | 你在浏览器中正常提交的检索请求与登录信息 |
| 外部链接 | 系统默认浏览器 | 你点击的具体 URL |

SciArk 不会主动向自己的服务器发送任何内容；不存在遥测、崩溃上报或使用统计。

## API Key

- 使用 Electron `safeStorage` 加密；Windows 上由 DPAPI 保护，通常与当前 Windows 用户账户绑定。
- Key 仅在主进程内解密，用于构造 `Authorization` 请求头。
- 渲染进程只能看到 `hasApiKey` 与末四位提示。
- 启动日志、活动记录、AI 错误信息与导出文件不会写入 Key。
- 若系统无法使用安全存储，SciArk 拒绝持久化 Key。

## 模板与经验

- 导入的 `.docx/.tex/.typ/.md` 只保存提取出的标题、章节、示例正文与图表位，不保存 Word/LaTeX 原始排版。
- 模板内容与项目文献/统计一样，可能被发送给你配置的模型服务用于结构规划与逐节撰写；发送前不会上传到 SciArk 服务器。
- 自学习只保存 humanizer-zh 提炼的表达偏好和采纳/丢弃计数，不保存论文原文、研究数据或引文正文。
- `skills/` 是普通本地 Markdown 文件，可由用户直接编辑；若设备多人共用，请使用 Windows 文件权限或磁盘加密保护。

模型提供商可能按其自身隐私政策留存请求。不要向模型发送未公开数据、受试者可识别信息或违反伦理审批的数据。

## 校园 VPN

- 校园通道是一个独立的 `WebContentsView`，不使用你的主窗口 Cookie。
- ScieArk 不注入登录脚本，不读取输入框，不抓取账号密码。
- 学校认证页面和数据库的隐私行为由学校系统决定。
- SciArk 不会自动从知网抓题录；RIS 文件由你主动导出并导入。
- 不会绕过知网、万方、Web of Science 等数据库的订阅或机构验证。

## 删除与备份

- 删除课题会级联删除该项目的文献、数据集、图表、方案、笔记、文稿、分析和活动记录。
- 目前 UI 不提供整库恢复；请在删除前自行复制 `%APPDATA%\SciArk` 到安全位置。
- “打开数据目录”可从设置进入。
- 研究数据建议使用系统级备份（例如 Windows 文件历史、OneDrive 加密文件夹或个人 NAS），并遵循所在机构的科研数据管理要求。

## 威胁模型边界

SciArk 主要防范：

- 渲染页面越权读取 Node/文件系统。
- 外部浏览器页面取得 preload API。
- API Key 以明文写入配置文件或日志。
- 任意网页在应用窗口内导航。

SciArk 不防范：

- 拥有你的 Windows 账户或管理员权限的攻击者。
- 已被入侵的模型服务、文献服务或学校系统。
- 你主动导出的文件被第三方读取。
- 恶意或被篡改的安装包。
