//! Local Markdown Skill library (Phase 7.4).
//!
//! Skills are pure Markdown `SKILL.md` templates with a strict frontmatter allow-list:
//! `name`, `description`, `tags`, `allowed-tools`.
//! Built-in skills are compiled into the core as read-only assets from `resources/skills/`.
//! User skills live under `<dataDir>/skills/<name>/SKILL.md`.
//! **No scripts or external processes are ever executed.**

use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_BODY_CHARS: usize = 16_000;
const MAX_DESC_CHARS: usize = 400;
const MAX_TAGS: usize = 12;
const MAX_ALLOWED_TOOLS: usize = 20;

const BUILTIN_SKILLS: &[&str] = &[
    include_str!("../../../resources/skills/systematic-review-outline.md"),
    include_str!("../../../resources/skills/evidence-table-extract.md"),
    include_str!("../../../resources/skills/stat-consistency-check.md"),
    include_str!("../../../resources/skills/figure-caption-spec.md"),
    include_str!("../../../resources/skills/bilingual-academic-polish.md"),
    include_str!("../../../resources/skills/rebuttal-letter-draft.md"),
    include_str!("../../../resources/skills/pre-submission-check.md"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillRecord {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub allowed_tools: Vec<String>,
    pub body: String,
    pub builtin: bool,
    pub executable: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NameParams {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveParams {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub allowed_tools: Vec<String>,
    pub body: String,
}

fn validate_name(name: &str) -> Result<String, CoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(CoreError::invalid_params(
            "skill name must be 1..=64 ASCII characters",
        ));
    }
    if trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') {
        return Err(CoreError::invalid_params(
            "skill name cannot contain path separators",
        ));
    }
    let mut chars = trimmed.chars();
    let first_ok = chars
        .next()
        .map(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
        .unwrap_or(false);
    let rest_ok = chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-');
    if !first_ok || !rest_ok {
        return Err(CoreError::invalid_params(
            "skill name must match ^[a-z0-9][a-z0-9-]{0,63}$",
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_list(
    items: &[String],
    max_items: usize,
    field: &str,
) -> Result<Vec<String>, CoreError> {
    if items.len() > max_items {
        return Err(CoreError::invalid_params(format!(
            "{field} must contain at most {max_items} entries"
        )));
    }
    let mut out = Vec::new();
    for item in items {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().count() > 64 {
            return Err(CoreError::invalid_params(format!(
                "each entry in {field} must be at most 64 characters"
            )));
        }
        if !out.iter().any(|existing: &String| existing == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    Ok(out)
}

fn parse_inline_list(value: &str) -> Vec<String> {
    let trimmed = value.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);
    inner
        .split(',')
        .map(|s| s.trim().trim_matches('"').trim_matches('\''))
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

/// Parse a `SKILL.md` document enforcing the strict frontmatter allow-list.
pub fn parse_skill_md(raw: &str, builtin: bool) -> Result<SkillRecord, CoreError> {
    let normalized = raw.replace("\r\n", "\n");
    let rest = normalized.strip_prefix("---\n").ok_or_else(|| {
        CoreError::invalid_params("SKILL.md must begin with YAML frontmatter ('---')")
    })?;
    let end = rest.find("\n---\n").ok_or_else(|| {
        CoreError::invalid_params("SKILL.md frontmatter must end with '\\n---\\n'")
    })?;
    let frontmatter = &rest[..end];
    let body = rest[end + 5..].trim().to_string();

    let mut name = String::new();
    let mut description = String::new();
    let mut tags = Vec::new();
    let mut allowed_tools = Vec::new();

    for line in frontmatter.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, val) = line.split_once(':').ok_or_else(|| {
            CoreError::invalid_params(format!("invalid frontmatter line: {line}"))
        })?;
        let key = key.trim();
        let val = val.trim();
        match key {
            "name" => name = validate_name(val)?,
            "description" => description = val.trim_matches('"').trim_matches('\'').to_string(),
            "tags" => tags = parse_inline_list(val),
            "allowed-tools" => allowed_tools = parse_inline_list(val),
            unknown => {
                return Err(CoreError::invalid_params(format!(
                    "unknown frontmatter key '{unknown}'; allowed keys are name, description, tags, allowed-tools"
                )));
            }
        }
    }

    if name.is_empty() {
        return Err(CoreError::invalid_params("frontmatter must include name"));
    }
    if description.is_empty() || description.chars().count() > MAX_DESC_CHARS {
        return Err(CoreError::invalid_params(format!(
            "description must be 1..={MAX_DESC_CHARS} characters"
        )));
    }
    if body.is_empty() || body.chars().count() > MAX_BODY_CHARS {
        return Err(CoreError::invalid_params(format!(
            "skill body must be 1..={MAX_BODY_CHARS} characters"
        )));
    }

    Ok(SkillRecord {
        name,
        description,
        tags: validate_list(&tags, MAX_TAGS, "tags")?,
        allowed_tools: validate_list(&allowed_tools, MAX_ALLOWED_TOOLS, "allowedTools")?,
        body,
        builtin,
        executable: false,
    })
}

fn render_skill_md(record: &SkillRecord) -> String {
    let tags = record.tags.join(", ");
    let tools = record.allowed_tools.join(", ");
    format!(
        "---\nname: {}\ndescription: {}\ntags: [{}]\nallowed-tools: [{}]\n---\n\n{}\n",
        record.name, record.description, tags, tools, record.body
    )
}

fn builtin_records() -> Vec<SkillRecord> {
    BUILTIN_SKILLS
        .iter()
        .filter_map(|raw| parse_skill_md(raw, true).ok())
        .collect()
}

fn is_builtin(name: &str) -> bool {
    builtin_records().iter().any(|s| s.name == name)
}

fn skills_root(data_dir: &Path) -> PathBuf {
    data_dir.join("skills")
}

fn user_skill_path(data_dir: &Path, name: &str) -> PathBuf {
    skills_root(data_dir).join(name).join("SKILL.md")
}

fn load_user_skills(data_dir: &Path) -> Vec<SkillRecord> {
    let root = skills_root(data_dir);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path().join("SKILL.md");
        if !path.is_file() {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(record) = parse_skill_md(&text, false) {
                if !is_builtin(&record.name) {
                    out.push(record);
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn validate(params: Value) -> Result<Value, CoreError> {
    if let Some(raw_md) = params.get("markdown").and_then(Value::as_str) {
        return match parse_skill_md(raw_md, false) {
            Ok(skill) => Ok(json!({
                "ok": true,
                "skill": skill,
                "errors": [],
            })),
            Err(err) => Ok(json!({
                "ok": false,
                "errors": [err.message()],
            })),
        };
    }

    let parsed: SaveParams = serde_json::from_value(params).map_err(|err| {
        CoreError::invalid_params(format!("invalid skills.validate params: {err}"))
    })?;
    let mut errors: Vec<String> = Vec::new();
    if let Err(err) = validate_name(&parsed.name) {
        errors.push(err.message().to_string());
    }
    let desc = parsed.description.trim();
    if desc.is_empty() || desc.chars().count() > MAX_DESC_CHARS {
        errors.push(format!(
            "description must be 1..={MAX_DESC_CHARS} characters"
        ));
    }
    let body = parsed.body.trim();
    if body.is_empty() || body.chars().count() > MAX_BODY_CHARS {
        errors.push(format!("body must be 1..={MAX_BODY_CHARS} characters"));
    }
    if let Err(err) = validate_list(&parsed.tags, MAX_TAGS, "tags") {
        errors.push(err.message().to_string());
    }
    if let Err(err) = validate_list(&parsed.allowed_tools, MAX_ALLOWED_TOOLS, "allowedTools") {
        errors.push(err.message().to_string());
    }

    Ok(json!({
        "ok": errors.is_empty(),
        "errors": errors,
        "executable": false,
    }))
}

pub fn list(data_dir: &Path) -> Result<Value, CoreError> {
    let mut skills = builtin_records();
    skills.extend(load_user_skills(data_dir));
    Ok(json!({
        "schema": "sciark-skills@1",
        "skills": skills,
        "count": skills.len(),
        "executable": false,
    }))
}

pub fn get(data_dir: &Path, params: NameParams) -> Result<Value, CoreError> {
    let name = validate_name(&params.name)?;
    if let Some(skill) = builtin_records().into_iter().find(|s| s.name == name) {
        return Ok(json!({ "skill": skill, "markdown": render_skill_md(&skill) }));
    }
    let path = user_skill_path(data_dir, &name);
    if !path.is_file() {
        return Err(CoreError::not_found(format!("skill '{name}' not found")));
    }
    let text = fs::read_to_string(&path)
        .map_err(|err| CoreError::storage(format!("cannot read skill file: {err}")))?;
    let skill = parse_skill_md(&text, false)?;
    Ok(json!({ "skill": skill, "markdown": text }))
}

pub fn save(data_dir: &Path, params: SaveParams) -> Result<Value, CoreError> {
    let name = validate_name(&params.name)?;
    if is_builtin(&name) {
        return Err(CoreError::invalid_params(format!(
            "cannot overwrite built-in read-only skill '{name}'"
        )));
    }
    let description = params.description.trim().to_string();
    if description.is_empty() || description.chars().count() > MAX_DESC_CHARS {
        return Err(CoreError::invalid_params(format!(
            "description must be 1..={MAX_DESC_CHARS} characters"
        )));
    }
    let body = params.body.trim().to_string();
    if body.is_empty() || body.chars().count() > MAX_BODY_CHARS {
        return Err(CoreError::invalid_params(format!(
            "body must be 1..={MAX_BODY_CHARS} characters"
        )));
    }
    let tags = validate_list(&params.tags, MAX_TAGS, "tags")?;
    let allowed_tools = validate_list(&params.allowed_tools, MAX_ALLOWED_TOOLS, "allowedTools")?;

    let record = SkillRecord {
        name: name.clone(),
        description,
        tags,
        allowed_tools,
        body,
        builtin: false,
        executable: false,
    };

    let path = user_skill_path(data_dir, &name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| CoreError::storage(format!("cannot create skill directory: {err}")))?;
    }
    let markdown = render_skill_md(&record);
    fs::write(&path, markdown.as_bytes())
        .map_err(|err| CoreError::storage(format!("cannot write SKILL.md: {err}")))?;

    Ok(json!({ "skill": record, "markdown": markdown }))
}

pub fn delete(data_dir: &Path, params: NameParams) -> Result<Value, CoreError> {
    let name = validate_name(&params.name)?;
    if is_builtin(&name) {
        return Err(CoreError::invalid_params(format!(
            "cannot delete built-in read-only skill '{name}'"
        )));
    }
    let dir = skills_root(data_dir).join(&name);
    if !dir.exists() {
        return Err(CoreError::not_found(format!("skill '{name}' not found")));
    }
    fs::remove_dir_all(&dir)
        .map_err(|err| CoreError::storage(format!("cannot remove skill directory: {err}")))?;
    Ok(json!({ "deleted": true, "name": name }))
}
