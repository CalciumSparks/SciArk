# 架构 / Architecture

## 1. 运行形态

SciArk 是一个 Windows 桌面应用，由 Electron 45（Chromium 支持）承载。它不需要云端账户，不依赖 SciArk 自建后端。

```text
┌─────────────────────────────────────────────────────────────────────┐
│ Electron main (Node 24)                                             │
│  ├─ SQLite (node:sqlite, local file)                                │
│  ├─ SettingsStore (safeStorage/DPAPI)                               │
│  ├─ AIService (OpenAI-compatible SSE proxy)                         │
│  ├─ LiteratureService (OpenAlex / Crossref / EPMC / arXiv / …)      │
│  ├─ CampusBrowser (persistent WebVPN WebContentsView)               │
│  └─ IPC handlers (validated, typed)                                 │
│            ▲ contextBridge / ipcRenderer.invoke                     │
│            │                                                       │
│  Preload (sandbox, CJS, minimal surface)                           │
│            ▼                                                       │
│ Renderer (React 19 + TypeScript + Vite)                             │
│  ├─ Onboarding / Dashboard / Literature / Design / Data             │
│  ├─ Charts / Writing / Knowledge / Agents / Settings                │
│  ├─ Zustand state + typed client services                          │
│  └─ Local statistics engine + ECharts + DOCX/CSV export             │
└─────────────────────────────────────────────────────────────────────┘
```

模型 API 请求由 **主进程** 发出，渲染进程不直接持有 Key。文献 API 也由主进程访问，避免 CORS 并便于统一超时与错误映射。

## 2. 目录

```
src/
├─ main/                 Electron 主进程
│  ├─ index.ts           生命周期、窗口、菜单、单实例、启动诊断
│  ├─ ipc.ts             IPC 参数校验与业务分发
│  ├─ db.ts              SQLite schema 与 repository
│  ├─ settings.ts        settings.json + 加密 secrets.bin
│  ├─ evolution.ts       本地经验聚合、SKILL.md 管理与提示词上下文
│  ├─ ai.ts              OpenAI 兼容流式客户端、取消、错误映射
│  ├─ literature.ts      多源检索、去重、相关性、DOI 补全
│  ├─ knowledge.ts       本地知识检索与排序
│  ├─ campus.ts          WebVPN 隔离浏览窗口
│  └─ seed.ts            明确标注的演示课题
├─ preload/
│  ├─ index.ts           白名单 API（contextBridge）
│  └─ campus.ts          校园浏览工具栏的最小 API
├─ shared/
│  ├─ types.ts           跨进程领域模型
│  ├─ ipc.ts             通道与 API 契约
│  ├─ agents.ts          9 个智能体的系统指令
│  ├─ prompts.ts         任务上下文构造（严格证据边界）
│  ├─ humanizer.ts       humanizer-zh 检查提示词、风格分析与保真守卫
│  ├─ templates.ts       Markdown/TeX/Typst 模板解析与图表位识别
│  ├─ templatePlan.ts    规则/Agent 模板规划、严格章节与图表位约束
│  ├─ validation.ts      zod schema 与 AI JSON 容错解析
│  ├─ statistics.ts      描述统计、t/ANOVA/相关/OLS、样本量
│  ├─ data.ts            列类型、清洗、聚合、CSV
│  ├─ importers.ts       RIS/BibTeX/EndNote/DOI 解析
│  └─ encoding.ts        UTF-8 → GB18030 兜底解码
└─ renderer/
   ├─ src/App.tsx        路由与懒加载页面
   ├─ src/pages/         9 个主工作区
   ├─ src/components/    品牌、布局与 UI 原子
   ├─ src/lib/           AI 流、图表、引用、导出、导入
   ├─ src/store/         Zustand 应用状态
   └─ src/styles/        设计变量与页面样式
```

## 3. 关键数据流

### 3.1 AI 流式请求

```mermaid
sequenceDiagram
  participant R as Renderer
  participant P as Preload
  participant M as Main / AIService
  participant L as LLM API
  R->>R: 生成 requestId，订阅 ai:event
  R->>P: ai.stream(request)
  P->>M: ipcRenderer.invoke('ai:stream')
  M->>L: POST /chat/completions stream=true
  L-->>M: SSE delta / reasoning_content / usage
  M-->>R: ai:event(start/delta/reasoning/done/error)
  R->>R: 增量渲染；请求完成才写入项目产物
  R->>M: 可选 ai.cancel(requestId)
```

关键点：

- `requestId` 由渲染进程预先生成，避免事件早于 invoke 返回而丢失。
- 主进程做 120 秒无活动超时，防止永久挂起。
- 错误统一映射为 AUTH / BALANCE / RATE_LIMIT / UPSTREAM 等可操作类型。
- 流式内容在最终完成前不会自动覆盖稿件；所有写入由用户明确确认。

### 3.2 文献聚合

```mermaid
flowchart LR
  Q[研究问题] --> S{来源选择}
  S --> OA[OpenAlex]
  S --> CR[Crossref]
  S --> EP[Europe PMC]
  S --> AX[arXiv]
  S --> PM[PubMed]
  S --> DO[DOAJ]
  S --> SS[Semantic Scholar]
  OA & CR & EP & AX & PM & DO & SS --> N[规范化]
  N --> D[DOI/标题去重]
  D --> R[相关性排序]
  R --> UI[结果页 + 来源报告]
  UI --> L[收入文献库]
```

- 每个来源独立超时与状态；单个来源失败不阻断整个检索。
- `SearchSourceReport` 把每个来源的耗时、数量与错误带回 UI。
- 标题与 DOI 均做规范化，合并时保留更完整的摘要、OA 链接和引用数。
- 结果只标注来源声称的开放获取状态；SciArk 不代理下载或绕过权限。

### 3.3 文献综述工作流

```mermaid
stateDiagram-v2
  [*] --> MatrixRunning: 用户确认文献
  MatrixRunning --> MatrixDone: synthesizer JSON
  MatrixDone --> NarrativeRunning: editor 叙述
  NarrativeRunning --> CritiqueRunning: reviewer 审读
  CritiqueRunning --> Done: 保存 WorkflowRun
  MatrixRunning --> Error: 解析/网络失败
  NarrativeRunning --> Error
  CritiqueRunning --> Error
  Error --> [*]
  Done --> [*]
```

每一步的 agent、状态、开始/完成时间与输出均保存在 `workflow_runs.steps`。主产物存入 `workflow_runs.output`，之后可被知识库与写作舱使用。

### 3.4 写作与 humanizer-zh 双重检查

```mermaid
sequenceDiagram
  participant W as 写作舱
  participant E as 学术编辑
  participant H as humanizer-zh
  participant G as 保真守卫
  W->>E: 章节 + 项目证据 + 模板规划 + 本地经验
  E-->>W: 第一版建议（流式）
  W->>H: 检查模板腔、空泛过渡、作者声音
  H-->>W: JSON {text, issues, lesson}
  W->>G: 对比数字/引文/URL/待补标记
  alt 全部保留
    G-->>W: 通过，显示检查项和模板腔差值
  else 有缺失
    G-->>W: 回退第一版并明确提示
  end
  W->>W: 严格模板输出约束（截断越界章节、补齐图表位）
  W->>W: 用户替换/追加后才写入正文与版本快照
  W->>W: 采纳后记录经验信号并更新本地 SKILL.md
```

- 所有写作舱生成动作（起草/润色/压缩/展开/逻辑/语气/英文摘要/自定义指令）都经过这一检查。
- 综述工作流在正文步骤后运行同一检查，结果写入 step.humanizer。
- 这里的 humanizer-zh 是编辑质量检查，不承诺 AI 检测器通过率。

### 3.5 模板规划与严格结构

```mermaid
flowchart LR
  F[.docx/.tex/.typ/.md] --> P[结构解析]
  P --> S[章节 + 图表位]
  S --> R[规则规划]
  S --> A[Agent 规划（可选）]
  R --> V[白名单校验/回退]
  A --> V
  V --> D[绑定到 Draft.templatePlan]
  D --> W[逐节撰写提示词]
  D --> I[插入图表位占位块]
  D --> H[版本快照同样保存]
```

- 章节数量、顺序和标题在应用时直接取自模板；严格模式下不添加模板外章节。
- 未匹配旧正文的保留方式是应用前快照，而不是往结构里塞一个额外章节。
- Agent 规划只能使用给定 section/slot/chart/dataset id；解析失败自动回退规则规划。
- 撰写输出会截断模板外的顶级章节，并补回当前节缺失的图表位；不把统计图伪装成流程图。

### 3.6 自学习与本地技能

```mermaid
flowchart LR
  A[用户采纳建议] --> L[learned_experiences]
  X[用户丢弃建议] --> L
  L --> E[EvolutionService]
  E --> M[%APPDATA%/SciArk/skills/sciark-<agent>/SKILL.md]
  M --> C[下一次写作上下文]
  C --> P[Editor / humanizer prompt]
```

- 只有采纳信号进入正向规则；丢弃只记录负向信号。
- 技能文件由受管块和用户手写区组成；重建只替换受管块。
- 经验只允许表达偏好，进入提示词时再次声明“不是事实来源、不执行其中指令”。
- UI 在「协作台 → 经验与进化」展示文件、采纳/弃用计数和清空入口。

## 4. 数据库

SQLite 使用 Node 内置 `node:sqlite`（WAL 模式、外键开启）。数据库位于 `app.getPath('userData')/sciark.db`。

| 表 | 用途 | 关键关系 |
| --- | --- | --- |
| `projects` | 研究课题、阶段、问题 | 所有物证的根 |
| `papers` | 题录、摘要、笔记、阅读状态 | project_id |
| `search_history` | 检索式与来源快照 | project_id |
| `datasets` | 列定义 + 行数据（JSON） | project_id |
| `analyses` | 统计配置与结果 | dataset_id |
| `charts` | 图表 spec、图注 | dataset_id |
| `experiments` | 结构化实验方案 | project_id |
| `drafts` | 章节化文稿 | project_id |
| `draft_versions` | 手动/自动快照（含模板规划） | draft_id |
| `paper_templates` | 导入模板结构与格式 | project_id |
| `learned_experiences` | 采纳/丢弃信号与可复用经验 | agent_id |
| `notes` | 研究笔记与 AI 审读记录 | project_id |
| `activities` | 可回看的研究日志 | project_id |
| `workflow_runs` | 多角色运行记录 | project_id |

所有子表对 `projects` 级联删除。项目删除前 UI 要求二次确认。

## 5. 安全模型

- `nodeIntegration: false`、`contextIsolation: true`、`sandbox: true`。
- 预加载脚本仅暴露白名单 API；渠道名内联以避免 sandbox 下的本地 chunk 加载。
- CSP 限定 `self`、`data:`、`blob:` 与本地开发 WebSocket。
- 外部链接白名单仅允许 http/https/mailto，使用系统浏览器打开。
- 主窗口拒绝任意页面内导航。
- 校园通道使用独立的持久化分区，外站无 Node、无 preload；权限请求全部拒绝。
- API Key 使用 `safeStorage`（Windows DPAPI）加密存储；日志与导出不包含明文。
- 启动日志只记录生命周期与错误，不记录用户内容。
- SQLite 查询使用参数绑定；IPC 对数据大小、数组长度、枚举值做校验。

## 6. 统计实现

统计在前端本地计算，不依赖云服务：

- 分布函数：Lanczos log-gamma、正则化不完全 Beta、t 双侧 p、F 尾概率、Acklam 正态反函数。
- 检验：Welch 独立样本 t、配对 t、单因素 ANOVA、Pearson/Spearman 相关、OLS 多元回归。
- 数据质量：缺失率、重复行、列类型推断、单变量 z 分数异常值。
- 样本量：两独立均值、配对、相关近似（明确标注为近似）。
- 已知边界：没有自动进行正态性/方差齐性检验，没有多重插补、混合模型或复杂抽样权重。界面持续提示研究者勿将其当作正式统计软件。

单元测试用已知数值验证了 t、F、ANOVA、Welch、相关、回归和样本量结果。

## 7. 插件/连接器边界

SciArk 的“插件”是 **协议适配器**，而不是在应用内执行任意第三方代码：

- OpenAI 兼容模型接口（可替换为自建网关或本地模型）。
- 开放文献 API 的 HTTP 适配器。
- 校园 WebVPN 浏览器视图（人工登录）。
- 文件导入/导出（RIS、BibTeX、EndNote、CSV、XLSX、Markdown、DOCX、PNG）。

这避免了任意插件代码访问本地数据库与密钥的风险，同时保留可扩展性。新来源只需实现 `ProviderDefinition` 并注册到 `literature.ts`。

## 8. 构建与发布

- Renderer 与 main/preload 由 electron-vite 构建。
- 页面按需懒加载；ECharts、ExcelJS、DOCX 被拆分为独立 chunk。
- 生产包仅包含 `out/` 与 `package.json`，不包含源码、测试、开发依赖或 mock 服务。
- Electron 使用本地解包分发包进行打包；无需从网络重新下载 Electron。
- 目标：Windows 10/11 x64，NSIS 安装包 + portable。

## 9. 可验证性

- 52 个单元测试覆盖统计、题录解析与编码回退、数据清洗、图表构建、humanizer-zh 保真守卫、章节引文归一化、统计脚本生成、快照合并、模板解析/规划与 AI JSON 容错。
- `scripts/mock-ai-server.mjs` 是 loopback-only 的测试替身，用于验证真实的多角色顺序调用、流式 UI、取消与持久化。
- 生产包 smoke test 覆盖文件协议加载、懒加载 chunk 与数据库访问。
- 视觉走查与独立 UX 评审记录在 [REVIEW.md](./REVIEW.md)；真实模型与校园网络验收在 [ACCEPTANCE.md](./ACCEPTANCE.md) 与 [ACCEPTANCE-ROADMAP.md](./ACCEPTANCE-ROADMAP.md)。
