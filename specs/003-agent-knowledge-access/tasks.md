---

description: "Task list for 003: finding what is not linked, and querying what is"
---

# Tasks: finding what is not linked, and querying what is (agent knowledge access)

**Input**: Design documents from `/specs/003-agent-knowledge-access/` (plan.md, spec.md,
research.md, data-model.md, contracts/, quickstart.md). 001's and 002's conventions apply unchanged.

**Tests**: MANDATORY (Constitution Principle VII). In every story phase the test tasks come first.
Their expectations are hand-written (expected JSON, text and exit codes written by hand from the
spec and contracts, never generated from the implementation and then accepted). Each story has:
- fixture corpora, clean and deliberately broken, with expected results asserted exactly;
- JSON golden tests and committed JSON Schemas;
- coverage in the CLI determinism test (`crates/plumb/tests/determinism.rs`: shuffled listing, 1 and
  8 threads).

**Phase exit gate** (every phase): `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`,
`cargo test -p plumb-core --features json-schema` (committed `schemas/` match), and
`cargo bench --workspace --no-run`.

**Organization**: tasks are grouped by user story (spec.md US1–US5).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: user story from spec.md (US1–US5)
- **[LEAD]**: run by the project lead, not by a builder

## Path Conventions

As 002: `crates/plumb-core/` (IO-free core), `crates/plumb/` (CLI), `crates/plumb-fixtures/`,
`tests/fixtures/`, `schemas/`, `docs/`, `examples/`. Core tests in `crates/plumb-core/tests/`, CLI
tests in `crates/plumb/tests/`, insta snapshots under each crate's `tests/snapshots/`.

---

## Phase 1: Setup — performance check of the mention scan (Shared)

**Purpose**: confirm early that the mention scan, including the inbound scan in the post-edit hook,
fits the budgets on 2,000 files (research R13) before stories depend on the design.

**⚠️ STOP-AND-REPORT RULE**: if T003 measures the post-edit path above 120 ms end to end or the full
scan above 150 ms on the 2,000-file corpus, the builder stops and reports to the project lead with
the numbers before any later task starts. Covered fallback: aho-corasick for the name/term lookup
(R2), with a one-line dependency reason.

- [X] T001 Add a `--mentions` option to the generator in `crates/plumb-fixtures/src/generate.rs` (and `main.rs`): a fixed, seeded share of sections that name document IDs, section addresses, a `code` field value and declared terms in their text (some in code spans, some with references, some without), a `code` field in every generated document type, and `[mentions] names = ["code"]`, `terms = "<soft type>"` in the generated `plumb.toml`. Output byte-identical for the same seed (extend the generator's determinism test).
- [X] T002 Implement the scan skeleton needed for measurement: `TextBlock` collection in `crates/plumb-core/src/parse/markdown.rs` (data-model.md `TextBlock.owner`, `TextBlock.text`, `TextBlock.offsets`; research R1) and a first `MentionIndex` + scanner in `crates/plumb-core/src/mentions.rs` (R2: addresses, names, terms; leftmost-longest), plus the inbound prefilter (R5). Add wallclock cases to `crates/plumb-core/benches/wallclock.rs`: block extraction, index build, full scan, and inbound scan for one changed file, on the T001 corpus (seed 1, 2,000 files).
- [X] T003 Measure T002 and the post-edit hook end to end (release build, recorded hook input editing one rule file) on the T001 corpus; record the numbers in `docs/benchmarks.md` (new "Mentions (003)" section) and the outcome in `specs/003-agent-knowledge-access/research.md` R13 ("Measured"). **Stop** per the rule above.
- [X] T004 [P] Check that no existing fixture, example or schema uses an inline `plumb:mention` comment or a reference type named `mention` (`tests/fixtures/`, `examples/`, the eval schemas named in research R15); record the result in research.md R4.

**Checkpoint**: budgets confirmed (or the lead has decided on the fallback).

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: schema table, marker syntax, text blocks, graph fields, the reference-type filter and
the shared fixtures every story builds on.

**⚠️ CRITICAL**: no user story work starts before this phase is complete.

### Tests first

- [X] T005 [P] Write schema tests for `[mentions]` in `crates/plumb-core/tests/schema.rs` with one hand-written `plumb.toml` per case under `tests/fixtures/mentions-schema-errors/`: valid table (all keys), each error code of contracts/syntax.md (`unknown-ref-type` with suggestion, `unknown-field` with suggestion, `terms-without-terms`, `duplicate-name-field`, `unknown-key`, `reserved-name` for `[ref_types.mention]`), exit 3 through the CLI (`crates/plumb/tests/cli_validate.rs`).
- [X] T006 [P] Write marker tests in `crates/plumb-core/tests/validate.rs` with the corpus `tests/fixtures/mentions-markers/`: inline mention markers in a paragraph, heading, list item and table row (valid); a marker-block mention line without an anchor marker (valid); a standalone `plumb:mention` HTML block outside a marker block (`marker.misplaced`); under a level-1 heading (`marker.level1`); malformed (`marker.malformed`); another inline `plumb:` comment (still `marker.misplaced`). Expected findings hand-written; the mention markers create no edge (graph export checked).
- [X] T007 [P] Write text-block tests in `crates/plumb-core/tests/text_blocks.rs`: code spans, fenced and indented code, HTML comments, raw HTML, link and image destinations, autolinks and frontmatter produce no text; link text, headings, list items and table cells do; text split by emphasis is joined; soft breaks become one space; offsets map back to exact line and 1-based column in Unicode scalar values (data-model.md `TextBlock.offsets`, `Mention.column`); owner is the innermost anchored section or the file.
- [X] T008 [P] Write graph `fields` tests: `crates/plumb-core/tests/graph_export.rs` and a hand-written JSON golden in `crates/plumb/tests/cli_graph.rs` for the invoicing fixture (file nodes carry declared fields and the terms field in field-name order, list fields as arrays, sections `null`, undeclared keys omitted; data-model.md `ExportNode.fields`).
- [X] T009 [P] Write regression tests in `crates/plumb-core/tests/impact.rs` and `crates/plumb-core/tests/requirements.rs`: with the default reference filter (`class:hard`), impact and requirements results on every existing fixture stay byte-identical to the committed goldens.

### Implementation

- [X] T010 Parse `[mentions]` in `crates/plumb-core/src/schema/parse.rs` and `schema/mod.rs` (data-model.md `MentionsConfig.addresses`, `MentionsConfig.terms`, `MentionsConfig.names`; contracts/syntax.md errors); reserve `mention` as a reference type name.
- [X] T011 Recognize the `mention` keyword in `crates/plumb-core/src/parse/markers.rs`; in `crates/plumb-core/src/parse/markdown.rs` accept inline mention markers (no longer `marker.misplaced`) and marker-block mention lines (no anchor required when only mention lines are present); store them as data-model.md `MentionMarker` (`MentionMarker.target`, `MentionMarker.scope`, `MentionMarker.line`, `MentionMarker.range`) on `Document` and `TextBlock.inline_markers` (research R4).
- [X] T012 Complete the `TextBlock` extraction from T002 in `crates/plumb-core/src/parse/markdown.rs` until T007 passes.
- [X] T013 Add `fields` to `ExportNode` in `crates/plumb-core/src/export.rs` (research R10); regenerate `schemas/graph.schema.json` with field descriptions (FR-029).
- [X] T014 Add a `RefFilter` to the propagation traversal in `crates/plumb-core/src/graph.rs`, used by `impact.rs` and `requirements.rs` with the default `class:hard` (research R6); T009 must stay green.
- [X] T015 Extend the invoicing fixture `tests/fixtures/invoicing/`: `procedures/dunning.md` step 2 names `rule-payment-terms#standard-term` in its text (as contracts/syntax.md's example, declared references unchanged), one code span naming an ID, and one sentence in `procedures/credit-note.md` using "grace period" without a reference; re-lock (`plumb.lock`, `plumb.snapshot`). Review every changed 001/002 golden line by line: only fingerprints and the changed texts may differ; record the review in the commit message.
- [X] T016 [P] Write the NIST-like fixture `tests/fixtures/nist-slice/`: the eval's NIST `plumb.toml` (research R15) plus a `code` field (e.g. `WK-68`) on controls and enhancements and `[mentions] names = ["code"]`; two families, about 8 controls and 14 enhancements in the disguised scheme, including withdrawn items with `incorporated-into`, `related` from statement sections and from frontmatter, an allowed `related` cycle, baselines and `privacy-baseline` values chosen so that each cov-* question shape (eval `nist/questions/cov-*`) has a non-empty answer; statement texts naming other items by code. Lock it. Hand-write `tests/fixtures/nist-slice/expected/` (coverage answers for the four cov-* shapes, the profile, the suggestions). Copy it to `tests/fixtures/nist-slice-wrong-enhances/` with two `enhances` references from one control to two controls (the shape of the eval's wrong links).

**Checkpoint**: foundation ready; US1 and US2 can start in parallel.

---

## Phase 3: User Story 1 — See text that names something without declaring a reference (P1) 🎯 MVP

**Goal**: unlinked mentions shown in the post-edit hook (both directions), impact, requirements,
`plumb mentions`, the MCP tools and status; resolved by `link` or a mention marker; never blocking.

**Independent Test**: spec US1 (invoicing fixture: hook, impact, mentions; then link or mark; exit
codes of validate, check, lock and stale unchanged).

### Tests first (hand-written expectations)

- [X] T017 [P] [US1] Write scanner tests in `crates/plumb-core/tests/mentions.rs` with the corpus `tests/fixtures/mentions-basic/`: file and section address mentions; `#anchor` that does not exist falls back to the file; longer token (`rule-a-v2`) not matched; `_`/`-` boundaries; exclusions of T007's positions; self mentions (own file and sections) not reported; ambiguous IDs and anchors never matched; overlap rules (address over name over term at equal start and length). Each expected `Mention` (data-model.md `Mention.path`, `.line`, `.column`, `.source`, `.target`, `.kind`, `.text`, `.status`) written by hand.
- [X] T018 [P] [US1] Write name-mention tests in `crates/plumb-core/tests/mentions.rs` with `tests/fixtures/mentions-names/` (`names = ["code"]`): `WK-68` and `WK-68(3)` match, `WK-689` and `wk-68` do not; a list field's items each name the document; a code carried by two documents is never matched and appears once in `ambiguous_names` (data-model.md `AmbiguousName`); `title` is not matched unless listed; a document's own code is not a mention.
- [X] T019 [P] [US1] Write term-mention tests: extend `tests/fixtures/terms/` with mention text and a variant schema with `[mentions] terms = "<soft type>"`: 001 normalization (case, whitespace runs), word boundaries, plural not matched, longer term wins, term split by emphasis matched, the declaring document's own term not a mention, a duplicated term never matched; without `terms` no term mention is reported. Expectations in `crates/plumb-core/tests/mentions.rs`.
- [X] T020 [P] [US1] Write linked/marked tests in `crates/plumb-core/tests/mentions.rs` on `tests/fixtures/mentions-markers/` (extended): linked by a reference of any type from the section, an enclosing section or the file, to T, to T's file or enclosing section, or to a section inside T; not linked by a sibling target; inline marker scope is its block only; marker-block line covers the section and subsections; marker naming T's enclosing node applies; unused markers with each `UnusedMarker.reason` (`unknown-target`, `ambiguous-target`, `covers-nothing`, `redundant`).
- [X] T021 [P] [US1] Write the advisory-invariance test `crates/plumb/tests/mentions_invariance.rs` (SC-007): for every fixture corpus, run `validate`, `check`, `stale`, `lock --check`, `impact` and `requirements` with and without the `[mentions]` table, and with and without the mention markers (both variants re-locked); exit codes and JSON results, minus the `mentions` and `covers` fields, are identical.
- [X] T022 [P] [US1] Write CLI goldens `crates/plumb/tests/cli_mentions.rs` on the T015 invoicing fixture, text and JSON hand-written from contracts/cli.md and contracts/output-json.md: default, `--all`, `--touched` (with an edited copy), target narrowing by path, ID and address, an unknown target (exit 1, `refused`), `complete: false` with `graph_findings` on `tests/fixtures/impact-errors/`, schema error exit 3.
- [X] T023 [P] [US1] Write post-edit hook goldens in `crates/plumb/tests/hooks.rs` with recorded inputs in `tests/fixtures/hooks/`: an edit of `rules/payment-terms.md` (`#standard-term` changed) lists the inbound mention in `proc-dunning#step-2`; an edit of `procedures/dunning.md` lists the mentions in that file; no mentions → no block; a capped output drops mention entries before dependents and requirements, with the truncation notice; the dependents block ends with the declared-only line (contracts/cli.md).
- [X] T024 [P] [US1] Write impact and requirements goldens in `crates/plumb/tests/cli_impact.rs` and `crates/plumb/tests/cli_requirements.rs`: `impact rule-payment-terms#standard-term` has unchanged dependents and `mentions` naming `proc-dunning#step-2` (data-model.md `ImpactResult.mentions`); `impact reg-late-payment-act#article-3` also lists it, as a mention of its dependent `#standard-term` (eval Q2 shape); with `--soft`, mentions of soft dependents are included; `requirements proc-dunning#step-2` lists the mention in its own text (`RequirementsResult.mentions`); exit codes unchanged.
- [X] T025 [P] [US1] Write status tests in `crates/plumb-core/tests/status.rs` and `crates/plumb/tests/cli_status.rs`: `mentions.touched` and `mentions.corpus` counts (data-model.md `StatusReport.mentions`); next step `link-mentions` only when nothing else is open and the touched count > 0, and before `lock`; unlinked mentions only in untouched files never set the next step; `check` and the stop hook outcomes unchanged on the same corpora (`crates/plumb/tests/cli_check.rs`).
- [X] T026 [P] [US1] Write MCP session goldens in `crates/plumb/tests/mcp_session/` and `crates/plumb/tests/mcp.rs`: the `mentions` tool (default, `all`, `limit` cut with the truncation object), `impact` and `status` structured content with mentions; `structuredContent` equals the CLI JSON (contracts/mcp.md).
- [X] T027 [P] [US1] Write rename tests in `crates/plumb-core/tests/edit.rs` with `tests/fixtures/renames/` extended by inline and marker-block mention markers: `rename-id` rewrites both forms in the same step as reference markers; `edits` lists the files.

### Implementation

- [X] T028 [US1] Finish `MentionIndex` in `crates/plumb-core/src/mentions.rs` (research R2): addresses, names from `MentionsConfig.names` with `AmbiguousName.name`, `.field`, `.documents`, terms only when `MentionsConfig.terms` is set.
- [X] T029 [US1] Finish the scanner over `TextBlock`s: `Mention.path`, `Mention.line`, `Mention.column`, `Mention.source`, `Mention.target`, `Mention.text`, `Mention.kind` (data-model.md), self-mention exclusion (FR-004), overlap order (FR-003), sort order (contracts/output-json.md).
- [X] T030 [US1] Implement the linked/marked rule (research R3) and unused markers in `crates/plumb-core/src/mentions.rs`: `Mention.status`, `UnusedMarker.path`, `UnusedMarker.line`, `UnusedMarker.target`, `UnusedMarker.scope`, `UnusedMarker.reason` (data-model.md); suggestions `Mention.ref_type`, `Mention.link_command` (002 `shell_word`), `Mention.marker`.
- [X] T031 [US1] Add `MentionsResult` (data-model.md `MentionsResult.scope`, `.entries`, `.unused_markers`, `.ambiguous_names`, `.counts`, `.config`, `.graph_findings`, `.refused`) to `crates/plumb-core/src/output.rs` with schemars; generate `schemas/mentions.schema.json`; `complete: false` when `graph_findings > 0` (plan decision 3).
- [X] T032 [US1] Add `plumb mentions` to `crates/plumb/src/cli.rs`, `crates/plumb/src/commands/mentions.rs` (targets, `--touched` via 002's touched files, `--all`) and the text rendering in `crates/plumb/src/render.rs` (contracts/cli.md).
- [X] T033 [US1] Implement the inbound scan with prefilter (research R5) as a core function for a set of changed or queried addresses; add a test in `crates/plumb-core/tests/mentions.rs` that it equals the full scan restricted to those targets on every fixture and on the T001 corpus.
- [X] T034 [US1] Add `ImpactResult.mentions` (queried items and every listed dependent, FR-011) and `RequirementsResult.mentions` in `crates/plumb-core/src/impact.rs` and `requirements.rs`, and their text blocks in `crates/plumb/src/render.rs`.
- [X] T035 [US1] Add the post-edit mention block in `crates/plumb/src/hook.rs` (outbound in the edited file, then inbound of the innermost changed items; cut first under the cap).
- [X] T036 [US1] Add mention counts and the `link-mentions` next step in `crates/plumb-core/src/status.rs` (research R12) and its text line in `render.rs`; regenerate `schemas/status.schema.json`, `impact.schema.json`, `requirements.schema.json`.
- [X] T037 [US1] Add the `mentions` MCP tool in `crates/plumb-core/src/mcp_tools.rs` and its dispatch and guidance in `crates/plumb/src/mcp/tools.rs` (contracts/mcp.md).
- [X] T038 [US1] Rewrite mention markers in `crates/plumb-core/src/edit/rename.rs` (research R14).
- [X] T039 [US1] Write `docs/mentions.md` (what counts, linked/marked rule, marker forms, `[mentions]`, advisory nature) and add the command to `docs/exit-codes.md` and `CHANGELOG.md`.

**Checkpoint**: US1 independently testable; exit gate passes.

---

## Phase 4: User Story 2 — Answer coverage questions in one call (P1)

**Goal**: `plumb coverage` and the `coverage` MCP tool, exact and linear.

**Independent Test**: spec US2 (invoicing Q4 shape, L3 truth set, NIST cov-* shapes, brute-force
equality).

### Tests first (hand-written expectations)

- [X] T040 [P] [US2] Write the corpus `tests/fixtures/coverage-containment/` with hand-written `expected/` per query: file-level references covering sections (upstream and downstream), nested sections, a witness in a sibling section of the same document (never counts), an allowed soft cycle, selected soft types followed transitively, `max_depth` 1 vs unlimited, an empty Y set, an empty X set.
- [X] T041 [P] [US2] Write core tests in `crates/plumb-core/tests/coverage.rs`: invoicing (procedure sections, upstream, `class:hard`, to regulation → exactly `proc-credit-note#step-2`, `proc-dunning#step-3`, `proc-invoice-issuing#step-2`); the T040 expectations; the four NIST cov-* shapes on `tests/fixtures/nist-slice/` against `expected/` (including the two-call answers with `covered`); field conditions `=`/`!=` on scalar, list and missing fields; kinds; counts invariant (data-model.md `CoverageResult` invariants); refusals `unknown-doc-type`, `ref.unknown-type`, `unknown-field` with suggestions, `invalid-selector`.
- [X] T042 [P] [US2] Write the property test `crates/plumb-core/tests/coverage_bruteforce.rs` (SC-008): an independent per-item implementation in the test (requirements/impact traversal with the filter, same-document exclusion, max depth) compared with `coverage` on every fixture and on generated corpora (seeds 1–5, 200 files) for seeded random selectors, `via` sets, directions and depths; witnesses must be at the minimal distance with the smallest address.
- [X] T043 [P] [US2] Write the L3 test: copy the eval's L3 expected set to `tests/fixtures/coverage-l3/truth.json`; in `crates/plumb/tests/cli_coverage.rs` generate the seed-2026, 2,000-file corpus and compare `coverage --from regulation --from-kind section --to procedure --direction downstream` with it (42 addresses).
- [X] T044 [P] [US2] Write CLI goldens in `crates/plumb/tests/cli_coverage.rs`: text and JSON hand-written from contracts/cli.md and output-json.md; `--covered` with witness and path (data-model.md `CoveredEntry.witness`, `.distance`, `.path`); usage errors (exit 2: `--max-depth 0`, missing `--from*`, bad `--direction`); refusals (exit 1); the findings warning on `tests/fixtures/impact-errors/`.
- [X] T045 [P] [US2] Write MCP session goldens for `coverage` in `crates/plumb/tests/mcp_session/`: structured selectors, enums in `tools/list`, a `limit` cut on the generated corpus, an unknown field refused with `fix-error`.

### Implementation

- [X] T046 [US2] Implement selectors in `crates/plumb-core/src/coverage.rs` (research R7; data-model.md `Selector.doc_types`, `Selector.kind`, `Selector.where`) with refusals and suggestions (`hints.rs`).
- [X] T047 [US2] Implement the two-label multi-source 0-1 BFS (research R6) with `max_depth`, deterministic witnesses and predecessor paths (data-model.md `CoveredEntry.witness`, `.distance`, `.path`) until T040–T043 pass; if exactness needs the documented fallback, record it in research.md R6.
- [X] T048 [US2] Add `CoverageEntry` (data-model.md `CoverageEntry.address`, `.kind`, `.doc_type`, `.path`, `.line`) and `CoverageResult` (data-model.md `CoverageResult.request`, `.from_count`, `.to_count`, `.covered_count`, `.uncovered_count`, `.uncovered`, `.covered`, `.graph_findings`, `.covers`, `.refused`) to `output.rs`; generate `schemas/coverage.schema.json`.
- [X] T049 [US2] Add `plumb coverage` options (data-model.md `CoverageRequest.from`, `.to`, `.via`, `.direction`, `.max_depth`, `.covered`; defaults as there) to `crates/plumb/src/cli.rs`, `crates/plumb/src/commands/coverage.rs` and text rendering in `render.rs`.
- [X] T050 [US2] Add the `coverage` MCP tool (definition with enums in `mcp_tools.rs`, dispatch and guidance in `mcp/tools.rs`).
- [X] T051 [US2] Add gungraun and wallclock benchmarks for coverage (L3 shape on 2,000 files, with `--covered`) in `crates/plumb-core/benches/`; record the wallclock numbers in `docs/benchmarks.md`.

**Checkpoint**: US2 independently testable; exit gate passes.

---

## Phase 5: User Story 3 — Reference profile and constraint suggestions (P2)

**Goal**: `plumb ref-profile` and the `ref_profile` MCP tool.

**Independent Test**: spec US3 (NIST-like fixtures; suggestions add no finding; wrong links become
`constraint.forbid`).

### Tests first (hand-written expectations)

- [X] T052 [P] [US3] Write core tests in `crates/plumb-core/tests/profile.rs` on `nist-slice`, `nist-slice-wrong-enhances` and invoicing against hand-written expectations: pairs, counts, `ProfilePair.sources`, `ProfilePair.per_document`, `ProfilePair.by_kind`, `ProfilePair.examples`, `ProfilePair.constraints` (data-model.md); `control -> control 2` on the wrong-links fixture; suggestions per FR-023 (including `forbid` control → control over `enhances` on the clean slice), none duplicating an existing constraint; untyped documents under `(none)` with no suggestion (an untyped document added to a copy).
- [X] T053 [P] [US3] Write the SC-009 test in `crates/plumb-core/tests/profile.rs`: append every suggestion's `ConstraintSuggestion.toml` to the schema and validate the same corpus (all fixtures and the T001 corpus): no new finding; the clean-slice suggestions applied to `nist-slice-wrong-enhances` give exactly two `constraint.forbid` findings at the references.
- [X] T054 [P] [US3] Write CLI goldens in `crates/plumb/tests/cli_ref_profile.rs` (text and JSON from contracts; `--ref-type`; unknown type exit 1 with suggestion; `plumb.toml` bytes unchanged after the run).
- [X] T055 [P] [US3] Write an MCP session golden for `ref_profile` in `crates/plumb/tests/mcp_session/`.

### Implementation

- [X] T056 [US3] Extract the per-document reference counting from `crates/plumb-core/src/validate/constraints.rs` into a shared function (research R8); validate goldens unchanged.
- [X] T057 [US3] Implement `crates/plumb-core/src/profile.rs`: data-model.md `RefTypeProfile.ref_type`, `.class`, `.total`, `.pairs`; `ProfilePair.from_type`, `.to_type`, `.count` (with the fields T052 tests); suggestions with `ConstraintSuggestion.rule`, `.ref_type`, `.from`, `.to`, `.description`, `.toml` (contracts/syntax.md key order and description templates); and `ProfileResult.ref_types`, `.suggestions`, `.graph_findings`, `.refused`; generate `schemas/ref-profile.schema.json`.
- [X] T058 [US3] Add `plumb ref-profile` to `cli.rs`, `crates/plumb/src/commands/ref_profile.rs` and `render.rs`.
- [X] T059 [US3] Add the `ref_profile` MCP tool (`mcp_tools.rs`, `mcp/tools.rs`) and a gungraun benchmark in `crates/plumb-core/benches/instructions.rs`.

**Checkpoint**: US3 independently testable; exit gate passes.

---

## Phase 6: User Story 4 — Output says it covers declared references only (P2)

**Goal**: fixed statement in impact, requirements, stale (text, JSON, MCP guidance) and the
post-edit dependents block.

**Independent Test**: spec US4 goldens.

- [ ] T060 [P] [US4] Update by hand the impact, requirements, stale, post-edit and MCP goldens (`crates/plumb/tests/cli_impact.rs`, `cli_requirements.rs`, `cli_stale.rs`, `hooks.rs`, `mcp_session/`) with the fixed lines and `covers` values of contracts/guide.md "Output wording" (data-model.md `ImpactResult.covers`, `RequirementsResult.covers`, `StaleResult.covers`).
- [ ] T061 [US4] Implement `covers` in `crates/plumb-core/src/impact.rs`, `requirements.rs`, `stale.rs`, the text lines in `crates/plumb/src/render.rs` and `hook.rs`, and the guidance sentence in `crates/plumb/src/mcp/tools.rs`; regenerate the three schemas.

**Checkpoint**: US4 done; exit gate passes.

---

## Phase 7: User Story 5 — The guide teaches import, scripting and mention handling (P2)

**Goal**: guide sections, MCP descriptions and instructions, regenerated examples.

**Independent Test**: spec US5 goldens; `guide --check` and `plugin --check`.

- [ ] T062 [P] [US5] Write guide goldens by hand from contracts/guide.md: update `tests/fixtures/guide/*/.claude/skills/plumb/SKILL.md` and add `tests/fixtures/guide/mentions/` (schema with `[mentions]` addresses, terms and names) in `crates/plumb-core/tests/guide.rs`; `guide --check` fails on the old guides (`crates/plumb/tests/cli_guide.rs`); the tool-list golden with the three new tools and the instructions sentence in `crates/plumb-core/tests/mcp_tools.rs`.
- [ ] T063 [US5] Implement the guide sections in `crates/plumb-core/src/guide.rs` ("What plumb's results cover", "Unlinked mentions", "Importing existing material", "Scripting against the graph", tool lines, marker syntax), schema-derived parts only from `MentionsConfig` (data-model.md).
- [ ] T064 [US5] Update tool descriptions and `initialize.instructions` in `crates/plumb-core/src/mcp_tools.rs` (contracts/mcp.md).
- [ ] T065 [US5] Regenerate `examples/claude-code/project/` and `examples/claude-code/plugin/` with `plumb plugin` and commit them; `plugin --check` passes; update `docs/claude-code.md` (new tools).

**Checkpoint**: all stories done.

---

## Phase 8: Polish & Cross-Cutting Concerns

- [ ] T066 [P] Extend `crates/plumb/tests/determinism.rs` to every new and changed output: `mentions` (all flags), `coverage` (with `--covered`), `ref-profile`, graph `fields`, impact/requirements mention lists, status, the post-edit block, and the three MCP tools; shuffled listing, 1 and 8 threads.
- [ ] T067 [P] Add gungraun benchmarks for `mentions` (full) and the post-edit path with mentions in `crates/plumb-core/benches/instructions.rs`; record reference-hardware numbers for SC-011 (hook < 200 ms; `mentions`, `coverage`, `ref-profile`, `impact`, `requirements`, `status` < 2 s) in `docs/benchmarks.md`.
- [ ] T068 [P] Check that `CHANGELOG.md` lists every additive JSON change (new commands, `mentions`, `covers`, `fields`, next-step kind `link-mentions`) and the reserved `mention` keyword.
- [ ] T069 Run `specs/003-agent-knowledge-access/quickstart.md` sections 1–5 on a release build and fix any divergence (in code or, with the lead's approval, in the contract).
- [ ] T070 Review against the constitution (plan.md Constitution Check), especially Principle V (no mention reaches a result, exit code or edge) and Principle II (no hardcoded type or field); record deviations in plan.md Complexity Tracking.

---

## Phase 9: Acceptance — targeted agent-eval re-run ([LEAD], eval repository branch `002-agent-eval`)

- [ ] T071 [LEAD] In `evals/agent/kb/` change `proc-dunning#step-2`'s text to name `rule-payment-terms#standard-term` (declared references unchanged), re-lock with the 003 release build, and regenerate the plugin setup for parts 1–3 with that build (`evals/agent/run.sh`, `run-qa-all.sh`, `nist/build.sh`).
- [ ] T072 [LEAD] Compute `plumb ref-profile` suggestions on the NIST reference conversion of all families except AU, add them to a 3a AU schema variant, and add a deterministic replay check (`evals/agent/nist/`) that applies the two recorded wrong `enhances` links to the AU answer key and expects one `constraint.forbid` finding each.
- [ ] T073 [LEAD] Run: L3 × 2 (part 2 variant A, scripts blocked), cov-* × 3 (part 3 variant `plugin`, scripts blocked), S1 × 2, Q1 × 2, Q2 × 2, and 3a AU × 3 with the constraint variant.
- [ ] T074 [LEAD] Grade with the earlier scorers, rubric and independent graders; evaluate SC-001–SC-005; write `evals/agent/results/after-003.md`; mark T071–T074 done here.

---

## Dependencies & Execution Order

### Phase dependencies

- **Phase 1** blocks everything (stop-and-report on budget failure).
- **Phase 2** depends on Phase 1 and blocks all stories. T015 and T016 can run in parallel with
  T010–T014.
- **US1** and **US2** depend only on Phase 2 and can run in parallel.
- **US3** depends on Phase 2 (uses the NIST-like fixtures; independent of US1/US2).
- **US4** depends on US1 (it edits the same impact/requirements/hook goldens; run after US1 merges
  to avoid conflicting golden edits); it is independent of US2/US3.
- **US5** depends on US1–US4 (the guide and tool descriptions name every new tool and the wording).
- **Polish** depends on all stories; **Phase 9** on Polish and a release build.

### Parallelization plan

| Wave | Runs in parallel | Shared-file risk |
|------|------------------|------------------|
| 1 | T001 → T002 → T003; T004 | none |
| 2 | T005–T009 tests in parallel; T010–T014 sequential; T015, T016 in parallel with them | `parse/markdown.rs` (T011, T012 sequential) |
| 3 | US1 (T017–T039), US2 (T040–T051), US3 (T052–T059), one builder each | `output.rs`, `cli.rs`, `render.rs`, `mcp_tools.rs`, `mcp/tools.rs`: each story adds its own module and one registration; merge US1 → US2 → US3 and rebase |
| 4 | US4 (T060–T061) | impact/requirements/stale goldens |
| 5 | US5 (T062–T065) | `guide.rs`, examples |
| 6 | T066–T068 in parallel; then T069, T070 | `docs/` |
| 7 | T071 → T074 [LEAD] | eval repository only |

### Within each story

Tests (hand-written expectations, failing first), then core module, then CLI wiring and rendering,
then MCP, then schema regeneration and the phase exit gate.

---

## Parallel Example: User Story 1

```text
T017 scanner | T018 names | T019 terms | T020 linked/marked | T021 invariance | T022 CLI | T023 hook | T024 impact/req | T025 status | T026 MCP | T027 rename
→ T028 → T029 → T030 → T031 → T032 → T033 → T034 → T035 → T036 → T037 → T038 → T039
```

## Parallel Example: Wave 3 across stories

```text
builder A: US1 (T017–T039)   builder B: US2 (T040–T051)   builder C: US3 (T052–T059)
```

---

## Implementation Strategy

### MVP first

Phases 1–2, then US1 (mentions where the agent works). This closes the gap no tool caught in any
eval and is what SC-002 measures.

### Incremental delivery

1. MVP: US1.
2. US2 (coverage): the cost case of SC-001; can be built in parallel with US1.
3. US3 (profile): the NIST case of SC-003.
4. US4 (wording), then US5 (guide), which names everything.
5. Polish, then the eval re-run (T071–T074).

Each phase ends at its exit gate and can merge on its own.

## Notes

- Hand-written expectations: a golden produced by running the code and accepting it is not a test
  of the spec. When a golden must change because a later story adds fields, the diff is reviewed
  against the contracts.
- No new dependency is planned; any added one needs a one-line reason in the commit message
  (Principle VIII).
- Commit after each task or logical group.
