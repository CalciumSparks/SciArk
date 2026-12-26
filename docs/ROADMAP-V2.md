# SciArk 开发路线图 V2（0.31.0 → 0.39.0）

> **✅ 已全部交付（2026-12-26）**：Phase 6.5 / 7A 至 Phase 15（`v0.31.0` → `v0.39.0`，迁移 `009_memory` → `016_shares`）已全部实现、验证并推送 Release。
> 下一代演进规划见：[`ROADMAP-V3.md`](ROADMAP-V3.md)（`0.40.0 → 1.0.0`）及市场调研与竞品分析 [`research/MARKET-AND-COMPETITORS-2026.md`](research/MARKET-AND-COMPETITORS-2026.md)。
> 基线：SciArk `0.30.1` · native-core contract `1` · Windows WinUI 3 + Android Compose + Rust 核心
> 上一轮路线图（Phase 0–6，v0.22.0–v0.29.0 以及 0.30.x 的 BYOK / 本地 CLI / 模型列表）已全部交付，归档于 [`ROADMAP-VNEXT.md`](ROADMAP-VNEXT.md)。
> 本文基于 2026-12-24 对三个参考项目原站公开页面与文档的两轮抓取核对（第二轮重取结果与首轮逐字节一致），融合其「独特创意与用户价值」为 SciArk 下一阶段的工作项与验收门禁；更新实现前先更新本文。

## 1. 调研摘要（2026-12-24）

| 项目 | 定位与形态 | 值得借鉴的机制 | 不适合直接照搬的部分 |
| --- | --- | --- | --- |
| **Open DeepTutor**（deeptutor.info，HKUDS，Apache 2.0，v1.7.7） | 本地优先的开源 AI 学习工作台：桌面/PyPI/Docker/CLI，任意模型 | ① **单一 agent loop** 与工具/能力注册（`deep_research`、`deep_solve`、`deep_question`、`visualize` 等），`ask_user` 可在澄清点暂停回合；② **上下文用量读数 chip**（按实际组装的分桶显示 prompt/工具/消息占用）；③ **三层可审阅记忆**：L1 工作区实时镜像 → L2 每表面摘要 → L3 跨表面综合，可编辑可审计，提供 Memory Graph，偏好只由显式 `write_memory` 写入；④ **可复用 Agent Skills**：纯 Markdown `SKILL.md`（name/description/tags/allowed-tools），社区库 EduHub；⑤ **学习闭环**：Books、Mastery Path（目标→路线→路标，记录测验或自述，Outline/Study/Review 三模式）、练习、沉浸阅读、资料/收藏/题库/学习日志；⑥ **Notebook 块编辑器 + 行内 AI 建议**（定位到块/行，建议需 accept/dismiss，目标块变化则标 stale）；⑦ **Partners / 个性角色 / MCP 服务商店 / IM 渠道**；⑧ **Agent Handoff**：CLI/SDK/JSON 输出让别的 agent 驱动它。 | 云端托管知识库、外部 IM 渠道与 OAuth MCP 商店会扩大凭据与数据外发面；学习型功能（拍照解题、视频课）与科研写作主线关联较弱，只取其「目标→路标→记录」与「建议须确认」的结构。 |
| **Modex · MH Agent**（mingheng.xin，明珩科技 MHcoding，Windows 桌面，展示仓库 321★，官网与《Modex 使用手册》24 章已完整核对） | 数模竞赛（12+ 赛事）+ 论文/投稿/科研全流程自动化 Windows 桌面软件，内置 Python/Node/Claude CLI/TinyTeX 等运行时；账户+实名+积分或自带 Key | ① **跨模型对抗式协作**：多角色分工（写作者/审稿人/验证者/推理者），论文评审支持最多 4 轮「模拟评审」循环并把问题清单落回修改，任何 OpenAI 兼容 Key 可用；② **右侧五分页**（预览/步骤/文件/历史/项目设置）：步骤页每步有状态与大白话小结，做完的步可「重跑这一步 / 从这一步重跑到最后 / 问 AI / 在后面加一步」，未做的可「只跑这一步 / 从这里跑到最后 / 跳过」；文件页按「最终成果、分析与报告、论文图表、题目与原始数据」分组并支持打包下载；③ **对话块**：任务块（可停止，已完成步骤保留）、结果块（改动文件 + 自动检查 + 看对比/撤销）、**选项框**（列出方案/理由/推荐，点选后锁定交由 AI 执行）、**要求核对卡**（逐条列出用户要求：做到/未做到/看不出/未到步骤，可让 AI 修）、模拟评审结果卡；④ **版本历史**：每次改文件前自动存版，可回到任意版本、两版对比、撤销；⑤ **按步选模型与思考强度**（聊天模型与执行模型分开），BYOK 粘贴 Key 后自动列出可用模型；⑥ **图表库**：100+ 统计图与流程图/架构图模板，可对整篇论文逐图评审「换个更合适画法」或一句话改图并同步脚本与版本；⑦ **MCP 外部工具接入确认卡**：列出将运行的程序/网址、参数、工作目录、环境变量，密钥只进本机密钥箱，默认只读，必须本人点「接上」；⑧ **诚信底线**：明确「辅助与草稿工具、不保证录用、没有真实数据时先找公开真实数据，模拟数据必须写明」；⑨ 90+ 纯 Markdown Skill、在线 LaTeX 编辑器（文件树+代码+PDF、10 项格式检查、一键编译）、智演 SlideAI（资料→PPTX/PDF）。 | 「一夜跑完、醒来 PDF」的全自动定位与实名/积分/云主机协作模式不采纳；内置庞大运行时与竞赛/问卷/软著/专利/PPT 生成器等非核心场景不在 SciArk 范围；AI 生成内容直接作为成品交付与「只给建议、写操作由人确认」原则冲突。 |
| **ClawsGO Science**（clawsgo.cn，BitMiracle.AI，云端 SaaS） | 一句话任务 → 云端主机数小时无人值守运行；三端同步；订阅/积分 | ① **可溯源的过程回放**：检索、阅读、命令、文件改动都在发生位置展示，整轮可重放、有步骤面板与耗时；② **交付物导向**：研究报告、LaTeX 论文、图表、系统综述（PRISMA 流程、风险偏倚）、尽调/政策/行研/RFC/竞品矩阵；③ **文献筛选流水线**：多源检索 → 去重 → 两轮筛选（题录→全文）→ 结构化证据表 → 统计脚本与图表（PRISMA 流图、森林图、漏斗图）→ 分节起草 → 逐条引用核对 → 编译；④ **可复现图表包**：图+代码+环境+版本历史，圈选批注生成修订清单；⑤ **AI 原生 LaTeX 工作台**（源码/PDF 并排、自动编译、SyncTeX、期刊引擎）；⑥ 项目即目录，任务/文件集中。 | 云端常驻主机、无人值守自动运行、云浏览器接管、SSH 实验室 GPU、积分与自动上传文稿均超出本地优先与用户确认边界；只吸收其「流水线可视化、交付物模板、可复现图表与引用核对」的产品设计。 |

> 调研方式：直接抓取 deeptutor.info 首页、中文首页、文档首页与 12 篇关键文档页；抓取 clawsgo.cn 首页全部可见文案；原站可达性修复后直接抓取 mingheng.xin 官网首页全部可见文案与《Modex 使用手册》（24 章、2000+ 行正文，含界面、步骤、检查点、撤销、模拟评审循环、图表库、MCP、设置与诚信章节），并参考公开展示仓库 `N-allpass/modex-mh-agent` README（2026-12-24 访问）。本文不包含任何来自未核实来源的断言。

## 2. 产品方向与不可妥协的原则（延续 V1）

1. **本地优先**：课题库、附件、记忆、计划与产物保存在本机；Rust 核心仍是唯一 SQLite 写入者，迁移只加表/列/索引，迁移前自动备份。
2. **证据可追溯**：检索 → 段落 → 证据卡 → 断言 → 修订 → 复核 → 交付物，每一步都能回到原文锚点；新增的记忆、工作流产物、交付物同样带来源引用。
3. **人机边界清晰**：模型只生成建议、排序、解释、评审意见或结构化草稿；任何写操作（写入正文、记忆、计划、图表修订）必须由用户确认；AI 建议只进入建议收件箱并经过保真/引用校验；澄清问题可暂停，但不得替用户做决定。
4. **不伪造**：不编造文献、引用、统计结论、记忆事实或运行结果；无法核验、缺输入、模型不可用时如实标注「无法核验 / 未完成」，并保留本地确定性回退。
5. **不越权**：不绕过付费墙/CAPTCHA/DRM/学校认证；不引入外部 IM 推送、云端常驻代理、远程 GPU 或自动投稿；每次模型/网络请求前显示目标、模型、范围并单独确认，敏感信息仅在本机脱敏。
6. **双端一致，各有侧重**：Windows 承担完整研究台与重活（工作流检查点、对抗审稿、记忆编辑、LaTeX 工作台、批量任务、图表修订）；Android 承担随身阅读、证据/摘要采集、轻量 Copilot、记忆只读与计划确认，重活统一标注「在 Windows 完成」。

完成定义：**核心契约 + 自动化测试（正反例/边界/无法核验） + Windows/Android 可达入口（Android 可选只读） + 文档/隐私说明** 四者一致。

## 3. 当前基线（0.30.1）

- 核心：Phase 0–6 全部交付，迁移至 `008_review_reports`；`models.profiles.*` 支持 `openai | byok | local-cli | local-onnx` 与 `cliAgent`；626 项 Rust 测试。
- Windows：0 警告 0 错误构建；NativeCore Probe 665/665；研究工作台六站 + 模型与隐私（TokenDance / BYOK / 本地 CLI / 本地 ONNX，含拉取模型列表）+ 新手引导 + 旧版兼容边界。
- Android：JUnit 650 项；启动页/案头入门清单、成稿/综合/复核/审计/扫描对齐、仪器化验收源集与签名状态检查。
- CI/CD：动态解析 NDK、artifact 7/30 天保留期、PR 只跑 core job、`v*` 标签发布 Release。
- 已交付的参考项目融合（详 V1 第 3 节）：ResearchTrace、super-anon-sci、knowledge-workbench、zhishi、研序、知阶、PaperLens、duigeshu、PaperProbe-LabTrace、AgentFlow、LocalMind、Adventure-X。

## 4. 参考项目融合矩阵（V2）

| 参考来源 | 核心创意 | SciArk 适配（本路线图） | 明确边界 |
| --- | --- | --- | --- |
| DeepTutor · 上下文用量 | 按实际组装内容分桶显示窗口占用 | 新增 `ai.context.estimate` 确定性估算 RPC：按任务模板与选区报告 system/任务提示/证据/历史/查询字符与估算 tokens、窗口上限百分比与超限建议；Windows/Android Copilot 与成稿/复核入口显示用量 chip | 估算为离线启发式，不宣称等于服务商精确 tokenizer；不自动截断用户内容 |
| DeepTutor · 三层可审阅记忆 | L1 实时镜像 → L2 表面摘要 → L3 综合；Memory Graph；偏好显式写入 | 迁移 `009_memory`：`memory_entries`（层、范围、表面、内容、来源引用、固定标记）；L1 仅由项目真实数据确定性生成（不调用模型）；L2 仅经用户确认的 `memory.summarize` 建议写入；L3 仅手动保存；`memory.list/refresh/update/delete/export` 与确定性来源边图；偏好只通过显式「保存为偏好」写入 | 不做隐藏向量记忆、不自动推断用户画像；所有条目可编辑/删除/导出 |
| DeepTutor · `ask_user` 澄清与技能 | 回合可在澄清点暂停；`SKILL.md` 可组合方法 | 新增 `copilot.clarify` 任务（结构化澄清问题，需 `ai.verify` 校验）；Copilot 问题卡由用户选择/作答后作为新回合继续。新增本地 Skill 库（纯 Markdown `SKILL.md`：frontmatter name/description/tags/allowed-tools，无脚本执行），内置科研写作技能包 + `<数据Dir>/skills` 用户技能，挂载到 Copilot/审稿/工作流时计入出站字符并确认 | 不运行技能脚本、不安装第三方插件、不接远程技能商店；技能只影响提示词组织 |
| Modex · 跨模型对抗审稿 | 写作者/审稿人/验证者等多角色分工，最多 4 轮模拟评审循环并落回修改清单 | 模型配置新增 `role`（`executor` / `reviewer`，非机密，Windows 主用）；新增任务 `paper.adversarialReview` 与 `ai.verify` 契约，评审报告保存为 `review_reports(kind="adversarial")`；同一 provider+model 时警告并拒绝作为独立评审；用户逐条处置，绝不自动改稿；可选「按步选模型」覆盖（工作流每步可指定 profile） | 不声称「同行评审」；不自动多轮互评循环消耗额度（每轮必须由用户确认发起）；不要求额外服务商 |
| Modex · 右侧五分页、对话块与检查点单步重跑 | 预览/步骤/文件/历史/项目设置；结果块带看对比与撤销；选项框给出方案/理由/推荐；要求核对卡逐条标注做到/未做到/看不出；步骤可单步重跑、从某步跑到最后、加步、跳过；改文件前自动存版 | 迁移 `010_workflow_runs`：本地确定性工作流（综述初稿 / 证据表 / 图表清单 / 审稿回复 / 论文投稿包），每步显式确认后才推进，步骤产物落为笔记/草稿/建议/交付物，单步重跑保留历史版本并记录日志；Windows 工作流面板包含步骤状态+小结、产物分组、历史对比/撤销、确认/修改意见/重跑/跳过/取消、**选项框**（多个合法方案+理由+推荐，点选即锁定记录）与**要求核对卡**（来自本机复核与预算检查的逐条满足/未满足/无法核验），Android 只读进度与确认 | 不提供「一夜全自动成稿」；没有模型或校验失败时停在当前步骤并如实说明；不执行网络脚本或任意命令 |
| Modex · 三栏 LaTeX 工作台与图表库 | 文件树 + 源码 + PDF、格式检查、一键编译、对话式编辑；整篇论文逐图评审「换画法」，改图时脚本与版本同步 | Windows 成稿/旧版写作舱升级：源码与编译 PDF 并排、自动编译防抖、编译日志与错误行定位；确定性 10 项格式检查（引用键存在、`\ref` 未定义、图表被引用、摘要/关键词、参考文献条目、Unicode/中文、行长度警告等）；「请 AI 修改」仅产生建议收件箱条目（保真守卫）；图表库按章节汇总全部图表（缺图/可改进标记），「请 AI 评审图表」与「换一种画法」只生成建议与修订项 | 不内置 TeX 发行版；无编译引擎时如实提示；SyncTeX 仅在检测到可用时启用；不内置 100+ 图表模板库 |
| ClawsGO · 过程时间线与回放 | 每个动作在原位展示、可重放、步骤耗时 | 新增 `trace.timeline`（聚合已有事件、证据、草稿修订、复核处置、AI 用量、工作流步骤，按时间排序、可过滤）与 `trace.replay`（草稿修订逐条回放所需状态；不执行任何代码）；Windows 时间线面板与版本回放播放条 | 不记录键盘/屏幕；不远程执行或回放命令 |
| ClawsGO · 文献筛选与交付物 | 去重→两轮筛选→证据表→图表→分节起草→引用核对→编译；PRISMA/森林图等交付物模板 | 迁移 `011_screening`：候选文献的纳入/排除决定与原因（本地）；确定性 PRISMA 计数与流程 SVG 导出；`deliverable.list/build/export` 本地生成：证据表 CSV、PRISMA 流程、投稿包（draft LaTeX + BibTeX + 图表清单 + sha256 清单）、审稿回复信骨架、政策/研究报告骨架；导出到 `<workspaceDir>/exports/`，保留本地 manifest | 不做自动全文抓取绕过访问限制；不自动投稿；不生成未经证据支持的结论 |
| ClawsGO · 可复现图表包 | 图+代码+环境+版本历史；圈选批注生成修订清单 | 扩展 `figure.*`：`script`、`environment`、修订项列表与版本历史（迁移 `012_figure_revisions`），`figure.revision.add/list/resolve` 与「请 AI 修订」仅生成建议；图表包可导出 JSON/文件夹 | 不在核心执行绘图脚本；无脚本时只记录来源与参数，不宣称可复现 |
| DeepTutor · Mastery Path / 题库 | 目标→路标→记录（测验或自述）、Outline/Study/Review | 迁移 `013_practice`：`practice.deck.generate`（从术语表/证据卡/断言确定性地生成复习卡）、`practice.attempt`（自评或模型评分建议）、`practice.due`（间隔重复计划）；Windows/Android 轻量复习卡与掌握进度 | 不自动判分不改写正文；不替代真正的同行评议；复习提醒不出系统通知 |
| DeepTutor · Notebook 块与行内建议 | 页面/子页、块选择后行内 AI、建议接受/忽略、目标变化标 stale | 升级 `notes.*`：`parentId` 页面树、`note_blocks` 或块级锚点；`notes.suggestEdit`（生成编辑建议，与 `editor` 收件箱同规则，目标块变化标 stale，确认才写入）；按块/行定位的精讲入口 | 不引入协同编辑与云端同步；笔记导出仍为本地文件 |
| DeepTutor / ClawsGO · 建议多端与 IM/云主机 | Partners + IM 渠道、云端常驻、SSH GPU、云浏览器 | **不做**（见第 6 节明确不做）；仅保留 SciArk 已有的 MCP 只读/写工具接口与本地导航，并在 Phase 12 增加 `SKILL.md` Agent Handoff 文档与只读时间线资源 | 任何外部渠道/OAuth 商店/远程主机/自动上传都不在本路线图内 |
| Modex · 诚信与数据真实性声明 | 明确「辅助与草稿工具、不保证录用」；无真实数据时先找公开真实数据，模拟数据必须写明；AI 使用声明提示 | 交付物模板与投稿包内置「AI 参与与数据真实性声明」检查项（`deliverable.build` 列出需作者核实/填写的条目：AI 使用披露、数据来源与模拟数据声明、姓名/单位占位），复核报告的边界声明保持「不替代同行评审/出版方检查」；`reference.check` 继续只给线索、不补造文献 | 不做实名认证、账号积分或云端账号体系；不代替作者承担学术责任 |
| Modex / DeepTutor · 规范与文档同步 | 开放文档、PR 共建、示例夹具 | 每个 Phase 同步 `protocol/native-core-v1.md`、`docs/PRIVACY.md`、`docs/ARCHITECTURE.md`、README「最新动态」、`release/notes.md`、核心/客户端/Probe/Android 测试与版本号；新 RPC 按已有约定编号迁移 | 不提交生成产物、真实密钥或用户数据 |

## 5. 分阶段路线图

每个 Phase 独立发布一个小版本（滚动 Tag + GitHub Release），保持「核心 → 双端 → Probe/JUnit → 版本/说明 → 标签 → CI 验收」的交付节奏；每个 Phase 结束必须满足统一验收命令（见 V1 第 4.2 节，另加 `node scripts/campus-fixtures.mjs` 与 `node scripts/release-manifest.mjs --check`）。

### Phase 6.5 / 7A — Meridian 2.0 信息架构、工作流重构与交互式新手引导（0.31.0 前置基座）

**目标**：先解决当前界面「单页垂直卡片过长、启动页被更新表单干扰、缺少实时导航遥测与跨站交互式引导」的体验瓶颈，建立可扩展的分栏槽位（Sub-Tabs）、`Ctrl+K` 全局命令面板与跨站伴随引导条（Coach Bar），避免 Phase 7–15 的新能力继续堆叠成冗长滚动页。

已完成与正在落地的重构项：

1. **站点分栏子视图（Sub-Tabs）**：六站从「6–9 张卡片垂直堆叠」升级为分段子标签切换（Windows 与 Android 一致）：
   - `01 案头`：`概览与任务` / `课题档案与目录`（预留 Phase 9 `计划` 子页）
   - `02 发现`：`聚合检索` / `校园数据库` / `课题文献库`（预留 Phase 10 `筛选` 子页）
   - `03 研读`：`段落检索与摘录` / `证据卡` / `资料与笔记` / `术语与精讲`
   - `04 综合`：`矩阵与断言` / `冲突与图谱` / `确定性重算` / `研究地图`
   - `05 成稿`：`章节写作与建议` / `诊断与蓝图` / `双语与引文` / `断言与修订`（预留 Phase 10 `LaTeX / 图表库` 槽位）
   - `06 复核`：`复核发现` / `统计与完整性` / `图表与预检` / `历史报告`（预留 Phase 8 `对抗审稿` 槽位）
2. **启动页聚焦与左栏遥测**：Windows 启动页将「最近课题」提升至 Hero 正下方，GitHub Release 更新配置表单默认折叠进可展开设置区；左栏导航增加激活态 3px 左缘指示条与实时计数徽标（文献数 / 证据数 / 待确认断言 / 待审建议 / 待处理复核）；眉题统一为 Meridian `<站点> · <短句>` 规范。
3. **`Ctrl+K` 全局命令面板**：从「仅聚焦案头输入框」升级为全局搜索与跳转浮层，支持中英文子串与关键词检索六站、子标签、常用操作（模型与隐私、新手引导、概念速览、Copilot、刷新）与本地 `ResearchIntent` 智能路由。
4. **完备交互式新手引导**：
   - **跨站伴随引导条（Coach Bar）**：在案头与其他站点顶部保持可见，展示 6 个可点击步骤圆点、当前站点/步骤的操作提示、一键「去执行」（自动跳转至目标站 + 推荐子标签）、「上一步 / 下一步」与「收起」。
   - **4 页交互式概念速览向导**：① 六站研究航线 ② `[P#]` 原文证据锚点与过期检测 ③ AI 建议收件箱与本地隐私 / 三种模型连接对比 ④ `Ctrl+K` 与快捷键高效工作流。启动页与工作台内随时可重开。
5. **Phase 7–15 UI 槽位约定**（防页面再次过载）：
   - 上下文用量 Chip → Copilot 顶栏；三层记忆 → 案头 `记忆` / Copilot 检查器；本地 Skill 库 → 模型与隐私子页；
   - 对抗审稿 → `06 复核 · 对抗审稿`；工作流检查点 → 独立工作流抽屉/子页；
   - 计划日历 → `01 案头 · 计划`；过程时间线与回放 → `05 成稿 · 修订` / 工具面板；
   - 文献筛选与 PRISMA → `02 发现 · 筛选`；交付物导出 → `06 复核 · 报告` 或独立导出抽屉；
   - 复习卡 → `01 案头 · 复习`；数据库健康/隐私守卫 → 模型与隐私子页。

### Phase 7 — 上下文透明、可审阅记忆与澄清回合（0.31.0）

**目标**：让模型上下文用量、长期记忆与澄清交互全部「可见、可审、可控」，把 DeepTutor 的透明记忆与 agent loop 思路落入本地研究场景。

工作项：

1. **上下文用量估算**（核心 `ai.context.estimate`）：输入 `{ projectId?, taskId?, mode?, limits? }` 或直接 `{ messages[], systemPromptChars?, evidenceChars?, historyChars?, queryChars?, modelContextWindow?, modelMaxTokens? }`；输出确定性估算（按 UTF-8/CJK 与 ASCII 规则估算 tokens，明确标注为估算）：`{ schema:"sciark-context@1", breakdown:{ system, taskPrompt, evidence, history, query, outputBudget }, estimatedTokens, contextWindow, usagePercent, status:"ok"|"near_limit"|"over_limit", advice[] }`；Windows/Android 在 Copilot、精讲、成稿复核入口显示用量 chip 与分桶明细（使用当前 chat profile 的上下文窗口配置，默认保守 8k/32k 可配置，不写死服务商）。不调用模型、不自动截断。
2. **三层可审阅记忆**（迁移 `009_memory`，`memory_entries` + `memory_links`）：
   - L1 `LIVE`：`memory.refresh` 从项目真实状态确定性生成实体镜像（课题阶段/研究问题、文献/证据/断言计数、术语表、最近修订、未处置复核发现、计划待办），只记录指纹/标签/变更，不调用模型。
   - L2 `CURATED`：用户手动新建或经 `ai.tasks.prepare("memory.summarize")` 生成「摘要建议」（输入为该表面 L1 实体与用户指定来源；必须指出引用实体 ID），建议先进入待确认列表，用户确认后才写入 `memory_entries`；`ai.verify` 拒绝无引用/超长摘要。
   - L3 `SYNTHESIS`：跨表面综合（profile/recent/scope/preferences）只能由用户显式点击「生成草稿 → 编辑确认 → 保存」写入；`preferences` 仅通过显式「保存为偏好」写入。
   - RPC：`memory.list { projectId, layer?, surface? }`、`memory.refresh { projectId }`、`memory.update { projectId, id, content?, pinned? }`、`memory.delete { projectId, id }`、`memory.graph { projectId }`（节点/边：L3→L2→L1 与实体引用）、`memory.export { projectId }`（Markdown/JSON）。
   - 记忆只在本项目范围内生效，按用户显式勾选注入 prompt（计入 egress 字符并在确认框标出「已附加 N 条记忆」）；不自动修改、不隐藏存储。Windows 提供记忆面板（三层切换、刷新、编辑/删除/固定、查看来源、预览注入内容、Memory 图列表）；Android 提供只读浏览与固定/删除。
3. **澄清回合 `copilot.clarify`**：共享任务契约要求模型在信息不足时只输出 JSON `{"needClarification":true,"questions":[{"id","question","options":[]}]}`（最多 3 问，每题 2–5 个选项可选），否则 `{"needClarification":false}`；`ai.verify` 校验 schema；Windows/Android Copilot 在发送后或首轮回答出现问题时显示澄清卡片，用户选择或输入后作为新消息继续（不自动重复扣费）；无模型时本地规则提示可改用哪类证据。计入 `ai.usage.record`（task `copilot.clarify`）。
4. **本地 Skill 库（纯 Markdown `SKILL.md`）**：`skills.list { projectId? }`、`skills.get`、`skills.save { name, description, tags?, body, allowedTools? }`、`skills.delete`、`skills.validate`；内置只读技能随 `resources/skills/` 打包（如：系统综述提纲、证据表提取、统计一致性核对、图表规范、双语润色、审稿回复、投稿前检查），用户技能存 `<数据Dir>/skills/<name>/SKILL.md`；`name` 满足 `a-z0-9-`，frontmatter 仅允许白名单键；挂载技能到任务时只把正文加入任务提示并计入 egress；不执行任何脚本或外部命令。Windows/Android 模型与隐私旁新增「技能库」面板（查看、启用、新建/编辑、删除、导入/导出 Markdown 文件）。

验收门：

- `ai.context.estimate` 对相同输入稳定；超限/接近上限状态正确；chip 在双端显示分桶且与实际发送字符一致。
- 记忆 L1 刷新幂等（重复刷新不产生重复项、内容变化才产生变更记录）；L2/L3 只能经确认写入；删除/导出后列表与图一致；注入记忆会在发送确认框中显示条数与字符。
- `copilot.clarify` 正反例（需要/不需要澄清、非法 JSON、超过 3 问、无选项）均有测试；`skills.validate` 拒绝非法名称/未知 frontmatter/超长正文；技能不会导致任何进程执行。
- 双端 UI 卡片/面板有测试（Android 纯规则单测 + Probe 离线与真实核心 RPC 检查）。

### Phase 8 — 跨模型对抗审稿、工作流检查点与单步重跑（0.32.0）

**目标**：吸收 Modex 的「执行者 ≠ 评审者、模拟评审循环」与「右侧五分页、选项框、要求核对卡、可暂停/单步重跑/撤销的工作流」，在 SciArk 的本地确认与证据锚点框架内落地。

工作项：

1. **对抗式审稿（`paper.adversarialReview`）**：
   - 模型配置新增非机密字段 `role`: `"executor" | "reviewer"`（`models.profiles.save` 可选，默认 `executor`；`local-cli` 不能设 `reviewer`，因评审需独立模型；旧配置无迁移默认 executor）。
   - 核心任务契约：输入 `{ draftTitle, sections:[{key,title,content}], evidenceSummary?, focus? }`（截断与出站统计写入 egress）；提示词要求评审者以中立、可核查方式输出 JSON `{"summary","findings":[{"severity","category","title","sectionKey","paragraphIndex","quote","observation","alternative","question"}],"verdict":"pass|revise|major"}`，最多 12 条；`ai.verify` 校验 schema、sectionKey 存在、quote 必须是该段原文连续子串、不得出现「抄袭/造假」等指控性结论词。
   - 客户端流程：选择执行者 profile 与评审者 profile（不同 provider、model 或 origin，否则拒绝并提示「评审模型必须与执行模型不同」）；先显示确认框（哪位评审者、收到哪些内容、字符数、预计消耗），再调用评审模型并逐条展示发现；用户可将发现存为 `review_reports(kind="adversarial")` 并在复核站/成稿站按原锚点查看，采纳与否由用户决定，绝不自动改稿。执行者生成的草稿与评审者的意见分开标注。
   - 无评审模型或调用失败：如实显示失败原因并保留已有本地复核结果。
2. **本地工作流与检查点**（迁移 `010_workflow_runs`：`workflow_runs(id, project_id, template_id, params_json, status, current_step, steps_json, created_at, updated_at)`）：
   - 内置确定性模板（本地定义，非脚本）：`review-draft`（综述初稿：协议 → 候选导入/筛选 → 证据表 → 断言/建议 → 分节成稿 → 复核 → 导出）、`evidence-table`（证据表提取）、`figure-plan`（图表清单与可复现数据）、`response-letter`（审稿回复骨架）、`submission-pack`（投稿包）。
   - RPC：`workflow.templates { }`、`workflow.create { projectId, templateId, params }`、`workflow.list { projectId }`、`workflow.get { projectId, id }`、`workflow.updateCheckpoint { projectId, id, stepId, decision:"confirm"|"revise"|"skip", note? }`、`workflow.rerunStep { projectId, id, stepId }`（保留旧步骤产物为新版本并记录日志）、`workflow.cancel { projectId, id }`、`workflow.stepArtifact { projectId, id, stepId }`。
   - 每步输出落为本地产物（证据表/清单/草稿/建议/复核发现/交付物引用），步骤状态：`pending|awaiting_confirm|running|done|skipped|failed|cancelled`；运行前检查每日 Token 预算；需要模型时只生成建议，不自动写入正文；重跑记录 `attempt` 与时间戳。
   - 工作流支持**每步模型覆盖**（步骤参数 `profileId?`，缺省用该角色或默认聊天配置）、**选项框**（步骤可声明 2–4 个合法选项及推荐与理由，用户点选后写入 `workflow_runs` 并锁定，等价于检查点决定）与**要求核对卡**（汇总该工作流参数与本机检查：已满足/未满足/无法核验，可一键跳到未满足步骤重跑）。
   - Windows 新增「工作流」面板（可从综合/成稿/复核进入或左侧工具入口）：模板选择与参数向导、步骤时间线（每步状态+小结+耗时）、步骤日志、当前检查点操作（确认继续 / 提交修改意见 / 单步重跑 / 从这一步重跑到最后 / 跳过 / 取消）、按「最终成果、分析与产物、图表、原始数据」分组的产物视图与历史对比/撤销。Android 显示只读进度与确认/取消（重计算标注「在 Windows 完成」）。
3. **模型与隐私扩展**：显示每个 profile 的角色标签（执行者/评审者），对抗审稿选择与预算/用量提示。；并显示「按步选模型」入口。

验收门：

- 对抗审稿：同模型被拒绝；quote 非原文子串、非法 category、指控性词语被 `ai.verify` 拒绝；报告保存/读取/删除闭环；评评审者与执行者的用量分别记录。
- 工作流：模板列表稳定；创建→确认→下一检查点→重跑单步→产物版本保留→取消的端到端测试（不依赖真实模型，模型步以失败/无模型路径验证「停在当前步骤」）；重启后状态可恢复；预算超限时拒绝模型步骤。
- Probe 与 Android 单测覆盖新 DTO/规则；文档同步。

### Phase 9 — 计划日历、可回放时间线与可复现图表包（0.33.0）

**目标**：把 DeepTutor 的日程/任务板、ClawsGO 的过程回放与可复现图表包，落成本地「看得见的进度与来源」。

工作项：

1. **研究计划与日历**（迁移 `011_plan_items`）：`plan_items(id, project_id, kind: task|milestone|reminder|review_due, title, due_at, status: open|done|dismissed, linked_target, notes, created_at, updated_at)`；RPC `plan.list { projectId, from?, to?, status? }`、`plan.create`、`plan.update`、`plan.complete`、`plan.delete`、`plan.upcoming { projectId, days? }`（含：到期复核建议、待确认断言/建议、长文未完成章节、审阅到期复习卡）；`plan.exportIcs { projectId }` 生成纯文本 ICS（本地下载，不发送）。Windows 案头新增「计划」卡片/月视图与到期提醒；Android 案头显示今日/本周待办并可完成/延后。
2. **统一过程时间线**（`trace.timeline { projectId, kinds?, since?, limit? }`）：只读聚合已有记录：草稿修订（`revisions`）、证据/断言事件（`editor_events`/`claims` 状态变化）、复核处置、AI 用量、工作流步骤、记忆刷新、交付物导出（若有表）；每条含 `at, kind, title, detail, target{type,id}, projectId`；排序稳定（时间倒序，同时间按 id）。`trace.replay { projectId, draftId, revisionId }` 返回从初始到目标修订的逐版本快照序列（只读数据，不执行）；`trace.export { projectId, format:"json"|"markdown" }`。Windows 时间线面板可过滤/搜索/复制；选定草稿修订进入「回放」模式（上一步/下一步/播放条，仅内存切换展示，不自动恢复）；Android 只读时间线。
3. **可复现图表包扩展**（迁移 `012_figure_revisions`）：`figure.*` 新增可选 `script`（≤20000 字符或脚本文件相对路径，仅存储不执行）、`environment`（≤2000 字符描述）；`figure_revisions(id, project_id, figure_id, version, items_json, note, created_at)`；RPC `figure.revision.add { projectId, figureId, item, anchor? }`、`figure.revision.list { projectId, figureId }`、`figure.revision.resolve { projectId, figureId, revisionId, status:"open"|"done"|"dismissed" }`、`figure.exportPack { projectId, figureId }`（导出 JSON 包：figure 元数据 + 参数 + 配色 + 对比度 + 修订历史 + 脚本/环境，写入本地文件并返回路径与哈希）。Windows 复核/成稿图表卡片支持添加修订项、标记完成、复制/导出图表包与「请 AI 修订」（生成建议到编辑器收件箱，保真守卫，需确认）。

验收门：

- `plan.*` 到期/排序/完成/ICS 文本格式正反例；`plan.upcoming` 能反映真实项目状态（如长文未完成、待确认建议、待复习卡）。
- `trace.timeline` 聚合顺序与过滤正确、删除或空项目不崩溃；`trace.replay` 版本序列与 `document.history` 一致；无任何写副作用。
- 图表修订项新增/解决/导出包内容完整（旧 `figure.save/list` 兼容无迁移破坏）；不执行脚本。
- 双端 UI 与文档同步，测试全绿。

### Phase 10 — 文献筛选、交付物导出与 LaTeX 工作台（0.34.0）

**目标**：吸收 ClawsGO 的「筛选—证据表—交付物」流水线与 Modex 的三栏 LaTeX 编辑、逐图评审与诚信披露体验，但保持本地导出与人工确认。

工作项：

1. **文献筛选与 PRISMA**（迁移 `013_screening`：`screening_decisions(id, project_id, paper_key, title, authors, year, doi, source, stage: title_abstract|fulltext, decision: include|exclude|maybe, reason, notes, created_at, updated_at)`）：RPC `screening.get { projectId, paperKey }`、`screening.set { projectId, paperKey, stage, decision, reason?, notes?, title?, authors?, year?, doi?, source? }`、`screening.list { projectId }`、`screening.prisma { projectId }`（确定性计数：来源记录数、重复、初筛排除、全文评估、纳入；缺输入处标 `null` 并列出缺失原因）、`screening.exportCsv { projectId }`。Windows 发现/研读页对待收录入候选提供纳入/排除/待定与排除原因；`screening.prisma` 生成确定性 SVG 流图（文字转义、无脚本、无外部资源）到导出目录。
2. **交付物生成与导出**（`deliverable.*`）：`deliverable.list { }`（模板：`research-report`、`policy-brief`、`systematic-review`、`response-letter`、`evidence-table`、`submission-pack`）；`deliverable.build { projectId, kind, draftId?, options? }` 返回结构化预览（各节/表格/引用锚点/缺失项提示，不调用模型）；`deliverable.export { projectId, kind, draftId?, format:"json"|"csv"|"markdown"|"html"|"zip" }` 写入 `<workspaceDir>/exports/<kind>-<timestamp>/`（含 `manifest.json` 与 sha256、CSV 证据表、BibTeX、图表清单、PRISMA SVG、投稿包 README），返回 `{ path, files:[{name,bytes,sha256}], missing[] }`；缺失项明确列出（例如无证据卡的断言、未保存的草稿、空筛选）。不自动上传、不自动投稿。预览与导出都附带「AI 参与与数据真实性声明」检查项：列出 AI 使用披露、数据来源、模拟数据声明（若参数声明为模拟，必须写入导出文件与 manifest）、姓名/单位占位等待作者确认项；不替作者填写或自动提交。
3. **Windows LaTeX 工作台升级**：在成稿/旧版写作舱：源码与编译 PDF 并排预览（现有 latex 编译能力检测可用引擎；无 TeX 时明确提示安装路径并可只做格式检查）；自动编译防抖（可关闭）；确定性格式检查清单（至少 10 项：`\cite` 键存在于 BibTeX、`\ref/\label` 成对、图表均有引用、摘要/关键词存在、参考文献条目、中文/Unicode 混排警告、过行警告、空章节、重复 label、图片文件存在），每项给出级别与行列锚点；「请 AI 修改当前段/当前行」只生成建议（经保真守卫）。
   - 若 `synctex` 可用（用户配置路径或随发行版），启用源码↔PDF 双向定位；不可用则隐藏并说明，不附带回退假实现。
   - **图表库视图**：按章节汇总当前草稿引用的全部图表与 `figure.*` 溯源记录，「缺图/无溯源/配色对比度未达 AA/修订项未解决」直接标出；「请 AI 评审图表」只生成评审线索（可选，经确认），「换一种画法/改图」只生成图表修订项或建议，不自动替换正文与文件名。

验收门：

- `screening.*` 状态与计数一致、PRISMA 缺失值如实标注、CSV/SVG 转义与无脚本；重复设置覆盖正确；更换 DOI/标题不丢失已定决定。
- `deliverable.export` 目录结构、manifest 哈希、缺失项列表与中文内容正确；不越界写入（工作区目录外拒绝）；导出不覆盖已有目录（追加序号/时间戳）。
- 格式检查正反例（10 项各自触发与不触发）；无法编译时的提示；双端（Android 只读/导出下载可选）与文档同步。

### Phase 11 — 复习卡与掌握记录、块级笔记建议（0.35.0）

**目标**：把 DeepTutor 的「Mastery Path（目标→路标→记录）」与 Notebook 行内确认建议，改造成面向研究写作与证据记忆的轻量复习闭环。

工作项：

1. **复习卡与掌握记录**（迁移 `014_practice`：`practice_cards(id, project_id, source_type: term|evidence|claim, source_id, front, back, due_at, interval_days, ease, lapses, created_at, updated_at)` 与 `practice_attempts(id, project_id, card_id, mode: self_assess|model_grade, rating: again|hard|good|easy|null, score?, feedback?, created_at)`）：
   - `practice.deck.generate { projectId, sources? }`：从术语表、证据卡、断言确定性地生成卡片（正面：术语/截断摘录/断言文本；背面：来源标题/定位/释义/证据原句），不调用模型；去重；≤200 张。
   - `practice.due { projectId, limit? }` 与间隔重复调度（确定性：again 1 天、hard 2 天、good ×2.5、easy ×3.5，上限 180 天，lapses+1）；`practice.attempt { projectId, cardId, rating }`（自评）与可选 `practice.gradeDraft { projectId, cardId, answer }`（先 `ai.tasks.prepare("practice.grade")`，验证后给出结构化评分建议与反馈，用户可采纳为 score/feedback）；`practice.stats { projectId }`（掌握百分比、到期数、连续天数仅本地日期）。
   - Windows 与 Android 新增「复习」轻量入口（可从案头进入）：显示到期卡片、显示答案、四档自评、统计；不做系统推送。
2. **块级笔记与行内建议**（扩展 `notes.*`）：笔记增加 `parentId` 形成页面树与 `note_blocks`（或 `blocks_json` 锚点：块序号 + 文本哈希）；`notes.suggestEdit { projectId, noteId, blockIndex, instruction? }` 返回建议（不直接写入，用户确认后写为新块内容并保留原块版本）；目标块哈希变化时建议标 `stale`；笔记页可对选中块调用 Copilot 精讲（`copilot.explain`，只发送所选块并计入 egress）。Windows 笔记/知识卡片支持子页、块选择与建议确认；Android 支持查看与块级精讲。
3. **计划与复习联动**：`plan.upcoming` 纳入到期复习卡（仅当用户启用复习）。

验收门：

- 调度算法单元测试（各 rating 的间隔、上限、lapses、稳定性）；卡片生成幂等与去重、来源失效（证据卡 stale）时卡片标注待复核；模型评分失败不写入。
- 笔记块锚点哈希与 stale 状态测试；确认写入后产生可回滚的旧块版本；`notes.*` 旧数据无 parentId 仍正常列出。
- 双端 UI 测试与文档更新。

### Phase 12 — Agent Handoff、多端一致性与发布运营收尾（0.36.0）

**目标**：让 SciArk 像 DeepTutor 一样可被外部 Agent 驱动，同时完成 V2 路线图的文档、示例与验收收尾。

工作项：

1. **`SKILL.md` Agent Handoff**：仓库根 `SKILL.md`（工作区外也可单独复制）说明如何通过 `sciark-cli` / `sciark-mcp` 驱动 SciArk：`core.version`、只读检索/证据/复核/时间线、写入类工具（创建证据卡/草稿建议/计划/筛选/工作流，均需确认或受 `--read-only` 限制）；`docs/MCP.md` 增加 V2 工具与资源（`sciark://plan`、`sciark://timeline`、`sciark://deliverables`），默认只读；MCP 仍不保存密钥、不调用模型。
2. **多端一致性检查**：双端新增入口对照表（Windows 完整 / Android 只读+轻量操作标注「在 Windows 完成」）；版本号三端一致；`node scripts/campus-fixtures.mjs`、`release-manifest.mjs --check` 纳入 Phase 验收；CI 保持现有 NDK 动态解析、artifact 保留期与 PR 只跑 core。
3. **文档与隐私同步**：`protocol/native-core-v1.md` 汇总 Phase 7–11 的 RPC/迁移（`009`–`014`）；`docs/PRIVACY.md` 增加记忆、技能、对抗审稿、工作流、计划、时间线、筛选、交付物、复习卡与图表包的数据边界；`docs/ARCHITECTURE.md` 增加模块映射；README「最新动态」与发布说明；`docs/DEV-SETUP.md` 记录新本地目录（`skills/`、`exports/`）。
4. **可选完成项（不影响主验收）**：为 `ai.context.estimate` 与本地技能增加示例夹具；为交付物导出增加离线样例；评估本地版面/OCR 可选包（仍坚持固定 SHA-256 与词法/规则回退，未落地不得宣称已交付）。

验收门：

- 干净检出可按 `SKILL.md` + MCP 只读模式完成：查询状态 → 检索 → 查看证据 → 查看复核发现 → 查看时间线；`--read-only` 下写工具全部拒绝。
- 三端版本一致；Release 资产四项齐全且 checksums 校验通过；文档无冲突链接；全部测试/Probe/Android/夹具通过。

### Phase 13 — 检索增强、对话续写与文献队列治理（0.37.0）

**目标**：补齐现有检索/问答/文献库在长期使用中的短板，让大篇幅证据、长对话、重复题录与隐私敏感词可控，不依赖外部服务。

工作项：

1. **分块证据回答与多轮对话续写**：
   - `ai.tasks.prepare("copilot.answer")` 增加可选 `history`（最近 ≤6 轮，每轮 ≤1200 字符，超出截断并计入 `egress.historyChars`）与可选 `part` 参数支持「继续生成剩余部分」（同一问题按既有证据续写，标明续写、不重复引用已给内容）；`copilot.answer` 校验保持引用集合不变；确认框显示历史轮数/字符与「续写」状态。
   - 新增 `chat.sessions` 存储（迁移 `015_chat_sessions`：`id, project_id, title, mode: answer|explain, messages_json, created_at, updated_at`）与 `chat.session.create/append/list/get/delete`；**仅保存用户本机对话记录**，写入由用户确认（默认不自动持久化，UI 提供「保存到本地会话」开关）；会话中的助手回答仍带 [P#] 引用与原始问题，便于复核；切换话题/清空会丢弃上下文。
   - 长回答拆分导出：`copilot.answer` 的回答可一键「追加为笔记」或「插入成稿建议」（走建议收件箱与保真守卫，不直接改正文）。
2. **AI 用量与上下文效率**：
   - `ai.usage.summary` 增加按日期序列 `daily[]`、最近调用明细（`recent[]` 限 50，含 task/model/tokens/outcome/时间）与 `avgTokensPerCall`，供模型与隐私面板画简单本地用量条形图（无外部统计）。
   - `ai.context.estimate` 的估算规则与 `ai.tasks.prepare` 的 `egress` 字符统计对齐并加测试（同一输入两条 RPC 一致）。
3. **文献库治理**：
   - `papers.update { projectId, id, title?, authors?, year?, venue?, doi?, abstract?, tags?, url? }`（本地编辑，校验非空标题、DOI 规范；修改历史写入 `papers_events` 或时间线来源）；`papers.merge { projectId, keepId, duplicateId }`（合并标签/注释/证据引用/全文记录到保留项，被合并项标记 `merged_into` 并隐去重复计数；不可逆操作需确认，提供撤销记录）。
   - **批量 PDF 导入**：`materials.import` 支持 `batch`（客户端传入多个源文件路径逐一提交，每项独立结果，失败不阻断其余）；Windows 研读页支持一次选多个 PDF 并显示成功/失败/跳过清单。
   - **本地脱敏自定义词表**（Windows DPAPI/Android Keystore 之外的纯本地非机密设置）：`redaction.get/save` 保存 ≤200 个自定义敏感词（姓名、机构、项目代号等），客户端在发送前脱敏中一并替换为占位符；规则只在内存生效，不上传，不出现在导出报告中。
   - **PDF 传输格式**：`review.report` 在无 PDF 库时导出「打印就绪 HTML」（\@media print 分页 + 目录 + 锚点编号），有可用 PDF 引擎（本地可用工具）时另存 `.pdf`；导出 JSON 的 `manifest` 记录各文件 sha256。`deliverable.build` 同等支持。

验收门：

- 续写/历史上下文：历史截断、字符统计、引用校验、确认框展示；会话默认不落盘、保存后重启可读、删除后不可恢复；本地会话不进入导出包与 MCP 读取（或按显式开关）。
- `papers.update/merge` 正反例、重复合并后 `papers.list` 计数/搜索/证据引用一致、合并留痕可查；批量导入失败项不丢结果；自定义脱敏词表命中/未命中、不写日志。
- 用量明细与 `ai.context.estimate` 规则一致；双端 UI 与文档同步。

### Phase 14 — 引文格式化、写作工坊与导出（0.38.0）

**目标**：让「从草稿到投稿件」的最后一步更完整：引文样式、跨章节批量一致改写、DOCX/Markdown/LaTeX 导出、投稿信与图表评审，而不改变人机边界。

工作项：

1. **多引文样式**（`drafts.bibliography` / `references.bibliography` 扩展）：
   - 新建 `reference.styles { }`（返回内置样式 id/名称/示例）与 `reference.render { projectId, draftId?, style, locale?, format:"text"|"latex" }`；内置至少 4 种：`numeric-brackets`（现有 `[1]` 顺序编号）、`author-date-apa`（作者-年括号、参考文献表 APA 7 近似）、`author-date-harvard`、`gb-t-7714`（中文 GB/T 7714 顺序编码近似）。所有样式只对已有题录做确定性格式化，缺失字段用占位并列出 `missing`；不编造题录。
   - `drafts.bibliography` 增加可选 `style`；引文编号/排序规则随样式变化并保持 `drafts.renumberCitations` 的幂等性；在草稿中改样式时生成 diff 预览，用户确认后应用（保留应用记录可撤回）。
   - Windows/Android 成稿站「参考文献」卡片提供样式选择、样例预览与缺失字段提示。
2. **跨章节一致性与批量改写（建议收件箱）**：
   - `editor.suggestScope { projectId, draftId, sectionKeys? }`：确定性扫描多章节，按规则（长句、套语、模板化表达、重复术语、绝对化措辞、术语不一致等）生成建议草稿；每条仍走 `editor.previewDiff` 保真校验，批量确认逐条应用或进收件箱。
   - `editor.batchApply { projectId, draftId, suggestionIds[], label? }`：在一个事务内按顺序应用所选建议；任一锚点已变化则整体不写并返回逐条 `stale` 结果（或明确策略）；保留撤回能力与修订记录（一条修订 + 事件列表）。
   - 术语一致性：调用项目术语表检查草稿中同一术语的多种写法/英文大小写，只给建议与定位，不自动替换。
3. **导出与投稿材料**：
   - `drafts.export { projectId, draftId?, format:"markdown"|"html"|"docx"|"latex", style?, includeBibliography? }`：生成到 `<workspaceDir>/exports/` 并返回 `{ path, bytes, sha256, missing[] }`；DOCX 用确定性最小 OOXML（标题/段落/粗体/参考文献）写出，HTML 无脚本，Markdown 含引用编号与参考文献表；不写入原稿、不覆盖已有文件。
   - `letter.draft { projectId, kind:"cover"|"rebuttal", journal?, notes? }`：确定性模板生成投稿信/审稿回复骨架（仅占位待作者填写，不调用模型；可选 AI 润色走建议收件箱）；列出需要作者确认的贡献声明、数据可用性与利益冲突条目。
   - `figure.library { projectId, draftId? }`：按章节汇总草稿引用的全部图表、溯源状态、对比度 AA 状态与未解决修订项；`figure.evaluate { projectId, figureId }` 只返回确定性检查清单（缺来源数据/缺证据卡/对比度未过 AA/修订未解决），模型评审经确认可选，不改图。

验收门：

- 4 种样式正反例（含缺失字段、中文姓名、多作者截断、DOI/URL 输出）与幂等性；切换样式不丢原引用节点；导出内容与 bibliography 一致；DOCX 可被 ZIP/XML 校验解析。
- 批量改写：选中所选全部应用、部分 stale 的整体不写与逐条报告、撤回恢复、修订历史一致性；术语表检测正反例。
- 投稿信/回复信骨架不编造数据与结论（固定占位并提示用户填写）；图表库汇总与草稿实际引用一致、无脚本无外部请求。

### Phase 15 — 隐私与安全守护、数据完整性与本地协作（0.39.0）

**目标**：把「本地优先」做到可证明、可恢复、可验证：敏感信息守卫、数据库健康、端口/模型安全审计、项目打包迁移与安全联机共享。

工作项：

1. **隐私与安全守卫**：
   - `privacy.scan { projectId?, draftId?, text?, kinds? }`：确定性本地扫描（邮箱、手机号、证件号、IP、密钥样式字符串如 `sk-…`/`Bearer …`、URL 中的 token 参数、作者姓名自定词表），返回命中类型/数量/段落锚点与脱敏建议（不自动改写正文）；双端在成稿/导出前可一键扫描。
   - `privacy.audit { projectId? }`：汇总本地隐私面（已保存密钥数量，不输出内容；最近外发记录数与目标主机/模型；当前每日预算；已启用模型阈值）；绝不读取或打印密钥内容。
   - 模型网络策略统一：所有模型/列表/测试/批量请求都经 `EndpointPolicy`（HTTPS 或回环）、拒绝重定向、超时与响应上限；Windows/Android 测试覆盖自定义 baseUrl、跨源重定向、大小写/尾斜杠、IPv6 回环（`[::1]`）。
   - 导出/报告 HTML/SVG 统一转义与无脚本测试（含注入样例）。
2. **数据库健康与本地备份**：
   - `db.health { }`：SQLite `integrity_check`（快速 + 外键检查）、表/索引与迁移清单、大小、最近备份、孤立文件检查；`db.backup { label? }` 使用 `VACUUM INTO` 写入 `<数据目录>/backups/` 并返回路径/sha256/大小（仅本机路径、拒绝越界）。
   - `db.restore { backupPath }`：仅在数据库未被占用且目标通过完整性检查时，先自动备份当前库再替换；需要显式二次确认与重启客户端；文档给出人工恢复步骤。
   - 自动保留最近 N 份备份（不删除用户手动命名的备份）；设置页/模型与隐私显示健康摘要与「立即备份」。
3. **项目导出/导入与迁移**：
   - `project.export { projectId, includeAttachments?: bool, format:"zip"|"json" }`：导出 `project.json`（课题元数据、草稿、证据、断言、笔记、术语表、设置，不含密钥/凭据）、可选附件目录与 `manifest.json`（版本、文件哈希、导出时间）；写入 `<workspaceDir>/exports/` 或指定本机安全路径；拒绝打包数据库文件与凭据文件。
   - `project.import { path, workspaceDir? }`：校验 manifest/版本/哈希与安全路径（防 zip-slip），创建新课题（不覆盖现有），报告跳过项与冲突；导入后重建索引并核对数量。
   - `project.relocate { projectId, newWorkspaceDir }`：现有 `projects.update` 仅记录路径不移动文件；新 RPC 可选移动项目文件（同盘/跨盘复制校验哈希后更新引用，失败回滚），并验证附件/导出路径安全。
4. **可选加密的局域网只读共享（在现有 v1 LAN 兼容层之外的新契约）**：
   - `share.create { projectId, scope: draft|evidence|notes|review, expiresAt?, passphrase? }` 生成一次性只读分享令牌（本机，带过期与访问日志）；`share.revoke`、`share.list`；`share.read { token }` 仅返回所选范围的只读摘要与来源锚点，不包含路径、密钥、未授权附件。
   - 传输默认要求本机回环或同一私网 + 用户确认配对码；不自动广播、不上传中继；访问全程记本地审计（时间/来源/读取条数）。Windows/Android 仅作客户端/查看端，接收分享需用户输入令牌或扫码（离线二维码，不联网）。
   - 与旧 `lan.*` 保持隔离，旧 LAN 仍为兼容适配器。

验收门：

- `privacy.scan/audit` 正反例、密钥不落日志、脱敏建议不移除正文内容（除非用户确认）；HTML/SVG 注入用例不产生脚本；网络策略测试（含 `[::1]`、重定向、超大响应）。
- `db.health/backup/restore` 在临时库上端到端验证（损坏库不替换、备份 sha256 一致、恢复前自动备份）；项目 zip 导出/导入往返一致、zip-slip 与越界拒绝、不含密钥/数据库；重定位失败不丢文件且不更新路径；分享令牌过期/撤销/范围隔离/审计记录正确。

## 6. 里程碑与优先级总表

| ID | 里程碑 | 版本 | 优先级 | 依赖 | 交付物 | 验收要点 |
| --- | --- | --- | --- | --- | --- | --- |
| V2-M7.1 | 上下文用量估算 | 0.31.0 | P1 | 0.30.1 | `ai.context.estimate`、双端用量 chip | 分桶一致、超限提示 |
| V2-M7.2 | 可审阅三层记忆 | 0.31.0 | P1 | 0.30.1 | `009_memory`、`memory.*`、记忆面板 | L1 幂等、L2/L3 仅确认写入、可导出 |
| V2-M7.3 | 澄清回合与本地 Skill 库 | 0.31.0 | P1 | 0.30.1 | `copilot.clarify`、`skills.*`、`resources/skills` | schema 正反例、无脚本执行 |
| V2-M8.1 | 跨模型对抗审稿 | 0.32.0 | P1 | 0.31.0 | `paper.adversarialReview`、role、`review_reports` | 同模型拒绝、quote 校验、不自动改稿 |
| V2-M8.2 | 工作流检查点与单步重跑 | 0.32.0 | P1 | 0.31.0 | `010_workflow_runs`、`workflow.*`、Windows 面板 | 暂停确认、重跑留痕、重启恢复 |
| V2-M9.1 | 计划日历 | 0.33.0 | P1 | 0.30.1 | `011_plan_items`、`plan.*`、ICS | 到期/完成、真实项目状态联动 |
| V2-M9.2 | 时间线与回放 | 0.33.0 | P1 | 0.32.0 | `trace.timeline/replay`、Windows 回放条 | 时间线聚合、回放只读一致 |
| V2-M9.3 | 可复现图表包 | 0.33.0 | P2 | 0.28.0 | `012_figure_revisions`、`figure.revision.*`、`figure.exportPack` | 修订项、导出包、不执行脚本 |
| V2-M10.1 | 文献筛选与 PRISMA | 0.34.0 | P1 | 0.30.1 | `013_screening`、`screening.*`、SVG/CSV | 计数一致、缺失诚实、无脚本 |
| V2-M10.2 | 交付物导出 | 0.34.0 | P1 | 0.30.1 | `deliverable.*`、`exports/` manifest | 路径安全、哈希、缺失清单 |
| V2-M10.3 | LaTeX 工作台升级 | 0.34.0 | P2 | 0.30.1 | 并排预览、10 项检查、错误定位 | 正反例、无 TeX 时诚实提示 |
| V2-M11.1 | 复习卡与掌握记录 | 0.35.0 | P2 | 0.30.1 | `014_practice`、`practice.*`、双端复习入口 | 调度算法、来源 stale、评分失败不写 |
| V2-M11.2 | 块级笔记建议 | 0.35.0 | P2 | 0.25.0 | `notes.suggestEdit`、块锚点 | stale 检测、可回滚、旧数据兼容 |
| V2-M12.1 | Agent Handoff | 0.36.0 | P2 | 0.30.1 | 根 `SKILL.md`、`docs/MCP.md` 扩展 | 只读全通、写工具受限 |
| V2-M12.2 | 收尾与文档同步 | 0.36.0 | P1 | 全部 | 协议/隐私/架构/README/发布 | 三端版本一致、CI 全绿 |
| V2-M13.1 | 检索增强/续写/本地会话 | 0.37.0 | P1 | 0.36.0 | `chat_sessions`、`copilot.answer` history/续写、会话 RPC | 历史截断统计、默认不落盘、引用保持 |
| V2-M13.2 | 文献库治理与自定义脱敏 | 0.37.0 | P1 | 0.30.1 | `papers.update/merge`、批量 PDF 导入、自定义脱敏词表 | 合并一致可回滚、失败不阻断、词表仅内存 |
| V2-M13.3 | 用量明细与打印就绪报告 | 0.37.0 | P2 | 0.30.1 | `ai.usage.summary` daily/recent、打印 HTML / 可选 PDF | 统计一致、manifest 哈希 |
| V2-M14.1 | 多引文样式与导出 | 0.38.0 | P1 | 0.37.0 | `reference.styles/render`、`drafts.export`、cover/rebuttal | 4 样式正反例、DOCX 可解析 |
| V2-M14.2 | 跨章节批量建议与术语一致 | 0.38.0 | P1 | 0.27.0 | `editor.suggestScope/batchApply`、术语表检测 | 全部/部分 stale、撤回、修订一致 |
| V2-M14.3 | 图表库与投稿材料 | 0.38.0 | P2 | 0.34.0 | `figure.library/evaluate`、`letter.draft` | 不自动改图、占位不编造 |
| V2-M15.1 | 隐私与安全守卫 | 0.39.0 | P1 | 0.38.0 | `privacy.scan/audit`、策略/转义测试 | 密钥不泄露、注入不执行 |
| V2-M15.2 | 数据库健康与备份恢复 | 0.39.0 | P1 | 0.30.1 | `db.health/backup/restore` | 损坏不替换、恢复前备份 |
| V2-M15.3 | 项目导出/导入/迁移与只读分享 | 0.39.0 | P2 | 0.30.1 | `project.export/import/relocate`、`share.*` | 往返一致、zip-slip 拒绝、令牌隔离审计 |

## 7. 风险、依赖与明确不做

### 风险与应对

- **模型上下文窗口差异**：估算与实际 tokenizer 有偏差。应对：明确标注「估算」，默认保守窗口值可配置，超限提供「拆分任务/减少证据条数」建议而非自动截断。
- **记忆漂移或误写偏好**：强制 L1 确定性生成、L2/L3 只经用户确认、偏好仅显式保存；所有条目可编辑删除导出；默认不注入任何记忆。
- **对抗审稿被误解为同行评审**：文案固定标注「辅助审稿线索，不替代同行评审」；`ai.verify` 拒绝指控性措辞；评审者身份与执行者分开显示。
- **工作流停在半途或重复扣费**：每步确认后推进、运行前检查预算、重跑保留版本并记录尝试、失败可取消与跳过；无模型时只做本地步骤。
- **交付物导出路径与隐私**：只写入 `<workspaceDir>/exports` 下新目录；所有导出为本地文件；HTML/SVG 转义、无脚本、无外部资源。
- **LaTeX 环境差异**：引擎/SyncTeX 探测失败时隐藏相应能力并提示安装位置；格式检查纯文本确定性执行，不依赖 TeX。
- **CI/测试体量增长**：每 Phase 控制 RPC 与 UI 变更在单次版本内，沿用 Probe/JUnit 离线 fixture，不新增外网测试。

- **长对话与本地会话记录**：只保存用户显式确认的会话，默认不持久化；会话不出现在导出包，不写入 MCP 可读资源，删除即不可恢复。
- **引文样式近似与 DOCX/PDF 导出差异**：样式为确定性近似，导出文件不保证与期刊模板像素级一致；缺失字段必须列出，用户需在投稿前人工核对。
- **批量改写/合并文献误操作**：全部支持预览、逐条或整体取消、应用记录与撤回；合并与重定位需要二次确认，失败不覆盖原数据。
- **只读分享的泄露面**：一次性令牌 + 过期 + 范围限制 + 本地审计 + 仅私网/回环；不提供中继或公网暴露。

### 明确不做 / 延后

- 不做 IM 渠道接入（微信/QQ/飞书/Slack/Telegram 等）、Partners 推送或第三方 MCP OAuth 商店；
- 不做云端常驻研究主机、无人值守自动运行、云浏览器接管、SSH 远程 GPU 或自动投稿；
- 不做内置运行时打包（TeX/Python/Pandoc 等由用户本机安装或已有）；
- 不执行 Skill/图表脚本，不做任意本地进程执行或远程代码运行；
- 不建立隐藏向量记忆、不自动推断用户画像、不把模型评审表述为同行评审或学术不端判定；
- 不绕过付费墙、登录认证、CAPTCHA、DRM 或数据库许可；不克隆或运行研究代码仓库；
- 学习型能力只做与科研写作直接相关的复习卡/掌握记录，不做拍照解题、视频课、课堂日历与社交学习；
- 不做实名认证、积分充值、云端账号体系、云 GPU/SSH 服务器执行、可见/可接管的浏览器自动化、问卷中心、软著/专利申请材料生成、PPT（智演类）生成或 100+ 图表模板库；不内置 Python/Node/TeX 运行时；
- 本地 ONNX 重排/版面/OCR 可选包仍不阻塞主路线，未固定 SHA-256 前不得宣称已交付。
- 不引入云端同步/协作编辑、自动投稿、期刊模板爬取、第三方引文样式商店或远程分享中继；出站请求仍仅由用户显式触发并逐次确认。

## 8. 文档与变更协同

| 变更类型 | 必须同步 |
| --- | --- |
| 新 RPC / 字段 / 迁移（`009_memory` → `014_practice`） | `protocol/native-core-v1.md`、核心测试、Windows DTO、Android DTO、`docs/ARCHITECTURE.md` |
| 新 AI 任务 / 验证规则（`copilot.clarify`、`memory.summarize`、`paper.adversarialReview`、`practice.grade`） | `core/sciark-core/src/ai.rs`、`ai.tasks.list`、`ai.verify`、双端准备/确认/记账/校验、`docs/PRIVACY.md` |
| 新模型配置字段（`role`） | `model_profiles.rs` + 双端模型 DTO/编辑/保存/校验 + README / 协议 |
| 本地目录（`skills/`、`exports/`）与时间线/交付物 | `docs/DEV-SETUP.md`、`docs/PRIVACY.md`、`.gitignore` 检查 |
| UI / 主题 / 交互 | `docs/design/UI-REDESIGN.md`、Windows XAML、Android Compose、双端截图/验收记录 |
| 版本 / 打包 / 发布 | `core/Cargo.toml`、`core/Cargo.lock`、Android `versionName`/`versionCode`、WinUI `<Version>`、`release/notes.md`（≤2000 字符）、manifest/checksums、GitHub Release |
| 路线图调整 | 本文（`docs/ROADMAP-V2.md`）与 README「最新动态」；V1 归档于 `docs/ROADMAP-VNEXT.md` |
