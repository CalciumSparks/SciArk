# SciArk 视觉与交互重设计：Meridian（子午线）

> **1.0.0 升级：Meridian Studio 3.0（Prism-Ark 品牌标记 + 清爽科研工作室色板 + 三阶段模块分组）**
> - **全新品牌标记**：由 `platforms/shared/sciark-logo.svg`、`platforms/shared/icons.json`、Windows `Controls/BrandMark.xaml` + 多尺寸 `Assets/SciArk.ico`（16/32/48/256）以及 Android `ic_launcher_foreground.xml` 统一承载 **Prism-Ark + 四芒星北极星** 标志（深空午夜蓝 `#0F172A` 渐变圆角底 + 冰白/科研青双棱镜翼 + 精密子午弧线 + 暖金 `#F59E0B` 四芒星）。
> - **现代科研工作室色板**：Canvas `#F8FAFC` / Surface `#F1F5F9` / Raised `#FFFFFF` / Ink `#0F172A` / Primary (Scientific Teal) `#0D9488` / Iris (AI Indigo) `#6366F1` / Beacon (Amber) `#D97706` / Moss (Emerald) `#059669` / Ember (Crimson) `#DC2626`。保留全部历史别名以兼容旧视图。
> - **三阶段语义分组导航与结构化 Hub**：左侧 6 站按科研心智分为「一 · 选题与文献（01–03）」「二 · 综合与成稿（04–05）」「三 · 复核与交付（06）」，顶栏精简去重并突出搜索式 `Ctrl+K` 面板与 Indigo AI Copilot 按钮；启动页新增「一键体验示范课题」与三栏工作流导览条；各站 Hub 卡片采用 KPI 指标瓷砖与结构化摘要替代原始 JSON 堆砌。

> 状态：0.23 设计基线（1.0.0 升级为 Meridian Studio 3.0）。适用于 Windows（WinUI 3）与 Android（Jetpack Compose）两个客户端。
> 本文是色彩、字体、图标、导航与窗口规格的单一事实来源；实现改动必须与本文一致，改设计先改本文。

## 1. 设计目标

SciArk 的核心承诺是「从问题到成稿，让每一步都能回到原文的一句证据」。上一版界面（`voyage` 暖纸 + 松绿）已经建立了安静的纸质基调，但存在四个问题：

1. **识别度不足**：主色松绿、高亮荧光黄绿与常见「学术工具」配色接近，且主色同时承担按钮、选中态、链接、图表与品牌，语义层次扁平。
2. **图标依赖字体字符**：`⌂ ⌕ ▤ ◈ ✎ ⚙ ← → ＋ 问` 等 Unicode 字符在不同系统字体下大小、基线、语义都不稳定，无法形成可识别的图标语言。
3. **工作流不可见**：五个空间只以文字按钮排列，用户看不到自己处在「研究航线」的哪一步、每步还积压多少工作；Windows 与 Android 的空间集合还不一致（Windows 有综合，Android 把模型设置放在第 5 个底部标签）。
4. **界面暴露实现细节**：启动页与各空间标题里出现「Windows 原生预览」「NativeCore 契约 v1」「M1 + M2」「search.query」「document.patchSection」等开发者语言；默认窗口 1480×960 也没有记忆，无法适配常见 1366×768 / 1440×900 笔记本。

**Meridian（子午线）** 是一次系统性重设计，而不是换色：以「深海蓝 + 灯塔琥珀 + 纸白」建立冷静、可长时间阅读的编辑器气质；用一套共享的 24 栅格线性图标替代所有字符图标；把两个客户端统一为同一条五站「研究航线」；窗口与标题栏按桌面工作台重新设定并记忆位置。

### 设计原则

- **证据优先**：颜色首先表达状态与来源（原文 / 证据 / 断言 / AI 建议 / 已过期），装饰次之。AI 相关内容一律使用 Iris 紫，用户内容保持墨色与纸白，避免混淆。
- **安静但有焦点**：大面积使用 Canvas 与 Surface 两级中性底；主色只用于主操作、当前导航项与关键读数；琥珀只做「注意力信号」（当前步骤、证据标记、高亮），面积不超过界面的 5%。
- **同一条航线**：Windows 与 Android 的五个空间名称、编号、图标、顺序完全一致：`01 案头 · 02 发现 · 03 研读 · 04 综合 · 05 成稿`。模型与隐私属于工具，不计入航线。
- **说用户的话**：所有面向用户的文案使用科研工作者的日常词汇（课题、研究问题、文献、摘要、全文、段落、摘录、证据、断言、引用、修订、参考文献），不出现 RPC 名、里程碑号、内核实现细节；技术信息只保留在「工具与活动」和「模型与隐私」里。
- **像一张研究桌，而不是待办清单**：界面密度、排版和信息单位都向学术工作台看齐——研究问题是桌面中央的对象，文献像参考文献管理器一样紧凑可扫读，证据像索引卡一样带出处，正文用可长时间阅读的衬线与舒适行宽；少用大圆角卡片堆叠和营销式标语，多用细分隔线、编号、来源元数据与等宽引用键。

### 1.1 科研场景适配要点

| 科研习惯 | 对应设计 |
| --- | --- |
| 以研究问题为纲 | 案头第一屏固定展示研究问题（可编辑）与阶段；左右两端的顶栏/标题区始终回显课题名与阶段 |
| 读文献时要一眼扫过元数据 | 文献与检索结果采用紧凑的「参考文献行」：标题（可选中）、作者·年份·期刊/会议、DOI/来源徽标、状态；摘要折叠为 2 行，不做营销卡片 |
| 证据必须可溯源 | 证据卡采用索引卡式排版：左上来源标题与作者年份，右上定位（段落序号/页码，等宽），正文摘录用阅读字体，底部是琥珀状态与操作；引用键 `[P3]` 以琥珀浅底等宽 chip 呈现 |
| 论证需要显性化 | 综合页以「断言 = 主张 + 证据关系（支持/矛盾/背景）+ 置信 + 状态」为单位；状态徽标颜色固定：待确认 BeaconSoft、已接受 MossSoft、已拒绝 EmberSoft、已过期中性灰 |
| 长时间写作 | 成稿编辑区 15px 正文、行高 ≥ 1.75、最大行宽约 68 个汉字；章节切换用编号标签；保存状态与修订号始终可见（「已保存 · 修订 12」） |
| 人机共写边界清晰 | AI 内容一律 Iris 紫容器并标注「AI 建议」；AI 从不直接改写正文，只进入「建议收件箱」，采纳前展示原段/新段对照与保真校验结果 |
| 桌面端高频操作 | Windows 提供全局快捷键：`Ctrl+1…5` 切换五个空间，`Ctrl+Shift+C` 展开/收起 Copilot，`Ctrl+K` 聚焦当前空间主检索框，`Esc` 关闭弹层；导航项右侧显示各步骤待处理计数 |
| 手机端是「随身读与记」 | Android 把「研读」作为核心动作：检索段落 → 摘为证据 → 补充笔记；底部固定五站航线；Copilot FAB 使用 `sparkle` 图标；重活（长文生成、编译、计算）明确标注「在 Windows 完成」 |
| 可信的本地性说明 | 启动页与页脚用一句学术化的本地优先说明（「课题库保存在本机，由共享内核读写」），替代内核与契约术语 |

### 1.2 参考项目与借鉴

| 参考 | 借鉴的创意 | 在本设计中的落点 |
| --- | --- | --- |
| **ResearchTrace（研迹）** 本地优先科研工作台 | 首页即任务入口（「输入你想做的」+ 常用入口 + 真实文献库读数）；文献搜索/资源库/分析分站；精读的「论文概览 · 批注 · 笔记 · 问答」；来源与核验状态诚实标注（待补证、仅摘要支持、待人工核对）；一键全流程与阶段进度 | 案头改为研究入口：研究问题置顶、研究航线步骤条、读数卡与「下一步」常用入口；文献结果用紧凑参考文献行并标注来源/年份；复核与证据状态使用明确的中文溯源标签（有效/待复核/待确认/已接受/已拒绝） |
| **super-anon-sci** 论文侦探与零幻觉引用门禁 | 双轨复核（数据/事实轨 + 逻辑/论证轨）；GRIM/GRIMMER/statcheck/表格算术/引文保真/中性措辞检查；**四条发现格式**：分级与原文锚点、客观证据、替代性良性解释、可操作核查建议；严禁指控性措辞；交付前必须过引用与中性 lint | 新增 06 复核站与核心 `review.run`：finding 固定含 `severity / anchor / observation / alternative / question`；数字溯源、断言状态、绝对化词、指控性措辞、局限讨论等 8 类确定性检查；界面只呈现「观察 / 可能的合理解释 / 建议核查」 |
| **knowledge-workbench（知识工作台）** | 笔记、截图与文档归档；按来源检索原文；文件夹汇总；把选题任务分享出去并保留出处 | 强调「每个证据卡可回到来源段落」的来源徽标与定位；复核卡片以原文短摘录为锚点；后续扩展归档与汇总时沿用同一卡片语言 |
| **zhishi（智识）** Windows 本地 AI 操作插件 | 安全边界默认拒绝、失败闭锁、目标漂移拦截、急停（双击 Esc）、操作后回读核验 | Copilot 发送前逐次确认与停止生成保持显眼；复核明确标注「本地规则 · 不上传正文」；模型与隐私中的预算/密钥边界继续使用显式状态行 |
| **知阶 Knowledge Ladder（HackFlows·2026）** 论文逐句精讲 AStudio Skill + MCP 插件 | 句子级而非整篇级的阅读帮助：选中卡住的原句 → 结合上下文与读者背景生成**三档解释**（通俗易懂 / 专业解读 / 深入探究）→ 结果卡片在侧栏展示「这句话在说什么 / 拆开看 / 前置与关联概念」并可一键回到原句；**显式授权**只发送选中片段与必要上下文，不上传整篇论文、不读本地密钥；Skill 负责教学策略与输出格式，MCP 负责选区授权、任务隔离、过期/迟到结果丢弃与回写；不打断阅读 | 研读空间与 Copilot 新增「逐句精讲」模式：核心任务 `copilot.explain` 统一编译三档提示并只核算原句/前后文/读者背景的出站范围；Windows 研读命中卡片与 Copilot 面板、Android 研读命中卡片与 Copilot 对话框均可进入；`ai.verify` 校验三档小节与三问结构；流式输出、可停止、只读不改稿 |
| **研序 · 通用科研工作台（HackFlows·2026）** 整理、脱敏与统计核查 | 文献整理与出处核查（PDF/DOCX/MD/TXT、段落锚点、DOI 识别、Crossref/arXiv 查证，**未核实就标「未核实」、不补造参考文献**）；**浏览器端隐私脱敏**（邮箱、手机号、身份证号、IP、自定义名称/机构/项目名；只把脱敏文本交给服务端，还原映射仅在内存，识别有边界需人工检查）；实验对比与统计核查（分组样本量、百分比、p 值一致性，展示命中规则/观察值/建议，只给复核线索、不判断研究者意图）；结果可导出 JSON | 所有向外模型请求在客户端本机先脱敏（Windows `Models/Redaction.cs`、Android `data/RedactionRules.kt`），出站确认显示替换计数与「自动识别有边界，请人工检查」；`review.run` 的统计/引用规则只陈述观察与核查建议、不判断意图；发现站来源徽标与证据卡字面校验承载「未核实」语义；复核清单可导出为文本报告 |
| **PaperLens（研鉴）** 审阅报告与进度处置 | 审阅进度可视化、按类汇总、可导出的审阅报告 | `review.run` 的 `summary`（分类/处置计数、已复核条数、章节/段落/断言/证据读数）与复核页四项读数、筛选器、「复制核对清单」导出 |
| **对个数（duigeshu）** 确定性重算与人工确认 | 不依赖模型的重算核验，结果只分「吻合 / 不一致 / 无法核验」，最终由人决定 | `review.run` 的确定性规则（本地、无模型、重复执行结果一致）；处置里的「无法核验」；界面只列观察与核查问题，绝不自动改写正文 |
| **AgentFlow** 预览分区与确认差异 | 先给可审阅的 diff / 预览，再让用户确认改动，而不是直接落盘 | AI 建议继续只进「建议收件箱」并做保真校验；复核页不提供「自动修改」，每条发现都要人工选择处置 |
| **PaperProbe-LabTrace（labcourt）** 实验记录与可追溯证据 | 证据与原文/实验步骤绑定，记录可回溯 | finding 的 `anchor`（章节键、章节名、段落序号、原文摘录）与 fingerprint 指纹；复核结果可重复定位到同一段原文 |
| **LocalMind ResearchVault（hackflow-qingdao）** 引文保真与审计报告 | 引文与来源逐字核对、生成审计报告、本地优先 | 证据卡摘录与来源字面一致、来源变化即标记待复核；复核清单可复制为审计式文本报告 |

---

## 2. 品牌标记（Mark）

SciArk 的标记是**方舟与航标**：两片风帆（纸白 + 琥珀）浮在两道水波之上，整体置于圆角方砖中。它是 Android 自适应图标已有构图的规范化版本，此后 Windows 标题栏、启动页、Android 应用图标、通知与空状态全部复用同一几何比例。

- 画布：24 × 24，圆角方砖 `rx = 6`。
- 方砖底色：Primary `#1B4D63`。
- 左帆（纸白 `#FAF9F5`）：`M 10.6,6.2 L 10.6,14.4 L 6.4,14.4 Z`
- 右帆（灯塔琥珀 `#E8B23C`）：`M 13.4,4.4 L 13.4,14.4 L 18.6,14.4 Z`
- 水波 1：`M 4.6,17.2 Q 12,20.8 19.4,17.2`，线宽 1.5，圆头。
- 水波 2：`M 7.6,19.6 Q 12,21.8 16.4,19.6`，线宽 1.1，圆头。
- 最小尺寸：16 px（仅显示方砖 + 双帆，水波可省略）。禁止拉伸、旋转、加描边或改双帆颜色。

Android 自适应图标（`ic_launcher_foreground.xml`）把上述比例放大到 108 × 108 视口并映射为安全区内的路径；底色 `ic_launcher_background` 为 `#1B4D63`。

---

## 3. 色彩系统：Meridian

### 3.1 原则

- **三层中性底**：Canvas（应用底）→ Surface（卡片）→ SurfaceRaised（输入框与对话框）。Sunk 用于左栏、井槽与弱分区。
- **主色只有一个**：Meridian Navy。深浅变化用于悬停/按下/选中容器，不再引入第二个「主色」。
- **语义色各自独立**：Ember（破坏/错误/警示操作）、Beacon（注意力与进度）、Iris（AI Copilot 与 AI 建议）、Moss（成功/有效/已校验）。
- **所有正文文本对比度 ≥ 4.5:1**；Muted 只用于辅助说明且不放在 Sunk 底上（Sunk 上用 InkFaint）。

### 3.2 浅色色板（唯一交付主题）

| Token（Kotlin / XAML 键前缀） | Hex | 角色 | 对比度（对 Surface `#FAF9F5`，除非注明） |
| --- | --- | --- | --- |
| `Canvas` / `Paper` | `#F1F0EA` | 应用画布、页面底 | Ink 15.1:1 |
| `Surface` / `PaperRaised` | `#FAF9F5` | 卡片、侧栏面板、底部导航 | — |
| `SurfaceRaised` / `PaperWhite` | `#FFFFFF` | 输入框、对话框、浮层 | — |
| `SurfaceSunk` / `PaperDeep` | `#E8E6DE` | 左栏底、井槽、禁用填充 | — |
| `SurfaceAlt` / `PaperWarm` | `#EDEBE3` | 次级分区、边框内嵌底 | — |
| `Ink` | `#111C24` | 标题与正文主色 | 16.0:1 |
| `InkSoft` | `#2F3D46` | 正文、说明文字 | 10.5:1 |
| `InkFaint` | `#46565F` | 次级正文、表单标签 | 7.0:1 |
| `Muted` | `#5A6971` | 辅助说明、时间戳 | 5.0:1（Canvas 上 4.6:1；不在 Sunk 上使用） |
| `Line` | `#D5D2C7` | 输入框、强分隔线 | — |
| `LineSoft` | `#E3E0D6` | 卡片描边、分隔线 | — |
| `LineStrong` | `#B8B4A6` | 次级按钮描边、滚动条 | — |
| `Primary` / `Pine` | `#1B4D63` | 主按钮、当前导航、链接、焦点环 | 8.8:1；白字其上 9.2:1 |
| `PrimaryDeep` / `PineDeep` | `#0F3444` | 主色按下态、主色容器内文字 | 对 PrimarySoft 10.7:1 |
| `PrimaryBright` | `#2C6C87` | 悬停态、图表主序列 | 白字其上 5.8:1 |
| `PrimarySoft` / `PineSoft` | `#DBEAF0` | 选中导航底、主色标签容器 | — |
| `PrimarySoftStrong` | `#C4DDE7` | 选中悬停态 | — |
| `Ember` / `Rust` | `#B8492A` | 错误、破坏性操作、冲突提示 | 5.1:1（Canvas 上 4.6:1） |
| `EmberDeep` / `RustDeep` | `#8A341A` | 错误容器内文字 | 对 EmberSoft 6.6:1 |
| `EmberSoft` / `RustSoft` | `#F7E4DB` | 错误提示底 | — |
| `Beacon` / `Signal` | `#E8B23C` | 注意力信号：当前步骤指示条、证据标记、品牌右帆 | Ink 其上 8.9:1 |
| `BeaconDeep` / `SignalDark` | `#805B10` | 琥珀文字（眉题、编号） | 5.8:1 |
| `BeaconSoft` / `SignalSoft` | `#FBF1D6` | 提示横幅底 | — |
| `Iris` | `#5B54A3` | AI Copilot、AI 建议、AI 生成内容标识 | 6.5:1；白字其上 6.5:1 |
| `IrisDeep` | `#3C3778` | AI 容器内文字 | 对 IrisSoft 8.7:1 |
| `IrisSoft` | `#EAE8F7` | AI 卡片/标签底 | — |
| `Moss` | `#2F7350` | 成功、有效证据、引用校验通过 | 对 MossSoft 4.8:1 |
| `MossSoft` | `#DFEFE6` | 成功容器底 | — |
| `Gold` / `GoldBrush` | `#9A732D` | 装饰性金属线与旧版兼容 | — |
| `GoldDeep` | `#7A5B24` | 眉题文字 | 对 Canvas 5.5:1 |
| `GoldSoft` | `#F4EBD9` | 提醒横幅底 | — |
| `Sky` | `#3F7C94` | 信息、来源标签（旧版兼容） | 白字其上 4.6:1 |
| `SkySoft` | `#E1EEF3` | 信息容器底 | — |
| `SkyDeep` | `#1F4554` | 信息容器内文字 | — |
| `Scrim` | `#B3101C24` | 模态遮罩 | — |

**旧 token 别名**：Kotlin 与 XAML 旧键（`Paper`、`Pine`、`Signal`、`Rust`、`Sky`、`Gold` 等）保留并映射到上表新值，使既有页面（含兼容视图）自动换肤；新代码必须使用语义名（`Canvas`、`Primary`、`Beacon`、`Iris` …）。

### 3.3 语义用色规则

| 场景 | 底色 | 文字/图标 |
| --- | --- | --- |
| 主按钮 | `Primary`（悬停 `PrimaryBright`，按下 `PrimaryDeep`） | `#FAF9F5` |
| 次按钮 | `SurfaceRaised` | `InkSoft`，描边 `LineStrong` |
| 幽灵按钮 | 透明 | `InkFaint`，悬停 6% 墨色叠层 |
| 当前导航项 | `PrimarySoft` + 左侧 3px `Primary` 条 | `PrimaryDeep` |
| 步骤序号/眉题 | 透明 | `BeaconDeep`（编号）或 `GoldDeep`（眉题） |
| 证据卡/引用标记 | `BeaconSoft` 或左缘 3px `Beacon` | `InkSoft` |
| 过期/冲突/错误 | `EmberSoft` | `Ember` / `EmberDeep` |
| AI 建议、Copilot 回答 | `IrisSoft` 边框 `Iris` 20% | `IrisDeep`；正文仍用 `Ink` |
| 成功/引用校验通过 | `MossSoft` | `Moss` |
| 焦点环 | — | 2px `PrimaryBright`，外移 1px |

---

## 4. 字体与字号

两端共享同一字体角色：**展示（Display）/ 正文（UI）/ 等宽（Mono）**。

- **Windows**：Display = `Segoe UI Variable Display, Microsoft YaHei UI, Segoe UI`；UI = `Microsoft YaHei UI, Segoe UI Variable Text, Segoe UI`；Mono = `Cascadia Mono, Consolas, Microsoft YaHei UI`。
- **Android**：Display = 系统衬线（Noto Serif CJK / 宋体）；UI = 系统无衬线；Mono = 系统等宽。

| 角色 | Windows 样式键 | Android 样式 | 规格 |
| --- | --- | --- | --- |
| 展示标题 | `DisplayTitleTextStyle` | `displaySmall` / `headlineLarge` | 32–34px，SemiBold，行高 1.32，字距 -0.4 |
| 页面标题 | `PageTitleTextStyle` | `headlineMedium` / `headlineSmall` | 23–24px，SemiBold，行高 1.38 |
| 分区标题 | `SectionTitleTextStyle` | `titleMedium` / `titleSmall` | 15px，SemiBold，行高 1.45 |
| 正文 | `BodyTextStyle` | `bodyMedium` / `bodySmall` | 13.5–14px，行高 1.65 |
| 辅助说明 | `CaptionTextStyle` | `bodySmall` + `Muted` | 12px，行高 1.5 |
| 表单标签 | `FormLabelTextStyle` | `labelMedium` | 11.5–12px，SemiBold，字距 0.2 |
| 眉题/步骤号 | `EyebrowTextStyle` | `labelMedium` | 10.5–11px，SemiBold，字距 1.2，`GoldDeep`（步骤号用 `BeaconDeep`） |
| 等宽元信息 | `MonoTextStyle` | 默认等宽 | 11.5px，行高 1.55 |

眉题统一格式：`<工作区名> · <短句>`（如 `案头 · 定题与进度`），不再出现 `01 / 案头` 的斜杠写法；步骤编号只出现在导航和步骤条中。阅读正文（成稿编辑区、证据摘录）使用 15px / 行高 1.75。

---

## 5. 形状、间距与层次

- **圆角**：xs 4 / sm 6 / md 8 / lg 10 / xl 12 / 2xl 16。卡片 12，按钮与输入框 8，对话框 16，标签 999（全圆角）。Android `Shapes`：extraSmall 4、small 6、medium 10、large 14、extraLarge 20。
- **间距刻度**：4 / 8 / 12 / 16 / 20 / 24 / 32 / 40。页面左右留白：Windows 内容 24，Android 20（`ScreenGutter`）。卡片内边距：Windows 18–20，Android 16–18。
- **卡片**：Surface 底 + 1px `LineSoft` 描边 + 12 圆角，无投影；Sunk 卡片用 `SurfaceAlt` 底。
- **层次**：只靠底色、描边与留白区分；禁止在同一屏堆叠超过两层卡片。强调信息用「左缘 3px 色条」或顶部 `SignalRule`（琥珀 34px 短划 + 分隔线）。
- **按钮高度**：Windows 主按钮 38（内边距 20,10），次按钮 38，幽灵按钮 32；Android 主按钮 48，次按钮 40（`OutlinedButton`）。
- **图标尺寸**：导航 20，按钮内 16–18，行内 16，空状态 32。

---

## 6. 图标系统

一套 24 × 24 栅格、1.8px 圆头描边的线性图标，两端共用同一份路径数据（单一来源：`platforms/shared/icons.json`）。Windows 由 `Styles/Icons.xaml` 的路径字符串资源 + `Controls/IconView.xaml.cs` 解析为 `PathGeometry` 渲染（WinUI 3 没有公开的 `Geometry.Parse`，故在控件内实现 `M L H V C Q A Z` 绝对命令子集解析并缓存）；Android 由 `ui/theme/SciArkIcons.kt` 的 `ImageVector` 渲染。

| 名称 | 用途 | 说明 |
| --- | --- | --- |
| `compass` | 01 案头 | 圆 + 指针，代表方向与定位 |
| `search` | 02 发现、检索 | 放大镜 |
| `book` | 03 研读、原文 | 展开的书 |
| `network` | 04 综合 | 三节点论证图 |
| `pen` | 05 成稿 | 钢笔笔尖与书写线 |
| `sliders` | 模型与隐私 | 三条滑杆 |
| `sparkle` | 证据 Copilot、AI 标识 | 四角星 |
| `library` | 项目库、返回启动页 | 档案盒 |
| `back` | 返回 | 左箭头 |
| `forward` | 前往 | 右箭头 |
| `chevronRight` | 列表项进入 | 右尖括号 |
| `refresh` | 刷新、重新检测 | 环形箭头 |
| `add` | 新建、添加章节 | 加号 |
| `close` | 关闭弹层 | 叉号 |
| `check` | 确认、已通过 | 对勾 |
| `review` | 06 复核、提交前检查 | 文稿 + 对勾 |
| `alert` | 警告、核心缺失 | 三角感叹号 |
| `history` | 修订、时间线 | 时钟回环 |
| `quote` | 证据卡 | 引号 |
| `stop` | 停止生成 | 实心方块 |
| `beaker` | 工具与活动 | 实验烧瓶（科研语境替代扳手） |
| `send` | 发送、收入 | 纸飞机 |

规则：描边图标不使用实心填充（`stop`、记号内点除外）；同一按钮内图标与文字间距 6–8px；图标继承文字前景色；禁止再用 Unicode 字符充当图标。

---

## 7. 工作流与导航

### 7.1 研究航线（两端一致）

| 步骤 | 名称 | 用户目标 | Windows 内容 | Android 内容 |
| --- | --- | --- | --- | --- |
| 01 | 案头 | 定题与进度 | 研究问题/摘要/阶段编辑、本地任务入口、六站步骤条、四项读数、下一步建议、证据读数 | 欢迎区、本地任务入口（`ResearchIntent`）、六站步骤条、四项读数、档案编辑、常用入口卡片 |
| 02 | 发现 | 检索与收入 | Crossref/OpenAlex 检索、文献库 | 文献雷达、校园来源、PDF/RIS 导入（复用既有页面） |
| 03 | 研读 | 段落与证据 | 段落检索、摘为证据、证据卡管理 | 索引状态、段落检索、证据卡 |
| 04 | 综合 | 论证与裁决 | 证据矩阵、断言—证据连接确认/拒绝 | **新增**：断言连接确认/拒绝（桌面完成 AI 建议生成） |
| 05 | 成稿 | 写作与修订 | 结构化章节、自动保存、AI 建议收件箱、修订时间线 | 结构化章节编辑、建议处理、修订恢复 |
| 06 | 复核 | 提交前核查 | 文稿复核：证据支撑、数字溯源、断言状态、绝对化表述、客观中性、局限讨论；问题卡片与导出式「复核清单」 | 同一套 `review.run` 核心规则的复核页（从成稿或案头的「提交前复核」进入，全屏返回成稿） |
| 工具 | 模型与隐私 | 模型配置、密钥、Token 预算、数据目录 | 左栏底部工具按钮 + 头部快捷入口 | 顶栏右侧滑杆图标 / 案头「连接模型」卡片（不再占底部标签） |
| 工具 | 工具与活动 | 计算任务、Git、长文、诊断等桌面工具 | 左栏底部工具按钮 | 不提供（重活留在 Windows） |

**设计意图**：模型配置是低频维护性的工具，不应和「案头/发现/研读/综合/成稿」这些每天使用的研究步骤并列在底部导航里。Android 因此把第 4 个底部位置还原给「综合」，把「模型与隐私」移到顶栏图标和案头入口；这样两端的底部/侧边导航拥有相同的五个日常目的地。Windows 左栏显示完整的六站航线（含 06 复核），Android 因底部导航最多五个目的地，把「复核」作为成稿与案头都可达的提交前流程页，编号仍为 06。

### 7.2 Windows 布局

```
┌──────────────────────────────────────────────────────────────────────────────┐
│  ▣ SciArk  科研方舟                                         ─   □   ✕        │ 44px 标题栏
├──────────────┬───────────────────────────────────────────┬───────────────────┤
│ 项目卡片      │ 眉题 · 02 发现                            │  ✦ 证据 Copilot       │
│ 阶段徽标      │ 标题 / 研究问题摘要           [Copilot 开关]  │ 范围 · 模型       │
│              ├───────────────────────────────────────────┤ ───────────────── │
│ 研究航线      │                                           │ 回答 / 证据卡片    │
│ 01 案头  ·10 │            内容区（最大 1080）              │                   │
│ 02 发现  ·10 │                                           ├───────────────────┤
│ 03 研读  ·4  │                                           │ 输入框 + 发送      │
│ 04 综合  ·2  │                                           │ 审阅当前段         │
│ 05 成稿  ·3  │                                           │                   │
│              │                                           │                   │
│ 模型与隐私    │                                           │                   │
│ 工具与活动    │                                           │                   │
│ 项目库        │                                           │                   │
└──────────────┴───────────────────────────────────────────┴───────────────────┘
  232px 左栏                     内容                                  340px Copilot（默认折叠）
```

- **左栏 232px**：顶部分区为品牌标记与项目卡（项目标题 + 阶段徽标 + 本地优先说明）；中部为「研究航线」六个导航按钮（01 案头 … 06 复核），每个按钮为左侧图标 + 名称 + 右侧编号，当前项 `PrimarySoft` 底 + `PrimaryDeep` 前景；底部为工具区（模型与隐私、工具与活动、返回启动页），分隔线上方显示版本号。
- **案头任务入口**：顶部「今天想推进什么？」输入框 + 开始按钮 + 六个建议 chip，由本地关键词规则 `ResearchIntent`（不调用模型）映射到对应航线步骤；下方是六站「研究路线」步骤条，按项目阶段高亮当前步骤。未识别的输入给出诚实的本地提示与建议，不假装理解。
- **快捷键**：`Ctrl+1…6` 切换 01–06 站，`Ctrl+Shift+C` 展开/收起 Copilot，`Ctrl+K` 聚焦案头任务入口，`Esc` 停止正在进行的 Copilot 生成。
- **内容区**：最大宽度 1080，左右 24 留白；页面头包含眉题、标题、说明三段式。
- **Copilot 面板 340px**，默认折叠；展开时左栏收起为 0，保证正文宽度 ≥ 640。面板头部使用 Iris 标识与 `sparkle` 图标。
- **全局**：当前导航项左缘条、计数徽标、步骤用 Beacons 只在「当前步骤编号」出现。

### 7.3 Android 布局

- **顶栏**：左侧品牌标记（36dp），中间项目标题 + 一行元信息（`01 案头 · 阶段 文献`），右侧一个 `sliders` 图标按钮进入「模型与隐私」；次级页面（项目库/新建）保留返回箭头。
- **底部导航**：五个目的地（案头/发现/研读/综合/成稿），每项 = 22dp 图标 + 11sp 标签；选中项使用 `PrimarySoft` 胶囊底 + `PrimaryDeep` 图标文字，未选中 `Muted`；不再使用「代码 + 字符」。
- **Copilot 入口**：右下角 56dp 圆形按钮，`Primary` 底 + 白色 `sparkle` 图标（不再是「问」字），点击打开 Copilot 对话框。
- **案头**：顶部欢迎区（眉题 + 项目标题 + 阶段），本地任务入口（一句话输入框 + 建议 chip + `ResearchIntent` 本地路由），「研究航线」步骤条（六个节点：编号 + 名称，按阶段高亮），进度读数四宫格（文献/证据/断言/修订），档案编辑卡，下一步与常用入口卡片（发现/研读/综合/成稿/复核/模型）。
- **综合**：四项读数（证据卡 / 断言连接 / 待确认 / 已接受）+ 断言卡片列表：状态徽标（待确认 BeaconSoft / 已接受 MossSoft / 已拒绝 EmberSoft）、断言文本、证据关系、分数、接受/拒绝按钮；空状态引导回到研读。
- **复核**：顶部说明「本地规则复核 · 不上传正文」与重新复核按钮；四项读数（发现总数 / 高优先 / 已处置 / 待处理）+ 处置分布；筛选 chip（全部 / 高优先 / 待澄清 / 提示 / 待处理 / 需补材料）；发现卡片按「观察 / 可能的合理解释 / 建议核查的问题」三问结构呈现，附原文摘录锚点、五态处置 chip 与备注对话框；成稿页的「提交前复核」卡片与案头入口都可进入，全屏返回成稿。

### 7.5 复核（Review）：对生成的论文做提交前核查

复核是 06 站，回答「这篇由我（或 AI）生成的稿子，哪些地方需要我回去核对原文」。它借鉴 super-anon-sci 的双轨审查思路，全部在本地由核心确定性执行（不调用模型、不上传文本），沿用其**客观中性**铁律：只陈述可核验的观察，不指控作者，不给出「造假/抄袭」类结论。

**核心 RPC `review.run`**：输入 `{ projectId, draftId? }`（缺省取最近文稿），输出 `{ schema: "sciark-review@1", projectId, draftId, checkedAt, summary, findings[] }`。每条 finding 固定包含：

| 字段 | 含义 | 界面呈现 |
| --- | --- | --- |
| `severity` | `high` / `clarify` / `note` | 徽标：`高优先待核查`（EmberSoft/Ember）、`建议澄清`（BeaconSoft/BeaconDeep）、`细节备忘`（SurfaceAlt/InkFaint） |
| `category` | `citation` / `statistics` / `logic` / `language` / `structure` | 分类 chip + 图标 |
| `title` | 一句话问题类型 | 卡片标题 |
| `anchor` | `{ sectionKey, sectionTitle, paragraphIndex, snippet }`（`paragraphIndex = -1` 表示不锚定到段落） | 眉题：`章节名 · ¶段落` + 等宽摘录 |
| `observation` | **客观复核证据**：确定性检查到的文本事实（引用的词、数字、状态） | 「观察」字段 |
| `alternative` | **替代性良性解释**：不涉及不端行为的合理解释 | 「可能的合理解释」字段 |
| `question` | **可操作的核查建议 / 给作者的澄清问题** | 「建议核查」字段 |

**确定性检查项（v1）**：

| 检查 | category | 默认 severity | 说明 |
| --- | --- | --- | --- |
| 数字与统计表述无证据来源 | statistics | clarify | 段落含百分比、小数、`p<.05` 类统计量、`n =`、`倍` 等定量 token，但归并后的 token 未出现在任何有效证据卡摘录中 |
| 事实/因果表述未连接证据 | citation | clarify | 段落含「表明/显示/导致/显著/研究表明…」等断言词或定量 token，长度 ≥ 40 字，且该段没有任何断言连接 |
| 断言连接待确认 / 已拒绝 / 已过期 | logic / citation | clarify / note / high | 直接读取 `claim_links` 状态；锚点段落越界单独报告 |
| 证据卡待复核 | citation | clarify | `evidence_cards.status != active`（来源变化后 stale） |
| 绝对化 / 过度声称表述 | language | clarify | 「首次、前所未有、填补空白、完全证明、绝对、最先进…」 |
| 主观定性 / 指控性措辞 | language | clarify | 「造假、伪造、篡改、抄袭、学术不端、欺诈…」，只提示改为中性表述并给澄清建议 |
| 章节尚无正文 | structure | note | 空章节或空文稿 |
| 未见局限性讨论 | structure | note | 通读所有段落未出现「局限/不足/限制/未来研究/展望/limitation」 |

类型严格限于 `invalid_params`（缺少 projectId、参数未知字段）与 `not_found`（课题或文稿不存在）。复核不写数据库、不产生修订，重复执行结果一致（除 `checkedAt`）。协议细节见 `protocol/native-core-v1.md`「复核」一节。

**处置 `review.decide`**：输入 `{ projectId, fingerprint, disposition, note? }`，其中 `disposition` ∈ `pending` / `resolved` / `needs_material` / `false_positive` / `cannot_verify`，`note` 最长 1000 字；按 `(project_id, fingerprint)` 幂等 upsert 到迁移 `003_review_decisions` 的 `review_decisions` 表。处置不会改写 finding 的确定性内容，只记录人的判断；再次 `review.run` 时按 fingerprint 合并回显。Windows 与 Android 均提供「复制/导出复核清单」，把当前发现与处置整理成可粘贴的审计式文本。

**界面规则**：复核页只展示清单，不提供「自动修改」；每条卡片都保留三问结构（观察 / 合理解释 / 建议核查），底部说明「复核为确定性文本规则，不能替代同行评审或作者判断」。生成式 AI 相关复核（改写保真校验）仍留在成稿与 Copilot，使用 Iris 色，不混入本地规则复核。

### 7.6 逐句精讲与发送前脱敏（0.23）

**逐句精讲（知阶 Knowledge Ladder → `copilot.explain`）**：

- **入口**：Android 研读命中卡片新增「逐句精讲」按钮，直接以该段落为原句打开逐句精讲；Copilot 对话框可在「证据问答 / 逐句精讲」间切换。Windows 研读结果卡片有「逐句精讲」，Copilot 面板底部也有「逐句精讲 · 只发送选中原句」。
- **输入与边界**：原句 4–1200 字（必填）、前后文 ≤1600 字（可选）、读者背景 ≤300 字（可选，如「软件工程大一，会数组和循环，没学过线性代数」）；核心 `ai.tasks.prepare` 的 `copilot.explain` 只把这三项与可选的少量证据编入提示，**不发送整篇论文**；`egress` 除总字符数与可选证据计数外，还报告 `sentenceChars / contextChars / backgroundChars`。
- **输出契约**：三档固定小节 `【通俗易懂】【专业解读】【深入探究】`，每档包含「这句话在说什么」「拆开看」「前置与关联概念」；引用证据时使用 `[P#]`。`ai.verify` 对 `copilot.explain` 检查三档小节（`missing_section`）、三问结构部分（`missing_part`）与 `[P#]` 是否落在实际发送的 `evidenceIds` 内；未发送证据时不强制引用。校验失败会在结果卡片上明确提示，不自动采纳。
- **交互**：沿用统一出口确认（目标端点、模型、出站字符数、脱敏摘要），流式输出、可停止，停止后保留已接收部分并标注未完成校验；不写数据库、不修改文稿，作为只读辅助留在 Copilot 输出面板。

**发送前脱敏（研序 → 客户端本机规则）**：

- Windows `Models/Redaction.cs` 与 Android `data/RedactionRules.kt` 在消息离开设备前把邮箱、中国大陆手机号、18 位身份证号与 IPv4 替换为 `[邮箱1]` / `[手机号1]` / `[证件号1]` / `[IP1]` 等占位符；同一请求内跨消息共享编号映射，保持指代一致。
- 映射只存在于单次发送的内存中，不落盘、不上传；出口确认对话框显示「发送前脱敏：将替换 N 处（邮箱 … / 手机号 … / 证件号 … / IP …）」；未检测到时也如实说明。
- 自动识别有边界（不猜测姓名、机构、项目名），因此出口确认仍保留人工复核提示；本地检索、证据卡、复核与数据库内容不受脱敏影响（只作用于外发消息与嵌入输入）。
- 与 `review.run`、证据卡字面校验共同体现「未核实就如实标注、不编造参考文献与结论」的科研诚信原则。

### 7.4 启动页（Windows / Android）

- **Windows**：两栏布局，最大宽 1120。左栏为品牌区：64px 标记、眉题 `SCIARK · 科研方舟`、展示标题「从问题到成稿，每一步都能回到原文的一句证据。」、说明文案、主按钮「新建课题」与次按钮「打开 .sciarkproj 文件」；右栏为「最近课题」列表（卡片：首字徽标、标题、阶段标签、研究问题摘要、领域/类型/更新时间、进入箭头）与刷新按钮。底部状态条显示核心状态胶囊、数据目录与版本。核心缺失与存储恢复横幅横跨两栏，保持在最上方。
- **Android**：顶栏（标记 + `SciArk` + 刷新图标）；欢迎卡片（标记 + 标题「把研究，安放在一处。」+ 说明 + 主按钮「新建研究项目」+ 次按钮「打开项目文件」）；「最近项目」列表；页脚（内核来源与本地优先说明）。
- **文案**：移除「Windows 原生预览」「NativeCore 契约 v1」「M1 + M2」等开发期字样；保留核心缺失时的技术详情（那是排障信息）。

---

## 8. 窗口规格（Windows）

| 项目 | 规格 |
| --- | --- |
| 默认尺寸 | 1360 × 860 逻辑像素（1440×900 屏幕留出任务栏与边距） |
| 最小尺寸 | 1080 × 720（左栏 232 + 正文 640 + Copilot 折叠余量） |
| 首次位置 | 主显示器工作区居中 |
| 位置记忆 | `%LOCALAPPDATA%\SciArk\window-state.json`：`{ "x", "y", "width", "height" }`；启动时校验：宽高不小于最小值、保存位置锚点（x+64, y+32）仍在某块显示器内，否则丢弃并回到默认居中；越界矩形钳制回工作区；移动/缩放后 650ms 防抖写入，关闭时再写一次；最大化/最小化状态不覆盖上次恢复矩形 |
| 标题栏 | 44px 高，内容延伸到标题栏；左侧 22px 标记 + `SciArk` + 分隔线 + `科研方舟 · 子午线工作台`；右侧系统按钮区保留 150px 拖拽留白 |
| 标题栏按钮 | 透明底；前景 `InkFaint`；悬停底 `SurfaceSunk`；按下底 `Line`；非活动前景 `Muted` |
| 窗口图标 | `Assets/SciArk.ico`（16/32/48/64/256 px，品牌标记），输出到可执行文件目录 |

Android 侧窗口相关规格：状态栏透明、浅色图标；导航栏底色 `Canvas` `#F1F0EA`；启动窗口背景 `Canvas`，避免冷启动白闪。

---

## 9. 组件规格

- **Pill / 标签**：全圆角；状态标签默认 `PrimarySoft` / `PrimaryDeep`；AI 标签 `IrisSoft` / `IrisDeep`；警告 `BeaconSoft` / `BeaconDeep`；错误 `EmberSoft` / `EmberDeep`；成功 `MossSoft` / `Moss`。字号 10–11，SemiBold，字距 0.4。
- **步骤号**：两位数字 `01`–`05`，等宽或表格数字，`BeaconDeep`，11px，字距 1。
- **参考文献行（`ReferenceRow`）**：替代文献库中的大卡片。布局为：勾选框 / 标题（14px SemiBold，最多 2 行）/ 元信息行（作者前 3 位 et al. · 年份 · 期刊或会议，`Muted` 12px）/ 右侧来源徽标与 DOI 等宽小字。默认高度约 64px，可直接扫读十几条。Windows 用 `ReferenceCardBorderStyle`，Android 用 `ReferenceRow` composable。
- **证据卡**：左侧 3px 琥珀条 + `BeaconSoft` 底（Windows `SunkCardBorderStyle` 派生 `EvidenceCardStyle`），顶部一行是「来源标题 · 作者 年份」与右侧等宽定位（如 `§3 · ¶2`），正文摘录 14–15px 阅读字体，底部为状态 chip 与操作。
- **引用键 chip**：`[P3]`、`[E12]` 等以等宽 11px、`BeaconSoft` 底、`BeaconDeep` 文字、4px 圆角呈现，正文中保持醒目但不抢视线。
- **读数卡（`MetricTile`）**：`SurfaceAlt` 底、10 圆角、内边距 12×14；顶部等宽 10px `Muted` 标签，下方 24px Display 数字（`Ink`），底部一行 11px `InkFaint` 说明（如「较昨日 +2」或「待确认 1」）。四项读数（文献 / 证据 / 断言 / 修订）在两端同样呈现。
- **输入框**：SurfaceRaised 底，Line 描边，8 圆角，聚焦 1.5px Primary 描边；占位文字 Muted。
- **对话框**：SurfaceRaised 底，16 圆角，1px Line 描边，内边距 24；遮罩 Scrim。
- **通知条**：DemoCore / 提醒 = BeaconSoft + Gold；错误 = EmberSoft + Ember；成功 = MossSoft + Moss；圆角 10，内边距 12×10。

---

## 10. 实施映射

| 层 | 文件 | 改动 |
| --- | --- | --- |
| 共享图标源 | `platforms/shared/icons.json`、`scripts/gen-icons.mjs` | 24 栅格路径与生成器（Windows 字符串路径 + Android ImageVector） |
| 核心复核 | `core/sciark-core/src/review.rs`、`dispatch.rs`、`workspace.rs`（迁移 `003_review_decisions`）、`tests/review_v1.rs`、`protocol/native-core-v1.md` | `review.run` / `review.decide` 确定性复核 RPC、处置存储与协议文档 |
| 核心 AI 任务 | `core/sciark-core/src/ai.rs`、`tests/ai_tasks_v2.rs`、`protocol/native-core-v1.md` | 新增 `copilot.explain`（三档逐句精讲提示 + 出站核算 + 结构/引用校验），`ai.tasks.list` 同步暴露 |
| Windows 主题 | `platforms/windows/SciArk.WinUI/Styles/Theme.xaml` | 新色值、旧键别名、框架控件 ThemeDictionaries |
| Windows 控件 | `Styles/Controls.xaml`、`Styles/Icons.xaml`（生成）、`Controls/IconView.xaml(.cs)`、`Controls/BrandMark.xaml(.cs)`、`App.xaml` | 圆角/字号/发现卡样式、图标路径解析控件、品牌标记、图标字典合并 |
| Windows 壳 | `MainWindow.xaml(.cs)` | 44px 标题栏品牌、1360×860 / 1080×720、位置持久化、标题栏配色 |
| Windows 启动页 | `Views/LaunchPage.xaml` | 两栏布局、品牌标记与图标、文案 |
| Windows 工作台 | `Views/ResearchDeskPage.xaml(.cs)`、`Models/ReviewModels.cs`、`Models/ResearchIntent.cs`、`Models/Redaction.cs` | 232px 航线左栏、本地任务入口与步骤条、评审面板（统计/筛选/发现卡/处置/备注/清单）、Copilot 逐句精讲（`copilot.explain`）、发送前脱敏与出口确认、快捷键、Copilot 面板 |
| Android 主题 | `ui/theme/Color.kt`、`Theme.kt`、`Type.kt` | Meridian 色板与别名、圆角、字号 |
| Android 图标 | `ui/theme/SciArkIcons.kt`（生成）、`components/SciArkComponents.kt` | ImageVector 图标、品牌标记、MetricTile / QuickEntryCard / 顶栏与导航组件 |
| Android 航线 | `ui/companion/*`、`ui/launch/*`、`data/WorkspaceContracts.kt`、`data/ProjectRepository.kt`、`data/CoreContract.kt`、`data/DemoCore.kt`、`data/RedactionRules.kt` | 六站研究路线与五站底部导航、案头任务入口（`ResearchIntent`）、综合页、复核页（DTO + 仓库调用 + 处置/备注）、Copilot 双模式（证据问答 / 逐句精讲 `copilot.explain`）、发送前脱敏、模型入口迁移、启动页 |
| Android 资源 | `res/values/colors.xml`、`themes.xml`、`drawable/ic_launcher_foreground.xml` | 启动背景、图标 |
| 测试 | `core/sciark-core/tests/review_v1.rs`、`ai_tasks_v2.rs`、`app/src/test/.../ReviewContractsTest.kt`、`ResearchIntentTest.kt`、`RedactionRulesTest.kt`、`CopilotExplainContractsTest.kt` | 复核规则/处置/校验、AI 任务契约、Android 契约与本地路由/脱敏单测 |

兼容视图（`WorkspacePage`、`WritingCabinView` 等）不单独改版，它们引用同一批 token，随主题自动换肤。

---

## 11. 验证记录

- **Rust 核心**（Fedora WSL，已通过 rustup 安装 stable 1.100.1 + rustfmt + clippy，并添加 `x86_64-pc-windows-gnu` 目标）：`cargo test --workspace --offline`、`cargo fmt --all -- --check`、`cargo clippy -p sciark-core --all-targets --offline -- -D warnings` 通过；`review_v1` 4 项、`ai_tasks_v2` 10 项（含 `copilot.explain` 3 项）测试通过。
- **Windows 原生核心**：使用 `x86_64-w64-mingw32-gcc` 链接器从 Fedora 交叉编译 `sciark_core.dll`（含 `review.run` / `review.decide` / `copilot.explain`），NativeCore Probe 218/219（唯一失败为与 Python 路径相关的既有环境检查），并替换进 Windows 发布包。
- **Windows**：`dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` — 0 警告 / 0 错误。
- **Android**：`gradlew.bat --no-daemon testDebugUnitTest assembleDebug`（JDK 21）— 测试与构建通过（含 `RedactionRulesTest` 与 `CopilotExplainContractsTest`）；JNI 库已用 NDK r27 重新编译 `arm64-v8a` / `x86_64` 两个 ABI，包含 `review.run` / `review.decide` / `copilot.explain`。
- **已知环境限制**：`platforms/android/app/src/main/jniLibs/*/libsciark_jni.so` 为构建产物且不随提交更新，干净检出后需按 `docs/DEV-SETUP.md` 重新交叉编译并替换，旧 `.so` 下相关页面会显示明确错误提示。

---

## 12. Phase 6 体验收敛（0.29.0）

- **Windows 新手引导**：研究工作台内置「研究入门」六步清单（连接模型 → 检索文献 → 收入课题文献库 → 摘录证据卡 → 生成/确认断言建议 → 采纳建议与复核），按本机数据真实进度打勾，支持「继续下一步」「刷新进度」「跳过引导」与随时重新打开（标题栏按钮或 `F1`/`Ctrl+Shift+H`），跳过状态保存在本机 `onboarding.json`，不写数据库；文案强调本地完成与密钥只存本机。
- **键盘与焦点**：保留 `Ctrl+1..6` 六站切换、`Ctrl+Shift+C` Copilot、`Ctrl+K` 任务入口、`Esc` 停止生成，新增 `Ctrl+Shift+H`/`F1` 引导、`Ctrl+Shift+M` 模型与隐私、`Ctrl+Shift+R` 刷新当前站；切站后焦点落在该站主输入框；导航按钮带快捷键提示与顺序 TabIndex。
- **高 DPI 与窄屏**：窗口宽度 ≥1100 左栏 232px、860–1099 为 184px、<860 收窄为 72px 图标栏（隐藏品牌文字与标签，ToolTip 保留），内容区保持横向不滚动、纵向可滚动；`app.manifest` 保持 PerMonitorV2 感知。
- **旧兼容页边界**：`WorkspacePage` 顶部固定「旧版兼容工作区」提示条与「打开研究工作台」入口；旧版写作/诊断/长文模块内提示推荐路径在「研究工作台」，不再与六站主路线竞争入口。
- **Android 伴侣**：启动页与案头新增「研究入门」清单（可跳过、可重新打开），长文、本地 ONNX 模型、批量与重计算步骤用统一「在 Windows 完成」提示；新增仪器化验收源集与 `testInstrumentationRunner`，签名配置沿用 `SCIARK_KEYSTORE_*` 并增加 `verifyReleaseSigningConfig` 任务。
- **可选本地重排**：`LocalRerank` 对 `bge-reranker-v2-m3` 保持 `pending-pin`（未固定 SHA-256、不下载），检索排序走确定性词法回退并记录回退原因；不冒充已交付 ONNX 重排。

---

## 13. Meridian 2.0 信息架构与交互式引导（0.31 前置基座）

### 13.1 为什么升级
随着 0.25–0.30 功能持续增加，每个站点内垂直堆叠了 6–9 张全宽卡片，导致频繁长距离滚动；启动页被展开的更新表单打断；新手引导只在案头显示，切到其他站点后失去操作上下文。Meridian 2.0 通过以下五项结构升级为后续 Phase 7–15 提供干净可扩展的槽位：

1. **站点分段子标签条（Sub-Tab Bar）**：Windows 与 Android 在内容密度较高的站点（研读/综合/成稿/复核，以及 Windows 案头/发现）提供胶囊分段标签条，每次只聚焦当前任务组，并保留「全部」或默认主视图，避免重复堆叠。
2. **左栏实时遥测与激活态指示**：Windows 左栏六个站点按钮增加左侧 3px `Primary` 激活条与右侧紧凑计数徽标（文献数 / 证据数 / 待确认断言 / 待审建议 / 待处理复核）；修复左栏/顶栏背景刷为 `SurfaceBrush`，六站眉题统一为 `<站点> · <短句>`。
3. **`Ctrl+K` 全局命令面板**：居中模态搜索浮层（`ScrimBrush` 遮罩），支持按名称、分类、别名过滤六站、子标签、工具入口（模型与隐私 / 新手引导 / 概念速览 / Copilot / 刷新），回车即跳；无匹配项时退回本地 `ResearchIntent` 建议。
4. **启动页聚焦**：Hero 下方直接展示「最近课题」列表，GitHub Release 更新配置表单默认折叠至「更新设置 ▾」开关内，仅保留紧凑的一行状态与「检查更新」操作；并增加「新手 60 秒速览」入口。
5. **跨站交互式新手引导**：
   - **跨站伴随引导条（Coach Bar）**：在工作台主内容区顶部跨站点显示，带 6 个可点击步骤圆点、当前步骤说明、到达目标站点后的本页操作提示（`CoachTip`）、进度读数以及「上一步 / 去执行 / 概念速览 / 下一步 / 收起」。
   - **4 页交互式概念速览向导**：涵盖 ① 六站研究航线 ② `[P#]` 原文证据锚点与过期检测 ③ AI 建议收件箱与本地隐私 / 三种模型连接对比 ④ `Ctrl+K` 与快捷键高效工作流。
   - **Copilot 顶栏上下文用量 Chip**：以确定性规则估算当前提示/证据/输入 tokens 与窗口占比，使用 `ok`（Moss）/ `near_limit`（Beacon）/ `over_limit`（Ember）语义色提示，不自动截断用户内容。

### 13.2 Phase 7–15 槽位映射
| 新能力 | 归属 UI 槽位 |
| --- | --- |
| 上下文用量估算（7.1） | Copilot 顶栏 Chip（Windows / Android） |
| 三层可审阅记忆（7.2） | 01 案头 · 记忆 / Copilot 检查器 |
| 本地 Skill 库（7.4） | 模型与隐私 → 技能库子页 |
| 跨模型对抗审稿（8.1） | 06 复核 · 对抗审稿 |
| 工作流检查点（8.2） | 独立工作流抽屉 / 工具入口 |
| 计划日历（9.1） | 01 案头 · 计划 |
| 过程时间线与回放（9.2） | 05 成稿 · 修订 / 工具与活动 |
| 文献筛选与 PRISMA（10.1） | 02 发现 · 筛选 |
| 交付物导出（10.2） | 06 复核 · 报告 |
| 复习卡（11.1） | 01 案头 · 复习 |
| 隐私扫描与数据库健康（15.1–15.2） | 模型与隐私 → 安全与健康子页 |

---

## 14. Meridian 4.0：证据主干驱动的三层渐进工作台（桌面端 + 移动伴侣架构重构）

### 14.1 三层信息架构（L0 / L1 / L2）
- **L0 极简常驻壳层**：40px 顶部跨站上下文栏（品牌、全局课题下拉、居中 `Ctrl+K` 全局对象检索/命令条、校园网会话指示、后台活动浮层、右侧停靠式 Grounded Copilot 开关）；左侧航线导轨严格只保留 **01–06 六站**（带实时待办计数徽标）+ 底部独立 `⚙ 设置与运行时`（`Ctrl+,`）入口。
- **L1 六大高频分栏工作台**：全屏 2–3 栏布局，通过 `WorkspaceTarget` 深链契约（`platforms/desktop/src/lib/workbench.ts`）打通跨站穿透：
  - `01 案头`：课题驾驶舱（研究问题就地编辑、可点击 6 站航线条、动态「下一步」行动条、4 项资产 KPI 跳转卡、计划待办 + SRS 单卡翻转复习）。笔记与术语迁回 `03 研读`。
  - `02 发现`：开放学术检索 + 3 步引导式校园网面板 + **邮件式左右两栏键盘 PRISMA 分诊台**（`I` 纳入 / `M` 待定 / `E` 排除 / `↑↓` 切篇），支持原生文件选择与拖拽导入（PDF/DOCX/RIS/BibTeX/Zotero JSON）。
  - `03 研读`：**三栏沉浸精读取证台**（左文献与材料目录 + 拖拽导入、中原文划词精读 / PDF 交互式归一化矩形框选标注、右证据/标注/全库检索/笔记/术语分析 Inspector）。划选文字即弹浮动微工具条（摘证 / 精讲 / 记笔记 / 术语）。
  - `04 综合`：**文献 × 维度证据抽取矩阵**（行绑定真实课题文献，右侧点选证据卡绑定与回跳原文）+ **论证与冲突工作板**（冲突置顶、接受/拒绝、共识仪表、确定性重算）+ 研究版图与 2 跳引文遍历。
  - `05 成稿`：**IDE 式三栏学术写作台**（左大纲 & 可插入证据素材、中专注写作 / 单一事实源派生 LaTeX/Typst 并排预览 / 中英双语对照 + Inline Diff 部分采纳、右统一问题与复核 / 建议 / 实时引文 / 可读导出）。
  - `06 复核`：**四步出版级签发漏斗**（1 确定性全景体检 + 前往正文修改 → 2 独立对抗审稿 → 3 AI 合规护照 → 4 交付物打包与只读分享令牌）。
- **L2 场景化渐进披露**：模型与 DPAPI 密钥、Python/R/Tectonic 运行时与计算任务、LAN 协作与 E2EE 同步冲突、记忆/技能/MCP、存储/备份/隐私审计统一收拢至 `SettingsModal`；调试控件（回环 PoC、原始 JSON 检查器、SSE 测试台）默认隐藏在「开发者调试模式」开关下。

### 14.2 Grounded Copilot 与双端分工
- 桌面端 Copilot 升级为右侧**非遮罩停靠分栏**，统一走 `search.query` → `ai.tasks.prepare` → 本机脱敏（`src/lib/redaction.ts`）→ 内联 Iris 紫出站确认卡（含脱敏预览与预算检查）→ SSE 流式可停止 → `ai.verify`（`[P#]` 验真与点击回跳原文）→ `ai.usage.record` / `explain.record`。
- Android 伴侣维持既有 5 站底部导航与纯 Kotlin 规则契约，新增案头动态「下一步」引导条、复核发现与断言卡片到正文章节的深链跳转（`openDraftSection`），并在重型排版/导出子页明确标注由桌面端完成。
