# SciArk RoadMap vNext

> Baseline: SciArk 0.22.0, native-core contract 1. This roadmap follows the current Windows research desk, Android companion, and shared Rust core. It replaces the earlier three-client plan, which still included the retired GTK client.

## Product direction

SciArk should keep each research claim traceable to source material, preserve user edits through conflicts and recovery, and make model-assisted changes reviewable before they affect a draft. Core owns persistent data and shared validation. Windows owns the full desktop workflow. Android provides the companion workflows supported by its UI and the same core contract.

Delivery is organized by dependency and verification gates rather than calendar estimates. An item is complete only when the contract, tests, client path, and documentation agree.

## Current status

| Area | Status | Delivered in 0.22.0 | Remaining work |
| --- | --- | --- | --- |
| Core data safety | Substantially delivered | Additive migration ledger, pre-upgrade backups, document revisions and CAS, evidence and assertion traceability, conflict handling, usage accounting | Run current source through Fedora Rust checks, then close any failures before expanding contracts |
| Research analysis | Delivered at baseline | Rule-based paper analysis, conservative evidence grades, coverage reporting, legacy database compatibility | Full-text analysis and research-map snapshots |
| AI assistance | Delivered at baseline | Shared versioned task contracts, bounded evidence, output verification, streaming, cancellation, token budgets, client-side key storage | Cost estimates, Android parity review, additional independently testable tasks |
| Windows research desk | Delivered at baseline | Discovery, reading, evidence, synthesis, drafting, suggestions, revision history, model settings | Restore prioritized legacy writing and PDF workflows into the new navigation |
| Android companion | Delivered at baseline | Project, evidence, draft, suggestion, history, and AI companion flows | Long-form workflow parity and device-level acceptance |
| Local semantic search | Delivered at baseline | Windows local ONNX embedding pack and OpenAI-compatible embedding support | Local reranking and layout detection remain optional follow-on work |
| Full-text sourcing | Partial | Existing metadata, import, and full-text asset workflows | Source capability policy, lawful OA discovery, clearer retrieval outcomes |
| Long-form planning | Partial | Core blueprint, chapter, digest, and progress contracts; client long-form surfaces exist | Validate persistence and recovery end to end across both clients |
| Bilingual writing | Not started | — | Term base, aligned drafts, and meaning-preserving comparison |
| Branching and merge | Deferred | Legacy core compatibility methods remain | Reconsider only after revision history and export workflows prove insufficient |
| Connectors and audit | Not started | Existing source integrations and client confirmation patterns | Common registry and audit record for new external integrations |
| Figure and submission checks | Not started | — | Local figure provenance and PDF preflight before account-based services |

## Phase 0 — Close the 0.22 verification gate

### Rust execution from Fedora WSL

- Run `bash scripts/run-core-checks-fedora.sh` from the already-open Fedora terminal. The script runs format, offline workspace tests, and Clippy, and stores Cargo outputs in the Fedora home directory by default.
- Keep the toolchain invocation inside the interactive Fedora shell. The current Codex/API-launched Windows process has no usable WSL logon session, although the user's Windows Terminal session works. This is an execution-context limitation, not evidence that Fedora or WSL is broken.
- Record the exact test totals and resolve source failures before treating the Rust baseline as verified.

### Client and packaging checks

- Run the Windows solution build and NativeCore Probe against a DLL built from the current Rust source.
- Run Android unit tests and APK assembly on a supported JDK and SDK, then reconcile documented test counts with the generated test report.
- Run release-manifest validation and verify the package contains the current native library and required WinUI resources.
- Update verification notes only from results produced by the current tree. Do not use an old bundled DLL as proof for a core-source fix.

### Completion gate

The phase is complete when Rust formatting, tests, and Clippy pass; Windows build and Probe pass with the matching core DLL; Android JVM tests and packaging pass; and README / release notes report the same versions and counts.

## Phase 1 — Finish research provenance and source handling

### Full-text workflow

- Add a source capability record describing supported metadata, abstract, open-access link, and full-text behavior, along with attribution and retrieval limits.
- Keep user import, direct links, and recognized open repositories as separate retrieval paths. Store attempts and their outcomes so `needs_manual`, `failed`, and `cancelled` remain distinguishable.
- Validate downloaded files before indexing. Keep original files immutable and preserve parse failures with actionable reasons.
- Add connector discovery incrementally, beginning with stable public metadata or open-access APIs. Each connector needs fixtures, rate-limit handling, source attribution, and an explicit no-paywall-bypass boundary.

### Research synthesis

- Extend analysis from abstracts to indexed full text while retaining passage-level source references.
- Add research-map snapshots for themes, methods, agreement, disagreement, and evidence gaps. Snapshots must preserve their source paper and analysis revisions.
- Add code-repository association as a user-confirmed candidate. Browsing a repository must not execute or clone its code by default.

### Completion gate

An imported or discovered source can be traced from its origin through retrieval, parsing, indexed passages, analysis, and any resulting evidence card. Tests cover unavailable sources, malformed files, cancellation, and stale source updates.

## Phase 2 — Strengthen drafting and long-form review

### Long-form reliability

- Exercise blueprint rebuild, chapter ordering, digest recovery, and progress calculation through core integration tests and both client repositories.
- Preserve chapter identity, status, word targets, and digest history when a plan is rebuilt. Make unavailable or stale evidence visible before a chapter is marked ready.
- Add per-chapter evidence and citation budgets with clear user-visible accounting.

### Review and diagnostics

- Expand paragraph review into deterministic, opt-in writing diagnostics. Each result should cite the affected draft range and explain the rule that triggered it.
- Keep generated rewrites in the existing suggestion workflow. Require a preview and preserve numeric, citation, URL, negation, and qualification details before accepting.
- Restore PDF-linked review in small slices. Begin with selecting source text and creating an anchored suggestion. Add visual-region or equation interpretation only after text anchoring is robust.
- Add replayable workflow summaries that link to source passages, evidence cards, and draft revisions. Store summaries and references, not secrets or unnecessary prompt bodies.

### Bilingual writing

- Add a project term base and aligned language variants without changing citation keys or source records.
- Show a paragraph-level comparison for edits across language variants. Flag differences for review rather than silently harmonizing claims.
- Reuse the same suggestion and fidelity checks used for single-language edits.

### Completion gate

Long-form planning and review survive restart, concurrent editing, and recovery. Every model-assisted edit can be inspected, accepted, rejected, and traced to its source context. Bilingual comparisons have tests for claims, numbers, citations, and terminology.

## Phase 3 — Reproducibility and publication preparation

- Add a read-only code association and external reproduction-link workflow with repository revision recorded by the user.
- Add figure provenance records tying plotted values to evidence or experiment files. Provide accessible palettes and local color-vision previews with an explicit approximation notice.
- Add local PDF preflight for page size, embedded fonts, links, and required metadata. Clearly separate local checks from publisher or account-based services.
- Add an integrity report that summarizes stale sources, unresolved evidence links, unreviewed suggestions, figure provenance, and PDF preflight results for a selected draft revision.
- Consider third-party image integrity or publisher integrations only after consent screens, data minimization, connector auditing, and failure recovery are implemented.

### Completion gate

Reports are reproducible from a selected draft revision, identify the input files and checks used, distinguish warnings from verified findings, and never claim to replace publisher review.

## Deferred and excluded work

- Linux/GTK is retired. It is outside this roadmap unless the product direction changes explicitly.
- Do not build a cloud-hosted unattended research agent or claim that generated work is publication-ready without review.
- Do not bypass paywalls, authentication, CAPTCHAs, or DRM. A free search result does not imply permission or availability to retrieve a full text.
- Do not execute or clone associated research repositories as part of discovery.
- Do not automatically upload drafts, PDFs, or figures to third-party services. Require a clear, per-action confirmation when an external upload is eventually supported.
- Do not present writing-style signals as authorship or misconduct judgments, or promise evasion of AI-detection systems.
- Keep project branching and field-level merge deferred while revision history, restore, and CAS satisfy tested recovery needs.

## Engineering rules

- Preserve the native-core v1 wire contract. Add fields and methods compatibly, and document migrations.
- Keep SQLite writes in Rust core. Client-owned model calls, process execution, and secret storage stay in platform clients.
- Test migration from representative older databases, including empty or missing optional columns.
- For each new RPC, add protocol documentation, validation tests, client contract coverage, and a user-accessible workflow before marking it delivered.
- Keep external integrations user-triggered, auditable, and minimal in the data they transmit.
- Update Android and Windows parity notes when a workflow is added to only one client.
- Do not mark a feature complete from a mock or stale binary alone. Include the exact verification command and current-tree result.
