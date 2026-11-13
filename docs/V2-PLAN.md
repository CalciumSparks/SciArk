# SciArk 2.0 设计与实施计划

> 版本：2.0.0 · 日期：2026-11-12 · 状态：实施中
> 目标：把 SciArk 从「单机科研工具箱」升级为「有长期记忆、能调用工具、算得清成本、读得进 PDF、跑得动计算、换得了皮肤」的本地科研智能体工作台。

## 1. 为什么做 V2

1.4.6 已经覆盖检索、综述、实验设计、数据统计、图表、写作、知识库与多智能体编排，但仍有四个结构性缺口：

| 真实问题 | 1.4.x 的现状 | 2.0 的解法 |
| --- | --- | --- |
| 信息分散在 PDF、笔记、检索结果之间，跨来源追问要反复复制粘贴 | 只能对单段文字润色；PDF 只抽文本，没有阅读界面 | 原生 PDF 阅读器 + 高亮批注 + 基于页码的论文问答 |
| 重复劳动：查文献、读摘要、算样本量、跑 Python 要来回切工具 | 每一步都是独立按钮，AI 不知道项目里已有什么 | Pi 研究代理：持久会话 + 项目工具（检索/统计/知识库/文件） |
| 服务响应：长任务一关窗口就丢，失败后要重来 | 统计与代码只在页面内跑，无队列、无日志留存 | 本地计算任务中心：排队、日志、取消、重试、产物 |
| Token 花在哪里、缓存有没有命中、下次会不会更便宜，完全看不见 | 只显示总 token；无账本、无预算、无缓存策略 | 用量账本 + 缓存感知上下文 + 预算面板 + 成本归因 |

同时补齐两类体验：ClawsGo 的「受理/执行解耦、断线可对账」思路，以及 OpenDesign 带来的多主题视觉系统。

## 2. 总体架构

```
┌───────────────────────────── Renderer (React 19) ─────────────────────────────┐
│ Dashboard  Literature(+PDF Reader)  Design  Data  Charts  Writing  Knowledge    │
│ Research Agent  Compute Queue  Settings(Theme/Usage)                             │
│            zustand store · typed window.sciark API · SSE-like events             │
└───────────────────────────────────┬─────────────────────────────────────────────┘
                                    │ contextBridge (sandboxed preload)
┌───────────────────────────────────▼─────────────────────────────────────────────┐
│ Main process (Electron 45, Node 22)                                              │
│  registerIpc ── ProjectStore(Proxy DB) ── SciArkDB(SQLite/WAL)                   │
│       │            │                                                             │
│       │            ├── AIService ── UsageLedger ── ai_usage                       │
│       │            ├── AnnotationsService ── PDF text / paper Q&A                 │
│       │            ├── JobService ── python/R child processes ── compute_jobs     │
│       │            └── PiKernel ── @earendil-works/pi-coding-agent                │
│       │                                   ├── persistent SessionManager           │
│       │                                   ├── custom tools (search/stats/kb)      │
│       │                                   └── models.json ($SCIARK_PI_KEY)        │
│       └── LiteratureService · EvolutionService · CampusBrowser · LanService       │
└───────────────────────────────────┬─────────────────────────────────────────────┘
                                    │
        Project folder: <title>/<title>.sciarkproj · sciark.db · attachments/ ·
                        exports/ · compute/<jobId>/ · .sciark/agent/
```

原则不变：本地优先、AI 不代理、Key 只在主进程、任何 AI 结论都要用户核对；新增能力不得把项目数据传到第三方，除非用户主动发起检索或模型请求。

## 3. 工作流与模块

### W1 共享契约与数据层（Lead）

新增 `src/shared/`：

- `usage.ts`：`UsageRecord`、`UsageSummary`、`UsageSettings`、`UsageFeature`。
- `agentKernel.ts`：`AgentSessionInfo`、`AgentEvent`（delta/message/tool/status/usage/compaction）、`AgentMessage`、`AgentToolCall`。
- `jobs.ts`：`ComputeJob`、`JobKind = 'python'|'r'`、`JobStatus = 'queued'|'running'|'succeeded'|'failed'|'cancelled'|'interrupted'`、`RuntimeInfo`。
- `annotations.ts`：`PdfAnnotation`、`AnnotationInput`、`PaperText`、`PaperAskRequest/Result`。

扩展 `types.ts`：

- `UISettings.theme: ThemeId`，`ThemeId = 'voyage'|'observatory'|'herbarium'|'celadon'`。
- `AppSettings.usage: { budgetUsd; inputPerM; outputPerM; cacheReadPerM }`。
- `AIStreamEvent.usage` 增加 `cachedTokens?`、`reasoningTokens?`。

`db.ts` 新增四张表（`CREATE TABLE IF NOT EXISTS`，沿用 snake_case 与 json helper）：

```sql
annotations(id TEXT PK, project_id TEXT, paper_id TEXT, page INTEGER, quote TEXT,
            note TEXT, color TEXT, rects TEXT, created_at TEXT, updated_at TEXT)
compute_jobs(id TEXT PK, project_id TEXT, kind TEXT, title TEXT, status TEXT,
             code TEXT, stdout TEXT, stderr TEXT, exit_code INTEGER, artifacts TEXT,
             created_at TEXT, started_at TEXT, finished_at TEXT)
ai_usage(id TEXT PK, project_id TEXT, feature TEXT, model TEXT, prompt_tokens INTEGER,
         completion_tokens INTEGER, cached_tokens INTEGER, reasoning_tokens INTEGER,
         total_tokens INTEGER, cost_usd REAL, duration_ms INTEGER, created_at TEXT)
agent_sessions(id TEXT PK, project_id TEXT, title TEXT, status TEXT, model TEXT,
               pi_session_path TEXT, messages TEXT, usage TEXT,
               created_at TEXT, updated_at TEXT)
```

新增 DAO 方法：`listAnnotations/saveAnnotation/removeAnnotation`、`listJobs/getJob/createJob/updateJob/markRunningJobsInterrupted`、`recordUsage/listUsage/summarizeUsage`、`listAgentSessions/getAgentSession/saveAgentSession/deleteAgentSession`。

### W2 AI 用量账本与缓存经济性（Lead）

**记账点**：`AIService.run` 的 `done` 分支；`AIRequest.metadata` 带 `feature`（`search-strategy`/`review`/`draft`/`polish`/`humanizer`/`paper-ask`/`agent`）与 `projectId`。账本写入当前项目 DB；无项目时不写。

**缓存 token 解析**（兼容 OpenAI/DeepSeek/OpenCode）：

```
usage.prompt_tokens_details.cached_tokens
usage.prompt_cache_hit_tokens
usage.cached_tokens
```

统一为 `cachedTokens`；`reasoning_tokens` 读 `completion_tokens_details.reasoning_tokens`。成本 = `prompt/1e6*inputPerM + completion/1e6*outputPerM - cached/1e6*(inputPerM-cacheReadPerM)`，保留 6 位小数。

**缓存友好上下文**（`src/shared/promptLayout.ts`）：

- `stablePrefix(project, settings)`：项目标题/领域/研究问题/类型/已启用阶段，格式固定、无时间戳、无随机排序。
- `buildCachedMessages(stable, dynamic)`：`system` 放稳定前缀，`user` 放本次任务；同一项目内前缀字节级一致，命中 provider 自动缓存。
- `compressEvidence(items, {maxChars, terms})`：按 query 词频 + 句子位置打分，去重、截断，确定性（不用模型），供综述/审读/问答共用；单测覆盖。

**预算与展示**：设置页新增「用量与经济性」；输入单价、输出单价、缓存读单价、月预算；概览卡显示本月花费/预算、缓存命中率、按功能 Top；超预算 80% 黄色、100% 红色提示，但不阻断请求。

**验收**：两次同项目请求第二次 `cachedTokens>0`（供应商支持时）；账本金额与手工计算一致；无项目时请求不崩。

### W3 Pi 研究代理（Lead）

**依赖**：`@earendil-works/pi-coding-agent@1.5.2`、`typebox@1.3.27` 放 `dependencies`（externalize + electron-builder 打包）；其余依赖保持现状。

**目录**：`<project>/.sciark/agent/` 下 `models.json`、`sessions/`；项目关闭不删除。

**models.json**：

```json
{
  "providers": {
    "sciark": {
      "baseUrl": "<settings.ai.baseUrl 去掉 /chat/completions>",
      "api": "openai-completions",
      "apiKey": "$SCIARK_PI_KEY",
      "headers": { "x-opencode-session": "<uuid>" },
      "models": [{
        "id": "<settings.ai.model>", "name": "SciArk · <model>",
        "reasoning": true, "contextWindow": 128000, "maxTokens": 8192,
        "cost": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0 }
      }]
    }
  }
}
```

Key 仍只存 DPAPI `secrets.bin`；启动会话前 `process.env.SCIARK_PI_KEY = settings.getApiKey()`，退出/切换时删除；JobService 的 spawn env 显式剔除该变量。

**会话**：`PiKernel.open(projectId, sessionId?)` 懒加载 SDK；`ModelRuntime.create({ modelsPath })` → `getModel('sciark', modelId)`；`SessionManager.create(projectFolder, sessionsDir)` 或 `SessionManager.open(path)`；`DefaultResourceLoader({ cwd, agentDir, systemPromptOverride })` + `reload()`；`createAgentSession({ cwd, agentDir, model, modelRuntime, sessionManager, resourceLoader, tools: ['read','grep','find','ls'], settingsManager: SettingsManager.inMemory({ compaction: { enabled: true } }) })`。事件转 `agent:event`。

**自定义工具**（extensionFactories 内 `pi.registerTool`，TypeBox）：

| 工具 | 作用 | 数据源 |
| --- | --- | --- |
| `search_literature` | 按主题检索并返回前 N 条（标题/年/DOI/摘要） | LiteratureService |
| `list_project_papers` | 列出项目文献与阅读状态 | DB |
| `read_paper` | 读某篇摘要/全文前 N 字 | DB |
| `project_stats` | 文献数、数据数、分析数、图表数、稿件字数 | DB |
| `run_statistics` | 对项目数据集跑描述统计/相关/t 检验并返回 JSON | shared/statistics |
| `search_notes` | 在项目笔记/知识库中检索 | knowledge/DB |
| `draft_section` | 把一段文字写入指定稿件章节草稿 | DB（可选） |

只读优先；`run_statistics` 不执行任意代码；不启用 `bash/edit/write`。

**UI（Research Agent 页）**：左会话列表（新建/切换/删除），右时间线（用户/助手/工具卡/压缩提示）、流式文本、工具调用状态、底部输入与停止；顶部显示模型、上下文占用、本轮 token/成本；空态给 3 个科研任务示例。页面 ID `agent`，侧栏 Intelligence 第 09 项。

**验收**：新建会话 → 问「我的课题里有哪些文献？帮我找 3 篇关于 X 的」→ 工具调用可见、回答引用项目数据；重启应用后可恢复会话；无 Key 时给出中文引导。

### W4 PDF 阅读器与论文问答（teammate: pdf-reader）

**文件**：`src/renderer/src/pages/literature/PdfReader.tsx`、`PdfReader.css`、`src/renderer/src/lib/pdf.ts`；主进程 `src/main/annotations.ts`；必要时在 `pdf.ts` 增加按页抽取。

**导入**：`papersImportPdf` 把原 PDF 复制到 `<project>/attachments/pdfs/<paperId>.pdf`，`Paper.metadata.pdfFile = 'attachments/pdfs/<paperId>.pdf'`；旧文献可「绑定 PDF」选择文件。读取走新增 IPC `papers.pdfData(projectId, paperId)` 返回 `Uint8Array`（限制 120MB）。没有本地文件但有 `pdfUrl` 时，主进程下载并缓存。

**渲染**：`pdfjs-dist`（worker 用 `?url` 引入），canvas + 透明文本层；页码跳转、缩放、适应宽度、双页可选；文本层支持鼠标选择。

**批注**：选中文字 → 浮动工具条（黄/青/红/灰）→ 保存 quote + 归一化 rects；右侧批注列表可跳页、编辑备注、删除；`annotations` 表持久化；页面叠加半透明色块。

**问答**：右侧「就这篇论文提问」；主进程取当前页 ±1 页文本 + 摘要，走 AIService（feature `paper-ask`），回答用 react-markdown 渲染，页码引用可点击跳转；保存最近 20 条问答到 `Paper.metadata.qa`（可选）。

**入口**：LibraryView 详情加「阅读全文」；有 `pdfFile` 直接开，没有则先绑定/下载。键盘 Esc 关闭，焦点管理，空态说明扫描件需 OCR。

**验收**：导入 PDF → 阅读 → 选中一段高亮 → 写备注 → 重开仍在 → 提问得到带页码的回答；无 PDF 的文献显示绑定入口。

### W5 本地计算任务中心（teammate: compute-jobs）

**文件**：`src/main/jobs.ts`；`src/renderer/src/pages/jobs/JobsPage.tsx` + `jobs.css`；共享类型 `jobs.ts`。

**运行时探测**：`python --version`、`py -3 --version`、`Rscript --version`，缓存 30s；返回 `RuntimeInfo { kind, available, command, version, hint }`。

**任务生命周期**：`queued → running → succeeded|failed|cancelled|interrupted`。并发 1，内存队列；应用启动把遗留 `running` 标 `interrupted`。任务目录 `<project>/compute/<jobId>/`：`main.py`/`main.R`、`output/`、`stdout.log`、`stderr.log`。spawn 时 `cwd=jobDir`，`windowsHide`，env 去掉 `SCIARK_PI_KEY`。stdout/stderr 各截断 256KB，流式 `jobs:event`；退出码 0 成功。取消：Windows `taskkill /PID <pid> /T /F`；其它 `SIGTERM` 后 3s `SIGKILL`。重试用同一 code 新 job。`reveal` 用 `shell.showItemInFolder`。

**UI**：左队列（状态点、耗时、运行时），右详情（代码只读、stdout/stderr 标签页、产物列表、取消/重试/打开文件夹）；顶部运行时状态卡与新建任务（模板：描述统计、相关、t 检验、自定义）；从数据页可「送入计算队列」（Lead 后续加按钮，先保证入口在侧栏 Tools「计算队列」）。

**验收**：无 Python 时显示安装提示不崩；有 Python 跑 `print` 与统计脚本成功；故意报错显示 stderr；运行中取消变 cancelled；重启后遗留任务显示 interrupted。

### W6 多主题与视觉（teammate: themes）

**机制**：`base.css` 的 `:root` 变量保持不变作为 `voyage`；新增 `[data-theme='observatory']`、`[data-theme='herbarium']`、`[data-theme='celadon']` 覆盖同一组变量（含 `color-scheme`）；必要时补 `--on-pine` 等派生变量，但不要改组件选择器。`applyDocumentPreferences` 写 `document.documentElement.dataset.theme`；旧设置无 theme 时默认 `voyage`。

**四套方向**（实施前用 OpenDesign `od_search` 找对应设计系统与模板，记录 id）：

| id | 名称 | 气质 | 关键色 |
| --- | --- | --- | --- |
| voyage | 海图（默认） | 暖纸、深墨绿、航标黄绿、朱红 | 现有 |
| observatory | 深空台 | 深夜蓝黑、铜金、冷白字，适合夜间长读 | `#0d1420` / `#d8b26a` |
| herbarium | 标本室 | 米白、苔藓绿、赭石，纸张纹理感 | `#f4f0e4` / `#5c6b4a` |
| celadon | 青瓷 | 青灰、墨色、少量朱砂，安静克制 | `#e8eee9` / `#2f4f4a` |

**设置页**：appearance 增加主题画廊（4 张预览卡，含色板与一句说明，点击即时切换并持久化）；保留缩放/动效。所有主题需检查对比度（正文 ≥ 7:1，次要 ≥ 4.5:1）、图表色、状态色、PDF 阅读器与代码块。

**验收**：切换四主题后刷新仍保留；无硬编码颜色导致的不可读区域；截图对比。

### W7 Archify 架构图与文档（teammate: archify-docs）

- `docs/diagrams/` 下生成：系统上下文、容器/进程、数据模型、关键流程（检索→综述、PDF 问答、Pi 会话、计算任务）、部署/打包。
- 用 Archify 技能校验语法；同时输出 Mermaid 源文件，保证 GitHub 可读。
- 更新 `README.md`：真实业务问题 → 技术方法 → 2.0 新能力 → 架构图 → 成本与隐私 → 快速开始；补 2.0 截图位。
- 更新 `docs/ARCHITECTURE.md`、`docs/USER-GUIDE.md`、`docs/ACCEPTANCE.md`、`docs/ROADMAP.md`。

## 4. IPC 契约

新增常量（shared/ipc.ts 与 preload 内联 map 同步）：

```
papers.pdfData        annotations.list/save/remove   annotations.paperText/ask
jobs.list/create/cancel/retry/reveal/runtimes         jobs.event
usage.summary/records
agent.create/list/open/prompt/abort/dispose           agent.event
```

`preload` 的 API 形状：

```ts
annotations: { list(projectId, paperId?), save(projectId, input), remove(projectId, id),
               paperText(projectId, paperId), ask(projectId, req) }
jobs: { list(projectId), create(projectId, input), cancel(projectId, id),
        retry(projectId, id), reveal(projectId, id), runtimes(), onEvent(cb) }
usage: { summary(projectId, days?), records(projectId, limit?) }
agent: { create(projectId, title?), list(projectId), open(projectId, sessionId),
         prompt(projectId, sessionId, text), abort(projectId, sessionId),
         dispose(projectId, sessionId), onEvent(cb) }
```

事件通过 `webContents.send`，返回 unsubscribe。

## 5. 团队与写入边界

| 成员 | 负责 | 写入范围 | 不碰 |
| --- | --- | --- | --- |
| Lead | 共享类型、DB、IPC、preload、AI ledger、Pi、集成、测试、构建、README 合并 | `src/shared/**`、`src/main/{db,ipc,ai,index,projectStore,settings,piAgent,usage}.ts`、`src/preload/index.ts`、`src/renderer/src/store/app.ts`、`App.tsx`、`Sidebar.tsx`、settings 现有文件、`tests/**` | 不碰队友新增页面文件（除接线） |
| pdf-reader | PDF 阅读器、批注、问答 UI/服务 | `src/main/annotations.ts`、`src/main/pdf.ts`（只加不改导出）、`src/renderer/src/pages/literature/PdfReader*`、`src/renderer/src/lib/pdf.ts`、`styles/pdf.css` | shared/db/ipc/preload |
| compute-jobs | 任务服务与页面 | `src/main/jobs.ts`、`src/renderer/src/pages/jobs/**`、`styles/jobs.css`、`tests/jobs.test.ts` | shared/db/ipc/preload |
| themes | 四主题与画廊 | `styles/themes.css`、`styles/theme-gallery.css`、`pages/settings/ThemeGallery.tsx`、`docs/themes.md` | 其他组件 |
| archify-docs | 架构图与文档 | `docs/diagrams/**`、`docs/*.md`、`README.md` | 源码 |

Lead 先落共享契约、DB 表、IPC/Preload 骨架与 AIService ledger，再让队友并行；队友完成后 Lead 接线、typecheck、修复集成、补测试、构建。

## 6. 里程碑与验收

1. **M0 契约**：shared 类型 + DB 表 + IPC 常量 + preload 骨架 + promptLayout/usage 单测；typecheck 绿。
2. **M1 代理**：Pi 安装、PiKernel、Agent 页、账本；真实模型测试一次工具调用。
3. **M2 阅读**：PDF 导入保存、阅读器、批注、问答；截图。
4. **M3 计算**：任务服务、页面、取消/重试；真实 Python 跑通。
5. **M4 主题**：四主题 + 画廊；四套截图。
6. **M5 交付**：Archify 图、README 重写、完整测试（目标 ≥ 150）、构建、安装包冒烟、git commit/tag。

全局验收：`pnpm typecheck`、`pnpm test`、`pnpm build` 全绿；安装包启动无报错；无项目时可浏览/设置，有项目时四条新链路可用；成本面板数字与实际请求一致；旧 1.4.6 项目可无损打开（新表自动建）。

## 7. 风险与对策

| 风险 | 对策 |
| --- | --- |
| Pi 打包进 asar 后动态加载/资源路径失败 | 先做最小 SDK 冒烟；必要时 `asarUnpack` Pi 与 photon；打包后真机启动验证 |
| Pi 依赖 Node ≥22.19 与 Electron 版本不匹配 | 启动时 `process.versions.node` 检查，低于要求禁用代理并提示升级 |
| pdfjs-dist worker 在 file:// 下加载失败 | worker 用打包后的 URL；开发/生产分别验证；失败回退主进程渲染（降级提示） |
| 旧项目没有 PDF 文件 | 绑定 PDF/下载 pdfUrl；不假装有全文 |
| Python/R 不存在 | 运行时探测 + 安装指引，不阻塞其它功能 |
| 记账污染旧库 | 新表 IF NOT EXISTS；无项目不写；金额异常有单测 |
| 主题硬编码色 | 只覆盖变量；截图审查；对比度清单 |
| 队友写冲突 | 严格文件边界；Lead 统一接线；完成后 Lead 跑全量检查 |

## 8. 不做的事

- 不把 Key 写入项目目录、日志、导出文件或分发包。
- 不做云端账号、不做远程执行、不把项目数据上传。
- 不让代理拥有 `bash/edit/write`；计算任务只跑用户确认的脚本。
- 不承诺 PDF 扫描件 OCR（仅提示）。
- 不在 2.0 重写既有检索/统计/写作引擎；只在其上增加代理、阅读、计算与成本层。
