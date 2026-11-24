//! Bibliography rendering and citation renumbering (`drafts.bibliography`,
//! `drafts.renumberCitations`).
//!
//! Both methods are read-only views over the existing `drafts` and `draft_citations`
//! tables: the client stays the only writer of the draft text, so `renumberCitations`
//! returns the rewritten text and never saves it.
//!
//! Ordering follows `protocol/native-core-v1.md` (M3.4): entries are sorted by the
//! first appearance of their marker in the draft text, markers the text does not
//! contain fall back to ledger insertion order, and two nodes pointing at the same
//! paper collapse into one entry whose `aliases` list the later markers.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::bibtex::{escape_latex, fetch_papers_optional, one_line, PaperRecord};
use crate::citations::{self, CitationNode};
use crate::drafts::{self, DraftDocument};
use crate::error::CoreError;

/// Maximum number of entries emitted by `drafts.bibliography`.
pub const MAX_ENTRIES: usize = 500;
/// Maximum number of characters in one rendered entry; longer text ends with `…`.
pub const MAX_ENTRY_TEXT_CHARS: usize = 2000;
/// Number of authors kept before `, et al.` is appended.
pub const MAX_LISTED_AUTHORS: usize = 6;

/// `drafts.bibliography` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BibliographyParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
}

/// `drafts.renumberCitations` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenumberParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
    /// Draft text to rewrite; the client saves the answer after the user confirms.
    pub text: String,
}

/// One rendered bibliography entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BibliographyEntry {
    /// Marker of the first citation node that pointed at this paper.
    pub marker: String,
    pub paper_id: String,
    /// Citation key, falling back to `p<paperId>` when the node has none.
    pub key: String,
    pub authors: String,
    pub title: String,
    pub venue: String,
    pub year: Option<i64>,
    pub doi: Option<String>,
    pub url: Option<String>,
    /// Rendered `Authors. Title. Venue, Year.` line.
    pub text: String,
    /// Markers of later citation nodes that resolved to the same paper.
    pub aliases: Vec<String>,
}

/// `drafts.bibliography` result.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BibliographyResult {
    pub entries: Vec<BibliographyEntry>,
    /// Complete `thebibliography` block (contract `{99}` header).
    pub latex: String,
    /// One numbered line per entry, for DOCX / Markdown exports.
    pub plain_text: String,
    /// Paper ids whose stored title was missing; the id was rendered as the title.
    pub missing_papers: Vec<String>,
}

/// One citation node's old and new number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenumberMapping {
    /// Citation node id, or the marker itself for a ledger-less (orphan) marker.
    pub id: String,
    /// Number carried by the marker before the rewrite.
    pub from: i64,
    /// Contiguous number assigned in first-appearance order.
    pub to: i64,
}

/// `drafts.renumberCitations` result.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenumberResult {
    pub text: String,
    pub changed: bool,
    pub mapping: Vec<RenumberMapping>,
    /// Markers present in the text but absent from the citation ledger, left untouched.
    pub orphans: Vec<String>,
}

fn draft_not_found(draft_id: &str) -> CoreError {
    CoreError::not_found(format!("draft not found: {draft_id}"))
}

/// Concatenate the draft body (section contents) and the LaTeX source.
///
/// Markers may legitimately live in either representation, so both are searched.
fn draft_text(draft: &DraftDocument) -> String {
    let mut text = draft
        .sections
        .iter()
        .map(|section| section.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    if !draft.latex_source.trim().is_empty() {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(&draft.latex_source);
    }
    text
}

/// Render `drafts.bibliography` from the stored draft and its citation ledger.
pub fn bibliography(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
) -> Result<BibliographyResult, CoreError> {
    let Some(draft) = drafts::get_draft(conn, project_id, Some(draft_id))? else {
        return Err(draft_not_found(draft_id));
    };
    let text = draft_text(&draft);
    let nodes = citations::list_citations(conn, project_id, draft_id)?;

    let mut paper_ids: Vec<String> = Vec::new();
    let mut seen_ids: HashSet<&str> = HashSet::new();
    for node in &nodes {
        let id = node.paper_id.trim();
        if !id.is_empty() && seen_ids.insert(id) {
            paper_ids.push(id.to_string());
        }
    }
    let papers = fetch_papers_optional(conn, project_id, &paper_ids)?;

    let mut pending: Vec<PendingEntry> = Vec::new();
    let mut index_by_paper: HashMap<&str, usize> = HashMap::new();
    for (order, node) in nodes.iter().enumerate() {
        // Unknown papers are skipped from `entries`; a missing title is a separate case.
        if !papers.contains_key(&node.paper_id) {
            continue;
        }
        let marker = node.marker.trim().to_string();
        match index_by_paper.get(node.paper_id.as_str()) {
            Some(&index) => {
                let entry = &mut pending[index];
                if !marker.is_empty() && marker != entry.marker && !entry.aliases.contains(&marker)
                {
                    entry.aliases.push(marker);
                }
            }
            None => {
                index_by_paper.insert(node.paper_id.as_str(), pending.len());
                pending.push(PendingEntry {
                    marker,
                    paper_id: node.paper_id.clone(),
                    key: node.key.clone(),
                    position: if node.marker.trim().is_empty() {
                        None
                    } else {
                        text.find(node.marker.as_str())
                    },
                    order,
                    aliases: Vec::new(),
                });
            }
        }
    }

    pending.sort_by_key(|entry| (entry.position.unwrap_or(usize::MAX), entry.order));
    pending.truncate(MAX_ENTRIES);

    let mut result = BibliographyResult::default();
    let mut latex = String::from("\\begin{thebibliography}{99}\n");
    let mut plain_lines: Vec<String> = Vec::with_capacity(pending.len());
    for (index, item) in pending.iter().enumerate() {
        let Some(record) = papers.get(&item.paper_id) else {
            continue;
        };
        let entry = build_entry(record, item);
        if record.title.trim().is_empty() {
            result.missing_papers.push(record.id.clone());
        }
        if index > 0 {
            latex.push('\n');
        }
        latex.push_str("\\bibitem{");
        latex.push_str(&latex_item_key(&entry.key));
        latex.push_str("} ");
        latex.push_str(&escape_latex(&entry.text));
        latex.push('\n');
        plain_lines.push(format!("[{}] {}", index + 1, entry.text));
        result.entries.push(entry);
    }
    latex.push_str("\\end{thebibliography}");

    result.latex = latex;
    result.plain_text = plain_lines.join("\n");
    Ok(result)
}

struct PendingEntry {
    marker: String,
    paper_id: String,
    key: String,
    position: Option<usize>,
    order: usize,
    aliases: Vec<String>,
}

fn build_entry(record: &PaperRecord, pending: &PendingEntry) -> BibliographyEntry {
    let missing_title = record.title.trim().is_empty();
    // The contract renders the paper id verbatim when a title is missing.
    let title = if missing_title {
        record.id.clone()
    } else {
        one_line(&record.title)
    };
    let authors = author_list(&record.authors);
    let venue = one_line(&record.venue);
    let text = truncate_chars(render_text(&authors, &title, &venue, record.year));
    BibliographyEntry {
        marker: pending.marker.clone(),
        paper_id: pending.paper_id.clone(),
        key: citation_key(&pending.key, &record.id),
        authors,
        title,
        venue,
        year: record.year,
        doi: record.doi.as_deref().map(one_line),
        url: record
            .url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        text,
        aliases: pending.aliases.clone(),
    }
}

/// First six authors plus `, et al.` when the stored list is longer.
fn author_list(authors: &[String]) -> String {
    let cleaned: Vec<String> = authors
        .iter()
        .map(|author| one_line(author))
        .filter(|author| !author.is_empty())
        .collect();
    if cleaned.is_empty() {
        return String::new();
    }
    let truncated = cleaned.len() > MAX_LISTED_AUTHORS;
    let shown = if truncated {
        &cleaned[..MAX_LISTED_AUTHORS]
    } else {
        &cleaned[..]
    };
    let mut text = shown.join(", ");
    if truncated {
        text.push_str(", et al.");
    }
    text
}

/// Compose `Authors. Title. Venue, Year.` from the already one-lined components.
fn render_text(authors: &str, title: &str, venue: &str, year: Option<i64>) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(3);
    if !authors.is_empty() {
        parts.push(authors.to_string());
    }
    if !title.is_empty() {
        parts.push(title.to_string());
    }
    let place = match (venue.is_empty(), year) {
        (false, Some(year)) => format!("{venue}, {year}"),
        (false, None) => venue.to_string(),
        (true, Some(year)) => year.to_string(),
        (true, None) => String::new(),
    };
    if !place.is_empty() {
        parts.push(place);
    }
    if parts.is_empty() {
        return String::new();
    }
    // `Authors. Title. Venue, Year.` — a part that already ends a sentence (a title with
    // its own full stop, `, et al.`) must not pick up a second one.
    let mut text = String::new();
    for part in &parts {
        if text.is_empty() {
            text.push_str(part);
            continue;
        }
        if !ends_sentence(&text) {
            text.push('.');
        }
        text.push(' ');
        text.push_str(part);
    }
    if !ends_sentence(&text) {
        text.push('.');
    }
    text
}

fn ends_sentence(text: &str) -> bool {
    matches!(text.chars().last(), Some('.') | Some('?') | Some('!'))
}

fn truncate_chars(text: String) -> String {
    if text.chars().count() <= MAX_ENTRY_TEXT_CHARS {
        return text;
    }
    let mut truncated: String = text.chars().take(MAX_ENTRY_TEXT_CHARS - 1).collect();
    truncated.push('…');
    truncated
}

fn citation_key(key: &str, paper_id: &str) -> String {
    let key = key.trim();
    if key.is_empty() {
        format!("p{paper_id}")
    } else {
        key.to_string()
    }
}

/// Keep citation keys safe inside `\bibitem{...}`; the JSON `key` stays untouched.
fn latex_item_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for ch in key.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':' | '.' | '+') {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    out
}

/// Rewrite `[P<n>]` tokens so the numbers are contiguous from 1 in first-appearance
/// order.
///
/// Tokens inside fenced code blocks, inside `\cite…{…}` commands and markdown link
/// labels/targets are left untouched; markers with no ledger node are reported in
/// `orphans` and also left untouched.
pub fn renumber(nodes: &[CitationNode], text: &str) -> RenumberResult {
    let mut ledger: Vec<(u64, &CitationNode)> = Vec::new();
    let mut by_number: HashMap<u64, &CitationNode> = HashMap::new();
    for node in nodes {
        let Some(from) = parse_marker_number(&node.marker) else {
            continue;
        };
        if by_number.insert(from, node).is_none() {
            ledger.push((from, node));
        }
    }

    let tokens = scan_tokens(text);
    let mut numbers: HashMap<u64, u64> = HashMap::new();
    let mut mapping: Vec<RenumberMapping> = Vec::new();
    let mut orphans: Vec<String> = Vec::new();
    let mut seen_orphans: HashSet<u64> = HashSet::new();
    let mut next: u64 = 1;

    for token in &tokens {
        if numbers.contains_key(&token.number) || seen_orphans.contains(&token.number) {
            continue;
        }
        if let Some(node) = by_number.get(&token.number) {
            numbers.insert(token.number, next);
            mapping.push(RenumberMapping {
                id: node.id.clone(),
                from: token.number as i64,
                to: next as i64,
            });
            next += 1;
        } else {
            seen_orphans.insert(token.number);
            orphans.push(format!("[P{}]", token.number));
        }
    }

    // Ledger nodes whose marker never showed up keep contiguous numbers after the
    // cited ones, so a second pass over another section stays stable.
    for (from, node) in &ledger {
        if !numbers.contains_key(from) {
            numbers.insert(*from, next);
            mapping.push(RenumberMapping {
                id: node.id.clone(),
                from: *from as i64,
                to: next as i64,
            });
            next += 1;
        }
    }

    let mut rewritten = String::with_capacity(text.len());
    let mut cursor = 0;
    for token in &tokens {
        rewritten.push_str(&text[cursor..token.start]);
        match numbers.get(&token.number) {
            Some(to) => {
                rewritten.push_str("[P");
                rewritten.push_str(&to.to_string());
                rewritten.push(']');
            }
            None => rewritten.push_str(&text[token.start..token.end]),
        }
        cursor = token.end;
    }
    rewritten.push_str(&text[cursor..]);

    // Ledger-less markers are reported to the client but never renumbered.
    for marker in &orphans {
        if let Some(from) = parse_marker_number(marker) {
            mapping.push(RenumberMapping {
                id: marker.clone(),
                from: from as i64,
                to: from as i64,
            });
        }
    }

    RenumberResult {
        changed: rewritten != text,
        text: rewritten,
        mapping,
        orphans,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Token {
    start: usize,
    end: usize,
    number: u64,
}

/// One `[P<digits>]` occurrence that is eligible for rewriting.
fn scan_tokens(text: &str) -> Vec<Token> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0usize;
    let mut line_start = true;
    let mut fenced = false;
    let mut cite_depth = 0usize;

    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\n' {
            line_start = true;
            index += 1;
            continue;
        }
        if line_start {
            if byte == b' ' || byte == b'\t' {
                index += 1;
                continue;
            }
            if byte == b'`' && bytes.get(index..index + 3) == Some(b"```") {
                fenced = !fenced;
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
                line_start = true;
                continue;
            }
            line_start = false;
        }
        if fenced {
            index += 1;
            continue;
        }
        if cite_depth == 0 {
            if let Some(open) = cite_command_open(bytes, index) {
                cite_depth = 1;
                index = open + 1;
                continue;
            }
        }
        if cite_depth > 0 {
            match byte {
                b'{' => cite_depth += 1,
                b'}' => cite_depth -= 1,
                _ => {}
            }
            index += 1;
            continue;
        }
        if byte == b'[' {
            if let Some((end, number)) = parse_token_at(bytes, index) {
                let followed_by_target = bytes.get(end) == Some(&b'(');
                let inside_target =
                    index >= 2 && bytes[index - 1] == b'(' && bytes[index - 2] == b']';
                if followed_by_target || inside_target {
                    index = end;
                    continue;
                }
                tokens.push(Token {
                    start: index,
                    end,
                    number,
                });
                index = end;
                continue;
            }
        }
        index += 1;
    }
    tokens
}

/// Byte offset of the opening `{` when a `\cite…` command starts at `start`.
fn cite_command_open(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'\\') {
        return None;
    }
    let mut cursor = start + 1;
    let word_start = cursor;
    while cursor < bytes.len() && bytes[cursor].is_ascii_alphabetic() {
        cursor += 1;
    }
    let word = &bytes[word_start..cursor];
    let lower = word.to_ascii_lowercase();
    if !(lower.starts_with(b"cite") || lower == b"nocite") {
        return None;
    }
    // Skip at most two optional `[...]` arguments (`\citep[see][p.~3]{…}`).
    for _ in 0..2 {
        while cursor < bytes.len() && (bytes[cursor] == b' ' || bytes[cursor] == b'\t') {
            cursor += 1;
        }
        if bytes.get(cursor) != Some(&b'[') {
            break;
        }
        while cursor < bytes.len() && bytes[cursor] != b']' {
            cursor += 1;
        }
        if cursor < bytes.len() {
            cursor += 1;
        }
    }
    while cursor < bytes.len() && (bytes[cursor] == b' ' || bytes[cursor] == b'\t') {
        cursor += 1;
    }
    if bytes.get(cursor) == Some(&b'{') {
        Some(cursor)
    } else {
        None
    }
}

/// Parse `[P<digits>]` starting at `start`, returning the end offset and the number.
fn parse_token_at(bytes: &[u8], start: usize) -> Option<(usize, u64)> {
    if bytes.get(start) != Some(&b'[') || bytes.get(start + 1) != Some(&b'P') {
        return None;
    }
    let digits_start = start + 2;
    let mut cursor = digits_start;
    while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
        cursor += 1;
    }
    if cursor == digits_start || bytes.get(cursor) != Some(&b']') {
        return None;
    }
    let digits = &bytes[digits_start..cursor];
    if digits.len() > 18 {
        return None;
    }
    let text = std::str::from_utf8(digits).ok()?;
    Some((cursor + 1, text.parse().ok()?))
}

/// Number carried by a stored citation marker (`[P7]` or a bare `P7`/`7`).
fn parse_marker_number(marker: &str) -> Option<u64> {
    let trimmed = marker.trim();
    if let Some((end, number)) = parse_token_at(trimmed.as_bytes(), 0) {
        if end == trimmed.len() {
            return Some(number);
        }
    }
    let bare = trimmed
        .strip_prefix('P')
        .or_else(|| trimmed.strip_prefix('p'))?;
    if bare.is_empty() || bare.len() > 18 || !bare.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    bare.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, paper_id: &str, marker: &str) -> CitationNode {
        CitationNode {
            id: id.to_string(),
            paper_id: paper_id.to_string(),
            marker: marker.to_string(),
            key: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            locator: String::new(),
            created_at: String::new(),
        }
    }

    #[test]
    fn marker_numbers_accept_brackets_and_bare_forms() {
        assert_eq!(parse_marker_number("[P7]"), Some(7));
        assert_eq!(parse_marker_number(" [P12] "), Some(12));
        assert_eq!(parse_marker_number("P3"), Some(3));
        assert_eq!(parse_marker_number("p3"), Some(3));
        assert_eq!(parse_marker_number("[p3]"), None);
        assert_eq!(parse_marker_number("[P]"), None);
        assert_eq!(parse_marker_number("P1x"), None);
        assert_eq!(parse_marker_number(""), None);
    }

    #[test]
    fn tokens_skip_fenced_code_and_cite_commands() {
        let text = "a [P2] b\n```\n[P9] inside\n```\nc \\cite{[P8]} d [P1]";
        let numbers: Vec<u64> = scan_tokens(text).iter().map(|token| token.number).collect();
        assert_eq!(numbers, vec![2, 1]);
    }

    #[test]
    fn tokens_skip_markdown_link_labels_and_targets() {
        let text = "[P3](#cite-3) and [P4](x) and [P5]";
        let numbers: Vec<u64> = scan_tokens(text).iter().map(|token| token.number).collect();
        assert_eq!(numbers, vec![5]);
    }

    #[test]
    fn renumber_orders_by_first_appearance() {
        let nodes = vec![node("c1", "p1", "[P7]"), node("c2", "p2", "[P1]")];
        let result = renumber(&nodes, "first [P7] then [P1]");
        assert_eq!(result.text, "first [P1] then [P2]");
        assert!(result.changed);
        assert_eq!(
            result.mapping,
            vec![
                RenumberMapping {
                    id: "c1".into(),
                    from: 7,
                    to: 1,
                },
                RenumberMapping {
                    id: "c2".into(),
                    from: 1,
                    to: 2,
                },
            ]
        );
        assert!(result.orphans.is_empty());
    }

    #[test]
    fn renumber_leaves_orphans_untouched() {
        let nodes = vec![node("c1", "p1", "[P1]")];
        let result = renumber(&nodes, "[P1] and [P4]");
        assert_eq!(result.text, "[P1] and [P4]");
        assert_eq!(result.orphans, vec!["[P4]".to_string()]);
        assert_eq!(result.mapping[1].id, "[P4]");
        assert_eq!(result.mapping[1].from, 4);
        assert_eq!(result.mapping[1].to, 4);
    }

    #[test]
    fn renumber_is_idempotent() {
        let nodes = vec![node("c1", "p1", "[P2]"), node("c2", "p2", "[P1]")];
        let once = renumber(&nodes, "b [P2] a [P1]");
        let twice = renumber(&nodes, &once.text);
        assert_eq!(once.text, "b [P1] a [P2]");
        assert!(once.changed);
        assert!(!twice.changed);
    }

    #[test]
    fn renumber_caps_unused_nodes_after_cited_ones() {
        let nodes = vec![node("c1", "p1", "[P5]"), node("c2", "p2", "[P2]")];
        let result = renumber(&nodes, "only [P5]");
        assert_eq!(result.text, "only [P1]");
        assert_eq!(result.mapping[0].to, 1);
        assert_eq!(result.mapping[1].to, 2);
    }

    #[test]
    fn authors_truncate_after_six() {
        let authors: Vec<String> = ["A", "B", "C", "D", "E", "F"]
            .iter()
            .map(|name| name.to_string())
            .collect();
        assert_eq!(author_list(&authors), "A, B, C, D, E, F");
        let mut longer = authors.clone();
        longer.push("G".to_string());
        assert_eq!(author_list(&longer), "A, B, C, D, E, F, et al.");
    }

    #[test]
    fn entry_text_composes_and_truncates() {
        assert_eq!(
            render_text("Ada, Bob", "A title", "Journal", Some(2024)),
            "Ada, Bob. A title. Journal, 2024."
        );
        assert_eq!(render_text("", "A title", "", None), "A title.");
        // `et al.` already ends with a full stop; the separator must not double it.
        assert_eq!(
            render_text("A, B, C, D, E, F, et al.", "A title", "", Some(2024)),
            "A, B, C, D, E, F, et al. A title. 2024."
        );
        let long = "x".repeat(MAX_ENTRY_TEXT_CHARS + 20);
        let truncated = truncate_chars(long);
        assert_eq!(truncated.chars().count(), MAX_ENTRY_TEXT_CHARS);
        assert!(truncated.ends_with('…'));
    }

    #[test]
    fn latex_item_keys_stay_printable() {
        assert_eq!(latex_item_key("doe2024"), "doe2024");
        assert_eq!(latex_item_key("a b}%"), "a_b__");
        assert_eq!(citation_key("", "paper-1"), "ppaper-1");
    }
}
