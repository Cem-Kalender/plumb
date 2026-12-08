# Implementation Plan: 0.1.10 gaps from the 0.1.9 trial

**Branch**: `012-ab-gaps` (from main at c1d5710, plumb 0.1.9) | **Date**: 2026-12-08 |
**Spec**: [spec.md](spec.md)

## Summary

Six stories, each one general rule with a hand-written test per edge-case row (D, H, K, PA, G, S
tables). US1: not-a-link records apply by containment (`MentionIndex`'s record index replaces
the exact-key set) and `plumb anchor` reports the difference its marker makes to the mention
state, computed exactly over the affected documents, with `--dry-run` (research R1, R2). US2:
a heading title names its section only when no other heading has it (`Document.headings`,
`name_tables`), common names (D² > N) and `[mentions] quiet_names` (R3, R4). US3: in a document
that is no register, a key in a defining shape is the document's own label; the scanner's key
resolution shadows it unless a binding applies; `local_keys` reports it (R5). US4: several
candidate files make an ambiguous path (a link's directory reading still decides), markers
after a table row's last cell belong to the row, a marker may select a suffix match, and a
marker naming no candidate is reported (R6, R7). US5: `[corpus] generated`, one refusal guard
over every edit plan, `generated.marker`/`generated.unknown` (R8). US6: `replaces = true` on a
reference type, `superseded.rs`, `ref.superseded`, `superseded_by` in impact, requirements and
graph (R9). Setup blesses `guard_012` on unchanged code with a surveyed list of the existing
outputs each story may change (R11).

## Technical Context

**Language/Version**: Rust stable, edition 2024; same workspace (no new crate).
**Primary Dependencies**: none new (pulldown-cmark, globset, toml as today).
**Storage**: none new; `plumb.toml` gains `[corpus] generated`, `[mentions] quiet_names`,
`[ref_types.<name>] replaces`; `plumb.notlinks` format unchanged (its reading changes, R1).
**Testing**: `cargo test`, insta goldens, `determinism.rs` (`sweep_012`), `guard_012.rs` with
`guard_012.expected`, `json_schema.rs` (`--features json-schema`), gungraun instruction benches,
the property test `report_equals_full_diff` (SC-002).
**Target Platform**: the shipped release targets (Linux, macOS, Windows).
**Project Type**: CLI plus libraries (Cargo workspace).
**Performance Goals**: `anchor` (and `--dry-run`), `related <id>` and the post-edit hook under
200 ms, `mentions`, `validate`, `related --all` under 2 s at 2,000 files; `bench-gate` 3% `ir`
against main, with the intended `anchor_2000` increase measured and recorded (R12).
**Constraints**: byte-identical output across runs, thread counts and file enumeration order;
format 1 additive only (contracts/json.md); no word lists, no inference from words (Principle
V).
**Scale/Scope**: FR-001–FR-009, FR-010–FR-014, FR-020–FR-025, FR-030–FR-034, FR-040–FR-046,
FR-050–FR-055, FR-060–FR-063 (42 FRs); rows D1–D24, H1–H21, K1–K21, PA1–PA20, G1–G19,
S1–S17 (122 rows); four validation rules, one refusal code, two schema error codes, one unused
reason.

No NEEDS CLARIFICATION remains: the ten answers are in spec.md; plan-time decisions are research
R1–R14.

## Constitution Check

- [x] **I. Determinism**: every new list has a stated sort key (data-model.md); D·D > N and title
  counts are integers; the anchor report is matched by place, not by order of discovery; the
  affected-document set is a set, scanned in document order.
- [x] **II. Schema single source**: `generated`, `quiet_names` and `replaces` are schema keys with
  their rules in `schema/parse.rs`; the guide sentences are generated from them; no word, folder
  name or header text is hardcoded.
- [x] **III. Fail loudly**: an unknown quiet name, a glob matching nothing and a marker in a
  generated file are findings; a malformed key is a schema error; a write into a generated file
  is refused; a marker after a table row is read (and may be `marker.misplaced`) instead of
  dropped; a marker naming no candidate is listed by default; a path with two candidates is
  reported instead of guessed.
- [x] **IV. Machine-first**: every text line is built from JSON members (`mention_changes`,
  `title_name`, `common_names`, `local_keys`, `UnusedMarker.paths`, `generated`,
  `superseded_by`); schemas regenerated.
- [x] **V. Explicit over inferred**: no edge or status is inferred; containment reads a record as
  a reference is read; local labels and title uniqueness are structural rules that remove
  suggestions, never add edges; superseded status comes only from a declared `replaces`
  reference; generated files only from the declared globs; the nearest-file guess is removed.
- [x] **VI. Performance**: R1 tests only occurrences whose text has a record; R2 scans the
  affected documents, not the corpus; R3 one count map; R5 one `match_at` per top-level block;
  R7 the suffix index only for blocks with a path and a marker; R9 one pass over edges. Benches
  per R12.
- [x] **VII. Realistic corpora**: synthetic fixtures `ab012-anchor`, `ab012-titles`,
  `ab012-keys`, `ab012-paths`, `ab012-generated`, `ab012-superseded` (and `-errors` variants for
  schema errors), JSON goldens, the survey of every existing fixture (R11).
- [x] **VIII. Minimal footprint**: no dependency, no service.

Post-design re-check: passes. Complexity Tracking empty.

## Project Structure

### Documentation (this feature)

```text
specs/012-ab-gaps/  spec.md plan.md research.md data-model.md quickstart.md tasks.md
  contracts/{cli,json}.md  checklists/requirements.md
```

### Source Code (repository root)

```text
crates/plumb-core/src/
  mentions.rs           US1: RecordIndex, MentionIndex::applying (statuses_doc,
                        undefined_status, path_status), used_records (was dismissed()),
                        covered_statuses (was status_of), citation_state/unresolved_state
                        containment; pub(crate) scan entry points for the report.
                        US2: name_tables title counts (Document.headings), NameCand.quiet,
                        best_at's name offer skips quiet hits, common_names() beside
                        common_terms(), carried_values(), MentionsConfigView.quiet_names.
                        US3: locals in MentionIndex::build, resolve_key shadowing,
                        Scan.shadowed, local_keys in mentions().
                        US4: scan_paths (ranked candidates, link rule, suffix selection,
                        selection before is_unresolved, Scan.block_paths), unused()
                        (NotACandidate, UnusedMarker.paths), mentions() and post_edit_block
                        listing them. US5: Mention.generated in MentionIndex::mention.
  mention_changes.rs    US1 (new): MentionChanges, affected documents, before/after diff (R2).
  notlinks.rs           US1: notlink() refusal order on covered_statuses; prune via
                        used_records (FR-002, FR-003).
  edit/anchor.rs        US1: AnchorRequest.dry_run, AnchorResult.{dry_run, mention_changes,
                        notlinks_problems}; US2: title_name; US5: generated.file refusal.
  edit/mod.rs           US5: generated_refusal(corpus, &EditPlan).
  edit/link.rs, edit/rename.rs, edit/new.rs, edit/adopt.rs   US5 guard / skip reason.
  review.rs             US5: ReviewLine.generated; the link refusal's rule passes through.
  parse/mod.rs          US2: Document.headings (from markdown::Heading); US4: excess-cell
                        reference markers through inline_refs (entry or marker.misplaced).
  parse/markdown.rs     US4: plumb comments after a table row's last cell (End(TableRow |
                        TableHead)) → inline_html / the row's inline_markers.
  numbering.rs          US3: local_labels() (block_form, defined_key, default forms only).
  path_resolution.rs    US4: RankedCandidate, decide(cands, own, selected, link).
  heading_names.rs      unchanged (title()).
  schema/mod.rs, schema/parse.rs   CorpusDef.generated(+_line), MentionsConfig.quiet_names
                        (+_line), RefType.replaces; their schema errors.
  lib.rs                Corpus::is_generated (compiled GlobSet).
  superseded.rs         US6 (new): Superseded::build, of().
  validate/mod.rs       calls: names::check (quiet-name.unknown), generated::check,
                        superseded::check; validate/markers.rs generated.marker;
                        validate/names.rs, validate/generated.rs, validate/superseded.rs (new);
                        validate/finding.rs five RuleCodes (ALL 51 → 56).
  impact.rs, requirements.rs, output.rs (RequirementEntry), export.rs (ExportNode)
                        US6: superseded_by.
  guide.rs              scope_and_mentions (FR-010 sentence, quiet names), numbered_items
                        (local labels), corpus section (generated globs), ref_type
                        (replaces).
  draft.rs              CORPUS_Q names `generated` (FR-046).
  mcp_tools.rs          anchor's dry_run in the tool schema.
  skills/*.md           discover, relate, maintain, onboard, edit (R14).
crates/plumb-related/src/
  segments.rs           Segment.generated, anchor_command None for generated files (US5).
crates/plumb/src/
  cli.rs                Anchor { dry_run }.
  commands/anchor.rs    load_notlinks (non-strict), skip apply_plan on dry run.
  commands/plugin.rs    generated instruction file refused in the corpus batch (US5).
  mcp/tools.rs          anchor param dry_run; next-step text for a dry run.
  render.rs             anchor_lines (counts, groups, changed lines, title line),
                        mentions_summary (common names, quiet_names lines, local keys,
                        not-a-candidate markers), mention_lines (generated tail),
                        entry_line/requirement_line (superseded suffix), finding lines.
  hook/mod.rs           post_edit: generated-file line, not-a-candidate markers.
crates/plumb-core/tests/  anchor_records.rs (D rows), heading_titles.rs (H rows), local_keys.rs
                        (K rows), path_candidates.rs (PA rows), generated.rs (G rows),
                        superseded.rs (S rows), mention_changes_property.rs (SC-002)
crates/plumb/tests/     cli_anchor_report.rs, cli_local_keys.rs, cli_paths_012.rs,
                        cli_generated.rs, cli_superseded.rs (text/JSON goldens, MCP parity),
                        guard_012.rs + guard_012.golden + guard_012.expected,
                        determinism.rs (sweep_012)
crates/plumb-related/tests/  related_012.rs (D13, K18, G19)
crates/plumb-core/benches/instructions.rs   R12 benches
tests/fixtures/ab012-{anchor,titles,keys,paths,generated,superseded}/ and -errors variants
schemas/*.schema.json (regenerated, additive)
docs/mentions.md, docs/onboarding.md, docs/hooks.md, docs/benchmarks.md,
examples/schema/plumb.toml, CHANGELOG.md, Cargo.toml (0.1.10)
```

**Structure Decision**: the existing workspace; the two new core modules
(`mention_changes.rs`, `superseded.rs`) hold one concern each, as `heading_names.rs` and
`bindings.rs` do.

## What the stories share

- `mentions.rs` is touched by US1 (status sites, record index), US2 (name tables, name offer,
  common names), US3 (key resolution, local keys), US4 (`scan_paths`, `unused`) and US5
  (`mention`): disjoint functions, but one file; stories are built in parallel worktrees and the
  second to merge rebases and re-runs every golden.
- `render.rs` and `schemas/mentions.schema.json`: every story but US6 adds members; the last to
  merge regenerates.
- US2's `title_name` and the common-name part of the anchor report build on US1's
  `mention_changes`; US2's anchor work (FR-013) starts after US1's checkpoint, its `mentions`
  work in parallel with US1.
- `guard_012.expected` (R11) assigns every surveyed change to one story; each story re-blesses
  only its own lines.

## Order of work

1. Setup: fixtures skeleton, `guard_012` blessed on c1d5710 code with the survey in
   `guard_012.expected`; older guards skip `ab012-*`.
2. Foundational: `Document.headings` (US2, US4 use parse changes), the five `RuleCode`s and
   schema keys parsed with their errors (shared by US2, US5, US6), `Corpus::is_generated`.
3. US1 ∥ US3 ∥ US4 ∥ US5 ∥ US6; US2's `mentions` part ∥ the others, its anchor part after US1.
4. Each story ends at a build-review checkpoint: an independent reviewer checks the story's diff
   against its FRs and table and its `guard_012.expected` lines; it merges into the feature
   branch only after it passes.
5. Polish: benches and wall clock, `sweep_012`, docs, skills, CHANGELOG, version 0.1.10;
   reviewed with the PR.

## Complexity Tracking

None.
