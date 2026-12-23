//! BibTeX export for `papers.bibtex`.
//!
//! `papers.bibtex` reads the same schema-tolerant `papers` table as `papers.list`.
//! The native table uses `authors_json`; the legacy desktop table uses `authors`, and both
//! are accepted. Citation keys mirror the legacy desktop Zotero helper: first author surname,
//! year (or `nd`) and the first title word, lowercased to ASCII, with `a`, `b`, ... for
//! collisions. The response also contains a standalone `thebibliography` block so a
//! client can insert references into a draft without an external `.bib` file.

use std::collections::{HashMap, HashSet};

use rusqlite::types::Value as SqlValue;
use rusqlite::{params_from_iter, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::drafts::validate_project_id;
use crate::error::CoreError;
use crate::store::table_columns;

/// Maximum number of paper ids accepted in one call.
pub const MAX_BIBTEX_IDS: usize = 200;
/// Maximum length of one paper id.
pub const MAX_PAPER_ID_CHARS: usize = 80;

/// `papers.bibtex` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BibtexParams {
    #[serde(default)]
    pub project_id: String,
    /// Required array; empty is valid and returns empty results.
    pub ids: Vec<String>,
}

/// One selected paper's BibTeX entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BibtexEntry {
    pub paper_id: String,
    pub key: String,
    pub bibtex: String,
}

/// `papers.bibtex` result.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct BibtexResult {
    pub entries: Vec<BibtexEntry>,
    /// Ready-to-insert `thebibliography` block; `""` when no papers were selected.
    pub thebibliography: String,
}

/// One row of the schema-tolerant `papers` table.
///
/// Shared with [`crate::references`]: the M3.4 bibliography needs the same
/// tolerant read as `papers.bibtex`, but must skip unknown ids instead of failing.
#[derive(Debug, Clone)]
pub(crate) struct PaperRecord {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) authors: Vec<String>,
    pub(crate) year: Option<i64>,
    pub(crate) venue: String,
    pub(crate) doi: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) abstract_text: String,
    pub(crate) metadata: Value,
}

fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::invalid_params(message)
}

fn not_found(paper_id: &str) -> CoreError {
    CoreError::not_found(format!(
        "paper not found in the native database: {paper_id}"
    ))
}

/// Validate `papers.bibtex`, trim ids and remove duplicates while preserving order.
pub fn validate(params: BibtexParams) -> Result<(String, Vec<String>), CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    if params.ids.len() > MAX_BIBTEX_IDS {
        return Err(invalid(format!(
            "params.ids may contain at most {MAX_BIBTEX_IDS} paper ids"
        )));
    }
    let mut ids = Vec::with_capacity(params.ids.len());
    let mut seen = HashSet::new();
    for (index, raw) in params.ids.into_iter().enumerate() {
        let id = raw.trim();
        if id.is_empty() {
            return Err(invalid(format!(
                "params.ids[{index}] must be a non-empty string"
            )));
        }
        if id.chars().count() > MAX_PAPER_ID_CHARS {
            return Err(invalid(format!(
                "params.ids[{index}] must be at most {MAX_PAPER_ID_CHARS} characters"
            )));
        }
        if seen.insert(id.to_string()) {
            ids.push(id.to_string());
        }
    }
    Ok((project_id, ids))
}

fn parse_authors(raw: &str) -> Vec<String> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| item.as_str().map(str::to_string))
        .collect()
}

fn readable_papers_columns(conn: &Connection) -> Result<Option<Vec<String>>, CoreError> {
    let columns = table_columns(conn, "papers")?;
    if columns.is_empty() {
        return Ok(None);
    }
    let missing: Vec<&str> = ["id", "project_id", "title"]
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing papers table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    Ok(Some(columns))
}

/// Read the requested papers without failing on ids that are not in the database.
///
/// An absent `papers` table yields an empty map. Strict callers (`papers.bibtex`)
/// turn a missing id into `not_found`; the M3.4 bibliography skips unknown papers.
pub(crate) fn fetch_papers_optional(
    conn: &Connection,
    project_id: &str,
    ids: &[String],
) -> Result<HashMap<String, PaperRecord>, CoreError> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let Some(columns) = readable_papers_columns(conn)? else {
        return Ok(HashMap::new());
    };
    let has = |name: &str| columns.iter().any(|column| column == name);
    let authors = if has("authors") {
        "COALESCE(authors, '[]')"
    } else if has("authors_json") {
        "COALESCE(authors_json, '[]')"
    } else {
        "'[]'"
    };
    let year = if has("year") { "year" } else { "NULL" };
    let venue = if has("venue") {
        "COALESCE(venue, '')"
    } else {
        "''"
    };
    let doi = if has("doi") {
        "NULLIF(COALESCE(doi, ''), '')"
    } else {
        "NULL"
    };
    let url = if has("url") {
        "NULLIF(COALESCE(url, ''), '')"
    } else {
        "NULL"
    };
    let abstract_column = if has("abstract") {
        "COALESCE(abstract, '')"
    } else {
        "''"
    };
    let metadata = if has("metadata") {
        "COALESCE(metadata, '{}')"
    } else {
        "'{}'"
    };

    let placeholders = (0..ids.len())
        .map(|index| format!("?{}", index + 2))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT COALESCE(id, ''), COALESCE(title, ''), {authors}, {year}, {venue}, \
         {doi}, {url}, {abstract_column}, {metadata} \
         FROM papers WHERE project_id = ?1 AND id IN ({placeholders})"
    );
    let mut values: Vec<SqlValue> = Vec::with_capacity(ids.len() + 1);
    values.push(SqlValue::Text(project_id.to_string()));
    values.extend(ids.iter().cloned().map(SqlValue::Text));

    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;
    let rows = stmt
        .query_map(params_from_iter(values.iter()), |row| {
            let raw_authors: String = row.get(2)?;
            let raw_metadata: String = row.get(8)?;
            let metadata = serde_json::from_str(&raw_metadata).unwrap_or(Value::Null);
            Ok(PaperRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                authors: parse_authors(&raw_authors),
                year: row.get(3)?,
                venue: row.get(4)?,
                doi: row.get(5)?,
                url: row.get(6)?,
                abstract_text: row.get(7)?,
                metadata,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;

    let mut found = HashMap::new();
    for row in rows {
        let record = row.map_err(|err| CoreError::storage(format!("cannot read paper: {err}")))?;
        found.insert(record.id.clone(), record);
    }

    Ok(found)
}

fn fetch_papers(
    conn: &Connection,
    project_id: &str,
    ids: &[String],
) -> Result<Vec<PaperRecord>, CoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let found = fetch_papers_optional(conn, project_id, ids)?;
    let mut ordered = Vec::with_capacity(ids.len());
    for id in ids {
        match found.get(id) {
            Some(record) => ordered.push(record.clone()),
            None => return Err(not_found(id)),
        }
    }
    Ok(ordered)
}

/// Generate entries for the selected papers, preserving the request order.
pub fn bibtex(
    conn: &Connection,
    project_id: &str,
    ids: &[String],
) -> Result<BibtexResult, CoreError> {
    if ids.is_empty() {
        return Ok(BibtexResult::default());
    }
    let papers = fetch_papers(conn, project_id, ids)?;
    let mut used = HashSet::new();
    let mut entries = Vec::with_capacity(papers.len());
    for paper in &papers {
        let key = unique_key(&citation_base(paper), &mut used);
        entries.push(BibtexEntry {
            paper_id: paper.id.clone(),
            key: key.clone(),
            bibtex: render_entry(paper, &key),
        });
    }
    let bibliography = render_thebibliography(&papers, &entries);
    Ok(BibtexResult {
        entries,
        thebibliography: bibliography,
    })
}

fn metadata_string(metadata: &Value, key: &str) -> Option<String> {
    let value = metadata.get(key)?;
    let text = match value {
        Value::String(text) => text.trim().to_string(),
        Value::Number(number) => number.to_string(),
        Value::Bool(value) => value.to_string(),
        _ => return None,
    };
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

pub(crate) fn one_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn ascii_fold(ch: char) -> Option<char> {
    Some(match ch {
        'a'..='z' | 'A'..='Z' => ch.to_ascii_lowercase(),
        '0'..='9' => ch,
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'æ' | 'Æ' => 'e',
        'ç' | 'Ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
        'ñ' | 'Ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => 'y',
        'ß' => 's',
        _ => return None,
    })
}

fn key_part(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        if ('\u{0300}'..='\u{036f}').contains(&ch) {
            continue;
        }
        if let Some(folded) = ascii_fold(ch) {
            if folded.is_ascii_alphanumeric() {
                out.push(folded);
            }
        }
    }
    out
}

fn first_author_surname(paper: &PaperRecord) -> String {
    let Some(first) = paper.authors.first() else {
        return "anon".to_string();
    };
    let first = first.trim();
    if first.is_empty() {
        return "anon".to_string();
    }
    let surname = if let Some((before, _)) = first.split_once(',') {
        before.trim()
    } else {
        first.split_whitespace().last().unwrap_or("")
    };
    let surname = key_part(surname);
    if surname.is_empty() {
        "anon".to_string()
    } else {
        surname
    }
}

pub(crate) fn citation_base(paper: &PaperRecord) -> String {
    let year = paper
        .year
        .map(|year| year.to_string())
        .unwrap_or_else(|| "nd".to_string());
    let title_word = paper
        .title
        .split_whitespace()
        .next()
        .map(key_part)
        .filter(|word| !word.is_empty())
        .unwrap_or_else(|| "untitled".to_string());
    format!("{}{}{}", first_author_surname(paper), year, title_word)
}

fn letter_suffix(mut index: usize) -> String {
    let mut chars = Vec::new();
    index += 1;
    while index > 0 {
        let remainder = (index - 1) % 26;
        chars.push((b'a' + remainder as u8) as char);
        index = (index - 1) / 26;
    }
    chars.iter().rev().collect()
}

fn unique_key(base: &str, used: &mut HashSet<String>) -> String {
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let mut index = 0usize;
    loop {
        let candidate = format!("{base}{}", letter_suffix(index));
        if used.insert(candidate.clone()) {
            return candidate;
        }
        index += 1;
    }
}

pub(crate) fn escape_latex(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\textbackslash{}"),
            '&' => out.push_str("\\&"),
            '%' => out.push_str("\\%"),
            '$' => out.push_str("\\$"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            _ => out.push(ch),
        }
    }
    out
}

fn is_conference(paper: &PaperRecord) -> bool {
    let mut haystack = paper.venue.to_lowercase();
    if let Some(object) = paper.metadata.as_object() {
        for key in ["itemType", "zoteroItemType", "type"] {
            if let Some(value) = object.get(key).and_then(Value::as_str) {
                haystack.push(' ');
                haystack.push_str(&value.to_lowercase());
            }
        }
    }
    [
        "conference",
        "proceedings",
        "symposium",
        "workshop",
        "inproceedings",
        "cpaper",
        "congress",
        "colloquium",
    ]
    .iter()
    .any(|needle| haystack.contains(needle))
}

fn render_entry(paper: &PaperRecord, key: &str) -> String {
    let conference = is_conference(paper);
    let kind = if conference {
        "inproceedings"
    } else {
        "article"
    };
    let mut fields: Vec<(&str, String)> = Vec::new();
    let title = one_line(&paper.title);
    if !title.is_empty() {
        fields.push(("title", escape_latex(&title)));
    }
    let authors = paper
        .authors
        .iter()
        .map(|author| escape_latex(&one_line(author)))
        .filter(|author| !author.is_empty())
        .collect::<Vec<_>>()
        .join(" and ");
    if !authors.is_empty() {
        fields.push(("author", authors));
    }
    if let Some(year) = paper.year {
        fields.push(("year", year.to_string()));
    }
    let venue = one_line(&paper.venue);
    if !venue.is_empty() {
        fields.push((
            if conference { "booktitle" } else { "journal" },
            escape_latex(&venue),
        ));
    }
    if let Some(volume) = metadata_string(&paper.metadata, "volume") {
        fields.push(("volume", escape_latex(&volume)));
    }
    if let Some(issue) = metadata_string(&paper.metadata, "issue")
        .or_else(|| metadata_string(&paper.metadata, "number"))
    {
        fields.push(("number", escape_latex(&issue)));
    }
    if let Some(pages) = metadata_string(&paper.metadata, "pages") {
        fields.push(("pages", escape_latex(&pages)));
    }
    if let Some(publisher) = metadata_string(&paper.metadata, "publisher") {
        fields.push(("publisher", escape_latex(&publisher)));
    }
    if let Some(doi) = paper
        .doi
        .as_deref()
        .map(one_line)
        .filter(|doi| !doi.is_empty())
    {
        fields.push(("doi", escape_latex(&doi)));
    }
    if let Some(url) = paper
        .url
        .as_deref()
        .map(one_line)
        .filter(|url| !url.is_empty())
    {
        fields.push(("url", escape_latex(&url)));
    }
    let abstract_text = one_line(&paper.abstract_text);
    if !abstract_text.is_empty() {
        fields.push(("abstract", escape_latex(&abstract_text)));
    }

    let mut entry = format!("@{kind}{{{key},\n");
    for (name, value) in fields {
        entry.push_str(&format!("  {name} = {{{value}}},\n"));
    }
    entry.push('}');
    entry
}

fn author_text(authors: &[String]) -> String {
    let authors = authors
        .iter()
        .map(|author| escape_latex(&one_line(author)))
        .collect::<Vec<_>>();
    match authors.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        _ => {
            let (last, rest) = authors.split_last().expect("non-empty");
            format!("{} and {last}", rest.join(", "))
        }
    }
}

fn render_thebibliography(papers: &[PaperRecord], entries: &[BibtexEntry]) -> String {
    if papers.is_empty() || entries.is_empty() {
        return String::new();
    }
    let mut out = String::from("\\begin{thebibliography}{200}\n");
    for (paper, entry) in papers.iter().zip(entries) {
        out.push_str(&format!("\\bibitem{{{}}} ", entry.key));
        let authors = author_text(&paper.authors);
        if !authors.is_empty() {
            out.push_str(&authors);
            out.push_str(". ");
        }
        let title = one_line(&paper.title);
        if !title.is_empty() {
            out.push_str(&format!("\\emph{{{}}}. ", escape_latex(&title)));
        }
        let venue = one_line(&paper.venue);
        if !venue.is_empty() {
            out.push_str(&format!("\\emph{{{}}}, ", escape_latex(&venue)));
        }
        if let Some(year) = paper.year {
            out.push_str(&format!("{year}. "));
        }
        if let Some(doi) = paper
            .doi
            .as_deref()
            .map(one_line)
            .filter(|doi| !doi.is_empty())
        {
            out.push_str(&format!("doi: {}. ", escape_latex(&doi)));
        }
        out.push('\n');
    }
    out.push_str("\\end{thebibliography}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(title: &str, authors: &[&str], year: Option<i64>) -> PaperRecord {
        PaperRecord {
            id: "p1".to_string(),
            title: title.to_string(),
            authors: authors.iter().map(|author| author.to_string()).collect(),
            year,
            venue: String::new(),
            doi: None,
            url: None,
            abstract_text: String::new(),
            metadata: Value::Null,
        }
    }

    #[test]
    fn keys_use_surname_year_and_first_title_word() {
        let first = paper("A Study of Things", &["Ada Lovelace"], Some(2024));
        assert_eq!(citation_base(&first), "lovelace2024a");
        let second = paper("Untitled", &[], None);
        assert_eq!(citation_base(&second), "anonnduntitled");
    }

    #[test]
    fn duplicate_keys_get_alphabetical_suffixes() {
        let mut used = HashSet::new();
        assert_eq!(unique_key("zhang2024study", &mut used), "zhang2024study");
        assert_eq!(unique_key("zhang2024study", &mut used), "zhang2024studya");
        assert_eq!(unique_key("zhang2024study", &mut used), "zhang2024studyb");
    }

    #[test]
    fn latex_specials_are_escaped() {
        assert_eq!(
            escape_latex("A & B_100% #1 {x} ~ y"),
            "A \\& B\\_100\\% \\#1 \\{x\\} \\textasciitilde{} y"
        );
    }

    #[test]
    fn conference_venues_produce_inproceedings() {
        let mut paper = paper("Paper", &["A B"], Some(2020));
        paper.venue = "Proceedings of the Test Conference".to_string();
        assert!(render_entry(&paper, "b2020paper").starts_with("@inproceedings"));
        paper.venue = "Journal of Tests".to_string();
        assert!(render_entry(&paper, "b2020paper").starts_with("@article"));
    }

    #[test]
    fn bibliography_is_self_contained() {
        let paper = paper("A & B", &["Ada Lovelace"], Some(2024));
        let entries = vec![BibtexEntry {
            paper_id: paper.id.clone(),
            key: "lovelace2024a".to_string(),
            bibtex: render_entry(&paper, "lovelace2024a"),
        }];
        let block = render_thebibliography(&[paper], &entries);
        assert!(block.starts_with("\\begin{thebibliography}{200}\n"));
        assert!(block.contains("\\bibitem{lovelace2024a}"));
        assert!(block.contains("\\emph{A \\& B}"));
        assert!(block.ends_with("\\end{thebibliography}"));
    }
}
