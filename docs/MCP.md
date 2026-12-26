# SciArk MCP 服务（AI Agent 接口）

`sciark-mcp` 是 SciArk 共享 Rust 核心的 **Model Context Protocol（MCP）** 适配器，让 Claude Code、Claude Desktop、Cursor、Codex 等支持 MCP 的 AI 智能体可以读写本地 SciArk 课题库。

它只是一个协议转换层：所有工具调用都通过 `sciark-core` 的 JSON RPC（`Core::dispatch`）执行。

- **核心仍是唯一 SQLite 写入者**：MCP 服务不直接打开或写入 `sciark.db`，复用核心的迁移、备份、CAS 修订与全部校验。
- **不调用模型、不保存密钥**：服务与核心都不发起模型请求，也不读取 API Key；`ai_task_prepare` 只编译提示词和出站统计，推理由智能体自行完成。
- **不绕过访问控制**：免费来源检索不携带账号/Cookie；校园订阅数据库必须由用户在自己的浏览器会话中登录检索；不绕过付费墙、验证码或 DRM。
- **本地运行**：默认 stdio；可选 `--http 127.0.0.1:8765` 只监听本机回环地址。

## 构建

```bash
cd core
cargo build --release -p sciark-mcp
# 产物：core/target/release/sciark-mcp（Windows 为 sciark-mcp.exe）
```

只依赖工作区已有 crate（`sciark-core`、`serde_json`，测试用 `tempfile`），`cargo test -p sciark-mcp --offline` 可离线运行。

## 启动参数

| 参数 | 说明 |
| --- | --- |
| （无） | 默认 stdio 传输；数据目录与数据库按 `SCIARK_DB_PATH` / `SCIARK_DATA_DIR`（别名 `SCIARK_USER_DATA`）或平台默认目录解析，与 `sciark-cli` 一致 |
| `--data-dir <dir>` | 指定数据目录（`settings.json` 与默认 `sciark.db`） |
| `--db <path>` | 指定 SQLite 数据库文件；同时给出 `--data-dir` 时数据目录仍单独生效 |
| `--read-only` | 只读模式：从 `tools/list` 中隐藏全部写工具并在 `tools/call` 中拒绝调用 |
| `--http <addr>` | 启动本地 HTTP 服务（如 `--http 127.0.0.1:8765`），使用 Streamable-HTTP 风格端点 |
| `-V`, `--version` | 打印 `sciark-mcp <version>` |
| `-h`, `--help` | 打印用法 |

stdio 模式下一行一条 JSON-RPC 2.0 消息；通知（无 `id`）不产生响应，空行被忽略；stdout 只输出 JSON-RPC 响应，日志只写 stderr。

## 传输

### stdio（默认）

适合 Claude Code、Claude Desktop、Cursor 等本地客户端。

### 本地 HTTP（`--http`）

- `POST /mcp`（也接受 `POST /`）：请求体为单条 JSON-RPC 消息或批量数组，返回 `Content-Type: application/json` 的响应；全部为通知时返回 `202` 空响应体。
- `GET /health`：返回 `{"status":"ok","server":"sciark-mcp","version":"..."}`。
- `OPTIONS` 返回 `204`；响应带 `Access-Control-Allow-Origin: *`、`Access-Control-Allow-Headers: content-type,mcp-protocol-version` 与 `Connection: close`。
- 未知路径 `404`，已知路径但方法不允许 `405`，请求体超过 1 MiB 返回 `413`。
- 连接逐条串行处理，因此本地 SQLite 访问天然串行；`Accept: application/json, text/event-stream` 的客户端会直接收到普通 JSON 响应（无需 SSE）。
- 注意：HTTP 模式没有认证，只应绑定回环地址；不要把 `--http 0.0.0.0:...` 暴露到不可信网络。

## 客户端配置示例

### Claude Code

```bash
claude mcp add sciark -- /abs/path/to/sciark-mcp --data-dir /abs/path/to/sciark-data
# 只读接入：
claude mcp add sciark-ro -- /abs/path/to/sciark-mcp --read-only --data-dir /abs/path/to/sciark-data
```

### Claude Desktop（`claude_desktop_config.json`）

```json
{
  "mcpServers": {
    "sciark": {
      "command": "/abs/path/to/sciark-mcp",
      "args": ["--data-dir", "/abs/path/to/sciark-data"]
    }
  }
}
```

Windows 下 `command` 指向 `sciark-mcp.exe`。省略 `--data-dir` / `--db` 时，可在 `env` 里设置 `SCIARK_DATA_DIR` 或 `SCIARK_DB_PATH`。

### HTTP 客户端（Cursor、自定义 MCP 客户端等）

```bash
sciark-mcp --http 127.0.0.1:8765 --data-dir /abs/path/to/sciark-data
```

客户端 MCP URL 填 `http://127.0.0.1:8765/mcp`（本服务是无状态的，不需要 `Mcp-Session-Id`）。

## MCP 协议实现

- 支持协议版本：`2025-06-18`（默认/最新）、`2025-03-26`、`2024-11-05`；`initialize` 时若客户端请求的版本在列表内则原样返回，否则返回 `2025-06-18`。
- 能力声明：`tools.listChanged=false`、`resources.subscribe=false, listChanged=false`、`prompts.listChanged=false`、`logging:{}`；`serverInfo` 为 `sciark-mcp`。
- 方法：`initialize`、`ping`、`tools/list`、`tools/call`、`resources/list`、`resources/read`、`prompts/list`（返回空列表）、`logging/setLevel`；`notifications/*`（已初始化、取消、roots 变化等）不响应；未知请求返回 `-32601`。
- 错误映射：非法 JSON `-32700`、非法请求 `-32600`、参数错误/未知工具 `-32602`、未知资源 `-32002`、内部错误 `-32603`。
  - 未知工具或非对象 `arguments` 是 JSON-RPC 协议错误 `-32602`。
  - 已知工具的缺失/类型错误/超范围参数返回 `isError: true` 的工具结果，文本以 `参数错误：` 开头（指出具体字段），便于模型自我纠正。
  - 核心返回 `ok:false` 时返回 `isError: true`，文本为 `{"ok":false,"error":{"code":"...","message":"...","data"?:...}}`；`conflict` 错误会在文本末尾额外提示当前 `currentRevision`。
- 工具结果：成功时 `isError: false`，`content[0].text` 为格式化的 JSON；结果为对象且序列化不超过 100 KB 时同时给出 `structuredContent`（数组/原始值不给）。超过 120000 字符的文本会被截断并追加 `…(truncated)`。
- 资源：
  - `sciark://core/status` — 核心版本、契约版本、数据目录、数据库路径、课题数量、只读模式与工具数量。
  - `sciark://projects` — 课题列表（同 `projects.list`）。
  - `sciark://guide` — 中文数据与边界说明（Markdown）。

## 工具一览

每个工具都在 `tools/list` 中带 `annotations`（`readOnlyHint`、`destructiveHint`、`idempotentHint`、`openWorldHint`）与 `additionalProperties: false` 的输入 schema。写工具在 `--read-only` 模式下隐藏；写工具描述均提醒“调用前向用户确认”。

### 只读工具

| 工具 | 核心方法 | 说明 |
| --- | --- | --- |
| `sciark_status` | `core.version` + `app.bootstrap` | 核心/契约版本、数据目录、课题数、`readOnly`、工具数 |
| `list_projects` | `projects.list` | 列出本地课题 |
| `get_project` | `projects.open` + `papers.list`(50) + `drafts.list` + `index.status` | 课题概览：元数据、前 50 篇文献、文稿、索引状态 |
| `list_papers` | `papers.list` | 文献分页列表（`limit` 1..200，`offset` >= 0） |
| `search_literature` | `literature.search` | 免费来源检索（`openWorldHint: true`，会联网，约 15 s 超时；无账号/Cookie） |
| `list_sources` | `literature.sources` + `literature.campusSources` | 免费来源状态 + 33 个校园来源目录（离线） |
| `fulltext_capabilities` | `fulltext.capabilities` | 各来源全文获取能力 |
| `campus_calibration` | `campus.calibration` | 31 个校园适配器校准记录（全部 `calibrated:false`） |
| `search_passages` | `search.query` | 本地段落检索（BM25 + 可选向量融合） |
| `list_evidence` | `evidence.list` | 证据卡列表 |
| `list_claims` | `claims.list` | 断言连接列表 |
| `get_draft` | `document.get` | 读取文稿与当前修订号 `revision` |
| `list_drafts` | `drafts.list` | 文稿摘要列表 |
| `review_run` | `review.run` | 本地确定性复核（不调用模型、不指控） |
| `ai_tasks_list` | `ai.tasks.list` | 共享 AI 任务契约 |
| `ai_task_prepare` | `ai.tasks.prepare` | 编译提示词与 `egress` 出站统计 |
| `ai_task_verify` | `ai.verify` | 确定性校验模型输出 |
| `connector_registry` | `connector.registry` | 外部连接器目录 |
| `trace_timeline` | `trace.timeline` | 运行与连接器审计时间线 |
| `check_update` | `app.checkUpdate` | 只读检查更新清单（`openWorldHint: true`；绝不下载/安装） |
| `discover_reports_list` | `discover.reports.list` | 已保存的发现报告 |
| `analysis_list` | `analysis.list` | 已存储的文献分析列表 |
| `get_analysis` | `analysis.get` | 读取单篇文献分析 |
| `analysis_coverage` | `analysis.coverage` | 主题覆盖与证据缺口 |
| `index_status` | `index.status` | 段落/向量索引状态（会同步段落索引） |
| `editor_diagnostics` | `editor.diagnostics` | 章节词法写作诊断 |
| `longform_status` | `longform.get` + `longform.progress` | 长文蓝图与计划进度 |
| `plan_list` | `plan.list` | 研究计划与里程碑列表（V2 只读） |
| `plan_upcoming` | `plan.upcoming` | 近期计划与真实项目信号（V2 只读） |
| `trace_replay` | `trace.replay` | 只读草稿修订快照回放（V2 只读） |
| `deliverable_list` | `deliverable.list` | 6 种结构化交付物模板列表（V2 只读） |
| `workflow_list` | `workflow.list` | 检查点工作流运行记录（V2 只读） |
| `memory_list` | `memory.list` | L1/L2/L3 可审阅记忆条目（V2 只读） |
| `screening_list` | `screening.list` | 文献筛选决定列表（V2 只读） |
| `practice_stats` | `practice.stats` | 复习卡与掌握统计（V2 只读） |

V2 新增只读资源：`sciark://deliverables`、`sciark://plan`、`sciark://timeline`、`sciark://memory`。Agent Handoff 规范见仓库根目录 [`SKILL.md`](../SKILL.md)。

### 写工具（`--read-only` 时隐藏并拒绝）

| 工具 | 核心方法 | 关键说明 |
| --- | --- | --- |
| `create_project` | `projects.create` | 新建课题；`workspaceDir` 为可选工作目录提示（当前核心不持久化该字段） |
| `update_project` | `projects.update` | 更新课题标题/领域/问题/摘要/类型/阶段 |
| `import_papers` | `papers.import` | 导入 1..500 条真实题录，核心去重；不得编造文献 |
| `save_discover_report` | `discover.report.save` | 保存发现报告（`kind`: `search`/`campus`/`ai_rank`） |
| `create_evidence` | `evidence.create` | `quote` 必须是来源段落字面子串，否则核心 `invalid_params` |
| `update_evidence` | `evidence.update` | 更新笔记与标签 |
| `create_claim` | `claims.create` | 断言文本必须字面出现在指定段落，初始状态 `proposed` |
| `decide_claim` | `claims.decide` | 用户裁决（`destructiveHint: true`） |
| `review_decide` | `review.decide` | 记录复核处置（`resolved`/`needs_material`/`false_positive`/`cannot_verify`/`pending`） |
| `apply_document` | `document.apply` | 整稿 CAS 保存/新建，`baseRevision` 必填且必须精确匹配；`destructiveHint: true` |
| `editor_create_suggestion` | `editor.createSuggestion` | 提交建议收件箱；省略 `source` 时默认 `ai`，触发核心保真守卫 |
| `editor_decide` | `editor.decide` | 用户采纳/拒绝建议；段落变化时核心标 `stale` 不改稿；`destructiveHint: true` |

不暴露的工具：`ai.usage.record`、`ai.budget.set`、`ai.saveSettings`、`models.profiles.*`、`lan.*`、`vcs.*`（模型调用、密钥与用量记账属于用户客户端；MCP 服务不伪造用量与配置）。`settings.json` 写入类方法也不暴露。

## `ai_task_prepare` / `ai_task_verify` 使用示例

核心不调用模型，智能体自己就是推理端：

1. `ai_tasks_list` 查看任务契约（输出格式、温度、令牌上限）。
2. `ai_task_prepare { "taskId": "copilot.answer", "inputs": { "question": "...", "researchQuestion": "...", "evidence": [{ "passageId": "p1", "paperId": "...", "source": "abstract", "text": "..." }] } }`，得到 `messages` 与 `egress`（总字符数、证据条数、是否含全文、`passageIds`）。向用户展示出站范围后再自行推理。
3. 按 `messages` 生成回答（`copilot.answer` 要求用 `[P1]` 这类编号引用证据）。
4. `ai_task_verify { "taskId": "copilot.answer", "payload": { "answer": "...", "evidenceIds": ["p1"] } }`，检查 `ok`、`violations`、`suggestions`；不通过则修正后重验。
5. 若要把建议写进文稿，用 `editor_create_suggestion`（`source: "ai"`）进入建议收件箱，由用户 `editor_decide` 采纳或拒绝。

`literature.expand` / `literature.rank` 的 `ai.verify` 期望的载荷分别是 `{ "reply": "<JSON 字符串>" }` 与 `{ "reply": "<JSON 字符串>", "candidateCount": N }`。

## 安全与隐私边界

- **仅本地**：只访问本机核心数据库与数据目录；HTTP 模式默认只绑定回环地址且无认证，勿暴露到公网。
- **核心是唯一写入者**：所有写入都经过核心校验与增量迁移；MCP 服务不打开 SQLite。
- **无密钥、无模型调用**：服务不读取、不保存任何 API Key 或 Cookie，也不发起模型请求。`search_literature` 与 `check_update` 会发起外部只读请求，已标 `openWorldHint: true`。
- **校园访问边界**：`search_literature` 仅查询免费来源；校园订阅数据库需要用户在客户端自己的浏览器会话中登录检索，本服务不自动化登录、不绕过付费墙/验证码/DRM。
- **写操作需用户确认**：任何写工具调用前请先向用户说明并取得同意；建议只读智能体使用 `--read-only` 启动（可用环境变量 `SCIARK_DATA_DIR` 指向专用数据目录）。
- **不编造**：导入的题录与摘录必须来自真实来源；核心会拒绝非字面子串的证据摘录、非字面断言的 claim 与非保真的 AI 建议。
- **建议与决定分离**：AI 只能进入建议收件箱或 `proposed` 状态；采纳/拒绝、复核处置是用户决定。

更多数据边界见 [`docs/PRIVACY.md`](PRIVACY.md) 与 `protocol/native-core-v1.md` 的 “MCP adapter” 一节。
