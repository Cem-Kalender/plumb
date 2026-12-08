---

description: "Task list for 012: 0.1.10 gaps from the 0.1.9 trial"
---

# Tasks: 0.1.10 gaps from the 0.1.9 trial

**Input**: `specs/012-ab-gaps/` (spec, plan, research, data-model, contracts, quickstart).
Conventions of 001–011 apply. Base: main at c1d5710 (0.1.9).

**Tests**: mandatory and first in every story (Principle VII); they fail before implementation.
Expectations are hand-written from the spec tables and contracts, never generated from the
implementation. Each story has one core test file with one test per row of its table, named
after the row with a short description (`d01_record_on_document_keeps_section_occurrence`,
`h03_two_anchored_copies_are_no_name`, `k10_register_of_another_numbering_is_not_local`,
`pa08_link_to_own_name_is_a_self_mention`, `g05_rename_touching_generated_refuses`,
`s10_chain_names_the_latest`); rows whose result is only visible through the CLI, the hook, MCP
or `plumb-related` have their test in the file the task names, and the task lists those rows.

**One rule per concern**: each story implements the one rule its FRs state (research R1–R9); no
special case for a fixture, a file name, a word or a heading. A review finding that a row fails
is fixed in the rule, never by a per-row branch.

**Phase exit gate**: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p plumb-core --features json-schema`, `cargo
bench --workspace --no-run`.

**Fixtures are synthetic**: invented names only (the ferry and quay domain of the spec tables,
`reg-dec`, `api/orders.md`, `agent-svc`); run the lead's confidentiality grep before every
commit.

## Format: `[ID] [P?] [Story] Description`

**[P]**: parallel-safe (different files, no dependency on an incomplete task).

---

## Phase 1: Setup

- [ ] T001 `crates/plumb/tests/guard_012.rs` and `guard_012.golden`, blessed on c1d5710 code
  (`PLUMB_GUARD_012_BLESS=1`, harness as `guard_011`): for every fixture corpus with a
  `plumb.toml` (`semantic-*`, `followups-*` and `ab012-*` excluded) the JSON output and exit code
  of `validate`, `check`, `graph`, `lock` (temporary copy), `stale`, `status`, `coverage`,
  `impact` and `requirements` of each document's first ID, `mentions --all`, `guide`, and every
  host's post-edit and stop hook output, as FNV-1a hashes with the version normalized. The guard
  reads `crates/plumb/tests/guard_012.expected` (T002): a hash listed there may differ only once
  its story is checked in (the expected file names the story), every other hash must stay equal
  through every phase.
- [ ] T002 Survey (research R11) on c1d5710 code, written to `crates/plumb/tests/guard_012.expected`
  by hand after a throwaway scan script (not committed) lists the candidates: per class (a)–(e)
  of R11, each (fixture, command) whose output a story will change, with the story (US1–US4) and
  one line saying why (the record, title, block, path or marker concerned); class (f) as one
  comment line (no existing fixture uses `generated`, `quiet_names` or `replaces`). Reviewed by
  the lead before T001 is blessed; each entry is re-checked when its story re-blesses.
- [ ] T003 [P] Older guards never take in the new fixtures: `guard_006.rs`, `guard_007.rs`,
  `guard_008.rs`, `guard_010.rs` and `guard_011.rs` each skip `ab012-*` explicitly, both when
  comparing and when re-blessing; goldens unchanged, all five green.

**Checkpoint**: T001 green on unchanged code with T002's survey reviewed; T003 green.

---

## Phase 2: Foundational

- [ ] T004 `crates/plumb-core/src/parse/mod.rs` and `parse/markdown.rs`: `Document.headings:
  Vec<HeadingTitle>` (data-model.md `HeadingTitle`) from the `markdown::Heading`s that
  `build_sections` already receives (top-level, level 2–6, anchored or not, source order); unit
  test that `Heading.start` equals the `range.start` of a `heading`-form definition block
  (`numbering::definitions_in`) for the same heading (research R3). No output changes; T001
  green.
- [ ] T005 [P] `crates/plumb-core/src/validate/finding.rs`: `RuleCode` `QuietNameUnknown`,
  `GeneratedMarker`, `GeneratedUnknown`, `RefSuperseded`, `GeneratedFile` (refusal only, doc
  comment says so) with codes per research R10; `ALL` 51 → 56; the rules list in
  `docs/` and `schemas/validate.schema.json`/`check.schema.json` regenerated; the test that
  every `RuleCode` is documented updated.
- [ ] T006 [P] `crates/plumb-core/src/schema/mod.rs`, `schema/parse.rs`: parse
  `[corpus] generated` (+ `generated_line`), `[mentions] quiet_names` (+ `quiet_names_line`,
  `key_line` as 011's `quiet_terms`), `[ref_types.<name>] replaces`; schema errors per
  data-model.md (`invalid-value`, `quiet-names-without-names`, `duplicate-quiet-name`); the
  `[corpus]` and `ref_types` known-key lists extended. `crates/plumb-core/src/lib.rs`:
  `Corpus::is_generated` over a `GlobSet` compiled once (literal separator, as
  `scope::CompiledScope`). Unit tests for each schema error (rows H15, H16, H18, G12, S12 are
  asserted again by their stories' fixtures). Keys are parsed but unused; T001 green.

**Checkpoint**: T004–T006 green, T001/T003 green; stories may start.

---

## Phase 3: User Story 1 — anchoring keeps decisions and reports its changes (P1) 🎯 MVP

**Goal**: spec FR-001–FR-009. **Independent test**: rows D1–D24; SC-002 property.

- [ ] T007 [P] [US1] Fixture `tests/fixtures/ab012-anchor/` (`plumb.toml` with `[mentions]`,
  numbering `dec` (`B[1-9]`) with register `reg-dec`, `note-ferry` with `## Crossing`
  unanchored, `### Night fares` and anchored `## Fares`, `note-quay`, `plumb.notlinks` with the
  D-row records), `expected/` JSON written by hand for D1, D15, D19, `README.md` locating each
  row; variants for D12, D14, D15/D16 (headings on), D22 and D23 as sibling corpora
  `ab012-anchor-<row>/` or built in memory by the tests.
- [ ] T008 [P] [US1] `crates/plumb-core/tests/anchor_records.rs`: one test per row D1–D23 except D13
  (D13 in T037's `related_012.rs`, D24 in T009), on in-memory corpora or T007's fixture, asserting the record's effect (status before
  and after, `unused_notlinks`, `notlink --prune` result) and the exact `mention_changes`
  (`added`, `removed`, `changed`, `counts`) the row states; failing first.
- [ ] T009 [P] [US1] `crates/plumb-core/tests/mention_changes_property.rs` (SC-002, research R2
  "Exactness"): for every `ab012-*` fixture present and every unanchored heading of
  `semantic-anchor` and `ab012-titles` (once US2's fixture exists; skipped until then), the
  report of a dry-run anchor equals the diff of `mentions::everything()` before and after the
  applied plan (positions mapped); and `crates/plumb/tests/cli_anchor_report.rs`: text and JSON
  goldens of `plumb anchor` (created, dry run, already anchored, refused; contracts/cli.md), the
  file bytes unchanged by `--dry-run`, MCP `anchor` with `dry_run` equal to the CLI JSON (D24),
  `notlink` refusal codes through the CLI (D9–D11); failing first.
- [ ] T010 [US1] `crates/plumb-core/src/mentions.rs`: `RecordIndex` replacing
  `MentionIndex.dismissals`, `MentionIndex::applying`, used at `statuses_doc`,
  `undefined_status` and `path_status`; `dismissed()` → `used_records()`;
  `citation_state`/`unresolved_state` containment; `status_of` → `covered_statuses`
  (research R1). `crates/plumb-core/src/notlinks.rs`: `notlink()` refusal order on
  `covered_statuses` (FR-003), `unused` and `prune` on `used_records` (FR-002). Rows D1–D12
  green (D13 once T037 exists).
- [ ] T011 [US1] `crates/plumb-core/src/mention_changes.rs` (new) and `pub(crate)` entry points
  in `mentions.rs` (`scan_doc`/`classify_doc` per document, inbound scan of a node set):
  `MentionChanges` (data-model.md), affected documents and matching by place (research R2);
  `crates/plumb-core/src/edit/anchor.rs`: `AnchorRequest.dry_run`, `AnchorResult.{dry_run,
  mention_changes, notlinks_problems}` computed in `plan()` after validation passes.
  Rows D14–D23 green; T009's property green.
- [ ] T012 [US1] `crates/plumb/src/cli.rs` (`--dry-run`), `commands/anchor.rs` (non-strict
  `load_notlinks`, no `apply_plan` on dry run), `crates/plumb/src/mcp/tools.rs` (`dry_run`
  param, next-step text), `crates/plumb-core/src/mcp_tools.rs` (tool schema),
  `crates/plumb/src/render.rs` `anchor_lines` (count line, grouped `added:` lines, `changed:`
  and `removed:` lines; contracts/cli.md); `schemas/anchor.schema.json` regenerated. T009 green.
- [ ] T013 [US1] Existing goldens whose fixture's output moves by containment (class (a) of
  `guard_012.expected`, and the anchor goldens of `semantic-anchor` that gain
  `mention_changes`): updated, each diff only the records' new reach or the new member,
  checked by the reviewer; older guards whose hash moved re-blessed with the moved (fixture,
  command) pairs in the commit message; `guard_012.golden` re-blessed for the US1 lines only.
- [ ] T014 [US1] `crates/plumb-core/skills/discover.md` (FR-008: anchoring keeps decisions,
  read `mention_changes`, `--dry-run` first when unsure), `docs/mentions.md` "Not a link"
  (containment, the upgrade effect).

**Checkpoint (build-review)**: T008/T009 green (D1–D24, SC-002), T001/T003 green; independent
review of the US1 diff against FR-001–FR-009 and D1–D24; merge into the feature branch only
after it passes.

---

## Phase 4: User Story 2 — heading titles cannot flood (P1)

**Goal**: spec FR-010–FR-014. **Independent test**: rows H1–H21. T015–T019 and T021 may start
after Phase 2; T020 (anchor `title_name`) after US1's checkpoint.

- [ ] T015 [P] [US2] Fixture `tests/fixtures/ab012-titles/` (`names = [{ headings = true }, "code"]`;
  `note-a`…`note-g` with the H-row headings, frontmatter `code` values, the open mentions of
  H10–H12, a file without frontmatter for H9), `expected/mentions.json` by hand,
  `ab012-titles-errors/` cases for H15, H16, H18 (expected schema errors by hand), `README.md`.
- [ ] T016 [P] [US2] `crates/plumb-core/tests/heading_titles.rs`: one test per row H1–H18 and
  H21 (H19 in T017, H20 in T017), failing first.
- [ ] T017 [P] [US2] `crates/plumb/tests/cli_heading_titles.rs`: text and JSON goldens of
  `plumb mentions` (the `Common name` and `quiet_names` lines), `plumb anchor … --dry-run` with
  `title_name` (H1, H19), narrowing by document (H20), `validate` with `quiet-name.unknown`
  (H17), exit codes of the schema errors; failing first.
- [ ] T018 [US2] `crates/plumb-core/src/mentions.rs` `name_tables`: title counts over
  `Document.headings` of usable unambiguous IDs, under the heading entry's case (research R3);
  a section carries its title only when the count is 1 (FR-010). Rows H1–H9 green.
- [ ] T019 [US2] `mentions.rs`: per-(item, value, source) counts and `common_names()` beside
  `common_terms()` (FR-011); `NameCand.quiet` and the name offer of `best_at` dropping a chosen
  quiet match (FR-012); `carried_values()`; `MentionsConfigView.quiet_names`;
  `crates/plumb-core/src/validate/names.rs` (new, `quiet-name.unknown`) wired in
  `validate/mod.rs`; `render.rs` `mentions_summary` lines; `schemas/mentions.schema.json`
  regenerated. Rows H10–H18, H20, H21 green.
- [ ] T020 [US2] `crates/plumb-core/src/edit/anchor.rs` `title_name` (FR-013) from the after
  index's count map and the report's added name mentions; `render.rs` title line;
  `schemas/anchor.schema.json` regenerated. Rows H19, H1 (anchor part), D15, D16 green.
- [ ] T021 [US2] `crates/plumb-core/src/guide.rs` `scope_and_mentions` (FR-014: the uniqueness
  sentence, quiet names listed); class (b) goldens of `guard_012.expected`
  (`resolution-titles`) updated and reviewed; `guard_012.golden` re-blessed for the US2 lines;
  `docs/mentions.md` "Names" (uniqueness, common names, `quiet_names`).

**Checkpoint (build-review)**: T016/T017 green (H1–H21), T001/T003 green; independent review
of the US2 diff against FR-010–FR-014 and H1–H21; merge after it passes.

---

## Phase 5: User Story 3 — local key labels (P1)

**Goal**: spec FR-020–FR-025. **Independent test**: rows K1–K21.

- [ ] T022 [P] [US3] Fixture `tests/fixtures/ab012-keys/` (numbering `dec` with `reg-dec`,
  numbering `opt` with a register for K10, `notes/plan.md`, `notes/log.md`, `notes/options.md`,
  `notes/other.md` with the K-row blocks), `expected/mentions.json` by hand, variants for K11
  (`binds`), K12/K13 (`undefined`/`ambiguous = "finding"`), K14 (`case = "ignore"`), K16
  (`scope`), K20 (`code_spans`), `README.md`.
- [ ] T023 [P] [US3] `crates/plumb-core/tests/local_keys.rs`: one test per row K1–K17, K19, K20
  (K18 in T024, K21 in T024), failing first.
- [ ] T024 [P] [US3] `crates/plumb/tests/cli_local_keys.rs`: `plumb mentions` text and JSON
  goldens (the `Local key` lines; contracts/cli.md), `plumb status` counts and the post-edit
  hook for `notes/plan.md` (K21), `validate` exit codes for K12/K13;
  `crates/plumb-related/tests/related_012.rs` `k18_local_label_is_no_vocabulary_citation`;
  failing first.
- [ ] T025 [US3] `crates/plumb-core/src/numbering.rs` `local_labels()` (research R5:
  `block_form` of `TableRow`, `ListItem`, `Heading` only; `defined_key`); unit tests for K4–K8,
  K17 in the same file.
- [ ] T026 [US3] `crates/plumb-core/src/mentions.rs`: `locals` in `MentionIndex::build` for
  documents that are a register of no numbering (`is_register`), shadowing in `resolve_key` on
  the path without a binding (FR-021, FR-022), `Scan.shadowed`, `local_keys` in `mentions()`
  (FR-023, narrowed by document); `render.rs` `Local key` lines; `schemas/mentions.schema.json`
  regenerated. Rows K1–K21 green.
- [ ] T027 [US3] `crates/plumb-core/src/guide.rs` `numbered_items` (FR-025), `docs/mentions.md`
  "Keys" (local labels, `binds` as the override); class (c) goldens of `guard_012.expected`
  updated and reviewed; `guard_012.golden` re-blessed for the US3 lines; older guards re-blessed
  with moved pairs listed.

**Checkpoint (build-review)**: T023/T024 green (K1–K21), T001/T003 green; independent review of
the US3 diff against FR-020–FR-025 and K1–K21; merge after it passes.

---

## Phase 6: User Story 4 — paths: no guess, markers that count (P2)

**Goal**: spec FR-030–FR-034. **Independent test**: rows PA1–PA20.

- [ ] T028 [P] [US4] Fixture `tests/fixtures/ab012-paths/` (`CLAUDE.md` with ID `agent-root`,
  `svc/CLAUDE.md` with `agent-svc`, `svc/guide.md`, `docs/ops.md` with the PA10–PA15 table rows,
  `README.md` `doc-root`, `deps/README.md` `dep-readme` with `## Steps` anchored, `reg` register
  with `entries = true` for PA14; a `path_roots` variant for PA5/PA6 and an
  `unresolved_paths = "finding"` variant for PA17), `expected/mentions.json` by hand,
  `README.md` locating each row (the fixture's own README is `doc-root`'s file; the row map goes
  in `ROWS.md`, excluded by `plumb.toml`).
- [ ] T029 [P] [US4] `crates/plumb-core/tests/path_candidates.rs`: one test per row PA1–PA19
  (PA20 in T030), failing first; `crates/plumb-core/src/parse/markdown.rs` unit tests pinning
  the source range pulldown-cmark reports for a row with cells beyond the header count and for a
  marker after the closing `|` (research R7).
- [ ] T030 [P] [US4] `crates/plumb/tests/cli_paths_012.rs`: `plumb mentions` text and JSON
  goldens (the `Marker … names no file` line), `validate` and `lock` for PA13/PA17, the
  post-edit hook for `docs/ops.md` (PA20); failing first.
- [ ] T031 [US4] `crates/plumb-core/src/path_resolution.rs`: `RankedCandidate`,
  `candidates` with the reading index, `decide(cands, own, selected, link)` (FR-030); callers in
  `mentions.rs` `scan_paths` pass `link` for link and image destinations. Rows PA1–PA8, PA16,
  PA17 green.
- [ ] T032 [US4] `crates/plumb-core/src/parse/markdown.rs`: plumb comments after a table row's
  last emitted cell, at `End(TableRow | TableHead)`, through `inline_html` with
  `entry_place = true` and into the row block's `inline_markers` (FR-032). Rows PA10, PA11,
  PA13, PA14 green.
- [ ] T033 [US4] `mentions.rs` `scan_paths`: suffix selection through `suffix_hints`, selection
  before `is_unresolved` (FR-031); `Scan.block_paths`; `unused()` with
  `UnusedReason::NotACandidate` and `UnusedMarker.paths`; `mentions()` listing those in every
  mode, `post_edit_block` (FR-033); `render.rs` and `crates/plumb/src/hook/mod.rs` lines;
  `schemas/mentions.schema.json` regenerated. Rows PA9, PA12, PA15, PA18–PA20 green.
- [ ] T034 [US4] The 008 expectations FR-030 changes (`crates/plumb-core/tests/resolution_paths.rs`,
  `path_mentions.rs`, `tests/fixtures/resolution-paths/expected/`) and class (d)/(e) goldens of
  `guard_012.expected`: updated by hand, each change named in the commit message with the row
  that justifies it; `guard_012.golden` re-blessed for the US4 lines; older guards re-blessed
  with moved pairs listed. `docs/mentions.md` "Path resolution" (FR-034) and the `relate` skill
  (how to write a path: `/`, `./`, a link, or a marker).

**Checkpoint (build-review)**: T029/T030 green (PA1–PA20), T001/T003 green; independent review of
the US4 diff against FR-030–FR-034 and PA1–PA20, with the 008 expectation changes listed; merge
after it passes.

---

## Phase 7: User Story 5 — generated files (P2)

**Goal**: spec FR-040–FR-046. **Independent test**: rows G1–G19.

- [ ] T035 [P] [US5] Fixture `tests/fixtures/ab012-generated/` (`generated = ["api/**"]`,
  doc type `api` with `api/orders.md` (`api-orders`, `## Fields` anchored, a declared term,
  frontmatter `refs` to `note-ferry`), `api/new.md` without ID, `note-ferry`, `AGENTS.md` in the
  corpus for G16), `ab012-generated-errors/` for G9–G12 (expected findings and schema errors by
  hand), `README.md`.
- [ ] T036 [P] [US5] `crates/plumb-core/tests/generated.rs`: one test per row G1–G15, G17, G18
  on the core entry points (`link`, `anchor::plan`, `review::apply`, `rename_id`, `new_doc`,
  `adopt`, validation, `mentions`, `draft`, `guide`), failing first.
- [ ] T037 [P] [US5] `crates/plumb/tests/cli_generated.rs`: CLI text and JSON goldens and exit
  codes for G1–G8, G11, G13, nothing written (file bytes compared), the post-edit hook (G14),
  `plumb plugin` (G16), MCP parity of `link`; `crates/plumb-related/tests/related_012.rs`
  `g19_generated_segment_has_no_anchor_command` and `d13_related_record_survives_anchor` (US1
  row D13, in this crate since plumb-core cannot depend on it); failing first.
- [ ] T038 [US5] `crates/plumb-core/src/edit/mod.rs` `generated_refusal`; calls in
  `edit/link.rs`, `edit/rename.rs` (every generated file in `related`), `edit/new.rs`,
  `edit/anchor.rs` (`AnchorRefusal` rule `generated.file`), `edit/adopt.rs` (`Skipped` reason
  `generated`); `review.rs` passes the rule through; `crates/plumb/src/commands/plugin.rs` corpus
  batch refusal (FR-042). Rows G1–G8, G16 green.
- [ ] T039 [US5] `crates/plumb-core/src/validate/markers.rs` `generated.marker`,
  `validate/generated.rs` (new) `generated.unknown` (FR-043, FR-044); `Mention.generated`
  in `MentionIndex::mention`, `ReviewLine.generated`, `render.rs` tail, `hook/mod.rs` generated
  line (FR-045); `crates/plumb-related/src/segments.rs` `Segment.generated` and `anchor_command:
  None`; schemas regenerated (`mentions`, `related`, `sections`, `adopt`, refusal enums). Rows
  G9–G15, G19 green.
- [ ] T040 [US5] `crates/plumb-core/src/draft.rs` `CORPUS_Q` (FR-046), `guide.rs` corpus
  section (G18); `docs/onboarding.md` (deciding `generated`), `docs/hooks.md` (the redirect
  line), the `onboard`, `maintain` and `edit` skills. Rows G17, G18 green; existing `init` and
  `guide` goldens updated (each diff only the new sentence).

**Checkpoint (build-review)**: T036/T037 green (G1–G19, D13), T001/T003 green; independent
review of the US5 diff against FR-040–FR-046 and G1–G19; merge after it passes.

---

## Phase 8: User Story 6 — superseded items (P2)

**Goal**: spec FR-050–FR-055. **Independent test**: rows S1–S17.

- [ ] T041 [P] [US6] Fixture `tests/fixtures/ab012-superseded/` (`[ref_types.supersedes]
  class = "soft"`, `replaces = true`; `requires` hard, `see-also` soft; `reg-dec` with B1–B5 as
  entries, `note-old`, `note-new`, `note-ferry`, `note-quay` with the S-row references),
  `expected/{validate,impact,requirements,graph}.json` by hand, `ab012-superseded-errors/` for
  S12, S15, S16, `README.md`.
- [ ] T042 [P] [US6] `crates/plumb-core/tests/superseded.rs`: one test per row S1–S16 (S17 in
  T043), failing first.
- [ ] T043 [P] [US6] `crates/plumb/tests/cli_superseded.rs`: `validate`, `impact`,
  `requirements` and `graph` text and JSON goldens (the `(superseded by …)` suffix), the
  post-edit hook for `notes/ferry.md` (S17), S13 by running the guarded commands on the fixture
  with `replaces` removed and asserting no `superseded_by` member; failing first.
- [ ] T044 [US6] `crates/plumb-core/src/superseded.rs` (new, `Superseded::build`, `of`) and
  `validate/superseded.rs` (new, `ref.superseded` with FR-052's exemptions) wired in
  `validate/mod.rs`. Rows S1, S5–S12, S15, S16 green.
- [ ] T045 [US6] `superseded_by` on `ImpactEntry`/`ImpactResult` (`impact.rs`),
  `RequirementEntry` (`output.rs`) and `RequirementsResult` (`requirements.rs`), `ExportNode`
  (`export.rs`); `render.rs` `entry_line`/`requirement_line` suffix (used by the hook);
  schemas regenerated (`impact`, `requirements`, `graph`). Rows S2–S4, S13, S14, S17 green.
- [ ] T046 [US6] `guide.rs` `ref_type` (the replacing role named), `examples/schema/plumb.toml`
  (a `supersedes` type with `replaces = true`), `docs/` reference-type section (FR-055), the
  `maintain` and `edit` skills.

**Checkpoint (build-review)**: T042/T043 green (S1–S17), T001/T003 green; independent review of
the US6 diff against FR-050–FR-055 and S1–S17; merge after it passes.

---

## Phase 9: Polish & cross-cutting

- [ ] T047 [P] Benchmarks (research R12): `crates/plumb-core/benches/instructions.rs`
  `anchor_2000` (increase measured and recorded), new `anchor_2000_titles`,
  `mentions_full_local_keys`, `paths_ambiguous`, `validate_superseded` with header comments;
  `mentions_full`, the post-edit benches, `validate` and `crates/plumb-related/benches` within
  the 3% `ir` gate against main; wall clock at 2,000 files in `docs/benchmarks.md`: `anchor`
  and `anchor --dry-run`, the post-edit hook and `related <id>` under 200 ms, `mentions`,
  `validate` and `related --all` under 2 s (FR-009).
- [ ] T048 [P] `crates/plumb/tests/determinism.rs` `sweep_012` (research R13): shuffled file
  order, 1 and 8 threads, byte-identical (FR-062).
- [ ] T049 [P] `CHANGELOG.md` `## 0.1.10` (FR-061: containment and its upgrade effect, the anchor
  report and `--dry-run`, title uniqueness, common names and `quiet_names`, local labels, the
  path outcome change and the 008 expectations it moves, table-row markers, `not-a-candidate`,
  `generated`, `replaces`, every new rule, refusal and JSON member); `README.md` command rows if a
  command line changed; `docs/mentions.md`, `docs/onboarding.md`, `docs/hooks.md` read through
  once; every skill under the 9,000-character cap (R14).
- [ ] T050 Version 0.1.10 in `Cargo.toml` (`[workspace.package]`) and `Cargo.lock`; full phase
  exit gate; quickstart.md run on fixture copies; `guard_012.expected` checked: every listed
  hash moved by its story and no other; final independent review of the whole diff against every
  principle (constitution "Compliance review"); confidentiality grep empty.

---

## Dependencies

- T001–T003 before any story change; T002's survey reviewed before T001 is blessed.
- T004 before US2 (T018) and US4 (T032 reads table rows from the same parse pass); T005 before
  T019, T038, T039, T044; T006 before T019, T038, T044.
- US1: T007–T009 (tests) → T010 → T011 → T012 → T013 → T014.
- US2: T015–T017 → T018 → T019 → T021; T020 after US1's checkpoint (T011) and T018.
- US3: T022–T024 → T025 → T026 → T027.
- US4: T028–T030 → T031 → T032 → T033 → T034.
- US5: T035–T037 → T038 → T039 → T040; T037's `d13_…` test needs US1's T010.
- US6: T041–T043 → T044 → T045 → T046.
- `mentions.rs`, `render.rs` and `schemas/mentions.schema.json` are shared by US1–US5: stories
  are built in their own worktrees; the second to merge rebases, regenerates the schema and
  re-runs every golden.
- Polish after every story checkpoint; T050 last.

## Parallel examples

- After Phase 2: US1 (T007 ∥ T008 ∥ T009) ∥ US2 (T015 ∥ T016 ∥ T017) ∥ US3 (T022 ∥ T023 ∥ T024)
  ∥ US4 (T028 ∥ T029 ∥ T030) ∥ US5 (T035 ∥ T036 ∥ T037) ∥ US6 (T041 ∥ T042 ∥ T043).
- US6's implementation touches no file of US1–US4 except `render.rs`: it can merge first.
- Polish: T047 ∥ T048 ∥ T049.

## Implementation strategy

US1 is the MVP: decisions survive anchoring and every anchor says what it changed, which makes
the discover loop safe. US2 and US3 (P1) remove the two largest sources of false suggestions
without adding any edge. US4–US6 (P2) close the remaining gaps: no guessed path, generated files
protected, superseded rules visible. Each story stops at its build-review checkpoint; Polish,
version and CHANGELOG are reviewed with the PR.
