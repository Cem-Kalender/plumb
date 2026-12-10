# Implementation Plan: 0.1.10 gaps from the 0.1.9 trial

**Branch**: `012-ab-gaps` (from main at c1d5710, plumb 0.1.9) | **Date**: 2026-12-08 |
**Spec**: [spec.md](spec.md)

## Summary

Six stories, each one general rule with a hand-written test per edge-case row (D, H, K, PA, G, S
tables). US1: not-a-link records apply by containment (`MentionIndex`'s record index replaces
the exact-key set) and `plumb anchor` reports the difference its marker makes to the mention
state, computed exactly over the affected documents for every list but the corpus-wide
aggregates `common_terms` and `common_names`, with `--dry-run` (research R1, R2). US2:
a heading title names its section only when no other heading has it (`Document.headings`,
`name_tables`), common names (D² > N) and `[mentions] quiet_names` (R3, R4). US3: in a document
that is no register, a key in a defining shape is the document's own label; the scanner's key
resolution shadows it unless a binding applies; `local_keys` reports it (R5). US4: path
resolution is unchanged (006, 007, 008); a path mention chosen by the ranking lists the other
files its readings name in `other_candidates` (mentions, review lines, the hook), a marker
chooses among them, markers after a table row's last cell belong to the row, a marker may select
a suffix match, and a marker naming no candidate is reported (R6, R7). US5: `[corpus] generated`, one refusal guard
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
`guard_012.expected`, `guard_012_paths.rs` (SC-005), `json_schema.rs` (`--features json-schema`), gungraun instruction benches,
the property test `report_equals_full_diff` (SC-002).
**Target Platform**: the shipped release targets (Linux, macOS, Windows).
**Project Type**: CLI plus libraries (Cargo workspace).
**Performance Goals** (budget class of every command 012 changes, spec FR-062, all at 2,000
files): single-file, under 200 ms: `anchor` (and `--dry-run`) when its affected set A holds
at most 10% of the documents (200 at 2,000; FR-009; benches `anchor_2000` and
`anchor_2000_titles`, A = 200), `notlink <from> <to>`, `link`, `new`, `impact <id>`,
`requirements <id>`, `related <id>`, the post-edit hook; corpus, under 2 s: `anchor` when A
holds more than 10%, among them the two whole-corpus cases (FR-009: a numbering's `sections` or
`binds` names the new address, `anchor_2000_whole`; a hub every document mentions,
`anchor_2000_hub`), `rename-id`, `adopt`, `plugin`, `guide`, `init`, `notlink --prune`,
`mentions` (every mode, `--review` and `--apply` included), `validate`, `check`, `status`,
`lock`, `graph`, `sections`, `related --all`, the stop hook, `view` (unchanged from 004);
`bench-gate` 3% `ir` against main, with the intended `anchor_2000` increase measured and
recorded (R12). The benches named here were superseded by the slim merge gate (PR #14, 2026-12-09): the gate's
`anchor` case (200 files) carries the report, and docs/benchmarks.md records its increase; the
rest is measured by wall clock.
**Constraints**: byte-identical output across runs, thread counts and file enumeration order;
format 1 additive only (contracts/json.md); no word lists, no inference from words (Principle
V).
**Scale/Scope**: FR-001–FR-009, FR-010–FR-014, FR-020–FR-025, FR-030–FR-034, FR-040–FR-046,
FR-050–FR-055, FR-060–FR-063 (42 FRs); rows D1–D26, H1–H23, K1–K25, PA1–PA23, G1–G20,
S1–S19 (136 rows); four validation rules, one refusal code, three schema error codes, one unused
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
- [x] **III. Fail loudly** (passes with one recorded deviation): an unknown quiet name, a glob
  matching nothing and a marker in a generated file are findings; a malformed key is a schema
  error; a write into a generated file is refused; a marker after a table row is read (and may
  be `marker.misplaced`) instead of dropped; a marker naming no candidate is listed by default;
  a path whose readings name several files shows the others instead of hiding them. **One
  deviation**, extending 006's (006 plan.md, Complexity Tracking): `anchor` reads
  `plumb.notlinks` as an advisory reader, so a malformed line sets `complete: false` and is
  listed in `notlinks_problems`, but the exit code stays 0 when the marker is written (spec
  FR-007, D23); recorded in Complexity Tracking.
- [x] **IV. Machine-first**: every text line is built from JSON members (`mention_changes`,
  `title_name`, `common_names`, `local_keys`, `UnusedMarker.paths`, `generated`,
  `superseded_by`); schemas regenerated.
- [x] **V. Explicit over inferred**: no edge or status is inferred; containment reads a record as
  a reference is read; local labels and title uniqueness are structural rules that remove
  suggestions, never add edges; superseded status comes only from a declared `replaces`
  reference; generated files only from the declared globs; another file a path could name is
  shown, never chosen: only a marker changes the choice.
- [x] **VI. Performance**: R1 tests only occurrences whose text has a record; R2 scans the
  affected documents A, not the corpus, and `anchor` is single-file while A holds at most 10%
  of the documents (about 180 ms at the bound, R2 Cost), a corpus command under 2 s above it,
  the two whole-corpus cases (a numbering naming the new address, a hub every document
  mentions) included (FR-009); R3 one count map; R5 one `match_at` per top-level block; R7 the
  suffix index only for blocks with a path and a marker; R9 one pass over edges. Benches per
  R12, each with its class.
- [x] **VII. Realistic corpora**: synthetic fixtures `ab012-anchor`, `ab012-titles`,
  `ab012-keys`, `ab012-paths`, `ab012-generated`, `ab012-superseded` (and `-errors` variants for
  schema errors), JSON goldens, the survey of every existing fixture (R11).
- [x] **VIII. Minimal footprint**: no dependency, no service.

Post-design re-check: passes, with the one Principle III deviation recorded in Complexity
Tracking.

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
                        in best_at's name offer a quiet hit consumes its text and adds
                        no hit, common_names() beside common_terms(), carried_values(),
                        MentionsConfigView.quiet_names.
                        US3: locals in MentionIndex::build, resolve_key shadowing,
                        Scan.shadowed, local_keys in mentions().
                        US4: scan_paths (Hit/Mention.other_candidates, suffix selection,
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
  review.rs             US4: ReviewLine.other_candidates; US5: ReviewLine.generated; apply's
                        own generated.file guard per line (apply does not call link()), as
                        review.link-refused with rule generated.file.
  parse/mod.rs          US2: Document.headings (from markdown::Heading); US4: excess-cell
                        reference markers through inline_refs (entry or marker.misplaced).
  parse/markdown.rs     US4: plumb comments after a table row's last cell (End(TableRow |
                        TableHead)) → inline_html / the row's inline_markers.
  numbering.rs          US3: local_labels() (block_form, defined_key, default forms only).
  path_resolution.rs    unchanged (readings, candidates, decide).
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
                        (local labels), paths_in_sub_projects and file_paths (US4 sentence),
                        `## Generated files` after `## What plumb's results cover` (only when
                        `generated` is set: the globs), ref_type (replaces).
  draft.rs              CORPUS_Q names `generated` (FR-046).
  mcp_tools.rs          anchor's dry_run in the tool schema.
  src/skills/*.md       discover, relate, maintain, onboard, edit (R14).
crates/plumb-related/src/
  segments.rs           Segment.generated, anchor_command None for generated files (US5).
  rank.rs               Candidate.generated (bool, skip_serializing_if false), set in
                        Candidate::of: `related` entries and `sections` segments (US5).
crates/plumb/src/
  cli.rs                Anchor { dry_run }; Mentions doc comment (US4, FR-034).
  commands/anchor.rs    load_notlinks (non-strict), skip apply_plan on dry run.
  commands/plugin.rs    generated instruction file refused in the corpus batch (US5).
  commands/guide.rs     a generated target refused (generated.file, exit 1), GuideResult.refused
                        (US5, FR-042).
  mcp/tools.rs          anchor param dry_run; next-step text for a dry run.
  render.rs             anchor_lines (counts, groups, changed lines, title line),
                        mentions_summary (common names, quiet_names lines, local keys,
                        not-a-candidate markers), mention_lines (generated tail,
                        other-candidate lines),
                        entry_line/requirement_line (superseded suffix), finding lines.
  hook/mod.rs           post_edit: generated-file line, not-a-candidate markers, other-candidate
                        lines of mention entries.
crates/plumb-core/tests/  anchor_records.rs (D rows), heading_titles.rs (H rows), local_keys.rs
                        (K rows), path_candidates.rs (PA rows), generated.rs (G rows),
                        superseded.rs (S rows), mention_changes_property.rs (SC-002)
crates/plumb/tests/     cli_anchor_report.rs, cli_heading_titles.rs, cli_local_keys.rs,
                        cli_paths_012.rs, cli_generated.rs, cli_superseded.rs (text/JSON
                        goldens, MCP parity),
                        guard_012.rs + guard_012.golden + guard_012.expected,
                        guard_012_paths.rs + guard_012_paths.golden.json (SC-005),
                        determinism.rs (sweep_012)
crates/plumb-related/tests/  related_012.rs (D13, D25, H23, K18, K23, PA22, G19)
crates/plumb/tests/skills_docs.rs   relate_and_onboard_do_not_grow_in_012 (R14)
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
  (`mention`); `render.rs` and `schemas/mentions.schema.json` by every story but US6. The build
  is strictly sequential in one worktree, so each story builds on the previous one's merged
  state and regenerates the schemas it changes; there is no rebase between stories.
- US2's `title_name` builds on US1's `mention_changes` (its affected set A and after scans),
  which the sequential order provides; the anchor report itself never holds `common_names`
  (spec FR-004).
- `guard_012.expected` (R11) assigns every surveyed change to one story; each story re-blesses
  only its own lines.

## Order of work

Strictly sequential, in the one worktree `/Users/cemkalender/repos/plumb-012` on branch
`012-ab-gaps`: each step is built, then reviewed at its checkpoint, and the next starts only
after the review passes. `[P]` in tasks.md marks tasks inside one story that touch different
files; it never means two stories at once.

1. Setup: fixtures skeleton, `guard_012` and `guard_012_paths` blessed on c1d5710 code with
   the survey in `guard_012.expected`; older guards skip `ab012-*`.
2. Foundational: `Document.headings` (US2, US4 use parse changes), the five `RuleCode`s and
   schema keys parsed with their errors (shared by US2, US5, US6), `Corpus::is_generated`.
3. US1 → US2 → US3 → US4 → US5 → US6, in priority order. Each story ends at a build-review
   checkpoint: an independent reviewer checks the story's diff against its FRs, its table and
   its `guard_012.expected` lines; the next story starts only after it passes.
4. Polish: benches and wall clock, `sweep_012`, docs, skills, CHANGELOG, version 0.1.10;
   reviewed with the PR.

## Complexity Tracking

One constitution deviation (Principle III), extending the one 006 recorded
(specs/006-corpus-onboarding/plan.md, Constitution Check III and Complexity Tracking, first row)
to one more command:

| Deviation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| **Principle III**: `plumb anchor` (CLI and MCP, `--dry-run` included) keeps its exit code when `plumb.notlinks` has a malformed line: it writes the marker (exit 0, or 1 when refused for another reason), sets `complete: false` and lists the line in `notlinks_problems` (spec FR-007, D23) | The same rationale as 006's row for `impact`, `requirements` and the post-edit hook: the primary result, the marker write, does not depend on `plumb.notlinks`; the file only decides statuses in the advisory `mention_changes` (FR-004), and `complete: false` says that report may be incomplete. `anchor` joins 006 FR-025 (b)'s advisory readers. | Exit 5, as 006 FR-025 (a)'s mention-state readers: a bad advisory record would block the discover loop's most frequent write, which never reads the file to decide what to write; or not reading the file: the report would show every dismissed occurrence as unlinked, a wrong state. |
