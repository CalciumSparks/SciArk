//! MCP tool catalogue, JSON input schemas and argument validation.
//!
//! Every tool is a thin adapter over one or more `sciark-core` JSON RPC methods. The
//! schemas are authored here so `tools/list` and `tools/call` validation cannot drift
//! apart. Descriptions are Chinese and carry the product boundaries (no fabricated
//! citations, no paywall/CAPTCHA bypass, writes require user confirmation).

use serde_json::{json, Map, Value};

/// One tool exposed through `tools/list`.
pub(crate) struct ToolDef {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
    pub read_only: bool,
    pub destructive: bool,
    pub idempotent: bool,
    pub open_world: bool,
    /// True for tools that mutate state; hidden when the server runs with `--read-only`.
    pub write: bool,
}

impl ToolDef {
    pub(crate) fn to_json(&self) -> Value {
        let description = if self.write {
            format!("{}\n\n{}", self.description, write_hint())
        } else {
            self.description.to_string()
        };
        json!({
            "name": self.name,
            "title": self.title,
            "description": description,
            "inputSchema": self.input_schema,
            "annotations": {
                "readOnlyHint": self.read_only,
                "destructiveHint": self.destructive,
                "idempotentHint": self.idempotent,
                "openWorldHint": self.open_world,
            }
        })
    }
}

/// Small builder for tool input schemas. Every schema disallows unknown properties so
/// typos are rejected by the MCP layer with a corrective message instead of silently
/// reaching the core.
struct Schema {
    properties: Map<String, Value>,
    required: Vec<&'static str>,
}

impl Schema {
    fn new() -> Self {
        Self {
            properties: Map::new(),
            required: Vec::new(),
        }
    }

    fn prop(mut self, name: &'static str, schema: Value) -> Self {
        self.properties.insert(name.to_string(), schema);
        self
    }

    fn prop_req(mut self, name: &'static str, schema: Value) -> Self {
        self.properties.insert(name.to_string(), schema);
        self.required.push(name);
        self
    }

    fn build(self) -> Value {
        json!({
            "type": "object",
            "properties": Value::Object(self.properties),
            "required": self.required,
            "additionalProperties": false,
        })
    }
}

fn string(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

fn non_empty_string(description: &str) -> Value {
    json!({ "type": "string", "minLength": 1, "description": description })
}

fn integer(description: &str, minimum: i64, maximum: i64) -> Value {
    json!({
        "type": "integer",
        "minimum": minimum,
        "maximum": maximum,
        "description": description
    })
}

fn integer_min(description: &str, minimum: i64) -> Value {
    json!({ "type": "integer", "minimum": minimum, "description": description })
}

fn boolean(description: &str) -> Value {
    json!({ "type": "boolean", "description": description })
}

fn string_array(description: &str) -> Value {
    json!({
        "type": "array",
        "items": { "type": "string" },
        "description": description
    })
}

fn enum_string(description: &str, values: &[&str]) -> Value {
    json!({ "type": "string", "enum": values, "description": description })
}

fn object(description: &str) -> Value {
    json!({
        "type": "object",
        "additionalProperties": true,
        "description": description
    })
}

const RESEARCH_TYPES: [&str; 5] = ["empirical", "review", "theoretical", "secondary", "case"];
const STAGES: [&str; 6] = [
    "question",
    "literature",
    "design",
    "data",
    "writing",
    "done",
];

const WRITE_HINT: &str =
    "写操作会修改本地课题库，调用前请先向用户说明并取得确认；核心会校验数据不变量。";

fn read_only(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    schema: Value,
) -> ToolDef {
    ToolDef {
        name,
        title,
        description,
        input_schema: schema,
        read_only: true,
        destructive: false,
        idempotent: true,
        open_world: false,
        write: false,
    }
}

fn write(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    schema: Value,
    destructive: bool,
    idempotent: bool,
) -> ToolDef {
    ToolDef {
        name,
        title,
        description,
        input_schema: schema,
        read_only: false,
        destructive,
        idempotent,
        open_world: false,
        write: true,
    }
}

/// The complete tool catalogue in display order.
pub(crate) fn all_tools() -> Vec<ToolDef> {
    let project_id = || non_empty_string("课题 ID（projects.create / list_projects 返回）。");
    let draft_optional = || non_empty_string("文稿 ID；省略时使用该课题最近更新的文稿。");
    let limit = |max: i64, desc: &str| integer(desc, 1, max);

    vec![
        read_only(
            "sciark_status",
            "SciArk 状态",
            "返回 SciArk 核心版本、契约版本、数据目录、课题数量、只读模式与工具数量。用于确认当前连接的是哪个本地数据目录。",
            Schema::new().build(),
        ),
        read_only(
            "list_projects",
            "课题列表",
            "列出本地 SQLite 课题库中的全部课题（含旧版桌面索引里的课题）。",
            Schema::new().build(),
        ),
        read_only(
            "get_project",
            "课题概览",
            "一次返回课题元数据、前 50 篇文献、文稿列表与段落索引状态，作为理解课题上下文的入口。",
            Schema::new().prop_req("projectId", project_id()).build(),
        ),
        read_only(
            "list_papers",
            "文献列表",
            "分页列出课题文献库中的文献（题录、摘要、标签、PDF 附件元数据）。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("limit", limit(200, "每页条数，默认 50，范围 1..=200。"))
                .prop("offset", integer_min("偏移量，默认 0，>= 0。", 0))
                .build(),
        ),
        ToolDef {
            open_world: true,
            ..read_only(
                "search_literature",
                "免费来源文献检索",
                "通过核心并行查询免费、免密钥的学术来源（Crossref、Europe PMC、arXiv、PubMed、OpenAlex、DOAJ、Semantic Scholar、Google Scholar、Google Research），按 DOI 与题名去重并返回逐源报告。会发起外部网络请求，耗时可达约 15 秒。不携带任何账号、Cookie 或密钥；校园订阅数据库必须由用户在自己的校园浏览器会话中检索，本工具不会登录或抓取校园站点。只引用真实返回的记录。",
                Schema::new()
                    .prop_req(
                        "query",
                        json!({ "type": "string", "minLength": 2, "maxLength": 500, "description": "检索词或研究问题，2..500 字符。" }),
                    )
                    .prop(
                        "sources",
                        string_array("可选来源 ID 列表；省略时查询全部免费来源。校园来源不可用。"),
                    )
                    .prop("limit", limit(50, "返回结果上限，默认 10，范围 1..=50。"))
                    .build(),
            )
        },
        read_only(
            "list_sources",
            "文献来源目录",
            "列出全部文献来源（免费来源启用状态）与 33 个校园来源目录（含入口 URL 模板）；纯离线读取，不发起网络请求，也不携带任何凭据。",
            Schema::new().build(),
        ),
        read_only(
            "fulltext_capabilities",
            "全文获取能力",
            "返回每个来源的全文可获取性（access / acquisition）与全文台账限制；说明哪些来源仅题录、哪些需要用户手动获取。",
            Schema::new().build(),
        ),
        read_only(
            "campus_calibration",
            "校园平台校准台账",
            "返回 31 个共享页面桥适配器的校准记录（sciark-campus-calibration@1）。所有条目均为 calibrated:false：夹具是合成 DOM 回归，不代表已在真实校园站点核实。",
            Schema::new().build(),
        ),
        read_only(
            "search_passages",
            "段落检索",
            "在课题的摘要/全文段落上执行本地 BM25（可选向量融合）检索，返回带 passageId 的命中段落，可继续用于证据卡与断言。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req(
                    "query",
                    json!({ "type": "string", "minLength": 1, "maxLength": 2000, "description": "检索关键词，1..2000 字符。" }),
                )
                .prop("limit", limit(50, "返回段落数上限，默认 10，范围 1..=50。"))
                .prop("sourceType", enum_string("限定段落来源类型。", &["abstract", "fulltext"]))
                .prop("paperId", non_empty_string("只在该文献的段落中检索。"))
                .build(),
        ),
        read_only(
            "list_evidence",
            "证据卡列表",
            "列出课题的证据卡（状态、摘录、哈希、关联段落）。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("paperId", non_empty_string("按文献过滤。"))
                .prop("status", enum_string("按状态过滤。", &["active", "stale"]))
                .prop("limit", limit(200, "返回条数上限，默认 100，范围 1..=200。"))
                .build(),
        ),
        read_only(
            "list_claims",
            "断言连接列表",
            "列出文稿中把正文断言锚定到段落/证据卡的 claim link（proposed / accepted / rejected / stale）。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("draftId", non_empty_string("按文稿过滤。"))
                .prop("status", enum_string("按状态过滤。", &["proposed", "accepted", "rejected", "stale"]))
                .prop("limit", limit(500, "返回条数上限，默认 200，范围 1..=500。"))
                .build(),
        ),
        read_only(
            "get_draft",
            "读取文稿",
            "读取结构化文稿（章节与正文、LaTeX 源、当前修订号 revision）。编辑前应先读取并记录 revision，供 apply_document 的 baseRevision 使用。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("draftId", draft_optional())
                .build(),
        ),
        read_only(
            "list_drafts",
            "文稿列表",
            "列出课题的全部文稿摘要（标题、更新时间、字数、章节数）。",
            Schema::new().prop_req("projectId", project_id()).build(),
        ),
        read_only(
            "review_run",
            "本地确定性复核",
            "对文稿运行本地确定性复核（数字溯源、断言连接、证据状态、绝对化/指控性措辞、结构等八类检查）。不调用模型、不写入正文、不指控作者；每条 finding 固定给出观察（observation）、可能的合理解释（alternative）与核查建议（question）以及处置用 fingerprint。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("draftId", draft_optional())
                .build(),
        ),
        read_only(
            "ai_tasks_list",
            "AI 共享任务契约",
            "列出核心内置的共享 AI 任务（copilot.answer、copilot.explain、review.paragraph、literature.expand、literature.rank）及输出契约与保真守卫。",
            Schema::new().build(),
        ),
        read_only(
            "ai_task_prepare",
            "准备 AI 任务提示词",
            "用核心编译某个共享 AI 任务的提示词 messages 与出站范围 egress（字符数、证据条数、是否含全文）。核心不调用任何模型、不联网、不需要密钥；智能体可以自行完成推理，再用 ai_task_verify 做确定性校验。",
            Schema::new()
                .prop_req("taskId", enum_string("任务 ID。", &["copilot.answer", "copilot.explain", "review.paragraph", "literature.expand", "literature.rank"]))
                .prop_req("inputs", object("任务输入对象，形状由 ai_tasks_list 的契约决定（例如 copilot.answer: {question, researchQuestion?, evidence:[{passageId, paperId?, source, text}]}）。"))
                .build(),
        ),
        read_only(
            "ai_task_verify",
            "校验 AI 任务输出",
            "按任务契约确定性校验模型输出 payload（引用编号、三档/三问结构、检索 JSON 形状、保真数字/回文/否定集合等），返回 ok、violations 与 suggestions；不调用模型。",
            Schema::new()
                .prop_req("taskId", enum_string("任务 ID。", &["copilot.answer", "copilot.explain", "review.paragraph", "literature.expand", "literature.rank"]))
                .prop_req("payload", object("待校验的输出载荷，例如 copilot.answer: {answer, evidenceIds}；literature.expand: {reply}；review.paragraph: {original, proposed}。"))
                .build(),
        ),
        read_only(
            "connector_registry",
            "外部连接器目录",
            "返回编译期内置的外部连接器目录（sciark-connectors@1）：每个连接器的模式、是否需要确认/账号与边界说明。",
            Schema::new().build(),
        ),
        read_only(
            "trace_timeline",
            "追溯时间线",
            "返回课题的工作流运行与连接器审计事件时间线（最新在前），用于了解历史上发生过什么。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("limit", limit(100, "返回条数上限，默认 50，范围 1..=100。"))
                .build(),
        ),
        ToolDef {
            open_world: true,
            ..read_only(
                "check_update",
                "检查更新",
                "调用核心的 app.checkUpdate 读取更新清单（manifestUrl、GitHub Release 或已保存设置），返回当前/最新版本、是否有更新与资产校验信息。只读取清单，绝不下载、安装或启动任何程序。",
                Schema::new()
                    .prop("manifestUrl", non_empty_string("更新清单 http(s) URL 或绝对路径；省略时使用已保存配置。"))
                    .prop("platform", enum_string("目标平台，用于返回对应资产。", &["windows", "linux", "android"]))
                    .prop("source", enum_string("来源选择，默认 auto。", &["auto", "manifest", "github"]))
                    .prop("refresh", boolean("是否绕过 GitHub 发布信息的缓存。"))
                    .prop("githubRepo", non_empty_string("覆盖已保存的 GitHub 仓库 slug（owner/repo）。"))
                    .build(),
            )
        },
        read_only(
            "discover_reports_list",
            "发现报告列表",
            "列出已保存到本地的发现报告（检索/校园/AI 排序的 JSON 审计记录）。",
            Schema::new()
                .prop("projectId", non_empty_string("按课题过滤。"))
                .prop("limit", limit(100, "返回条数上限，默认 20，范围 1..=100。"))
                .build(),
        ),
        read_only(
            "analysis_list",
            "文献分析列表",
            "列出课题中已存储的结构化文献分析记录（按更新时间倒序）。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("limit", limit(100, "返回条数上限，默认 50，范围 1..=100。"))
                .build(),
        ),
        read_only(
            "get_analysis",
            "读取文献分析",
            "读取单篇文献已保存的结构化分析（设计、立场、证据强度、局限等）；尚未分析时返回 null。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req("paperId", non_empty_string("文献 ID。"))
                .build(),
        ),
        read_only(
            "analysis_coverage",
            "主题覆盖分析",
            "按主题汇总课题文献的已分析情况、立场分布与证据缺口（gaps），并返回 Markdown 声明。覆盖统计不代表系统综述或完整性。",
            Schema::new().prop_req("projectId", project_id()).build(),
        ),
        read_only(
            "index_status",
            "段落索引状态",
            "返回课题段落与向量数量及已写入向量的模型列表。注意：该调用会同步段落索引（惰性写入 passages）。",
            Schema::new().prop_req("projectId", project_id()).build(),
        ),
        read_only(
            "editor_diagnostics",
            "段落写作诊断",
            "对文稿某一章节做词法级写作诊断（长句、堆叠限定、模板腔、首先其次最后等），只定位到段落并给出提示，不修改正文。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req("draftId", non_empty_string("文稿 ID。"))
                .prop_req("sectionKey", non_empty_string("章节 key。"))
                .build(),
        ),
        read_only(
            "longform_status",
            "长文计划与进度",
            "一次返回长文蓝图（longform.get）与计划进度（longform.progress）；未生成蓝图时返回 built:false。",
            Schema::new().prop_req("projectId", project_id()).build(),
        ),
        read_only(
            "plan_list",
            "研究计划列表",
            "只读列出课题的研究计划与里程碑条目（plan.list）。",
            Schema::new().prop_req("projectId", project_id()).build(),
        ),
        read_only(
            "plan_upcoming",
            "近期研究待办",
            "只读汇总近期计划与真实项目信号（plan.upcoming：待确认断言、过期证据、待审建议）。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("days", limit(365, "向前/向后天数窗口。"))
                .build(),
        ),
        read_only(
            "trace_replay",
            "修订历史回放",
            "只读按修订号升序返回草稿快照序列（trace.replay），不产生任何写入副作用。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req("draftId", non_empty_string("文稿 ID。"))
                .prop("revisionId", non_empty_string("可选的目标修订 ID。"))
                .build(),
        ),
        read_only(
            "deliverable_list",
            "交付物模板列表",
            "只读返回 6 种内置结构化交付物模板（deliverable.list）。",
            Schema::new().build(),
        ),
        read_only(
            "workflow_list",
            "工作流列表",
            "只读列出课题的检查点工作流运行记录（workflow.list）。",
            Schema::new().prop_req("projectId", project_id()).build(),
        ),
        read_only(
            "memory_list",
            "可审阅记忆列表",
            "只读列出课题的 L1/L2/L3 可审阅记忆条目（memory.list）。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("layer", non_empty_string("可选层级过滤：L1 / L2 / L3。"))
                .prop("surface", non_empty_string("可选表面过滤。"))
                .build(),
        ),
        read_only(
            "screening_list",
            "文献筛选列表",
            "只读列出课题的文献筛选决定（screening.list）。",
            Schema::new().prop_req("projectId", project_id()).build(),
        ),
        read_only(
            "practice_stats",
            "复习掌握统计",
            "只读返回课题复习卡数量、到期数、已掌握数与练习次数（practice.stats）。",
            Schema::new().prop_req("projectId", project_id()).build(),
        ),
        write(
            "create_project",
            "创建课题",
            "在本地课题库创建一个新课题，返回 ProjectSummary。workspaceDir 为可选的工作目录提示，当前核心版本可能不会持久化该字段。仅在用户明确要求新建课题时调用。",
            Schema::new()
                .prop_req("title", string("课题标题；空标题在核心中回退为「未命名研究」。"))
                .prop("field", string("学科领域。"))
                .prop("question", string("研究问题。"))
                .prop("summary", string("课题摘要。"))
                .prop("researchType", enum_string("研究类型，默认 empirical。", &RESEARCH_TYPES))
                .prop("stage", enum_string("研究阶段。", &STAGES))
                .prop("workspaceDir", non_empty_string("可选工作目录的绝对路径提示。"))
                .build(),
            false,
            false,
        ),
        write(
            "update_project",
            "更新课题",
            "更新课题的标题、领域、研究问题、摘要、研究类型或阶段；省略的字段保持原值。",
            Schema::new()
                .prop_req("id", non_empty_string("课题 ID。"))
                .prop("title", string("新标题（1..200 字符）。"))
                .prop("field", string("学科领域。"))
                .prop("question", string("研究问题。"))
                .prop("summary", string("课题摘要。"))
                .prop("researchType", enum_string("研究类型。", &RESEARCH_TYPES))
                .prop("stage", enum_string("研究阶段。", &STAGES))
                .build(),
            false,
            true,
        ),
        write(
            "import_papers",
            "导入文献题录",
            "把一个或多个 SearchRecord 导入课题文献库（核心按 DOI 与题名去重，最多 500 条）。只导入实际检索到的真实记录，不得编造参考文献。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req(
                    "records",
                    json!({
                        "type": "array",
                        "minItems": 1,
                        "maxItems": 500,
                        "description": "文献题录数组；每条至少包含非空 title。",
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "properties": {
                                "title": { "type": "string", "minLength": 1, "description": "题名。" },
                                "authors": { "type": "array", "items": { "type": "string" }, "description": "作者列表。" },
                                "year": { "type": "integer", "minimum": 0, "maximum": 3000, "description": "出版年份。" },
                                "venue": { "type": "string", "description": "期刊/会议。" },
                                "doi": { "type": "string", "description": "DOI（可省略）。" },
                                "abstract": { "type": "string", "description": "摘要。" },
                                "url": { "type": "string", "description": "链接。" },
                                "source": { "type": "string", "description": "来源包标识，例如 crossref 或 manual。" }
                            },
                            "required": ["title"]
                        }
                    }),
                )
                .build(),
            false,
            true,
        ),
        write(
            "save_discover_report",
            "保存发现报告",
            "把一次检索/校园检索/AI 排序的结果保存为本地 JSON 报告记录（payload 为对象，序列化不超过 200000 字节）。",
            Schema::new()
                .prop("projectId", non_empty_string("可选课题 ID；提供时必须是已存在的课题。"))
                .prop_req("kind", enum_string("报告类型。", &["search", "campus", "ai_rank"]))
                .prop_req("query", string("检索词或查询说明，最多 1000 字符。"))
                .prop_req("payload", object("报告内容对象。"))
                .build(),
            false,
            false,
        ),
        write(
            "create_evidence",
            "创建证据卡",
            "从已检索到的段落（passageId）创建证据卡。quote 必须是该段落文本的字面连续子串（省略时使用整段），核心会校验并记录哈希；摘要/全文变化后证据自动标为 stale。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req("passageId", non_empty_string("search_passages 返回的段落 ID。"))
                .prop("quote", string("必须是来源段落的字面子串，最多 4000 字符。"))
                .prop("note", string("笔记，最多 4000 字符。"))
                .prop("tags", string_array("标签数组，最多 20 个。"))
                .build(),
            false,
            false,
        ),
        write(
            "update_evidence",
            "更新证据卡",
            "更新证据卡的笔记与标签（省略的字段保持原值）。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req("id", non_empty_string("证据卡 ID。"))
                .prop("note", string("笔记，最多 4000 字符。"))
                .prop("tags", string_array("标签数组，最多 20 个。"))
                .build(),
            false,
            true,
        ),
        write(
            "create_claim",
            "创建断言连接",
            "把文稿某章节段落中的断言文本（claimText 必须字面存在于该段落）锚定到段落 passageId（可选关联同段落证据卡）。新连接状态为 proposed，需要用户裁决。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req("draftId", non_empty_string("文稿 ID。"))
                .prop_req("sectionKey", non_empty_string("章节 key。"))
                .prop_req("blockIndex", integer_min("段落序号（按空行分块，从 0 开始）。", 0))
                .prop_req("claimText", string("必须字面出现在该段落中的断言文本，最多 4000 字符。"))
                .prop_req("passageId", non_empty_string("支撑段落 ID。"))
                .prop("evidenceCardId", non_empty_string("可选证据卡 ID，必须属于同一 passageId。"))
                .prop("relation", enum_string("关系，默认 mention。", &["support", "contradict", "mention"]))
                .prop("score", json!({ "type": "number", "minimum": 0, "maximum": 1, "description": "置信度 0..1。" }))
                .prop("modelId", string("产生该连接建议的模型标识（若由 AI 提议）。"))
                .build(),
            false,
            false,
        ),
        write(
            "decide_claim",
            "裁决断言连接",
            "接受或拒绝一条 proposed 断言连接。接受时核心会重新校验断言仍存在于当前段落，否则标为 stale。这是用户决定，调用前必须取得用户明确确认。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req("id", non_empty_string("claim link ID。"))
                .prop_req("decision", enum_string("裁决。", &["accept", "reject"]))
                .build(),
            true,
            false,
        ),
        write(
            "review_decide",
            "记录复核处置",
            "为 review_run 的一条 finding（按 fingerprint）记录人工处置：resolved、needs_material、false_positive、cannot_verify，或用 pending 重置为未处理。由用户决定。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req("fingerprint", non_empty_string("finding 的 fingerprint（1..64 位十六进制）。"))
                .prop_req("disposition", enum_string("处置。", &["resolved", "needs_material", "false_positive", "cannot_verify", "pending"]))
                .prop("note", string("可选备注，最多 1000 字符。"))
                .build(),
            false,
            true,
        ),
        write(
            "apply_document",
            "保存文稿（CAS）",
            "以乐观锁（baseRevision 必须等于 get_draft 返回的当前 revision，新建草稿时为 0）整稿保存或新建文稿，并追加不可变修订。这是整稿保存：省略 sections 会被视为空数组并清空章节，已有文稿请先用 get_draft 读取完整内容再提交。修订不匹配时返回 conflict 错误并携带 currentRevision，请重新读取后再试。调用前请向用户展示改动。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("draftId", non_empty_string("已有文稿 ID；省略且 baseRevision=0 时新建文稿。"))
                .prop_req("baseRevision", integer_min("当前修订号；必须与核心返回的 revision 完全一致。", 0))
                .prop("title", string("文稿标题。"))
                .prop(
                    "sections",
                    json!({
                        "type": "array",
                        "description": "章节数组；每节需要 key、title 与 content。",
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "properties": {
                                "key": { "type": "string", "minLength": 1, "maxLength": 120, "description": "章节 key。" },
                                "title": { "type": "string", "minLength": 1, "maxLength": 300, "description": "章节标题。" },
                                "content": { "type": "string", "description": "章节正文。" }
                            },
                            "required": ["key", "title", "content"]
                        }
                    }),
                )
                .prop("latexSource", string("LaTeX 源（可选）。"))
                .prop("templateId", non_empty_string("模板 ID（可选）。"))
                .prop("kind", enum_string("修订类型，默认 edit。", &["edit", "manual", "accept", "restore", "import", "auto"]))
                .prop("label", string("修订标签，最多 200 字符。"))
                .build(),
            true,
            false,
        ),
        write(
            "editor_create_suggestion",
            "提交写作建议",
            "向文稿某一章节的段落提交一条修改建议，进入建议收件箱等待用户采纳或拒绝，不直接改写正文。blockIndex 为按空行分块的段落序号；source 为 ai 时核心会执行保真守卫（不得增删数字、[P#] 引用、URL 或否定/限定标记），违反则拒绝。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop_req("draftId", non_empty_string("文稿 ID。"))
                .prop_req("sectionKey", non_empty_string("章节 key。"))
                .prop_req("blockIndex", integer_min("段落序号（按空行分块，从 0 开始）。", 0))
                .prop("originalText", string("可选：期望的当前段落原文；提供时核心校验必须与当前段落一致。"))
                .prop_req("proposedText", string("建议的新段落文本，最多 8000 字符。"))
                .prop("rationale", string("建议理由，最多 400 字符。"))
                .prop("source", enum_string("建议来源；省略时默认为 ai。AI 智能体提交请使用 ai，核心会执行保真守卫。", &["rule", "ai", "manual"]))
                .build(),
            false,
            false,
        ),
        write(
            "editor_decide",
            "处理写作建议",
            "采纳或拒绝建议收件箱中的一条建议。采纳时核心会校验段落哈希，段落已变化则标为 stale 且不改稿；调用前必须取得用户确认。",
            Schema::new()
                .prop_req("projectId", project_id())
                .prop("draftId", non_empty_string("可选：建议所属文稿 ID；提供时必须与建议一致。"))
                .prop_req("suggestionId", non_empty_string("建议 ID。"))
                .prop_req("decision", enum_string("决定。", &["accept", "reject"]))
                .build(),
            true,
            false,
        ),
    ]
}

/// A human-readable validation error carrying a JSON-pointer-like field path.
pub(crate) struct ArgError {
    pub path: String,
    pub message: String,
}

impl ArgError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }

    pub(crate) fn render(&self) -> String {
        if self.path.is_empty() {
            self.message.clone()
        } else {
            format!("{}：{}", self.path, self.message)
        }
    }
}

/// Validate `arguments` against the tool's JSON schema and return the core-style params
/// object (camelCase keys, absent optionals omitted). Unknown keys, wrong types, missing
/// required fields, enum violations and numeric bounds are all reported before any core
/// call is made.
pub(crate) fn validate_arguments(tool: &ToolDef, arguments: &Value) -> Result<Value, ArgError> {
    let Value::Object(args) = arguments else {
        return Err(ArgError::new("", "arguments 必须是 JSON 对象"));
    };
    validate_object(
        tool.input_schema.as_object().expect("object schema"),
        args,
        "",
    )
}

fn validate_object(
    schema: &Map<String, Value>,
    args: &Map<String, Value>,
    prefix: &str,
) -> Result<Value, ArgError> {
    let properties = schema.get("properties").and_then(Value::as_object);
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let deny_unknown = schema.get("additionalProperties").and_then(Value::as_bool) == Some(false);

    for name in &required {
        if !args.contains_key(*name) || args.get(*name).is_some_and(Value::is_null) {
            let path = join_path(prefix, name);
            return Err(ArgError::new(
                format!("缺少必填参数 {path}"),
                "请补充该参数后重试",
            ));
        }
    }

    let mut out = Map::new();
    for (name, value) in args {
        let path = join_path(prefix, name);
        let Some(prop_schema) = properties.and_then(|props| props.get(name)) else {
            if deny_unknown {
                return Err(ArgError::new(
                    format!("未知参数 {path}"),
                    "该工具不接受此参数",
                ));
            }
            out.insert(name.clone(), value.clone());
            continue;
        };
        if value.is_null() {
            // Optional nullable members are treated as omitted; required ones were checked above.
            continue;
        }
        let validated = validate_value(prop_schema, value, &path)?;
        out.insert(name.clone(), validated);
    }
    Ok(Value::Object(out))
}

fn join_path(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}.{name}")
    }
}

fn validate_value(schema: &Value, value: &Value, path: &str) -> Result<Value, ArgError> {
    let Some(object) = schema.as_object() else {
        return Ok(value.clone());
    };
    if let Some(kind) = object.get("type").and_then(Value::as_str) {
        match kind {
            "object" => {
                let Value::Object(map) = value else {
                    return Err(ArgError::new(path, "必须是 JSON 对象"));
                };
                if let Some(Value::Object(properties)) = object.get("properties") {
                    let mut obj_schema = Map::new();
                    obj_schema.insert("properties".to_string(), Value::Object(properties.clone()));
                    if let Some(required) = object.get("required") {
                        obj_schema.insert("required".to_string(), required.clone());
                    }
                    if let Some(additional) = object.get("additionalProperties") {
                        obj_schema.insert("additionalProperties".to_string(), additional.clone());
                    }
                    return validate_object(&obj_schema, map, path);
                }
            }
            "array" => {
                let Value::Array(items) = value else {
                    return Err(ArgError::new(path, "必须是数组"));
                };
                if let Some(min) = object.get("minItems").and_then(Value::as_u64) {
                    if (items.len() as u64) < min {
                        return Err(ArgError::new(path, format!("至少需要 {min} 项")));
                    }
                }
                if let Some(max) = object.get("maxItems").and_then(Value::as_u64) {
                    if (items.len() as u64) > max {
                        return Err(ArgError::new(path, format!("最多允许 {max} 项")));
                    }
                }
                if let Some(item_schema) = object.get("items") {
                    let mut out = Vec::with_capacity(items.len());
                    for (index, item) in items.iter().enumerate() {
                        let item_path = format!("{path}[{index}]");
                        out.push(validate_value(item_schema, item, &item_path)?);
                    }
                    return Ok(Value::Array(out));
                }
            }
            "string" => {
                let Some(text) = value.as_str() else {
                    return Err(ArgError::new(path, "必须是字符串"));
                };
                let chars = text.chars().count() as u64;
                if let Some(min) = object.get("minLength").and_then(Value::as_u64) {
                    if chars < min {
                        return Err(ArgError::new(path, format!("长度至少为 {min} 个字符")));
                    }
                }
                if let Some(max) = object.get("maxLength").and_then(Value::as_u64) {
                    if chars > max {
                        return Err(ArgError::new(path, format!("长度最多为 {max} 个字符")));
                    }
                }
            }
            "integer" => {
                let Some(number) = value.as_i64() else {
                    return Err(ArgError::new(path, "必须是整数"));
                };
                if let Some(min) = object.get("minimum").and_then(Value::as_i64) {
                    if number < min {
                        return Err(ArgError::new(path, format!("必须大于等于 {min}")));
                    }
                }
                if let Some(max) = object.get("maximum").and_then(Value::as_i64) {
                    if number > max {
                        return Err(ArgError::new(path, format!("必须小于等于 {max}")));
                    }
                }
            }
            "number" => {
                let Some(number) = value.as_f64() else {
                    return Err(ArgError::new(path, "必须是数字"));
                };
                if let Some(min) = object.get("minimum").and_then(Value::as_f64) {
                    if number < min {
                        return Err(ArgError::new(path, format!("必须大于等于 {min}")));
                    }
                }
                if let Some(max) = object.get("maximum").and_then(Value::as_f64) {
                    if number > max {
                        return Err(ArgError::new(path, format!("必须小于等于 {max}")));
                    }
                }
            }
            "boolean" if !value.is_boolean() => {
                return Err(ArgError::new(path, "必须是布尔值 true 或 false"));
            }
            "boolean" => {}
            _ => {}
        }
    }
    if let Some(Value::Array(allowed)) = object.get("enum") {
        if !allowed.contains(value) {
            let options: Vec<String> = allowed
                .iter()
                .filter_map(Value::as_str)
                .map(|item| format!("\"{item}\""))
                .collect();
            return Err(ArgError::new(
                path,
                format!("必须是以下之一：{}", options.join("、")),
            ));
        }
    }
    Ok(value.clone())
}

/// Confirmation reminder appended to write-tool descriptions.
pub fn write_hint() -> &'static str {
    WRITE_HINT
}
