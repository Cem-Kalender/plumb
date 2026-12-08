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
`pa08_mentioning_file_is_an_other_candidate`, `g05_rename_touching_generated_refuses`,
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

**[P]**: parallel-safe inside its story (different files, no dependency on an incomplete
task). Stories themselves are built strictly one after another (see "Dependencies").

---

## Phase 1: Setup

- [ ] T001 `crates/plumb/tests/guard_012.rs` and `guard_012.golden`, blessed on c1d5710 code
  (`PLUMB_GUARD_012_BLESS=1`, harness as `guard_011`): for every fixture corpus with a
  `plumb.toml` (`semantic-*`, `followups-*` and `ab012-*` excluded) the JSON output and exit code
  of `validate`, `check`, `graph`, `lock` (temporary copy), `stale`, `status`, `coverage`,
  `impact` and `requirements` of each document's first ID, `mentions --all`, `guide`, and every
  host's post-edit and stop hook output, plus `related --all --format json` on the related
  fixtures `semantic-anchor`, `semantic-gold`, `semantic-related`, `followups-paths` and
  `followups-terms`, as FNV-1a hashes with the version normalized. The guard
  reads `crates/plumb/tests/guard_012.expected` (T002): a hash listed there may differ only once
  its story is checked in (the expected file names the story), every other hash must stay equal
  through every phase.
- [ ] T002 Survey (research R11) on c1d5710 code, written to `crates/plumb/tests/guard_012.expected`
  by hand after a throwaway scan script (not committed) lists the candidates: per class (a)–(e),
  (g) and (h) of R11, each (fixture, command) whose output a story will change, with the story
  (US1–US4) and one line saying why (the record, title, block, path, marker, related pair or
  guide section concerned); class (f) as one comment line (no existing fixture uses
  `generated`, `quiet_names` or `replaces`). Reviewed by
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
  data-model.md (`invalid-value`, `quiet-names-without-names`, `duplicate-quiet-name`,
  `duplicate-generated`); the known-key lists of `[corpus]` (`generated`), `[mentions]`
  (`quiet_names`, in `mentions_config`'s `unknown_keys` list beside `quiet_terms`) and
  `ref_types` (`replaces`) extended. `crates/plumb-core/src/lib.rs`:
  `Corpus::is_generated` over a `GlobSet` compiled once (literal separator, as
  `scope::CompiledScope`). Unit tests for each schema error (rows H15, H16, H18, G12, S12 are
  asserted again by their stories' fixtures). Keys are parsed but unused; T001 green.

**Checkpoint**: T004–T006 green, T001/T003 green; US1 may start.

---

## Phase 3: User Story 1 — anchoring keeps decisions and reports its changes (P1) 🎯 MVP

**Goal**: spec FR-001–FR-009. **Independent test**: rows D1–D25; SC-002 property.

- [ ] T007 [P] [US1] Fixture `tests/fixtures/ab012-anchor/` (`plumb.toml` with `[mentions]`,
  numbering `dec` (`B[1-9][0-9]*`, as the spec's fixtures) with register `reg-dec`,
  `note-ferry` with `## Crossing` unanchored, anchored `## Fares` with unanchored
  `### Night fares`, `note-quay`, `note-pier`; no `plumb.notlinks`: each test writes its row's
  records), `expected/` JSON written by hand for D1, D15, D19, `README.md` locating each row;
  variants for D9–D11 (the only `note-quay` text of `note-ferry` under `## Fares`), D12
  (`entries = true`), D14, D15/D16 (headings on), D22 (only `note-quay` cites `dec` keys outside
  `reg-dec`; `## Pending` with `B3`), D23 and D25 (no related record) as sibling corpora
  `ab012-anchor-<row>/` or built in memory by the tests.
- [ ] T008 [P] [US1] `crates/plumb-core/tests/anchor_records.rs`: one test per row D1–D23 except
  D13 (D13 and D25 in T009's `related_012.rs`, D24 in T009), on in-memory corpora or T007's
  fixture, asserting the record's effect (status before and after, `unused_notlinks`,
  `notlink --prune` result) and the exact `mention_changes` (`added`, `removed`, `changed` with
  every member compared, `counts`) the row states; failing first.
- [ ] T009 [P] [US1] `crates/plumb-core/tests/mention_changes_property.rs` (SC-002, research R2
  "Exactness"): for every `ab012-*` fixture present and every unanchored heading of
  `semantic-anchor` and `ab012-titles` (once US2's fixture exists; skipped until then), the
  report of a dry-run anchor equals the diff of `mentions::everything()` before and after the
  applied plan (positions mapped, every member of every element compared); and
  `crates/plumb/tests/cli_anchor_report.rs`: text and JSON
  goldens of `plumb anchor` (created, dry run, already anchored, refused; contracts/cli.md), the
  file bytes unchanged by `--dry-run`, MCP `anchor` with `dry_run` equal to the CLI JSON (D24),
  `notlink` refusal codes through the CLI (D9–D11); and
  `crates/plumb-related/tests/related_012.rs` (created here; plumb-core cannot depend on
  plumb-related) with `d13_related_record_survives_anchor` and
  `d25_dismissed_by_containment_excludes_nothing` (`Signals.mentioned` and the listing); failing
  first.
- [ ] T010 [US1] `crates/plumb-core/src/mentions.rs`: `RecordIndex` replacing
  `MentionIndex.dismissals`, `MentionIndex::applying`, used at `statuses_doc`,
  `undefined_status` and `path_status`; `dismissed()` → `used_records()`;
  `citation_state`/`unresolved_state` containment; `status_of` → `covered_statuses`
  (research R1). `crates/plumb-core/src/notlinks.rs`: `notlink()` refusal order on
  `covered_statuses` (FR-003), `unused` and `prune` on `used_records` (FR-002). Rows D1–D13
  and D25 green.
- [ ] T011 [US1] `crates/plumb-core/src/mention_changes.rs` (new) and `pub(crate)` entry points
  in `mentions.rs` (`scan_doc`/`classify_doc` per document, inbound scan of a node set):
  `MentionChanges` (data-model.md), affected documents (including the whole-corpus case) and
  matching by list and place, any member difference a `changed` pair (research R2);
  `crates/plumb-core/src/edit/anchor.rs`: `AnchorRequest.dry_run`, `AnchorResult.{dry_run,
  mention_changes, notlinks_problems}` computed in `plan()` after validation passes.
  Rows D14–D23 green; T009's property green.
- [ ] T012 [US1] `crates/plumb/src/cli.rs` (`--dry-run`), `commands/anchor.rs` (non-strict
  `load_notlinks`, no `apply_plan` on dry run), `crates/plumb/src/mcp/tools.rs` (`dry_run`
  param, next-step text), `crates/plumb-core/src/mcp_tools.rs` (tool schema),
  `crates/plumb/src/render.rs` `anchor_lines` (count line, grouped `added:` lines, `changed:`
  and `removed:` lines; contracts/cli.md); `schemas/anchor.schema.json` regenerated. T009 green.
- [ ] T013 [US1] Existing goldens whose fixture's output moves by containment (class (a) and
  US1's class (g) lines of `guard_012.expected`, and the anchor goldens of `semantic-anchor` that gain
  `mention_changes`): updated, each diff only the records' new reach or the new member,
  checked by the reviewer; older guards whose hash moved re-blessed with the moved (fixture,
  command) pairs in the commit message; `guard_012.golden` re-blessed for the US1 lines only.
- [ ] T014 [US1] `crates/plumb-core/src/skills/discover.md` (3,943 of 9,000 characters; FR-008:
  anchoring keeps decisions, read `mention_changes`, `--dry-run` first when unsure),
  `docs/mentions.md` "Not a link" (containment, the upgrade effect).

**Checkpoint (build-review)**: T008/T009 green (D1–D25, SC-002), T001/T003 green; independent
review of the US1 diff against FR-001–FR-009 and D1–D25; US2 starts only after it passes.

---

## Phase 4: User Story 2 — heading titles cannot flood (P1)

**Goal**: spec FR-010–FR-014. **Independent test**: rows H1–H23. Starts after US1's checkpoint.

- [ ] T015 [P] [US2] Fixture `tests/fixtures/ab012-titles/` (`names = ["code", { headings = true
  }]`, heading entry `case` default `exact`; numbering `dec` with `forms` including `heading` and
  register `reg-dec`): the N = 9 documents with usable IDs, pinned: `notes/a.md`…`notes/h.md`
  (`note-a`…`note-h`) and `regs/decisions.md` (`reg-dec`), holding rows H1, H2, H4, H8, H10, H12
  and an anchored `## Scope` in `note-a` only; `expected/mentions.json` by hand; `README.md`
  locating each row and naming each variant. In-memory variants built by the tests from the
  base, N staying 9: H3 (`## Scope` anchored in `note-b`), H5 (`## SCOPE` in `note-b`, heading
  entry `case` `ignore` and `exact`), H6 (`> ## Scope` in `note-b`), H7 (`# Scope` in
  `note-b`), H9 (`drafts/x.md` without frontmatter with `## Scope`), H11 (one of H10's four
  mentioning documents without "Layout"), H13 and H14 (`quiet_names` lines, H14 also the
  `case`), H17 (`quiet_names = ["Nope"]`), H19 (`## Layout` not yet anchored), H21 and H22 (the
  `Night fares`/`Fares` carriers and text). `ab012-titles-errors/` schemas for H15, H16, H18
  (expected schema errors by hand).
- [ ] T016 [P] [US2] `crates/plumb-core/tests/heading_titles.rs`: one test per row H1–H18, H21
  and H22 (H19, H20 in T017, H23 in T017), failing first.
- [ ] T017 [P] [US2] `crates/plumb/tests/cli_heading_titles.rs`: text and JSON goldens of
  `plumb mentions` (the `Common name` and `quiet_names` lines), `plumb anchor … --dry-run` with
  `title_name` (H1, H19), narrowing by document (H20), `validate` with `quiet-name.unknown`
  (H17), exit codes of the schema errors; `crates/plumb-related/tests/related_012.rs`
  `h23_shared_title_and_quiet_name_exclude_nothing`; failing first.
- [ ] T018 [US2] `crates/plumb-core/src/mentions.rs` `name_tables`: title counts over
  `Document.headings` of usable unambiguous IDs, under the heading entry's case (research R3);
  a section carries its title only when the count is 1 (FR-010). Rows H1–H9 green.
- [ ] T019 [US2] `mentions.rs`: per-(item, value, source) counts and `common_names()` beside
  `common_terms()` (FR-011); `NameCand.quiet` and, in `best_at`'s per-length name loop, a
  length group holding a quiet value offering `Cited::Nothing` when it resolves or has a carrier
  in scope, ambiguous included (FR-012, research R4); `carried_values()`;
  `MentionsConfigView.quiet_names`; `crates/plumb-core/src/validate/names.rs` (new,
  `quiet-name.unknown`) wired in `validate/mod.rs`; `render.rs` `mentions_summary` lines;
  `schemas/mentions.schema.json` regenerated. Rows H10–H18, H20–H23 green.
- [ ] T020 [US2] `crates/plumb-core/src/edit/anchor.rs` `title_name` (FR-013) from the after
  index's count map and the report's added name mentions; `render.rs` title line;
  `schemas/anchor.schema.json` regenerated. Rows H19, H1 (anchor part), D15, D16 green; T009's
  property test now also runs the `ab012-titles` case (the skip removed).
- [ ] T021 [US2] `crates/plumb-core/src/guide.rs` `scope_and_mentions` (FR-014: the uniqueness
  sentence, quiet names listed). The 008 expectations FR-010 replaces (008 FR-031 rows H4 and
  H5), updated by hand: the two `ambiguous_names` entries `Archive rules` (`#heading`,
  `policy-archive#rules`, `policy-ledger#rules`) and `Exceptions` (`#heading`,
  `policy-ledger#exceptions-close`, `policy-ledger#exceptions-intake`) leave
  `tests/fixtures/resolution-titles/expected/ambiguous-names.json` (and row H4's outcome in
  `expected/outcomes.json` becomes `nothing`), `crates/plumb-core/tests/resolution_titles.rs`
  (`h04_…`, `h05_…`) and
  `crates/plumb/tests/snapshots/cli_resolution_titles__resolution_titles_mentions_text.snap`
  (the two `ambiguous name` lines); each change named in the commit message with FR-010. Other
  class (b) and US2's class (g)/(h) goldens of `guard_012.expected` updated and reviewed;
  `guard_012.golden` re-blessed for the US2 lines. `docs/mentions.md` "Names" (uniqueness,
  common names, `quiet_names`);
  `examples/schema/plumb.toml` (commented `names = ["code", { headings = true }]` with a
  one-line note on the title rule, and `quiet_names`); the `maintain` skill
  (`crates/plumb-core/src/skills/maintain.md`, 4,662 of 9,000 characters: `quiet_names` as the
  fix for a common name).

**Checkpoint (build-review)**: T016/T017 green (H1–H23), T009's `ab012-titles` case enabled
and green, T001/T003 green; independent review of the US2 diff against FR-010–FR-014 and
H1–H23; US3 starts only after it passes.

---

## Phase 5: User Story 3 — local key labels (P1)

**Goal**: spec FR-020–FR-025. **Independent test**: rows K1–K23. Starts after US2's checkpoint.

- [ ] T022 [P] [US3] Fixture `tests/fixtures/ab012-keys/` (numbering `dec` (`B[1-9][0-9]*`) with
  `reg-dec`, numbering `opt` with a register for K10, `notes/plan.md`, `notes/log.md`,
  `notes/options.md`, `notes/other.md`, `notes/trace.md` (K22's trace matrix) with the K-row
  blocks), `expected/mentions.json` by hand, variants for K11 and K22 (`binds`), K12/K13
  (`undefined`/`ambiguous = "finding"`), K14 (`case = "ignore"`), K16 (`scope`), K20
  (`code_spans`), K23 (`note-plan` without "see B2"), `README.md`.
- [ ] T023 [P] [US3] `crates/plumb-core/tests/local_keys.rs`: one test per row K1–K17, K19, K20,
  K22 (K18, K21 and K23 in T024), failing first.
- [ ] T024 [P] [US3] `crates/plumb/tests/cli_local_keys.rs`: `plumb mentions` text and JSON
  goldens (the `Local key` lines; contracts/cli.md), `plumb status` counts and the post-edit
  hook for `notes/plan.md` (K21), `validate` exit codes for K12/K13;
  `crates/plumb-related/tests/related_012.rs` `k18_local_label_is_no_vocabulary_citation` and
  `k23_local_label_excludes_no_pair`; failing first.
- [ ] T025 [US3] `crates/plumb-core/src/numbering.rs` `local_labels()` (research R5:
  `block_form` of `TableRow`, `ListItem`, `Heading` only; `defined_key`); unit tests for K4–K8,
  K17 in the same file.
- [ ] T026 [US3] `crates/plumb-core/src/mentions.rs`: `locals` in `MentionIndex::build` for
  documents that are a register of no numbering (`is_register`), shadowing in `resolve_key` on
  the path without a binding (FR-021, FR-022), `Scan.shadowed`, `local_keys` in `mentions()`
  (FR-023, narrowed by document); `render.rs` `Local key` lines; `schemas/mentions.schema.json`
  regenerated. Rows K1–K23 green.
- [ ] T027 [US3] `crates/plumb-core/src/guide.rs` `numbered_items` (FR-025), `docs/mentions.md`
  "Keys" (local labels, the trace-matrix trade-off, `binds` as the override); the `relate` skill
  (`crates/plumb-core/src/skills/relate.md`, 6,479 of 9,000 characters; at most about 700 added
  here): after a new or imported document, check `local_keys` in `plumb mentions`, and for a
  document that cites the register row by row (a trace matrix) bind it in the numbering's
  `binds`; class (c) and US3's class (g)/(h) goldens of `guard_012.expected` updated and
  reviewed; `guard_012.golden` re-blessed for the US3 lines; older guards re-blessed with moved
  pairs listed.

**Checkpoint (build-review)**: T023/T024 green (K1–K23), T001/T003 green; independent review of
the US3 diff against FR-020–FR-025 and K1–K23; US4 starts only after it passes.

---

## Phase 6: User Story 4 — paths: other candidates shown, markers that count (P2)

**Goal**: spec FR-030–FR-034. **Independent test**: rows PA1–PA22. Starts after US3's
checkpoint.

- [ ] T028 [P] [US4] Fixture `tests/fixtures/ab012-paths/` (`CLAUDE.md` with ID `agent-root`,
  `svc/CLAUDE.md` with `agent-svc`, `svc/guide.md` `svc-guide`, `docs/ops.md` `doc-ops` with the
  PA10–PA15 table rows, `README.md` `doc-root`, `deploy/README.md` `dep-readme` with `## Steps`
  anchored, `deploy/runbook.md` `dep-runbook`, `notes/ferry.md` `note-ferry`; variants: a
  `path_roots` corpus for PA5/PA6, `svc/svc/guide.md` added for PA8, a `reg` register with
  `entries = true` for PA14, `unresolved_paths = "finding"` for PA17, `docs/ops.md` with PA10's
  row as its only path for PA22), `expected/mentions.json` by hand, the row map in `ROWS.md`
  (excluded by `plumb.toml`; the fixture's own `README.md` is `doc-root`'s file).
- [ ] T029 [P] [US4] `crates/plumb-core/tests/path_candidates.rs`: one test per row PA1–PA19
  (PA20, PA21 in T030, PA22 in T030), failing first; `crates/plumb-core/src/parse/markdown.rs`
  unit tests pinning the source range pulldown-cmark reports for a row with cells beyond the
  header count and for a marker after the closing `|` (research R7).
- [ ] T030 [P] [US4] `crates/plumb/tests/cli_paths_012.rs`: `plumb mentions` text and JSON
  goldens (the `another reading names …` line, the `Marker … names no file` line), the
  `--review` line of PA1 with `other_candidates`, `validate` and `lock` for PA13/PA17, the
  post-edit hook for `docs/ops.md` (PA20) and `svc/guide.md` (PA21);
  `crates/plumb-related/tests/related_012.rs` `pa22_selected_suffix_match_moves_the_pair`;
  failing first.
- [ ] T031 [US4] `crates/plumb-core/src/mentions.rs` `scan_paths`: when `decide` (unchanged)
  returns `Mention(i)` with no selecting marker, the other candidates as
  `Hit.other_candidates` → `Mention.other_candidates` (sorted by path; FR-030, research R6);
  `ReviewLine.other_candidates` in `review.rs` (union over locations);
  `crates/plumb/src/render.rs` `mention_lines` and `crates/plumb/src/hook/mod.rs` mention
  entries (the `another reading names …` line). `path_resolution.rs` unchanged. Rows PA1–PA9,
  PA16, PA17, PA21 green.
- [ ] T032 [US4] `crates/plumb-core/src/parse/markdown.rs`: plumb comments after a table row's
  last emitted cell, at `End(TableRow | TableHead)`, through `inline_html` with
  `entry_place = true` and into the row block's `inline_markers` (FR-032). Rows PA13, PA14
  green (PA10, PA11 also need T033's suffix selection).
- [ ] T033 [US4] `mentions.rs` `scan_paths`: suffix selection through `suffix_hints`, selection
  before `is_unresolved` (FR-031; the `cands.is_empty()` branch and its 008 FR-011 comment);
  `Scan.block_paths`; `unused()` with `UnusedReason::NotACandidate` and `UnusedMarker.paths`;
  `mentions()` listing those in every mode, `post_edit_block` (FR-033); `render.rs` and
  `hook/mod.rs` lines; `schemas/mentions.schema.json` and the review-line docs regenerated.
  Rows PA10–PA12, PA15, PA18–PA20, PA22 green.
- [ ] T034 [US4] Every earlier expectation, golden and help text US4 changes, updated by hand,
  each change named in the commit message with the FR or row that justifies it:
  - 008 row P17 (FR-033 replaces it): `crates/plumb-core/tests/resolution_paths.rs`
    `p17_marker_naming_no_candidate_selects_nothing` (reason `not-a-candidate`, `paths`) and the
    P17 entry of `tests/fixtures/resolution-paths/expected/outcomes.json` `unused_markers`;
  - `other_candidates` on path mentions with several candidates (FR-030; e.g. 008 rows P1, P17,
    P25 of `resolution-paths`): the full-element goldens
    `crates/plumb/tests/snapshots/cli_resolution_paths__resolution_paths_mentions_all_{json,text}.snap`,
    and every other test or golden the survey's class (d)/(e) lines name (e.g.
    `crates/plumb-core/tests/path_mentions.rs`, the `cli_path_hints__followups_paths_*` and
    `cli_mentions__register_precision_path_mentions_us3` snapshots where they hold such a path);
  - help and guide text (FR-034): the `Mentions` doc comment in `crates/plumb/src/cli.rs` (the
    `--help` text: `other_candidates` and selection by a marker, also of an unresolved path) and
    `crates/plumb-core/src/guide.rs` `paths_in_sub_projects` and `file_paths` (contracts/cli.md),
    with their goldens `crates/plumb-core/tests/snapshots/path_mentions__guide_paths_in_sub_projects.snap`,
    `crates/plumb/tests/cli_resolution_unresolved.rs` ("File paths") and
    `crates/plumb/tests/agent_ready_e2e.rs` ("Paths in sub-projects");
  - class (d)/(e) and US4's class (g)/(h) goldens of `guard_012.expected`; `guard_012.golden`
    re-blessed for the US4 lines; older guards re-blessed with moved pairs listed.
  Docs: `docs/mentions.md` "Path resolution" (FR-034). The `relate` skill
  (`crates/plumb-core/src/skills/relate.md`; with T027's text at most about 1,500 characters
  added in all, staying under 9,000): a path mention's `other_candidates` and the marker that
  chooses one, `not-a-candidate` markers, writing a path with `/`, `./` or a marker.

**Checkpoint (build-review)**: T029/T030 green (PA1–PA22), T001/T003 green; independent review of
the US4 diff against FR-030–FR-034 and PA1–PA22, with the earlier expectation changes listed;
US5 starts only after it passes.

---

## Phase 7: User Story 5 — generated files (P2)

**Goal**: spec FR-040–FR-046. **Independent test**: rows G1–G19. Starts after US4's
checkpoint.

- [ ] T035 [P] [US5] Fixture `tests/fixtures/ab012-generated/` (`generated = ["api/**"]`,
  doc type `api` with `api/orders.md` (`api-orders`, `## Fields` unanchored as the spec's
  fixture states, so G3 can anchor it and G19 lists it with `anchor_command: null`; a declared
  term; frontmatter `refs` to `note-ferry`), `api/new.md` without ID, `note-ferry`, `AGENTS.md`
  in the corpus for G16), `ab012-generated-errors/` for G9–G12 (G9's anchored heading and G10's
  anchor marker live there; expected findings and schema errors, `duplicate-generated`
  included, by hand), `README.md`.
- [ ] T036 [P] [US5] `crates/plumb-core/tests/generated.rs`: one test per row G1–G15, G17, G18
  on the core entry points (`link`, `anchor::plan`, `review::apply`, `rename_id`, `new_doc`,
  `adopt`, validation, `mentions`, `draft`, `guide`), failing first.
- [ ] T037 [P] [US5] `crates/plumb/tests/cli_generated.rs`: CLI text and JSON goldens and exit
  codes for G1–G8, G11, G13, nothing written (file bytes compared), the post-edit hook (G14),
  `plumb plugin` (G16), MCP parity of `link`; `crates/plumb-related/tests/related_012.rs`
  `g19_generated_segment_has_no_anchor_command`; failing first.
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
  line); `examples/schema/plumb.toml` (a commented `generated = [...]` in `[corpus]`); the skills
  in `crates/plumb-core/src/skills/`: `onboard` (7,727 of 9,000 characters: at most about 400
  added, deciding `generated` in the draft), `maintain` (`generated`: never edit, regenerate
  from the source; with T021's text still under 9,000) and `edit` (never edit a generated file).
  Rows G17, G18 green; existing `init` and `guide` goldens updated (each diff only the new
  sentence).

**Checkpoint (build-review)**: T036/T037 green (G1–G19), T001/T003 green; independent review of
the US5 diff against FR-040–FR-046 and G1–G19; US6 starts only after it passes.

---

## Phase 8: User Story 6 — superseded items (P2)

**Goal**: spec FR-050–FR-055. **Independent test**: rows S1–S17. Starts after US5's
checkpoint.

- [ ] T041 [P] [US6] Fixture `tests/fixtures/ab012-superseded/` (`[ref_types.supersedes]
  class = "soft"`, `replaces = true`; `requires` hard, `see-also` soft; `reg-dec` with B1–B5 as
  entries, `note-old`, `note-new`, `note-ferry`, `note-quay` with the S-row references),
  `expected/{validate,impact,requirements,graph}.json` by hand, `ab012-superseded-errors/` for
  S12 and S15, an in-memory variant for S16 (the mutual soft `supersedes`, no cycle),
  `README.md`.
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
  (a `[ref_types.supersedes]` with `replaces = true`), `docs/` reference-type section (FR-055),
  the `maintain` and `edit` skills (`replaces`; a hard reference to a superseded item), each
  still under 9,000 characters.

**Checkpoint (build-review)**: T042/T043 green (S1–S17), T001/T003 green; independent review of
the US6 diff against FR-050–FR-055 and S1–S17; Polish starts only after it passes.

---

## Phase 9: Polish & cross-cutting

- [ ] T047 [P] Benchmarks (research R12): `crates/plumb-core/benches/instructions.rs`
  `anchor_2000` (increase measured and recorded), new `anchor_2000_whole` (a numbering whose
  `binds` names the address being anchored: the affected documents are the whole corpus),
  `anchor_2000_titles`, `mentions_full_local_keys`, `paths_other_candidates`,
  `validate_superseded`, with header comments; `mentions_full`, the post-edit benches,
  `validate` and `crates/plumb-related/benches` within the 3% `ir` gate against main; wall clock
  at 2,000 files in `docs/benchmarks.md` per budget class (spec FR-009, FR-062): under 200 ms
  `anchor` and `anchor --dry-run`, `notlink <from> <to>`, `impact <id>`, `requirements <id>`,
  `related <id>`, the post-edit hook; under 2 s the whole-corpus `anchor`, `notlink --prune`,
  `mentions`, `validate`, `graph`, `related --all`.
- [ ] T048 [P] `crates/plumb/tests/determinism.rs` `sweep_012` (research R13): shuffled file
  order, 1 and 8 threads, byte-identical (FR-062).
- [ ] T049 [P] `CHANGELOG.md` `## 0.1.10` (FR-061: containment and its upgrade effect, the anchor
  report and `--dry-run`, title uniqueness and the 008 rows H4/H5 it replaces, common names and
  `quiet_names`, local labels and the `binds` override for trace matrices, `other_candidates`
  (no path outcome changes), suffix and table-row markers and the 008 row P17 they move,
  `not-a-candidate`, the effect on `plumb related` per story, `generated`, `replaces`, every
  new rule, refusal, schema error and JSON member); `README.md` command rows if a
  command line changed; `docs/mentions.md`, `docs/onboarding.md`, `docs/hooks.md` read through
  once; every skill under the 9,000-character cap (R14).
- [ ] T050 Version 0.1.10 in `Cargo.toml` (`[workspace.package]`) and `Cargo.lock`; full phase
  exit gate; quickstart.md run on fixture copies; `guard_012.expected` checked: every listed
  hash moved by its story and no other; final independent review of the whole diff against every
  principle (constitution "Compliance review"); confidentiality grep empty.

---

## Dependencies

- Strictly sequential, in one worktree (`/Users/cemkalender/repos/plumb-012`, branch
  `012-ab-gaps`): Setup → Foundational → US1 → US2 → US3 → US4 → US5 → US6 → Polish. Each
  story is built, then reviewed at its checkpoint; the next starts only after that review
  passes. Inside a story, `[P]` tasks may run together.
- T001–T003 before any story change; T002's survey reviewed before T001 is blessed.
- T004 before US2 (T018) and US4 (T032 reads table rows from the same parse pass); T005 before
  T019, T038, T039, T044; T006 before T019, T038, T044.
- US1: T007–T009 (tests) → T010 → T011 → T012 → T013 → T014.
- US2: T015–T017 → T018 → T019 → T020 → T021.
- US3: T022–T024 → T025 → T026 → T027.
- US4: T028–T030 → T031 → T032 → T033 → T034.
- US5: T035–T037 → T038 → T039 → T040.
- US6: T041–T043 → T044 → T045 → T046.
- `mentions.rs`, `render.rs` and `schemas/mentions.schema.json` are shared by US1–US5: each
  story regenerates the schemas it changes on top of the previous story's state.
- T050 last.

## Parallel examples (inside one story only)

- US1: T007 ∥ T008 ∥ T009. US2: T015 ∥ T016 ∥ T017. US3: T022 ∥ T023 ∥ T024. US4: T028 ∥ T029 ∥
  T030. US5: T035 ∥ T036 ∥ T037. US6: T041 ∥ T042 ∥ T043.
- Polish: T047 ∥ T048 ∥ T049.

## Implementation strategy

US1 is the MVP: decisions survive anchoring and every anchor says what it changed, which makes
the discover loop safe. US2 and US3 (P1) remove the two largest sources of false suggestions
without adding any edge. US4–US6 (P2) close the remaining gaps: no hidden alternative path,
generated files protected, superseded rules visible. Each story stops at its build-review checkpoint; Polish,
version and CHANGELOG are reviewed with the PR.
