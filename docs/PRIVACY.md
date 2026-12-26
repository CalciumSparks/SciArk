# 隐私与数据边界（0.22）

- **本地优先**：课题数据（`sciark.db`、附件、全文、导出、`backups/`）保存在用户选择的数据目录。SQLite 与附件默认不加密；安全依赖操作系统账户与磁盘加密。
- **核心不接触密钥**：新 `models.profiles.*` 与 `ai.settings` 只存非密钥配置；`models.profiles.save` 拒绝未知字段（包括 `apiKey`）。密钥由 Windows DPAPI（`%LOCALAPPDATA%\SciArk\model-keys`，可用 `SCIARK_MODEL_KEY_DIR` 明确覆盖位置）或 Android Keystore 保存。
- **主机绑定**：模型密钥的密文文件名与 DPAPI 熵绑定 `profileId + 规范 origin`；更改 host/port/scheme 或配置 id 不会复用旧密钥，必须重新输入。旧版 `AiKeyStore` 仅保留给旧设置界面兼容。
- **TokenDance 授权**：Windows 与 Android 的 TokenDance 入口使用官方授权码 + S256 PKCE。授权码交换只在客户端进行，返回的密钥仍只写入 Windows DPAPI 或 Android Keystore。请求 TokenDance 网关时附带 `X-App-URL: https://tokendance.space/apps/01MAC794BJGKR14V8MA8T9HXM2` 归因头，不会把密钥写入核心或设置文件。
- **传输**：客户端 `ModelGateway` 与 Android `EndpointPolicy` 只允许 HTTPS，回环 HTTP 仅允许 localhost / 127.0.0.1 / [::1]；拒绝带凭据/query/fragment 的 baseUrl；不跟随重定向；限制响应体上限并支持超时/取消。
- **发送前同意**：Copilot 的带引用问答与段落审阅在调用模型前弹出对话框，显示目标主机、配置/模型、输入范围（段落数/当前段）与大致字符数。用户取消则不发起网络请求；检索结果保留在本机。
- **隔离不可信内容**：论文摘要/全文与校园页面文本作为数据包在任务标签中，不赋予工具权限、不自动写入。模型只返回建议，写入必须由用户采纳并落入建议账本/修订。
- **数据出境例外**：用户配置的 LLM / 嵌入端点（含 Ollama 等本机服务）会收到本次检索段落/当前段或嵌入文本；发送范围在确认框显示。离线时使用词法检索与规则过滤。
- **本地模型包**：`multilingual-e5-small` 模型文件只在用户点击「下载并校验本地嵌入模型」时从 Hugging Face 官方仓库的固定修订下载（5 个文件，HTTPS，不附带任何密钥），默认保存到 `%LOCALAPPDATA%\SciArk\model-packs`（可用 `SCIARK_MODEL_PACK_DIR` 覆盖）。每个文件按清单大小与 SHA-256 校验通过后才改名为正式文件，并记录 `pack-manifest.json`；「校验完整性」会重新哈希，篡改/损坏的包不会被推理加载。选择 `transport=local-onnx` 的嵌入配置在本机 ONNX Runtime 推理，不上传段落或查询；模型推理不需要 API Key。Android 不下载或执行本地 ONNX 模型包。
- **迁移备份**：迁移前备份位于数据目录 `backups/`，包含完整旧库内容；用户应像保护原数据库一样保护备份目录。
- **缓存数据**：段落文本、向量、证据卡与修订快照复制自用户本地材料，保存在同一本地数据库；删除来源会使相关证据/向量失效，但已写入的修订快照和历史不会被静默删除。
- **不做**：不自动上传论文/稿件到未配置服务，不拿用户数据训练模型，不绕过付费墙/CAPTCHA/DRM，不读取第三方网站 Cookie 以外的校园会话（校园登录规则沿用既有客户端白名单与会话存储）。

## 0.23 发现与校准边界

- **发现报告本地保存**：`discover.report.save` 只把客户端提交的 JSON 报告（查询、来源状态、耗时、去重计数与 AI 回退说明）写入本机 SQLite `discovery_reports` 表；报告不包含校园 Cookie、账号口令或模型密钥。用户可在发现站导出并复制 JSON。
- **校园校准账本**：`campus.calibration` 为编译期静态目录（31 个适配器），`calibrated:false` 明确表示仅通过合成页面夹具回归，未对真实校园站点作出验证声明；真实站点仍需用户在本人校园会话中核对，登录墙/验证码不绕过。
- **AI 校验提示**：`ai.verify` 的 `suggestions` 仅由确定性规则生成，不包含任何用户数据；模型输出校验失败时客户端显示修复提示并回退本地关键词排序，不编造排序结果。

## 0.24 自动更新边界

- **更新源**：默认从 GitHub Release 读取 `manifest.json`（仓库默认 `CalciumSparks/SciArk`，可在更新设置中修改或改用自定义清单地址/本机文件）。检查只读取发布清单，不发送任何本机课题数据、API Key、Cookie 或设备标识。
- **下载与校验**：更新包只允许 HTTPS（本机回环测试除外），限制大小与超时，先写入 `.part` 临时文件并边下载边计算 SHA-256；只有字节数与 SHA-256 都与发布清单一致才改名保留。校验失败会删除临时文件并如实提示，不覆盖当前版本。
- **安装确认**：Windows 将已校验的 zip 解压到 `%LOCALAPPDATA%\SciArk\updates\<version>\`（可用 `SCIARK_UPDATE_DIR` 覆盖），确认压缩包内路径不越界且关键文件齐全后，由用户确认「安装更新并重启」才启动新版本；Android 将已校验 APK 存入应用缓存 `updates/<version>/`，通过 FileProvider 交给系统安装器，需要用户在系统中允许「安装未知应用」并再次确认。两者都不会静默安装，也不会在下载/校验失败时修改现有程序。
- **设置**：`settings.json` → `update` 只保存 `manifestUrl`、`githubRepo`、`autoCheck`、`autoUpdate` 四个非机密字段。

## 0.24 项目文件夹边界

- 每个课题有一个可选的「项目文件夹」（`workspaceDir`）：默认位于数据目录下的 `projects/<课题ID>`，也可在创建课题、案头或工作区改为其他本机绝对目录。核心会创建该目录并把导出文件、附件与任务产物放在其中；不会自动移动或删除旧目录中的文件。
- 课题数据库与设置仍保存在核心数据目录（`sciark.db`、`settings.json`），客户端不直接读写数据库，只通过 JSON 契约保存文件夹位置。

## 0.25 研读、证据与知识归档边界

- **材料导入**：`materials.import` 把用户选择的 PDF/DOCX/Markdown/TXT/RIS/BibTeX 复制到项目 `materials/` 文件夹（受 50 MiB 上限约束），提取的文本、段落与快照保存在同一本机 SQLite 数据库。核心不做 OCR：扫描版 PDF 返回 `needs_manual`/`no_extractable_text`，请求 `ocr:true` 如实返回 `ocr_unavailable`，不伪造识别结果；损坏文件返回 `failed` 与错误码。
- **资料库**：笔记、截图与归档文件保存在本机数据库；截图/附件 `sourcePath` 复制到项目资料目录并记录 SHA-256、字节与文件名。笔记只与显式选择的证据卡/材料/文献建立链接（`notes.link`），不自动上传或同步到云端。
- **术语表与精讲历史**：术语定义、别名与来源引用，以及用户确认完成（或停止前）的逐句/术语/公式/图表/表格精讲结果只保存在本机 `glossary_terms` / `explain_history`；不包含 API Key。精讲仍只发送选中的原句、少量上下文、读者背景与引用备注（≤300 字），由用户确认出站范围。
- **删除**：删除材料会移除项目内部保存的副本并让依赖证据变为 `stale`；删除笔记会移除其附件副本与链接；不触碰用户原始文件路径。

## 0.26 综合、论证与研究地图边界

- **确定性综合**：`synthesis.matrix` / `synthesis.graph` / `synthesis.conflicts` / `synthesis.recompute` 只读取本机课题库（草稿、证据卡、断言连接、分析与文献库），不调用模型、不联网；冲突只给出中性的「可能的合理解释」与核查清单，不对作者或来源作任何定性；重算结果仅区分为「吻合 / 不一致 / 无法核验」，不一致只是核查线索。
- **研究地图快照**：`researchmap.save` 把主题/方法/人群/争议/证据缺口/读数的 JSON 快照保存在本机 `research_maps` 表（`contentHash` 不含生成时间与标签）；`researchmap.diff` 只比较本机两份快照，不上传、不合并外部数据。

## 0.27 写作安全、双语与外部线索边界

- **建议应用与撤回**：`editor_applications` 记录最近一次采纳/部分采纳的原段、新段与应用的改动位置，只保存在本机数据库；`editor.revert` 仅在段落仍与应用结果一致（且修订号匹配）时恢复原文，并追加恢复修订，不会静默覆盖之后的编辑。
- **双语对照**：译文段落保存在本机 `bilingual_paragraphs`，与草稿版本、段落位置和原文哈希关联；`bilingual.compare` 只做确定性差异提示（数字、引用、链接、否定/限定语气、项目术语），不调用模型、不静默合并主张。
- **参考文献线索核查**：仅在用户点击并确认后，`reference.check` 通过核心向 Crossref 与 arXiv 公开接口发送用户输入的 DOI/标题/检索词（不发送正文、课题库或密钥）；结果明确标注「仅作线索提示」，并作为本地发现报告保存，不会自动写入或补造参考文献。
- **额外诊断**：模板化表达、重复句/重复词组与段落长度仅为本地规则提示，不改写正文，不上传数据。

## 0.28 复核、出版准备与审计边界

- **复核报告与完整性报告**：`review.report` / `review.reportGet` / `integrity.report` 只读取本机课题库，导出内容保存在本地 `review_reports` 与工作区 `exports/`；不调用模型、不上传。报告明确声明只是本地确定性线索，不是同行评审、学术不端判定或出版保证。
- **GRIM/GRIMMER 与统计重算边界**：仅在输入完整且适用整数型数据时给出「相容 / 不相容 / 无法核验」；样本量过大、缺少分母或非整数型数据时只标为无法核验，不猜测作者意图。
- **图表溯源与配色**：图表记录（来源数据、证据卡 ID、材料 ID、参数、配色）只保存在本机 `figure_provenance`；对比度与色差检查为 WCAG 公式的近似提示，不替代色觉障碍模拟或出版方要求。
- **PDF 预检**：`papers.preflight` 只读取课题附件副本做本地结构检查（可解析性、页面尺寸、字体嵌入、链接、元数据、加密标记）；不修改 PDF、不绕过加密，也不替代出版社或官方预检系统。

## 0.30 可选模型连接：BYOK 与本地 CLI

- **不强制 TokenDance**：用户可选择 TokenDance 账户、BYOK（自带 API Key 直连兼容服务商）或本地 CLI（本机已安装并登录的 Claude Code / Codex）。三者都无需绑定 TokenDance 账号，费用分别由 TokenDance 余额、模型服务商或 Agent 订阅/API 承担。
- **BYOK**：API Key 只由客户端写入本机凭据存储（Windows DPAPI / Android Keystore），按 `profileId + origin` 绑定；核心 `models.profiles.*` 只保存非机密配置（名称、类型、传输 `byok`、接口地址、模型）。测试连接与正式调用由用户显式触发，发送前仍显示主机、模型与范围并脱敏；请求不附带 TokenDance 归因头，也不消耗 TokenDance 额度。
- **本地 CLI**：由 Windows 客户端在本机执行 `claude` / `codex` 的非交互模式（禁用工具、只读沙箱 / 安全模式、不持久化会话），提示词仅通过标准输入传入，不读取、不复制、不上传 Agent 的登录令牌或凭据。内容会按 Agent 自身登录的服务商规则离开本机，费用按 Agent 订阅或 API 照常计费；每次调用前仍显示目标 Agent 与范围并单独确认。Android 只同步非机密配置，不运行本地 CLI。
- **边界**：本地 CLI 默认模型与可用模型由已安装的 Agent 决定；核心不保存任何密钥/令牌。未登录或未安装时客户端如实报错，不回落为伪造输出。
- **拉取模型列表**：仅在用户点击「拉取模型列表」时，客户端用已保存或当前输入的 API Key 向用户配置的 OpenAI 兼容接口 `GET {baseUrl}/models` 发送一次请求，不携带提示词、正文或证据；响应上限 1 MiB、超时 20 秒、拒绝重定向。列表只在本机用于选择模型 ID，不写入核心数据库；本地 CLI 与本地 ONNX 配置不发起此请求。

## 0.31 上下文透明、可审阅记忆、澄清回合与本地技能边界

- **上下文估算（`ai.context.estimate`）**：离线启发式估算，不调用模型、不上传正文、不自动截断用户输入。
- **三层可审阅记忆（`009_memory`）**：L1 镜像仅从本机课题库确定性生成；L2 摘要与 L3 综合/偏好只能由用户显式确认写入；所有条目可编辑（L1 仅可固定）、删除、导出，且绝不隐式上传或建立隐藏向量记忆。
- **本地 Markdown 技能（`skills.*`）**：纯文本提示模板（frontmatter 仅允许 `name`、`description`、`tags`、`allowed-tools`），内置只读技能随核心打包，用户技能存 `<dataDir>/skills/<name>/SKILL.md`，严禁执行任何脚本或外部进程。
