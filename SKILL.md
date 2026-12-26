---
name: sciark-agent-handoff
description: Interact with a local SciArk research workspace via sciark-cli or sciark-mcp while respecting local-first privacy, citation grounding, and human-in-the-loop confirmation rules.
tags: [sciark, research, mcp, local-first, citations]
allowed-tools: [sciark_status, list_projects, get_project, list_papers, search_literature, search_passages, list_evidence, list_claims, get_draft, list_drafts, review_run, trace_timeline, trace_replay, plan_list, plan_upcoming, deliverable_list, workflow_list, memory_list, screening_list, practice_stats, ai_tasks_list, ai_task_prepare, ai_task_verify]
---

# SciArk Agent Handoff (`SKILL.md`)

Use this skill when driving a local SciArk research workspace through `sciark-mcp` (preferred) or `sciark-cli`.

## Hard Safety & Privacy Boundaries

1. **Rust core is the sole SQLite writer.** Never open or modify `sciark.db` directly.
2. **Never fabricate citations, numbers, quotes, or study outcomes.**
   - Evidence quotes must be exact literal substrings of a stored passage.
   - Claims must appear literally in the referenced draft paragraph.
3. **Human-in-the-loop confirmation.** Never silently overwrite drafts, accept/reject review findings, or run destructive operations without explicit user confirmation.
4. **No secrets & no bypass.** Never request, store, or log API keys, cookies, or campus credentials. Never bypass paywalls, CAPTCHAs, DRM, or authentication walls.
5. **Read-only mode.** When launched with `--read-only`, all write tools are hidden and refused.

## Recommended Agent Flow

1. Inspect workspace: `sciark_status` → `list_projects` → `get_project`.
2. Ground evidence: `search_passages` → `list_evidence` → `list_claims` → `screening_list`.
3. Track progress & history: `plan_list` / `plan_upcoming` → `workflow_list` → `trace_timeline` / `trace_replay` → `memory_list` → `practice_stats`.
4. Draft & review (read-only first): `get_draft` → `review_run` → `deliverable_list`.
5. AI-assisted tasks: `ai_tasks_list` → `ai_task_prepare` → reason locally → `ai_task_verify`.
6. Only when explicitly approved by the user: submit suggestions via `editor_create_suggestion` (never skip the fidelity guard).

## CLI / MCP Quickstart

```bash
# stdio MCP server (read-only recommended for analysis agents)
sciark-mcp --read-only --data-dir /abs/path/to/sciark-data

# Local loopback HTTP MCP endpoint
sciark-mcp --read-only --http 127.0.0.1:8765 --data-dir /abs/path/to/sciark-data

# Direct CLI check
sciark-cli core.version
```

See `docs/MCP.md` and `protocol/native-core-v1.md` for full schemas.
