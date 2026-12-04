//! Native backend: the shared `sciark-core` crate linked as a path dependency.
//!
//! This is a thin adapter, deliberately free of business logic: the core owns the
//! JSON method table, SQLite store and migrations. The GTK layer only translates
//! *bytes in → bytes out* and lets [`crate::backend::CoreClient`] decode envelopes.
use sciark_core::Core;

use crate::backend::{CoreError, Transport};

/// Transport over the shared core dispatcher.
pub struct NativeTransport {
    core: Core,
}

impl NativeTransport {
    /// Resolve the database from `SCIARK_DB_PATH` / `SCIARK_DATA_DIR` /
    /// `SCIARK_USER_DATA`, matching the Windows and Android clients.
    pub fn from_env() -> Self {
        Self {
            core: Core::from_env(),
        }
    }

    pub fn database_path(&self) -> String {
        self.core.paths().db_path.display().to_string()
    }
}

impl Transport for NativeTransport {
    fn backend_label(&self) -> &'static str {
        "native core"
    }

    fn backend_detail(&self) -> String {
        format!(
            "sciark-core {} · SQLite {}",
            sciark_core::VERSION,
            self.database_path()
        )
    }

    fn invoke(&self, request: &str) -> Result<String, CoreError> {
        let outcome = self.core.dispatch(request);
        match outcome.status {
            // 0: contract-shaped response. 1: malformed envelope, still a JSON
            // response the client can turn into a user-facing error.
            0 | 1 => Ok(outcome.body),
            code => Err(CoreError::Transport(format!(
                "sciark-core 返回状态 {code}：{}",
                outcome.body
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sciark_core::CorePaths;
    use serde_json::json;

    use crate::backend::{
        CitationNode, CoreClient, CreateProjectInput, DraftSaveInput, DraftSection, JobArtifact,
        JobInput, JobPatch, LanImportGrant, LanPeer, LanPeerAccount, LiteratureRecord,
        CONTRACT_VERSION, LAN_ROLE_OWNER, LAN_ROLE_PARTICIPANT,
    };
    /// 端到端校验：客户端序列化 → core 方法表 → SQLite → 读取。
    #[test]
    fn native_core_round_trips_contract_methods() {
        let dir =
            std::env::temp_dir().join(format!("sciark-gtk-native-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp data dir");

        let core = Core::new(CorePaths::new(&dir, dir.join("sciark.db")));
        let client = CoreClient::new(NativeTransport { core });

        let version = client.version().expect("core.version");
        assert_eq!(version.contract, CONTRACT_VERSION);

        let bootstrap = client.bootstrap().expect("app.bootstrap");
        assert!(bootstrap.projects.is_empty(), "新建数据库应为空");

        let created = client
            .create_project(&CreateProjectInput {
                title: "GTK 契约冒烟测试".into(),
                field: "测试".into(),
                question: "native core 是否按契约落库？".into(),
                summary: String::new(),
                research_type: "empirical".into(),
                stage: "question".into(),
            })
            .expect("projects.create");
        assert_eq!(created.title, "GTK 契约冒烟测试");
        assert_eq!(created.stage, "question");

        let projects = client.list_projects().expect("projects.list");
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].id, created.id);

        let opened = client.open_project(&created.id).expect("projects.open");
        assert_eq!(opened.id, created.id);

        // M2.1：入库 → 列出。core 0.2.0 还没有 papers.list 时跳过该段，
        // 0.3.0 落地后同一测试自动覆盖真实 SQLite 往返。
        let record = LiteratureRecord {
            title: "GTK 文献库往返测试".into(),
            authors: vec!["Ada Lovelace".into()],
            year: Some(2024),
            venue: "SciArk Tests".into(),
            doi: Some("10.9999/gtk-roundtrip".into()),
            abstract_text: String::new(),
            url: None,
            source: "crossref".into(),
        };
        let summary = client
            .import_papers(&created.id, &[record])
            .expect("papers.import");
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.duplicates, 0);

        match client.list_papers(&created.id, 50, 0) {
            Ok(list) => {
                assert_eq!(list.total, 1);
                assert_eq!(list.papers.len(), 1);
                let paper = &list.papers[0];
                assert!(!paper.id.is_empty(), "core 应返回文献 id");
                assert_eq!(paper.title, "GTK 文献库往返测试");
                assert_eq!(paper.year, Some(2024));
                assert_eq!(paper.venue, "SciArk Tests");
                assert_eq!(paper.source, "crossref");
                assert_eq!(paper.authors, vec!["Ada Lovelace"]);
            }
            Err(error) if error.code() == Some("method_not_found") => {
                eprintln!("sciark-core 尚未实现 papers.list；GTK 界面会显示明确的不可用状态。");
            }
            Err(error) => panic!("papers.list 失败：{error:?}"),
        }

        // M3：草稿是纯读取——项目存在但没有 drafts 表时应返回空列表，
        // 而不是创建数据库对象或伪造草稿。
        let drafts = client.list_drafts(&created.id).expect("drafts.list");
        assert!(drafts.drafts.is_empty(), "新课题不应有草稿");
        match client.get_draft(&created.id, None) {
            Err(error) => assert_eq!(error.code(), Some("not_found")),
            Ok(_) => panic!("没有草稿时 drafts.get 应返回 not_found"),
        }

        // 写入 → 读取 → 再列出：客户端信封 + core 的 CJK 字数重算。
        let saved = client
            .save_draft(
                &created.id,
                &DraftSaveInput {
                    id: None,
                    title: "GTK 草稿往返".into(),
                    sections: vec![DraftSection::new(
                        "intro",
                        "引言",
                        "数字转型 changes innovation 2024",
                    )],
                    latex_source: "\\documentclass{article}".into(),
                    template_id: None,
                },
            )
            .expect("drafts.save");
        assert!(!saved.id.is_empty(), "core 应生成草稿 id");
        assert_eq!(saved.project_id, created.id);
        assert_eq!(saved.title, "GTK 草稿往返");
        assert_eq!(saved.sections.len(), 1);
        assert_eq!(saved.sections[0].key, "intro");
        assert_eq!(saved.sections[0].word_count, Some(7));
        assert_eq!(saved.word_count, None, "DraftDocument 没有顶层 wordCount");
        assert_eq!(saved.latex_source, "\\documentclass{article}");

        let loaded = client
            .get_draft(&created.id, Some(&saved.id))
            .expect("drafts.get 按 id");
        assert_eq!(loaded.id, saved.id);
        assert_eq!(loaded.sections[0].word_count, Some(7));
        let newest = client
            .get_draft(&created.id, None)
            .expect("drafts.get 最新");
        assert_eq!(newest.id, saved.id);

        let summaries = client.list_drafts(&created.id).expect("drafts.list 写入后");
        assert_eq!(summaries.drafts.len(), 1);
        assert_eq!(summaries.drafts[0].id, saved.id);
        assert_eq!(summaries.drafts[0].word_count, 7);
        assert_eq!(summaries.drafts[0].section_count, 1);

        let updated = client
            .save_draft(
                &created.id,
                &DraftSaveInput {
                    id: Some(saved.id.clone()),
                    title: "GTK 草稿往返（修订）".into(),
                    sections: vec![DraftSection::new("intro", "引言", "只有中文")],
                    latex_source: String::new(),
                    template_id: None,
                },
            )
            .expect("drafts.save 更新");
        assert_eq!(updated.id, saved.id);
        assert_eq!(updated.title, "GTK 草稿往返（修订）");
        assert_eq!(updated.sections[0].word_count, Some(4));
        assert_eq!(updated.created_at, saved.created_at, "更新保留 createdAt");

        // ---- M3.2 ----------------------------------------------------------
        // 模板：纯静态目录，不碰数据库，顺序固定。
        let templates = client.draft_templates().expect("drafts.templates");
        assert_eq!(
            templates.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ["article-en", "ctexart-zh", "report", "ieee"]
        );
        assert!(templates[0].latex_source.contains("\\documentclass"));
        assert!(templates.iter().all(|t| !t.section_titles.is_empty()));

        // 文献 → BibTeX：真实 SQLite 里的两条记录，返回顺序与请求顺序一致。
        let second = client
            .import_papers(
                &created.id,
                &[LiteratureRecord {
                    title: "GTK 第二条文献".into(),
                    authors: vec!["Alan Turing".into()],
                    year: Some(1950),
                    venue: "SciArk Tests".into(),
                    doi: Some("10.9999/gtk-roundtrip-2".into()),
                    abstract_text: String::new(),
                    url: None,
                    source: "crossref".into(),
                }],
            )
            .expect("papers.import 第二条");
        assert_eq!(second.imported, 1);
        let papers = client
            .list_papers(&created.id, 50, 0)
            .expect("papers.list 两条");
        assert_eq!(papers.papers.len(), 2);
        let ids: Vec<String> = papers.papers.iter().map(|paper| paper.id.clone()).collect();
        let reversed = vec![ids[1].clone(), ids[0].clone()];
        let bibtex = client
            .papers_bibtex(&created.id, &reversed)
            .expect("papers.bibtex");
        assert_eq!(bibtex.entries.len(), 2);
        assert_eq!(bibtex.entries[0].paper_id, reversed[0]);
        assert_eq!(bibtex.entries[1].paper_id, reversed[1]);
        assert!(bibtex
            .entries
            .iter()
            .all(|entry| !entry.key.is_empty() && !entry.bibtex.is_empty()));
        assert!(bibtex.thebibliography.contains("\\begin{thebibliography}"));
        for entry in &bibtex.entries {
            assert!(
                bibtex
                    .thebibliography
                    .contains(&format!("\\bibitem{{{}}}", entry.key)),
                "thebibliography 缺少 {}：{}",
                entry.key,
                bibtex.thebibliography
            );
        }
        // 不存在的文献必须 not_found，而不是静默少一条。
        let missing = client.papers_bibtex(&created.id, &["no-such-paper".to_string()]);
        assert_eq!(missing.unwrap_err().code(), Some("not_found"));

        // 快照 → 列表 → 恢复：全部落在真实 SQLite 的 draft_versions 表。
        let snapshot = client
            .snapshot_draft(&created.id, &updated.id, Some("GTK 快照"))
            .expect("drafts.snapshot");
        assert_eq!(snapshot.label, "GTK 快照");
        assert_eq!(snapshot.draft_id, updated.id);
        assert_eq!(snapshot.title, updated.title);
        assert_eq!(snapshot.word_count, 4);

        let versions = client
            .draft_versions(&created.id, &updated.id)
            .expect("drafts.versions");
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].id, snapshot.id);

        // 改标题后恢复：回到快照内容，createdAt 不变。
        client
            .save_draft(
                &created.id,
                &DraftSaveInput {
                    id: Some(updated.id.clone()),
                    title: "临时标题".into(),
                    sections: vec![DraftSection::new("intro", "引言", "临时内容")],
                    latex_source: String::new(),
                    template_id: None,
                },
            )
            .expect("drafts.save 临时");
        let restored = client
            .restore_draft(&created.id, &updated.id, &snapshot.id)
            .expect("drafts.restore");
        assert_eq!(restored.title, "GTK 草稿往返（修订）");
        assert_eq!(restored.created_at, saved.created_at, "恢复保留 createdAt");
        assert_eq!(restored.id, updated.id);

        // core 不会隐式建「恢复前快照」，所以恢复后仍只有 1 条；空白标签由 core 命名。
        let versions = client
            .draft_versions(&created.id, &updated.id)
            .expect("drafts.versions 恢复后");
        assert_eq!(versions.len(), 1, "恢复不应隐式新增快照");
        let unnamed = client
            .snapshot_draft(&created.id, &updated.id, None)
            .expect("空白标签快照");
        assert_eq!(unnamed.label, "未命名快照");
        let versions = client
            .draft_versions(&created.id, &updated.id)
            .expect("drafts.versions 最新");
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].id, unnamed.id, "最新快照排在最前");

        let bogus = client.restore_draft(&created.id, &updated.id, "no-such-version");
        assert_eq!(bogus.unwrap_err().code(), Some("not_found"));

        // ---- M3.3：结构化引用（真实 SQLite 的 draft_citations 表）------------
        let citations = client
            .draft_citations(&created.id, &updated.id)
            .expect("drafts.citations 空");
        assert!(citations.is_empty(), "新草稿不应有结构化引用");

        let mut first_citation = CitationNode::for_paper(&ids[0], "");
        first_citation.locator = "  p. 12  ".into();
        first_citation.prefix = "see ".into();
        let saved_citation = client
            .save_citation(&created.id, &updated.id, &first_citation)
            .expect("drafts.saveCitation");
        assert!(!saved_citation.citation.id.is_empty(), "core 应生成引用 id");
        assert!(
            !saved_citation.citation.created_at.is_empty(),
            "core 应生成 createdAt"
        );
        // marker 缺省 = 文献在 papers.list 里的 1 基序号。
        assert_eq!(saved_citation.citation.marker, "[P1]");
        assert_eq!(saved_citation.citation.locator, "p. 12", "两端 trim");
        assert_eq!(saved_citation.citation.paper_id, ids[0]);
        assert_eq!(saved_citation.citations.len(), 1);

        // 同一个 id 再保存是更新而不是追加。
        let mut edited = saved_citation.citation.clone();
        edited.locator = "p. 13".into();
        let updated_citation = client
            .save_citation(&created.id, &updated.id, &edited)
            .expect("drafts.saveCitation 更新");
        assert_eq!(updated_citation.citation.id, saved_citation.citation.id);
        assert_eq!(updated_citation.citation.locator, "p. 13");
        assert_eq!(
            updated_citation.citation.created_at,
            saved_citation.citation.created_at,
            "更新保留 createdAt"
        );
        assert_eq!(updated_citation.citations.len(), 1);

        // 200 字符裁剪发生在 core：250 个字符的定位符回来只剩 200。
        let mut long = CitationNode::for_paper(&ids[1], "");
        long.locator = "位".repeat(250);
        let long_saved = client
            .save_citation(&created.id, &updated.id, &long)
            .expect("drafts.saveCitation 长文本");
        assert_eq!(long_saved.citation.locator.chars().count(), 200);
        assert_eq!(long_saved.citations.len(), 2);

        let listed = client
            .draft_citations(&created.id, &updated.id)
            .expect("drafts.citations 两条");
        assert_eq!(listed.len(), 2);

        // 不存在的文献必须 not_found，而不是留一条悬空引用。
        let orphan = CitationNode::for_paper("no-such-paper", "");
        let orphan_error = client
            .save_citation(&created.id, &updated.id, &orphan)
            .unwrap_err();
        assert_eq!(orphan_error.code(), Some("not_found"));

        let deleted = client
            .delete_citation(&created.id, &updated.id, &long_saved.citation.id)
            .expect("drafts.deleteCitation");
        assert!(deleted.deleted);
        assert_eq!(deleted.citations.len(), 1);
        let after_delete = client
            .draft_citations(&created.id, &updated.id)
            .expect("drafts.citations 删除后");
        assert_eq!(after_delete.len(), 1);
        assert_eq!(after_delete[0].id, saved_citation.citation.id);
        // 再删一次是幂等：deleted=false，列表不变。
        let again = client
            .delete_citation(&created.id, &updated.id, &long_saved.citation.id)
            .expect("drafts.deleteCitation 幂等");
        assert!(!again.deleted);
        assert_eq!(again.citations.len(), 1);

        // ---- M2.2：PDF 附件（真实 SQLite + 真实文件复制）-------------------
        // core 只是把源文件复制进数据目录，不做 PDF 语法校验，所以这里用一段
        // 带 %PDF 头的字节就够验证往返；界面上的样例 PDF 另由截图脚本生成。
        let source_pdf = dir.join("gtk-roundtrip-sample.pdf");
        std::fs::write(&source_pdf, b"%PDF-1.4\n% SciArk GTK roundtrip sample\n")
            .expect("写出样例 PDF");
        let pdf = client
            .import_pdf(
                &created.id,
                &source_pdf.to_string_lossy(),
                Some("GTK PDF 往返"),
            )
            .expect("papers.importPdf");
        assert!(!pdf.paper_id.is_empty(), "core 应返回文献 id");
        assert!(pdf.has_pdf);
        assert!(pdf.pdf_size > 0, "PDF 大小应来自复制后的文件");
        assert!(!pdf.duplicate, "首次导入不应判为重复");

        // papers.list 必须对这条记录返回 hasPdf/pdfSize，界面据此显示徽标。
        let listed = client
            .list_papers(&created.id, 50, 0)
            .expect("papers.list PDF 列");
        let attached = listed
            .papers
            .iter()
            .find(|paper| paper.id == pdf.paper_id)
            .expect("导入的文献应在列表里");
        assert!(attached.has_pdf, "papers.list 应返回 hasPdf");
        assert_eq!(attached.pdf_size, Some(pdf.pdf_size as u64));

        // papers.pdf 返回绝对路径，文件必须真的存在且大小一致。
        let file = client
            .paper_pdf(&created.id, &pdf.paper_id)
            .expect("papers.pdf");
        assert!(!file.file_name.is_empty());
        let stored = std::path::Path::new(&file.path);
        assert!(stored.is_absolute(), "附件路径应为绝对路径：{}", file.path);
        assert!(stored.is_file(), "附件文件应存在：{}", file.path);
        assert_eq!(
            file.size,
            std::fs::metadata(stored).expect("读取附件元数据").len()
        );

        // 同一篇文献再导入一次：core 复用记录并标记 duplicate，不新建第二行。
        let again = client
            .import_pdf(
                &created.id,
                &source_pdf.to_string_lossy(),
                Some("GTK PDF 往返"),
            )
            .expect("papers.importPdf 重复");
        assert!(again.duplicate, "同名文献应判为重复");
        assert_eq!(again.paper_id, pdf.paper_id);
        let after = client
            .list_papers(&created.id, 50, 0)
            .expect("papers.list 重复后");
        assert_eq!(after.total, 3, "重复导入不应新增文献行");

        // 不存在的文献 / 不存在的源文件都必须是明确的错误码。
        let missing_pdf = client.paper_pdf(&created.id, "no-such-paper");
        assert_eq!(missing_pdf.unwrap_err().code(), Some("not_found"));
        let missing_source = client.import_pdf(
            &created.id,
            &dir.join("not-here.pdf").to_string_lossy(),
            None,
        );
        assert_eq!(
            missing_source.unwrap_err().code(),
            Some("invalid_params"),
            "源文件不存在属于参数错误，界面要如实提示"
        );

        // ---- M2.3a：RIS 导入（真实 SQLite + core 解析/去重）----------------
        // core 0.7.0 起提供 papers.importRis；旧 core 返回 method_not_found，
        // 这里跳过而不是失败，界面对旧 core 也会显示「需要 0.7.0」。
        let ris_sample = concat!(
            "TY  - JOUR\r\n",
            "TI  - GTK RIS 往返（一）\r\n",
            "AU  - Zhang, San\r\n",
            "PY  - 2024\r\n",
            "DO  - 10.1000/gtk.ris.1\r\n",
            "ER  - \r\n\r\n",
            "TY  - JOUR\r\n",
            "TI  - GTK RIS 往返（二）\r\n",
            "AU  - Li, Si\r\n",
            "PY  - 2023\r\n",
            "ER  - \r\n\r\n",
        );
        match client.import_ris(
            &created.id,
            ris_sample,
            Some("campus"),
            &["Campus".to_string()],
        ) {
            Ok(imported) => {
                assert_eq!(imported.imported, 2, "两条 RIS 记录都应入库");
                assert_eq!(imported.duplicates, 0);
                let listed = client
                    .list_papers(&created.id, 50, 0)
                    .expect("papers.list RIS");
                assert_eq!(listed.total, 5, "原有 3 条 + 2 条 RIS 记录");
                for paper in listed
                    .papers
                    .iter()
                    .filter(|paper| paper.title.starts_with("GTK RIS 往返"))
                {
                    assert_eq!(paper.source, "campus");
                    assert!(
                        paper.tags.iter().any(|tag| tag == "Campus"),
                        "标签应回传 Campus：{paper:?}"
                    );
                }

                // 同一份 RIS 再导入：全部按 DOI/标题判重，不新增文献行。
                let again = client
                    .import_ris(
                        &created.id,
                        ris_sample,
                        Some("campus"),
                        &["Campus".to_string()],
                    )
                    .expect("papers.importRis 重复");
                assert_eq!(again.imported, 0);
                assert_eq!(again.duplicates, 2, "第二次导入应判为重复");
                let after = client
                    .list_papers(&created.id, 50, 0)
                    .expect("papers.list RIS 重复后");
                assert_eq!(after.total, 5, "重复导入不应新增文献行");
            }
            Err(error) if matches!(error.code(), Some("method_not_found" | "unknown_method")) => {
                eprintln!("sciark-core 尚未实现 papers.importRis；GTK 界面会显示明确的版本提示。");
            }
            Err(error) => panic!("papers.importRis 失败：{error:?}"),
        }

        // ---- M2.4：校园注册表检索与选校（core 0.8.0+）----------------------
        // 0.8.0 已有 registry/searchSchools/selectedSchool/applySchool；旧 core
        // 返回 method_not_found 时跳过，界面会显示「需要 0.8.0」。
        match client.search_campus_schools("青岛科技", 10) {
            Ok(result) => {
                assert_eq!(result.query, "青岛科技");
                assert!(!result.schools.is_empty(), "中文校名应能检索到学校");
                let target = result
                    .schools
                    .iter()
                    .find(|school| school.name.contains("青岛科技"))
                    .expect("样例注册表应含青岛科技大学");
                assert!(!target.roots.is_empty());
                assert_eq!(target.access, "webvpn");
                assert!(target.entry_count > 0);

                match client.apply_campus_school(&target.name) {
                    Ok(selection) => {
                        assert_eq!(selection.name, target.name);
                        assert!(
                            !selection.templates.is_empty(),
                            "有 WebVPN 的学校应派生校园入口：{selection:?}"
                        );
                        assert!(selection.template("campus-db-1").is_some());
                        let selected = client
                            .selected_campus_school()
                            .expect("campus.selectedSchool");
                        assert_eq!(
                            selected.as_ref().map(|school| school.name.as_str()),
                            Some(selection.name.as_str()),
                            "applySchool 后 selectedSchool 应回读同一学校"
                        );
                    }
                    Err(error) if error.code() == Some("method_not_found") => {
                        eprintln!("sciark-core 尚未实现 campus.applySchool；界面会显示版本提示。");
                    }
                    Err(error) => panic!("campus.applySchool 失败：{error:?}"),
                }
            }
            Err(error) if error.code() == Some("method_not_found") => {
                eprintln!("sciark-core 尚未实现 campus.searchSchools；界面会显示版本提示。");
            }
            Err(error) => panic!("campus.searchSchools 失败：{error:?}"),
        }

        // ---- M2.5：Gate M4 页面规则（core 0.9.0+）--------------------------
        // 0.9.0 尚未落地时这里必然 method_not_found；不伪造通过，明确跳过。
        match client.campus_page_schemas() {
            Ok(schemas) => {
                assert!(schemas.len() <= 100, "core 最多保存 100 条页面规则");
                let probe = json!({
                    "url": "https://example.edu/search?q=test",
                    "title": "Example 检索",
                    "source": "campus-db-1",
                    "platformId": "example",
                    "loginWall": false,
                    "captcha": false,
                    "forms": [],
                    "candidates": [],
                    "text": "",
                    "capturedAt": "2026-11-22T00:00:00.000Z"
                });
                match client.propose_campus_page_schema(&probe) {
                    Ok(proposal) => {
                        let schema = proposal.schema.expect("propose 应返回 schema");
                        assert_eq!(schema.generated_by, "heuristic");
                        assert!(
                            (0.2..=0.9).contains(&proposal.confidence),
                            "置信度应在 0.2–0.9：{}",
                            proposal.confidence
                        );
                        let (saved, all) = client
                            .save_campus_page_schema(&schema)
                            .expect("campus.savePageSchema");
                        assert!(!saved.id.is_empty(), "空 id 应由 core 生成 UUID");
                        assert!(all.iter().any(|item| item.id == saved.id));
                        let deleted = client
                            .delete_campus_page_schema(&saved.id)
                            .expect("campus.deletePageSchema");
                        assert!(deleted.deleted);
                        assert!(!deleted.schemas.iter().any(|item| item.id == saved.id));
                    }
                    Err(error) if error.code() == Some("method_not_found") => {
                        eprintln!(
                            "sciark-core 尚未实现 campus.proposePageSchema；GTK 会显示需要 0.9.0。"
                        );
                    }
                    Err(error) => panic!("campus.proposePageSchema 失败：{error:?}"),
                }
            }
            Err(error) if error.code() == Some("method_not_found") => {
                eprintln!("sciark-core 尚未实现 campus.pageSchemas；GTK 会显示需要 0.9.0。");
            }
            Err(error) => panic!("campus.pageSchemas 失败：{error:?}"),
        }

        // M3.1：latex.status 只探测本机 Tectonic，不编译、不写草稿；
        // 0.4.0 还没有该方法时跳过，0.4.1 起自动覆盖真实探测。
        match client.latex_status() {
            Ok(status) => {
                assert!(!status.engine.as_deref().unwrap_or_default().is_empty());
                if !status.available {
                    assert!(
                        status
                            .reason
                            .as_deref()
                            .is_some_and(|reason| !reason.is_empty()),
                        "不可用状态必须说明原因：{status:?}"
                    );
                }
            }
            Err(error) if error.code() == Some("method_not_found") => {
                eprintln!("sciark-core 尚未实现 latex.status；GTK 界面会显示明确的不可用状态。");
            }
            Err(error) => panic!("latex.status 失败：{error:?}"),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M4.1：真实 core 0.12.0 的 `ai.settings` / `ai.saveSettings` 往返。
    /// 样例后端对保存返回 unavailable，所以这条测试专门证明设置落到真实
    /// settings.json，而不是 fixture 兜底。
    #[test]
    fn native_core_round_trips_ai_settings() {
        let dir = std::env::temp_dir().join(format!("sciark-gtk-ai-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp data dir");

        let core = Core::new(CorePaths::new(&dir, dir.join("sciark.db")));
        let client = CoreClient::new(NativeTransport { core });

        let defaults = client.ai_settings().expect("ai.settings");
        assert_eq!(defaults.provider, "deepseek");
        assert_eq!(defaults.base_url, "https://api.deepseek.com/v1");
        assert_eq!(defaults.model, "deepseek-chat");
        assert_eq!(defaults.temperature, 0.7);
        assert_eq!(defaults.max_tokens, 2048);
        assert!(!defaults.enabled);

        let wanted = crate::backend::AiSettings {
            provider: "custom".into(),
            base_url: " http://127.0.0.1:18765/v1/ ".into(),
            model: " stub-chat ".into(),
            temperature: 9.0,
            max_tokens: 999_999,
            enabled: true,
        };
        let saved = client.ai_save_settings(&wanted).expect("ai.saveSettings");
        assert_eq!(saved.provider, "custom");
        assert_eq!(saved.base_url, "http://127.0.0.1:18765/v1");
        assert_eq!(saved.model, "stub-chat");
        assert_eq!(saved.temperature, 2.0);
        assert_eq!(saved.max_tokens, 32_768);
        assert!(saved.enabled);

        let read_back = client.ai_settings().expect("ai.settings after save");
        assert_eq!(read_back, saved, "保存后再读必须拿到同一份设置");

        let bad = crate::backend::AiSettings {
            provider: "magic".into(),
            ..saved
        };
        let error = client
            .ai_save_settings(&bad)
            .expect_err("非法 provider 应被 core 拒绝");
        assert_eq!(error.code(), Some("invalid_params"));
        let message = error.user_message();
        assert!(message.contains("provider"), "错误应点名字段：{message}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M4.2：真实 core 0.13.0 的 `jobs.*` 往返：创建、运行、日志块、
    /// 成功产物、列表/详情、清理与崩溃恢复，全部走 SQLite 持久化。
    #[test]
    fn native_core_round_trips_compute_jobs() {
        let dir = std::env::temp_dir().join(format!("sciark-gtk-jobs-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp data dir");

        let core = Core::new(CorePaths::new(&dir, dir.join("sciark.db")));
        let client = CoreClient::new(NativeTransport { core });

        let project = client
            .create_project(&CreateProjectInput {
                title: "计算任务往返".into(),
                field: "计算社会科学".into(),
                question: String::new(),
                summary: String::new(),
                research_type: "empirical".into(),
                stage: "data".into(),
            })
            .expect("projects.create");

        let input = JobInput {
            kind: "python".into(),
            title: "清洗问卷数据".into(),
            script_path: "jobs/clean.py".into(),
            args: vec!["--top".into(), "10".into()],
            timeout_seconds: 30,
            artifacts_dir: Some("jobs/out".into()),
        };
        let created = client.jobs_create(&project.id, &input).expect("jobs.create");
        assert_eq!(created.project_id, project.id);
        assert_eq!(created.kind, "python");
        assert_eq!(created.script_path, "jobs/clean.py");
        assert_eq!(created.args, ["--top", "10"]);
        assert_eq!(created.timeout_seconds, 30);
        assert_eq!(created.artifacts_dir.as_deref(), Some("jobs/out"));
        assert_eq!(created.status, "queued");
        assert!(created.exit_code.is_none());
        assert!(created.started_at.is_none());
        assert!(created.log_tail.is_empty());
        assert_eq!(created.log_bytes, 0);
        assert!(created.artifacts.is_empty());
        assert!(!created.created_at.is_empty(), "core 必须写 createdAt");

        let bad_kind = JobInput {
            kind: "ruby".into(),
            ..input.clone()
        };
        let error = client
            .jobs_create(&project.id, &bad_kind)
            .expect_err("非法 kind 应被 core 拒绝");
        assert_eq!(error.code(), Some("invalid_params"));

        let running = client
            .jobs_update(
                &project.id,
                &created.id,
                &JobPatch {
                    status: Some("running".into()),
                    started_at: Some("2024-01-01T00:00:00Z".into()),
                    message: Some("进程已启动".into()),
                    ..JobPatch::default()
                },
            )
            .expect("jobs.update running");
        assert_eq!(running.status, "running");
        assert_eq!(running.started_at.as_deref(), Some("2024-01-01T00:00:00Z"));
        assert_eq!(running.message, "进程已启动");

        let first = client
            .jobs_update(
                &project.id,
                &created.id,
                &JobPatch {
                    log_chunk: Some("第一行\n".into()),
                    ..JobPatch::default()
                },
            )
            .expect("jobs.update logChunk 1");
        assert_eq!(first.log_tail, "第一行\n");
        assert_eq!(first.log_bytes, "第一行\n".len() as u64);

        let second = client
            .jobs_update(
                &project.id,
                &created.id,
                &JobPatch {
                    log_chunk: Some("第二行\n".into()),
                    ..JobPatch::default()
                },
            )
            .expect("jobs.update logChunk 2");
        assert_eq!(second.log_tail, "第一行\n第二行\n");
        assert_eq!(second.log_bytes, "第一行\n第二行\n".len() as u64);

        let succeeded = client
            .jobs_update(
                &project.id,
                &created.id,
                &JobPatch {
                    status: Some("succeeded".into()),
                    exit_code: Some(0),
                    finished_at: Some("2024-01-01T00:00:05Z".into()),
                    artifacts: Some(vec![JobArtifact {
                        name: "out/result.csv".into(),
                        bytes: 12,
                    }]),
                    ..JobPatch::default()
                },
            )
            .expect("jobs.update succeeded");
        assert_eq!(succeeded.status, "succeeded");
        assert_eq!(succeeded.exit_code, Some(0));
        assert_eq!(succeeded.artifacts.len(), 1);
        assert_eq!(succeeded.artifacts[0].name, "out/result.csv");
        assert_eq!(succeeded.artifacts[0].bytes, 12);
        assert_eq!(
            succeeded.finished_at.as_deref(),
            Some("2024-01-01T00:00:05Z")
        );

        let listed = client
            .jobs_list(&project.id, None)
            .expect("jobs.list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, created.id);

        let fetched = client.jobs_get(&project.id, &created.id).expect("jobs.get");
        assert_eq!(fetched, succeeded);

        let error = client
            .jobs_update(
                &project.id,
                &created.id,
                &JobPatch {
                    status: Some("running".into()),
                    ..JobPatch::default()
                },
            )
            .expect_err("终态任务不能再改状态");
        assert_eq!(error.code(), Some("invalid_params"));

        let error = client
            .jobs_get(&project.id, "job-does-not-exist")
            .expect_err("未知 jobId 应返回 CORE_NOT_FOUND");
        assert!(
            error
                .code()
                .is_some_and(|code| code == "not_found" || code == "CORE_NOT_FOUND"),
            "未知任务必须走 not-found 错误：{error:?}"
        );

        let removed = client
            .jobs_clear(&project.id, Some(&[created.id.clone()]))
            .expect("jobs.clear with ids");
        assert_eq!(removed, 1);
        assert!(
            client
                .jobs_list(&project.id, None)
                .expect("jobs.list after clear")
                .is_empty(),
            "指定 jobIds 清理后不应留下记录"
        );

        // 恢复流程：queued/running 在客户端重启后转 interrupted；无 jobIds 的
        // clear 只清终态，所以排队中的任务会保留。
        let left_over = client
            .jobs_create(&project.id, &input)
            .expect("jobs.create leftover");
        let still_queued = client
            .jobs_clear(&project.id, None)
            .expect("jobs.clear terminal only");
        assert_eq!(still_queued, 0, "queued 任务不属于终态，不应被清掉");

        let interrupted = client
            .jobs_reconcile_interrupted(&project.id)
            .expect("jobs.reconcileInterrupted");
        assert_eq!(interrupted, 1);
        let recovered = client
            .jobs_get(&project.id, &left_over.id)
            .expect("jobs.get interrupted");
        assert_eq!(recovered.status, "interrupted");
        assert_eq!(recovered.message, "客户端上次退出时任务仍在运行");
        assert!(recovered.finished_at.is_some());

        let removed = client
            .jobs_clear(&project.id, None)
            .expect("jobs.clear terminal interrupted");
        assert_eq!(removed, 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M4.3：真实 core 0.14.0 的 `lan.*` 往返——身份/账号、邀请码、
    /// 授权账本、撤销幂等、所有权转移与审计。配对密钥只留在文件层，
    /// 这条测试只验证 core 侧记录。
    #[test]
    fn native_core_round_trips_lan_collaboration() {
        let dir = std::env::temp_dir().join(format!("sciark-gtk-lan-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp data dir");

        let core = Core::new(CorePaths::new(&dir, dir.join("sciark.db")));
        let client = CoreClient::new(NativeTransport { core });

        let project = client
            .create_project(&CreateProjectInput {
                title: "协作网络往返".into(),
                field: "研究基础设施".into(),
                question: String::new(),
                summary: String::new(),
                research_type: "empirical".into(),
                stage: "writing".into(),
            })
            .expect("create project");

        let identity = client.lan_identity().expect("lan.identity");
        assert!(!identity.device.device_id.is_empty());
        assert!(identity.account.is_none());

        let device = client
            .lan_save_identity("  GTK 主机  ")
            .expect("lan.saveIdentity");
        assert_eq!(device.name, "GTK 主机");
        assert_eq!(device.device_id, identity.device.device_id);

        let account = client
            .lan_save_account("gtk@example.com", "GTK 用户")
            .expect("lan.saveAccount");
        assert_eq!(account.email, "gtk@example.com");
        assert_eq!(account.display_name, "GTK 用户");
        let identity = client.lan_identity().expect("lan.identity with account");
        assert_eq!(
            identity.account.as_ref().map(|account| account.email.as_str()),
            Some("gtk@example.com")
        );

        // 宿主自己的 owner 行按契约只经 lan.importGrant 进入账本。
        let owner_grant = client
            .lan_import_grant(
                &project.id,
                &project.title,
                &LanImportGrant {
                    grant_id: "owner-grant-gtk-1".into(),
                    project_id: project.id.clone(),
                    role: LAN_ROLE_OWNER.into(),
                    host_device_id: device.device_id.clone(),
                    host_name: device.name.clone(),
                    peer_email: None,
                },
            )
            .expect("import owner grant");
        assert_eq!(owner_grant.role, LAN_ROLE_OWNER);
        assert!(!owner_grant.is_revoked());

        let invite = client
            .lan_create_invite(&project.id, LAN_ROLE_PARTICIPANT, Some(10))
            .expect("lan.createInvite");
        assert_eq!(invite.role, "participant");
        assert_eq!(invite.code.len(), 8);
        assert!(invite
            .code
            .chars()
            .all(|ch| "ABCDEFGHJKLMNPQRSTUVWXYZ23456789".contains(ch)));
        assert!(!invite.expires_at.is_empty());

        let peer = LanPeer {
            device_id: "gtk-guest-device".into(),
            name: "访客平板".into(),
            account: Some(LanPeerAccount {
                email: "guest@example.com".into(),
                display_name: "访客".into(),
            }),
        };
        let redeemed = client
            .lan_redeem_invite(
                &invite.invite_id,
                &format!(" {} ", invite.code.to_lowercase()),
                &peer,
            )
            .expect("lan.redeemInvite normalizes the code");
        assert_eq!(redeemed.project_id, project.id);
        assert_eq!(redeemed.project_title, project.title);
        assert_eq!(redeemed.grant.role, LAN_ROLE_PARTICIPANT);
        assert_eq!(redeemed.grant.device_id, "gtk-guest-device");
        assert_eq!(
            redeemed.grant.account_email.as_deref(),
            Some("guest@example.com")
        );

        let used = client
            .lan_redeem_invite(&invite.invite_id, &invite.code, &peer)
            .unwrap_err();
        assert_eq!(used.code(), Some("invalid_params"));
        assert!(
            used.user_message().contains("already used"),
            "unexpected message: {}",
            used.user_message()
        );

        let grants = client.lan_grants(Some(&project.id)).expect("lan.grants");
        assert_eq!(grants.len(), 2);
        assert!(grants.iter().any(|grant| grant.is_owner()));
        assert!(grants
            .iter()
            .any(|grant| grant.role == LAN_ROLE_PARTICIPANT && !grant.is_revoked()));

        let revoked = client
            .lan_revoke_grant(&project.id, &redeemed.grant.grant_id)
            .expect("lan.revokeGrant");
        assert!(revoked.is_revoked());
        let revoked_again = client
            .lan_revoke_grant(&project.id, &redeemed.grant.grant_id)
            .expect("lan.revokeGrant is idempotent");
        assert_eq!(revoked.revoked_at, revoked_again.revoked_at);

        let second = client
            .lan_create_invite(&project.id, LAN_ROLE_PARTICIPANT, Some(30))
            .expect("second invite");
        let second_peer = LanPeer {
            device_id: "gtk-guest-device-2".into(),
            name: "第二台访客".into(),
            account: None,
        };
        let second_redeemed = client
            .lan_redeem_invite(&second.invite_id, &second.code, &second_peer)
            .expect("redeem second");
        let transfer = client
            .lan_transfer_ownership(
                &project.id,
                &second_redeemed.grant.grant_id,
                &device.device_id,
            )
            .expect("lan.transferOwnership");
        assert_eq!(transfer.owner_grant_id, second_redeemed.grant.grant_id);
        assert_eq!(transfer.previous_owner_grant_id, owner_grant.grant_id);

        let grants = client.lan_grants(Some(&project.id)).expect("grants after transfer");
        let previous = grants
            .iter()
            .find(|grant| grant.grant_id == owner_grant.grant_id)
            .expect("previous owner row");
        assert_eq!(previous.role, LAN_ROLE_PARTICIPANT);
        let current = grants
            .iter()
            .find(|grant| grant.grant_id == second_redeemed.grant.grant_id)
            .expect("new owner row");
        assert_eq!(current.role, LAN_ROLE_OWNER);

        let audit = client
            .lan_audit(Some(&project.id), Some(20))
            .expect("lan.audit");
        assert_eq!(
            audit.len(),
            7,
            "import, invite x2, redeem x2, revoke, transfer"
        );
        assert_eq!(audit[0].event, "ownership.transferred");
        assert!(audit.iter().any(|event| event.event == "grant.imported"));
        assert!(audit.iter().any(|event| event.event == "grant.revoked"));
        assert!(audit
            .iter()
            .all(|event| event.project_id == project.id));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M5.1：真实 core 的 `app.updateSettings` / `app.saveUpdateSettings` /
    /// `app.checkUpdate` 往返。清单走本地文件，全程离线；检查只读，不下载
    /// 资产、不写磁盘。
    ///
    /// core 的更新方法由 M5.1 并行落地；旧 core 返回 method_not_found 时
    /// 打印一行并跳过，而不是伪装通过。
    #[test]
    fn native_core_round_trips_update_check() {
        let dir =
            std::env::temp_dir().join(format!("sciark-gtk-update-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp data dir");

        let core = Core::new(CorePaths::new(&dir, dir.join("sciark.db")));
        let client = CoreClient::new(NativeTransport { core });

        let defaults = match client.update_settings() {
            Ok(settings) => settings,
            Err(error) if error.code() == Some("method_not_found") => {
                eprintln!(
                    "sciark-core 尚未实现 app.updateSettings（需要 0.15.0）：{}",
                    error.user_message()
                );
                let _ = std::fs::remove_dir_all(&dir);
                return;
            }
            Err(error) => panic!("app.updateSettings 失败：{error:?}"),
        };
        assert_eq!(defaults.manifest_url, "", "新数据库的清单地址应为空");

        let manifest_path = dir.join("sciark-release.json");
        let manifest_url = manifest_path.to_string_lossy().into_owned();
        let saved = client
            .save_update_settings(&format!(" {manifest_url} "))
            .expect("app.saveUpdateSettings");
        assert_eq!(saved.manifest_url, manifest_url, "core 应 trim 清单地址");

        let read_back = client.update_settings().expect("app.updateSettings after save");
        assert_eq!(read_back, saved, "保存后再读必须拿到同一份设置");

        let bad = client
            .save_update_settings("ftp://example.com/sciark-release.json")
            .expect_err("非法协议应被 core 拒绝");
        assert_eq!(bad.code(), Some("invalid_params"));
        assert!(
            bad.user_message().contains("manifestUrl"),
            "错误应点名字段：{}",
            bad.user_message()
        );

        // 清单版本必须比运行中的 GTK 版本新，否则 available 取决于 core 版本。
        let mut parts = env!("CARGO_PKG_VERSION").split('.');
        let major: u64 = parts.next().expect("major").parse().expect("major is a number");
        let minor: u64 = parts.next().expect("minor").parse().expect("minor is a number");
        let patch: u64 = parts
            .next()
            .expect("patch")
            .split('-')
            .next()
            .expect("patch without suffix")
            .parse()
            .expect("patch is a number");
        // 清单版本必须比运行中的 core 版本新；core 的版本可能比 GTK 包版本高
        // （例如 M6 已把 core 升到 0.16.0，而 GTK 仍是 0.15.0），所以取两者较大者。
        let core_version = client.version().expect("core.version").version;
        let mut core_parts = core_version.split('.');
        let core_major: u64 = core_parts
            .next()
            .and_then(|part| part.parse().ok())
            .unwrap_or(0);
        let core_minor: u64 = core_parts
            .next()
            .and_then(|part| part.parse().ok())
            .unwrap_or(0);
        let core_patch: u64 = core_parts
            .next()
            .and_then(|part| part.split('-').next())
            .and_then(|part| part.parse().ok())
            .unwrap_or(0);
        let latest = if (core_major, core_minor, core_patch) > (major, minor, patch) {
            format!("{core_major}.{core_minor}.{}", core_patch + 1)
        } else {
            format!("{major}.{minor}.{}", patch + 1)
        };

        let manifest = json!({
            "schema": "sciark-release@1",
            "version": latest,
            "channel": "stable",
            "generatedAt": "2026-12-01T00:00:00Z",
            "notes": "本地清单往返\n第二行说明",
            "assets": {
                "linux": {
                    "file": "sciark-gtk-linux-x86_64.tar.gz",
                    "bytes": 42_123_456,
                    "sha256": "b".repeat(64)
                }
            }
        });
        std::fs::write(
            &manifest_path,
            serde_json::to_vec_pretty(&manifest).expect("serialize manifest"),
        )
        .expect("write manifest");

        let check = client
            .check_update(None)
            .expect("app.checkUpdate 应读取已保存的清单地址");
        assert_eq!(check.current, sciark_core::VERSION, "current 必须是运行中的 core 版本");
        assert_eq!(check.latest, latest);
        assert!(check.available, "更新版本应判定为有新版本");
        assert_eq!(check.channel, "stable");
        assert!(check.notes.contains("本地清单往返"), "notes 应保留：{}", check.notes);
        assert!(!check.checked_at.is_empty(), "core 必须写 checkedAt");
        let asset = check.asset.as_ref().expect("linux 资产应保留");
        assert_eq!(asset.file, "sciark-gtk-linux-x86_64.tar.gz");
        assert_eq!(asset.bytes, 42_123_456);
        assert_eq!(asset.sha256, "b".repeat(64));

        // 单次参数优先于已保存地址；没有 linux 条目时 asset 必须是 null。
        let older_path = dir.join("sciark-release-old.json");
        let older_url = older_path.to_string_lossy().into_owned();
        let older = json!({
            "schema": "sciark-release@1",
            "version": "0.0.1",
            "channel": "stable",
            "generatedAt": "2026-12-01T00:00:00Z",
            "notes": "",
            "assets": {
                "windows": {
                    "file": "sciark-windows-x86_64.zip",
                    "bytes": 1024,
                    "sha256": "c".repeat(64)
                }
            }
        });
        std::fs::write(
            &older_path,
            serde_json::to_vec_pretty(&older).expect("serialize older manifest"),
        )
        .expect("write older manifest");

        let older_check = client
            .check_update(Some(&older_url))
            .expect("app.checkUpdate 单次地址");
        assert_eq!(older_check.latest, "0.0.1");
        assert!(!older_check.available, "旧版本不应判定为有新版本");
        assert_eq!(older_check.asset, None, "没有 linux 条目时资产应为 null");
        assert_eq!(
            client.update_settings().expect("settings unchanged").manifest_url,
            manifest_url,
            "单次检查不能改动已保存的地址"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
