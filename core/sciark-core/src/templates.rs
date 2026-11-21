//! Built-in LaTeX draft templates for `drafts.templates`.
//!
//! The templates are static: no file system access, no network access and no
//! project-specific state. Every source is a complete document that Tectonic can
//! compile without external `.bib`, `.sty` or image files. Clients use
//! `sectionTitles` only as the initial outline; the source remains the editable truth.

use serde::Serialize;

/// A built-in template. The fields are borrowed from static source strings, so the
/// result can be returned without cloning the (multi-kilobyte) LaTeX body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub language: &'static str,
    pub latex_source: &'static str,
    pub section_titles: &'static [&'static str],
}

/// `drafts.templates` result. At least the four templates below are always present.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TemplatesResult {
    pub templates: &'static [DraftTemplate],
}

const ARTICLE_EN_SECTIONS: &[&str] = &[
    "Abstract",
    "Introduction",
    "Methods",
    "Results",
    "Discussion",
    "Conclusion",
];

const CTEXART_ZH_SECTIONS: &[&str] = &["摘要", "引言", "方法", "结果", "讨论", "结论"];

const REPORT_SECTIONS: &[&str] = &[
    "Abstract",
    "Introduction",
    "Background",
    "Methods",
    "Results",
    "Discussion",
    "Conclusion",
];

const IEEE_SECTIONS: &[&str] = &[
    "Abstract",
    "Introduction",
    "Related Work",
    "Method",
    "Experiments",
    "Results",
    "Conclusion",
];

const ARTICLE_EN_SOURCE: &str = r#"\documentclass[11pt]{article}
\usepackage[margin=2.5cm]{geometry}
\usepackage{amsmath,amssymb}
\usepackage{graphicx}
\title{Untitled Manuscript}
\author{Author Name}
\date{\today}
\begin{document}
\maketitle
\begin{abstract}
Write your abstract here.
\end{abstract}
\section{Introduction}
Write the introduction.
\section{Methods}
Describe the methods.
\section{Results}
Present the results.
\section{Discussion}
Discuss the findings.
\section{Conclusion}
Conclude the paper.
\end{document}
"#;

const CTEXART_ZH_SOURCE: &str = r#"\documentclass[UTF8,11pt]{ctexart}
\usepackage[margin=2.5cm]{geometry}
\usepackage{amsmath,amssymb}
\title{未命名中文文稿}
\author{作者}
\date{\today}
\begin{document}
\maketitle
\begin{abstract}
在此撰写摘要。
\end{abstract}
\section{引言}
在此撰写引言。
\section{方法}
在此描述研究方法。
\section{结果}
在此呈现研究结果。
\section{讨论}
在此讨论研究结果。
\section{结论}
在此总结全文。
\end{document}
"#;

const REPORT_SOURCE: &str = r#"\documentclass[11pt]{report}
\usepackage[margin=2.5cm]{geometry}
\usepackage{amsmath,amssymb}
\usepackage{graphicx}
\title{Untitled Report}
\author{Author Name}
\date{\today}
\begin{document}
\maketitle
\tableofcontents
\chapter{Introduction}
Write the introduction.
\chapter{Background}
Provide the background.
\chapter{Methods}
Describe the methods.
\chapter{Results}
Present the results.
\chapter{Discussion}
Discuss the findings.
\chapter{Conclusion}
Conclude the report.
\end{document}
"#;

const IEEE_SOURCE: &str = r#"\documentclass[conference]{IEEEtran}
\usepackage{amsmath,amssymb}
\usepackage{graphicx}
\title{Untitled IEEE Paper}
\author{\IEEEauthorblockN{Author Name}\IEEEauthorblockA{Institution\\Email}}
\begin{document}
\maketitle
\begin{abstract}
Write your abstract here.
\end{abstract}
\section{Introduction}
Write the introduction.
\section{Related Work}
Review related work.
\section{Method}
Describe the method.
\section{Experiments}
Describe the experiments.
\section{Results}
Present the results.
\section{Conclusion}
Conclude the paper.
\end{document}
"#;

const TEMPLATES: &[DraftTemplate] = &[
    DraftTemplate {
        id: "article-en",
        name: "English Article",
        description: "A compact single-column article for an English journal submission.",
        language: "en",
        latex_source: ARTICLE_EN_SOURCE,
        section_titles: ARTICLE_EN_SECTIONS,
    },
    DraftTemplate {
        id: "ctexart-zh",
        name: "中文期刊论文",
        description: "使用 ctexart 的中文单栏论文模板，可直接使用中文标题与正文。",
        language: "zh",
        latex_source: CTEXART_ZH_SOURCE,
        section_titles: CTEXART_ZH_SECTIONS,
    },
    DraftTemplate {
        id: "report",
        name: "Research Report",
        description:
            "A chapter-based report with a table of contents, for technical or project reports.",
        language: "en",
        latex_source: REPORT_SOURCE,
        section_titles: REPORT_SECTIONS,
    },
    DraftTemplate {
        id: "ieee",
        name: "IEEE Conference Paper",
        description: "A two-column IEEE conference paper using the IEEEtran class.",
        language: "en",
        latex_source: IEEE_SOURCE,
        section_titles: IEEE_SECTIONS,
    },
];

/// Return the built-in templates in a stable order.
pub fn templates() -> TemplatesResult {
    TemplatesResult {
        templates: TEMPLATES,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_the_four_required_templates() {
        let result = templates();
        let ids: Vec<&str> = result
            .templates
            .iter()
            .map(|template| template.id)
            .collect();
        assert_eq!(ids, ["article-en", "ctexart-zh", "report", "ieee"]);
        for template in result.templates {
            assert!(!template.name.is_empty());
            assert!(!template.description.is_empty());
            assert!(["en", "zh"].contains(&template.language));
            assert!(template.latex_source.contains("\\documentclass"));
            assert!(template.latex_source.contains("\\begin{document}"));
            assert!(template.latex_source.contains("\\end{document}"));
            assert!(!template.section_titles.is_empty());
        }
    }

    #[test]
    fn ctex_template_is_chinese_and_uses_utf8() {
        let result = templates();
        let ctex = result
            .templates
            .iter()
            .find(|template| template.id == "ctexart-zh")
            .expect("ctexart-zh template");
        assert_eq!(ctex.language, "zh");
        assert!(ctex.latex_source.contains("ctexart"));
        assert!(ctex.latex_source.contains("UTF8"));
        assert!(ctex.latex_source.contains("未命名中文文稿"));
    }
}
