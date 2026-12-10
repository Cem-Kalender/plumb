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

- [X] T001 `crates/plumb/tests/guard_012.rs` and `guard_012.golden`, blessed on c1d5710 code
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
- [X] T002 Survey (research R11) on c1d5710 code, written to `crates/plumb/tests/guard_012.expected`
  by hand after a throwaway scan script (not committed) lists the candidates: per class (a)–(e),
  (g) and (h) of R11, each (fixture, command) whose output a story will change, with the story
  (US1–US4) and one line saying why (the record, title, block, path, marker, related pair or
  guide section concerned); class (f) as one comment line (no existing fixture uses
  `generated`, `quiet_names` or `replaces`). For `guard_012_paths` (T004), classes (a) and
  (d)/(e) also list each path element allowed to differ by (fixture, path, line, column), with
  the story (a status that becomes `dismissed` by containment: US1; an outcome a 012 marker rule
  changes: US4). Reviewed by the lead before T001 and T004 are blessed; each entry is re-checked
  when its story re-blesses.
- [X] T003 [P] Older guards never take in the new fixtures: `guard_006.rs`, `guard_007.rs`,
  `guard_008.rs`, `guard_010.rs` and `guard_011.rs` each skip `ab012-*` explicitly, both when
  comparing and when re-blessing; goldens unchanged, all five green.
- [X] T004 `crates/plumb/tests/guard_012_paths.rs` and `guard_012_paths.golden.json` (SC-005,
  research R11): for every fixture corpus with a `plumb.toml` (`semantic-*` and `followups-*`
  included, `ab012-*` excluded), the path elements of `plumb mentions --all --format json`
  (`entries` of kind `path`, `ambiguous_paths`, `unresolved_paths`), each with
  `other_candidates` removed and nothing else, compared whole with the golden (readable JSON per
  fixture, not hashes). The golden is produced by blessing on the unchanged tree at c1d5710
  (`PLUMB_GUARD_012_PATHS_BLESS=1`) in this phase, so it is the 0.1.9 output, before any story
  and before US4; it is never re-blessed. A difference is allowed only for an element T002 lists
  (by fixture, path, line, column) and only once its story is checked in; every other path
  element stays equal through every phase.

**Checkpoint**: T001 and T004 green on unchanged code with T002's survey reviewed; T003 green;
phase exit gate green.

---

## Phase 2: Foundational

- [X] T005 `crates/plumb-core/src/parse/mod.rs` and `parse/markdown.rs`: `Document.headings:
  Vec<HeadingTitle>` (data-model.md `HeadingTitle`: `HeadingTitle.level` 2–6, `.line`, `.start`
  the source offset, `.text` the rendered text) from the `markdown::Heading`s that
  `build_sections` already receives (top-level, level 2–6, anchored or not, source order); unit
  test that `Heading.start` equals the `range.start` of a `heading`-form definition block
  (`numbering::definitions_in`) for the same heading (research R3). No output changes; T001
  green.
- [X] T006 [P] `crates/plumb-core/src/validate/finding.rs`: `RuleCode` `QuietNameUnknown`,
  `GeneratedMarker`, `GeneratedUnknown`, `RefSuperseded`, `GeneratedFile` (refusal only, doc
  comment says so) with codes per research R10; `ALL` 51 → 56; the rules list in
  `docs/` and `schemas/validate.schema.json`/`check.schema.json` regenerated; the test that
  every `RuleCode` is documented updated.
- [X] T007 [P] `crates/plumb-core/src/schema/mod.rs`, `schema/parse.rs`: parse
  `[corpus] generated` (data-model.md `CorpusDef.generated`, + `generated_line`),
  `[mentions] quiet_names` (data-model.md `MentionsConfig.quiet_names`, + `quiet_names_line`,
  `key_line` as 011's `quiet_terms`), `[ref_types.<name>] replaces` (data-model.md
  `RefType.replaces`); schema errors per those entries (`invalid-value`,
  `quiet-names-without-names`, `duplicate-quiet-name`, `duplicate-generated`); the known-key lists of `[corpus]` (`generated`), `[mentions]`
  (`quiet_names`, in `mentions_config`'s `unknown_keys` list beside `quiet_terms`) and
  `ref_types` (`replaces`) extended. `crates/plumb-core/src/lib.rs`:
  `Corpus::is_generated` over a `GlobSet` compiled once (literal separator, as
  `scope::CompiledScope`). Unit tests for each schema error (rows H15, H16, H18, G12, S12 are
  asserted again by their stories' fixtures). Keys are parsed but unused; T001 green.

**Checkpoint**: T005–T007 green, T001/T003/T004 green; phase exit gate green; US1 may start.

---

## Phase 3: User Story 1 — anchoring keeps decisions and reports its changes (P1) 🎯 MVP

**Goal**: spec FR-001–FR-009. **Independent test**: rows D1–D26; SC-002 property.

- [X] T008 [P] [US1] Fixture `tests/fixtures/ab012-anchor/` (`plumb.toml` with `[mentions]`,
  numbering `dec` (`B[1-9][0-9]*`, as the spec's fixtures) with register `reg-dec`,
  `note-ferry` with `## Crossing` unanchored, anchored `## Fares` with unanchored
  `### Night fares`, `## Crossing` holding exactly the occurrences of D1, D3, D7 and D8,
  `### Night fares` holding one occurrence of the text `note-quay` (D4, D6; source
  `note-ferry#fares` until D4's anchor), these two the only `note-quay` texts of `note-ferry`,
  `note-quay` citing `B1` and `B2` with no reference, `note-pier`; every key citation outside
  `reg-dec` in prose, never in a defining shape (US3 would make it a local label); no
  `plumb.notlinks`: each test writes its row's records), `expected/` JSON written by hand for
  D1, D15, D19 (D15's and D19's without `title_name`: US1 does not emit it; US2's T021 adds it),
  `README.md` locating each row, excluded by `plumb.toml`; in-memory variants built by the
  tests, as the spec's fixture paragraph lists them: D9–D11 (the base without the `## Crossing`
  occurrence of `note-quay`), D12 (`entries = true`),
  D15/D16/D19/D24 (`names = [{ headings = true }]`, D16 also `code`, with `note-pier`'s
  frontmatter `code: Crossing`; `note-quay` writes "Crossing" twice; no other text of the corpus
  equals a heading title), D18 (`note-quay` declares `see-also reg-dec#rules`), D21 (a second
  unanchored `## Crossing` in `notes/ferry.md`), D22 (only `note-quay` cites `dec` keys outside
  `reg-dec`; `## Pending` with `B3`), D26 (`<!-- plumb:see-also note-quay -->` directly under
  `## Crossing`); every other row runs on the base (D23's test writes the malformed line).
- [X] T009 [P] [US1] `crates/plumb-core/tests/anchor_records.rs`: one test per row D1–D23 and
  D26 except D13 (D13 and D25 in T010's `related_012.rs`, D24 in T010), on in-memory corpora
  or T008's fixture, asserting the record's effect (status before and after,
  `unused_notlinks`, `notlink --prune` result) and the exact `mention_changes` (`added`, `removed`, `changed` with every
  member compared, `counts`) the row states; plus `sc001_anchoring_every_heading_keeps_decisions`
  (SC-001): on T008's base fixture with the distinct records of rows D1–D8 written as file lines
  (each asserted used before the first anchor), anchor every unanchored heading one by one
  (applying each plan) and assert after each that the number of dismissed occurrences and of
  records is unchanged and `plumb notlink --prune` would prune nothing; failing first.
- [X] T010 [P] [US1] `crates/plumb-core/tests/mention_changes_property.rs` (SC-002, research R2
  "Exactness"): for every unanchored heading of every `ab012-*` fixture present and of `semantic-anchor`,
  skipping headings the anchor refuses (e.g. `generated.file`, `anchor.ambiguous-heading`, a file
  without an ID) (once US2's fixture exists; skipped until then), the
  report of a dry-run anchor equals the diff of the public `mentions::mentions` with
  `MentionsRequest { targets: &[], touched: false, all: true }` (every list of `mentions --all`
  except the corpus-wide aggregates `common_terms` and `common_names`, which the report leaves
  out, spec FR-004; not the private `MentionIndex::everything()`) before and after the applied
  plan (positions mapped, every member of every element compared); and
  `crates/plumb/tests/cli_anchor_report.rs`: text and JSON
  goldens of `plumb anchor` (created, dry run, already anchored, refused; contracts/cli.md as
  at US1: no title line and no `title_name`, which T021 adds), the
  file bytes unchanged by `--dry-run`, MCP `anchor` with `dry_run` equal to the CLI JSON (D24),
  `notlink` refusal codes through the CLI (D9–D11); and
  `crates/plumb-related/tests/related_012.rs` (created here; plumb-core cannot depend on
  plumb-related) with `d13_related_record_survives_anchor` and
  `d25_dismissed_by_containment_excludes_nothing` (`Signals.mentioned` and the listing); failing
  first.
- [X] T011 [US1] `crates/plumb-core/src/mentions.rs`: `RecordIndex` replacing
  `MentionIndex.dismissals`, `MentionIndex::applying`, used at `statuses_doc`,
  `undefined_status` and `path_status`; `dismissed()` → `used_records()`;
  `citation_state`/`unresolved_state` containment; `status_of` → `covered_statuses`
  (research R1; data-model.md "Record coverage": `RecordIndex`, `used_records`).
  `crates/plumb-core/src/notlinks.rs`: `notlink()` refusal order on `covered_statuses`
  (FR-003), `unused` and `prune` on `used_records` (FR-002). Rows D3–D6, D8–D13 and D25 green,
  and the record part of D1, D2 and D7 (status, `unused_notlinks`, `--prune`); their `changed`
  part needs T012's report.
- [X] T012 [US1] `crates/plumb-core/src/mention_changes.rs` (new) and `pub(crate)` entry points
  in `mentions.rs` (`scan_doc`/`classify_doc` per document, inbound scan of a node set):
  `MentionChanges` (data-model.md), affected documents (including the whole-corpus case) and
  matching by list and place, any member difference a `changed` pair, counted in `moved` only
  when its differing members are `source` and the commands built from it (`link_command`,
  `notlink_command`; data-model.md `MentionChangeCounts`, research R2);
  `crates/plumb-core/src/edit/anchor.rs`: `AnchorRequest.dry_run` (data-model.md
  `AnchorRequest`, FR-005), `AnchorResult.{dry_run,
  mention_changes, notlinks_problems}` computed in `plan()` after validation passes
  (data-model.md `AnchorResult.dry_run`: `true` with `--dry-run`, omitted when false, `created`
  stays `false`; `AnchorResult.mention_changes`: present whenever not refused, absent on
  refusal; `AnchorResult.notlinks_problems`: omitted when empty, a malformed line sets the
  envelope's `complete: false`, exit unchanged (plan.md Complexity Tracking);
  `MentionChanges`: `added`/`removed` sorted by (`list`, the list's own order), `changed` by
  (`list`, `after`'s order), no `common_terms`/`common_names` element, `local_keys` joining in
  T027 (US3); `ambiguous_keys`'
  check outside A, research R2 step 2).
  Rows D14–D23 and D26 green (D15, D16 and D19 without `title_name`, as T008 writes them), D1,
  D2 and D7 now in full; T010's property green.
- [X] T013 [US1] `crates/plumb/src/cli.rs` (`--dry-run`), `commands/anchor.rs` (non-strict
  `load_notlinks`, no `apply_plan` on dry run), `crates/plumb/src/mcp/tools.rs` (`dry_run`
  param, next-step text), `crates/plumb-core/src/mcp_tools.rs` (tool schema),
  `crates/plumb/src/render.rs` `anchor_lines` (spec FR-006 and contracts/cli.md, same wording:
  when `dry_run` and the heading is not already anchored, the first line is `would anchor
  <address> (<path>:<line>)` (today's branch on `created` would print `already anchored:`),
  an already anchored heading keeps its 0.1.9 line, dry run or not; the count line always;
  one `added:` line per (list, mentioned item, kind, status) group of
  added occurrences and one per added element of another list; one `removed:` line per removed
  element; one `changed:` line per changed pair that is not a move (spec FR-004's `moved`);
  no title line, which T021
  adds); `schemas/anchor.schema.json` regenerated (no `title_name` yet). T010 green, D24's MCP
  golden included, all without `title_name`: the goldens of D15, D19 and D24 hold the US1
  state.
- [X] T014 [US1] Existing goldens whose fixture's output moves by containment (class (a) and US1's
  class (g) lines of `guard_012.expected`, and the anchor goldens of `semantic-anchor` that gain
  `mention_changes`): updated, each diff only the records' new reach or the new member, checked by
  the reviewer; older guards whose hash moved re-blessed with the moved (fixture, command) pairs
  in the commit message; `guard_012.golden` re-blessed for the US1 lines only.
- [X] T015 [US1] `crates/plumb-core/src/skills/discover.md` (research R14 budget: expanded body
  4,454 characters at c1d5710, at most 700 added in 012, so ≤ 5,154; FR-008: anchoring keeps
  decisions, read `mention_changes`, `--dry-run` first when unsure, a whole-document rejection
  with document addresses; US2's T022 adds the `title_name`/`quiet_names` sentence within the
  same 700), `docs/mentions.md` "Not a link" (containment, the strict exceptions of FR-002, the
  upgrade effect). Body measured before and after (`plumb skill discover | wc -m`), both numbers
  in the commit message. `crates/plumb/tests/skills_docs.rs` gains
  `relate_and_onboard_do_not_grow_in_012` (research R14: `skills::body("relate")` ≤ 8,995 and
  `skills::body("onboard")` ≤ 8,999 characters), green from here to the end.

**Checkpoint (build-review)**: T009/T010 green (D1–D26, SC-001, SC-002) with US1's code alone
(no row's expectation at this point holds `title_name` or the title line, FR-013, US2),
T001/T003/T004 green; phase exit gate green; independent review of the US1 diff against
FR-001–FR-009 and D1–D26; US2 starts only after it passes.

---

## Phase 4: User Story 2 — heading titles cannot flood (P1)

**Goal**: spec FR-010–FR-014. **Independent test**: rows H1–H24. Starts after US1's checkpoint.

- [X] T016 [P] [US2] Fixture `tests/fixtures/ab012-titles/` (`names = ["code", { headings = true
  }]`, heading entry `case` default `exact`; numbering `dec` with `forms` including `heading` and
  register `reg-dec`): the N = 9 documents with usable IDs, pinned: `notes/a.md`…`notes/h.md`
  (`note-a`…`note-h`) and `regs/decisions.md` (`reg-dec`), holding rows H1, H2, H4, H8, H10, H12
  and an anchored `## Scope` in `note-a` only; `expected/mentions.json` by hand; `README.md`
  locating each row and naming each variant, excluded by `plumb.toml`. In-memory
  variants built by the tests from the base, N staying 9: H3 (`## Scope` anchored in `note-b`), H5
  (`## SCOPE` in `note-b`, heading
  entry `case` `ignore` and `exact`), H6 (`> ## Scope` in `note-b`), H7 (`# Scope` in
  `note-b`), H9 (`drafts/x.md` without frontmatter with `## Scope`), H11 (one of H10's four
  mentioning documents without "Layout"), H13 and H14 (`quiet_names` lines, H14 also the
  `case`), H17 (`quiet_names = ["Layuot", "Nope"]`), H19 (`## Layout` not yet anchored), H20
  (one "Layout" added to `note-c`; in the base H10's four documents are `note-d`, `note-e`,
  `note-g`, `note-h` and `note-c` holds none), H21 and H22 (the `Night fares`/`Fares` carriers
  and text). Every key citation outside `reg-dec` in prose, never in a defining shape.
  `ab012-titles-errors/` schemas for H15, H16, H18 (expected schema errors by hand).
- [X] T017 [P] [US2] `crates/plumb-core/tests/heading_titles.rs`: one test per row H1–H18, H21
  and H22 (H19, H20 in T018, H23 in T018), failing first; H24 added by the rework of review
  012-us2-1 (fails on 895d909).
- [X] T018 [P] [US2] `crates/plumb/tests/cli_heading_titles.rs`: text and JSON goldens of
  `plumb mentions` (the `Common name` and `quiet_names` lines), `plumb anchor … --dry-run` with
  `title_name` (H1, H19), narrowing by document (H20), `validate` with `quiet-name.unknown`
  (H17), exit codes of the schema errors; `crates/plumb-related/tests/related_012.rs`
  `h23_shared_title_and_quiet_name_exclude_nothing`; failing first.
- [X] T019 [US2] `crates/plumb-core/src/mentions.rs` `name_tables`: title counts over
  `Document.headings` of usable unambiguous IDs, under the heading entry's case (research R3;
  data-model.md Title count);
  a section carries its title only when the count is 1 (FR-010). Rows H1–H9 green.
- [X] T020 [US2] `mentions.rs`: per-(item, value, source) counts and `common_names()` beside
  `common_terms()` (FR-011); `NameCand.quiet` and, in `best_at`'s per-length name loop, a
  length group holding a quiet value offering `Cited::Nothing` when it resolves or has a carrier
  in scope, ambiguous included (FR-012, research R4); `carried_values()`;
  `MentionsConfigView.quiet_names` (data-model.md `MentionsConfig.quiet_names`: omitted when
  empty); `common_names` (data-model.md `CommonName`: `name`, `field` (or `#heading`), `names`,
  `documents` and `mentions` corpus-wide, `scanned`; sorted by `documents` descending, then
  `name`, then `names`; omitted when empty); `crates/plumb-core/src/validate/names.rs` (new,
  `quiet-name.unknown`, data-model.md finding: suggestion by `hints::closest`, so H17's
  `Layuot` gets `Layout` and `Nope` none) wired in `validate/mod.rs`; `render.rs`
  `mentions_summary` lines; `schemas/mentions.schema.json` regenerated. Rows H10–H18, H20–H23
  green.
- [X] T021 [US2] `crates/plumb-core/src/edit/anchor.rs` `title_name` (FR-013; data-model.md
  `TitleName`: `title`, `carries_name` (count 1), `headings` (the count) always; `documents`,
  `scanned`, `common` only with `carries_name`, omitted otherwise; the member itself only with
  `{ headings = true }` on a created or dry-run new anchor) from the after index's count map,
  with D computed from the after state (documents holding an open name mention of the title
  after the write, research R4), never from the `added` list; `render.rs` title line;
  `schemas/anchor.schema.json` regenerated. `title_name` (and the title line) added by hand to
  the US1 goldens of D15, D19 and D24 (T008's `expected/` JSON, T010's CLI text and JSON and MCP
  goldens; contracts/cli.md and contracts/json.md show this state after US2). Rows H19, H1
  (anchor part), D15, D16, D19 and D24 green; T010's property test now also runs the
  `ab012-titles` case (the skip removed).
- [X] T022 [US2] `crates/plumb-core/src/guide.rs` `scope_and_mentions` (FR-014: the uniqueness
  sentence, quiet names listed). The 008 expectations FR-010 replaces (008 FR-031 rows H4 and
  H5), updated by hand: the two `ambiguous_names` entries `Archive rules` (`#heading`,
  `policy-archive#rules`, `policy-ledger#rules`) and `Exceptions` (`#heading`,
  `policy-ledger#exceptions-close`, `policy-ledger#exceptions-intake`) leave
  `tests/fixtures/resolution-titles/expected/ambiguous-names.json`, the entries of rows H4
  (`notes/overview.md:10:1`, "Archive rules") and H5 (`policies/ledger.md:8:15`, "exceptions")
  in `expected/outcomes.json` (variants `plumb` and `no-spans`: `ambiguous-name` → `nothing`),
  `crates/plumb-core/tests/resolution_titles.rs` (`h04_…`, `h05_…`) and
  `crates/plumb/tests/snapshots/cli_resolution_titles__resolution_titles_mentions_text.snap`
  (the two `ambiguous name` lines); each change named in the commit message with FR-010. Other
  class (b) and US2's class (g)/(h) goldens of `guard_012.expected` updated and reviewed;
  `guard_012.golden` re-blessed for the US2 lines. `docs/mentions.md` "Names" (uniqueness,
  common names, `quiet_names`);
  `examples/schema/plumb.toml` (commented `names = ["code", { headings = true }]` with a
  one-line note on the title rule, and `quiet_names`). Skills (research R14 budgets, expanded
  bodies measured before and after, numbers in the commit message): `maintain`
  (`crates/plumb-core/src/skills/maintain.md`, 5,173 at c1d5710, ≤ 6,973 after all of 012:
  `quiet_names` as the fix for a `common_names` entry, `quiet-name.unknown`); `discover` (within
  T015's 700: quiet a title the anchor reports `common`); `relate`, net zero (≤ 8,995): its
  `{ headings = true }` bullet states FR-010 (a title names its section only when no other
  heading has it; the clause "the mentioning document's own sections first" goes), paid for by
  tightening other text of at least equal length without losing meaning.

**Checkpoint (build-review)**: T017/T018 green (H1–H24), T010's `ab012-titles` case enabled and
green, T001/T003/T004 green; phase exit gate green; independent review of the US2 diff against
FR-010–FR-014 and H1–H24; US3 starts only after it passes.

---

## Phase 5: User Story 3 — local key labels (P1)

**Goal**: spec FR-020–FR-025. **Independent test**: rows K1–K25. Starts after US2's checkpoint.

- [X] T023 [P] [US3] Fixture `tests/fixtures/ab012-keys/` (numbering `dec` (`B[1-9][0-9]*`) with
  `reg-dec`, numbering `opt` (`O[1-9]`) with its register `notes/opts.md` (`note-opts`, K10,
  holding "- B1. …"), `notes/plan.md` (K1, K2), `notes/log.md` (K3), `notes/options.md` (K4),
  `notes/other.md` (K15, K19), `notes/trace.md` (K22's trace matrix) with the K-row blocks),
  `expected/mentions.json` by hand; in-memory variants built by the tests: K5, K6, K8 and K17
  (`notes/plan.md` without K1's "- B1." item, holding the row's block: the header row, the
  nested item, the paragraph, "- B12." with prose "B1"), K11, K22 and K25 (`binds`), K12/K13
  (`undefined`/`ambiguous = "finding"`), K14 (`case = "ignore"`, K1's item replaced by
  "- b1. …"), K16 (`scope`), K20 (`code_spans`), K23 (`note-plan` without "see B2"); K24 on
  the base; `README.md` locating each row, excluded by `plumb.toml`.
- [X] T024 [P] [US3] `crates/plumb-core/tests/local_keys.rs`: one test per row K1–K17, K19, K20,
  K22, K24, K25 (K25 added at the US3 follow-ups, build review 012-us3-1 L1; K24 through the
  `mentions` of `impact::impact` and `requirements::requirements`; K18, K21 and K23 in T025),
  failing first.
- [X] T025 [P] [US3] `crates/plumb/tests/cli_local_keys.rs`: `plumb mentions` text and JSON
  goldens (the `Local key` lines; contracts/cli.md), `plumb status` counts and the post-edit
  hook for `notes/plan.md` (K21; extended: `plumb_core::mentions::matched_ranges` on K1's
  corpus holds no range for `note-plan`'s `B1`, research R5), `validate` exit codes for K12/K13;
  `crates/plumb-related/tests/related_012.rs` `k18_local_label_is_no_vocabulary_citation` and
  `k23_local_label_excludes_no_pair`; failing first.
- [X] T026 [US3] `crates/plumb-core/src/numbering.rs` `local_labels()` (data-model.md
  `LocalLabel`; research R5:
  `block_form` of `TableRow`, `ListItem`, `Heading` only; `defined_key`); unit tests for K4–K8,
  K17 in the same file.
- [X] T027 [US3] `crates/plumb-core/src/mentions.rs`: `locals` in `MentionIndex::build` for
  documents that are a register of no numbering (`is_register`), shadowing in `resolve_key` on
  the path without a binding (FR-021, FR-022), `Scan.shadowed`, `local_keys` in `mentions()`
  (FR-023, narrowed by document; data-model.md `LocalKey`: `path`, `document`, `key` as written
  at the first defining block, that block's `line`, `numberings` sorted, `occurrences` with the
  defining ones; sorted by (`path`, `line`, `key`); narrowed by mentioning document; omitted
  when empty); `render.rs` `Local key` lines; `schemas/mentions.schema.json` regenerated;
  the anchor report's `local_keys` list (spec FR-004): in
  `crates/plumb-core/src/mention_changes.rs` the list enum gains `local_keys` and its elements
  are matched by place (`path`, `key`) (data-model.md `MentionChanges`, "Place of an element"),
  `schemas/anchor.schema.json` regenerated. Rows K1–K25 green.
- [X] T028 [US3] `crates/plumb-core/src/guide.rs` `numbered_items` (FR-025), `docs/mentions.md`
  "Keys" (local labels, the trace-matrix trade-off, `binds` as the override). Skills (research
  R14): `maintain` (within its ≤ 6,973: a document listed in `local_keys` that cites the register
  row by row, a trace matrix, is bound in the numbering's `binds`); `relate`, net zero (≤ 8,995):
  one clause in its numbering bullet (a key in a defining shape of a non-register document is its
  own label, listed in `local_keys`; `binds` makes it a citation), paid for by tightening; bodies
  measured before and after, numbers in the commit message; class (c) and US3's class (g)/(h)
  goldens of `guard_012.expected` updated and reviewed; `guard_012.golden` re-blessed for the US3
  lines; older guards re-blessed with moved pairs listed.

**Checkpoint (build-review)**: T024/T025 green (K1–K25), T010's property test green on
`ab012-keys`, T001/T003/T004 green; phase exit gate green; independent review of the US3 diff
against FR-020–FR-025 and K1–K25; US4 starts only after
it passes.

---

## Phase 6: User Story 4 — paths: other candidates shown, markers that count (P2)

**Goal**: spec FR-030–FR-034. **Independent test**: rows PA1–PA23. Starts after US3's
checkpoint.

- [X] T029 [P] [US4] Fixture `tests/fixtures/ab012-paths/` (`CLAUDE.md` with ID `agent-root`,
  `svc/CLAUDE.md` with `agent-svc`, `svc/guide.md` `svc-guide`, `docs/ops.md` `doc-ops` with the
  PA10–PA15 table rows, `README.md` `doc-root`, `deploy/README.md` `dep-readme` with `## Steps`
  anchored, `deploy/runbook.md` `dep-runbook`, `notes/ferry.md` `note-ferry`; variants: a
  `path_roots` corpus for PA5/PA6, `svc/svc/guide.md` added for PA8, a `reg` register with
  `entries = true` for PA14, `unresolved_paths = "finding"` for PA17, `docs/ops.md` with PA10's
  row as its only path for PA22), `expected/mentions.json` by hand, the row map in `ROWS.md`
  (excluded by `plumb.toml`; the fixture's own `README.md` is `doc-root`'s file).
- [X] T030 [P] [US4] `crates/plumb-core/tests/path_candidates.rs`: one test per row PA1–PA19
  and PA23 (PA20, PA21 in T031, PA22 in T031), failing first; `crates/plumb-core/src/parse/markdown.rs`
  unit tests pinning the source range pulldown-cmark reports for a row with cells beyond the
  header count and for a marker after the closing `|` (research R7).
- [X] T031 [P] [US4] `crates/plumb/tests/cli_paths_012.rs`: `plumb mentions` text and JSON
  goldens (the `another reading names …` line, the `Marker … names no file` line), the
  `--review` line of PA1 with `other_candidates`, `validate` and `lock` for PA13/PA17, the
  post-edit hook for `docs/ops.md` (PA20) and `svc/guide.md` (PA21);
  `crates/plumb-related/tests/related_012.rs` `pa22_selected_suffix_match_moves_the_pair`;
  failing first.
- [X] T032 [US4] `crates/plumb-core/src/mentions.rs` `scan_paths`: when `decide` (unchanged)
  returns `Mention(i)` with no selecting marker, the other candidates as
  `Hit.other_candidates` → `Mention.other_candidates` (FR-030, research R6; data-model.md
  `Mention.other_candidates`: `{ path, address }` per other candidate, the mentioning file
  included, sorted by `path`, omitted when empty, so always absent on other kinds, marker-selected
  and self mentions and ambiguous paths); `ReviewLine.other_candidates` in `review.rs` (union
  over the line's locations, sorted by `path`, each once, omitted when empty);
  `crates/plumb/src/render.rs` `mention_lines` and `crates/plumb/src/hook/mod.rs` mention
  entries (the `another reading names …` line). `path_resolution.rs` unchanged. Rows PA1–PA9,
  PA16, PA17, PA21 green.
- [X] T033 [US4] `crates/plumb-core/src/parse/markdown.rs`: plumb comments after a table row's
  last emitted cell, at `End(TableRow | TableHead)`, through `inline_html` with
  `entry_place = true` and into the row block's `inline_markers` (FR-032). Rows PA13, PA14
  green (PA10, PA11 also need T034's suffix selection).
- [X] T034 [US4] `mentions.rs` `scan_paths`: suffix selection through `suffix_hints`, selection
  before `is_unresolved` (FR-031; data-model.md Marker selection; the `cands.is_empty()` branch
  and its 008 FR-011 comment);
  `Scan.block_paths`; `unused()` with `UnusedReason::NotACandidate` and `UnusedMarker.paths`
  (data-model.md `UnusedReason::NotACandidate`: serialized `not-a-candidate`, listed in every
  listing mode while other reasons stay `--all` only; data-model.md `UnusedMarker.paths`:
  `[{ text, candidates }]` per path occurrence of the block, candidates' paths sorted, omitted
  when empty, so absent for every other reason); `mentions()` listing those in every mode,
  `post_edit_block` (FR-033); `render.rs` and
  `hook/mod.rs` lines; `schemas/mentions.schema.json` and the review-line docs regenerated.
  Rows PA10–PA12, PA15, PA18–PA20, PA22 green.
- [X] T035 [US4] Every earlier expectation, golden and help text US4 changes, updated by hand,
  each change named in the commit message with the FR or row that justifies it:
  - 008 rows P17 and U10 (FR-033 replaces them): `crates/plumb-core/tests/resolution_paths.rs`
    `p17_marker_naming_no_candidate_selects_nothing` (reason `not-a-candidate`, `paths`
    [{`docs/decisions.md`, its candidates' paths}]) and
    `crates/plumb-core/tests/resolution_unresolved.rs` `u10_marker_never_rescues_an_unresolved_path`
    (the path stays unresolved; the marker at `docs/missing.md:19` reason `not-a-candidate`,
    `paths` [{`docs/retired.md`, []}]), and the P17 and U10 entries of
    `tests/fixtures/resolution-paths/expected/outcomes.json` `unused_markers`;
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
  Docs: `docs/mentions.md` "Path resolution" (FR-034: `other_candidates`, suffix and
  table-row markers, `not-a-candidate`). Skills (research R14, bodies measured before and after,
  numbers in the commit message): `edit` (7,290 at c1d5710, ≤ 8,190 after all of 012: when
  writing a path, a path mention's `other_candidates` and how to choose: `/`, `./`, or a mention
  marker naming the meant file; a `not-a-candidate` marker names no file its paths can name);
  `relate`, net zero (≤ 8,995): its ambiguous-paths paragraph also names `other_candidates` and
  a marker naming the meant file, paid for by tightening.

**Checkpoint (build-review)**: T030/T031 green (PA1–PA23), T001/T003/T004 green (T004: only the
US4 elements T002 lists differ); phase exit gate green; independent review of the US4 diff against
FR-030–FR-034 and PA1–PA23, with the earlier expectation changes listed; US5 starts only after it
passes.

---

## Phase 7: User Story 5 — generated files (P2)

**Goal**: spec FR-040–FR-046. **Independent test**: rows G1–G20. Starts after US4's
checkpoint.

- [X] T036 [P] [US5] Fixture `tests/fixtures/ab012-generated/` with exactly the spec's base
  files: `plumb.toml` (`generated = ["api/**"]`, doc types `api` and `note`, `[mentions]
  addresses` and `terms`, `[terms] field = "defines"`, `see-also`), `api/orders.md`
  (`api-orders`, `defines: [order line]`, no `refs`, `## Fields` unanchored so G3 can anchor it
  and G19 lists it with no `anchor_command` member (`None`) and no anchor hint, text naming
  `note-ferry`
  with no reference, so
  G4 and G13 have an unlinked mention), `notes/ferry.md` (`note-ferry`, text "order line"); the G19 variant (`notes/quay.md`) is in memory, in T038, not on disk;
  `README.md` (excluded); the base validates with exit 0. In-memory variants built by the
  tests: G5 (`refs` with `see-also: [note-ferry]` in `api-orders`), G8 (`api/new.md` without
  frontmatter), G16 (`AGENTS.md` with an ID in the corpus, `generated = ["api/**", "AGENTS.md"]`,
  `**/.*/**` in `[corpus] exclude`; run with `plumb plugin --host codex`, whose bundle writes
  plumb's block into `AGENTS.md`);
  `ab012-generated-errors/` for G9–G12, one subdirectory per case as the spec's fixture
  paragraph names them: `markers/` (G9's anchored heading with its reference marker and G10's
  anchor marker), `unknown-glob/` (G11), `not-a-list/`, `empty-entry/`, `bad-glob/`,
  `duplicate/` (G12); expected findings and schema errors, `duplicate-generated` included, by
  hand.
- [X] T037 [P] [US5] `crates/plumb-core/tests/generated.rs`: one test per row G1–G13, G15,
  G17, G18 (G14, G16, G19, G20 in T038) on the core entry points (`link`, `anchor::plan`,
  `review::apply`, `rename_id`, `new_doc`, `adopt`, validation, `mentions`, `draft`, `guide`),
  failing first.
- [X] T038 [P] [US5] `crates/plumb/tests/cli_generated.rs`: CLI text and JSON goldens and exit
  codes for G1–G8, G11, G13, nothing written (file bytes compared), the post-edit hook (G14),
  `plumb plugin` (G16), `plumb guide --out api/orders.md` refused and `plumb view --out
  api/orders.md` refused as before (G20, file bytes compared), MCP parity of `link`;
  `crates/plumb-related/tests/related_012.rs` `g19_generated_segment_has_no_anchor_command`
  (`generated: true`, no `anchor_command` member (`None`), no `anchor_name_required` member, no
  `anchor_hint`); in `cli_generated.rs` for G19 a JSON assertion of `plumb sections api-orders
  --format json` (the `## Fields` segment with `generated: true` and no `anchor_command` or
  `anchor_name_required` member) and a text assertion of `plumb related note-quay` on the G19 variant (in
  memory: `notes/quay.md`, `note-quay`, sharing `## Fields`' rare words, no mention to or from
  `api-orders`; the test asserts the segment is listed), with no `anchor:`
  line for it (`plumb sections` text prints no `anchor:` line for any segment);
  failing first.
- [X] T039 [US5] `crates/plumb-core/src/edit/mod.rs` `generated_refusal`; calls in
  `edit/link.rs`, `edit/rename.rs` (every generated file in `related`), `edit/new.rs`,
  `edit/anchor.rs` (`AnchorRefusal` rule `generated.file`), `edit/adopt.rs` (`Skipped` reason
  `generated`; data-model.md `AdoptResult.skipped[].reason`: the new value `generated`, checked
  before the other skip reasons); `review.rs` `apply`: its own explicit guard, since `apply` does
  not call `edit::link::link` but `syntax_checks`, `source_document` and `text_edit`: a line
  whose source document's file is generated is refused before `text_edit` with
  `link_refusal(n, …)`, `review.link-refused` with rule `generated.file` (data-model.md refusal
  `generated.file`), nothing written; `crates/plumb/src/commands/plugin.rs` corpus batch
  refusal; `crates/plumb/src/commands/guide.rs`: a target that is a corpus file matching
  `generated` (schema globs only, no corpus read) refused before `write_guide`, exit 1,
  `GuideResult.refused` (data-model.md: present only when refused), `--check` unchanged
  (FR-042). Rows G1–G8, G16, G20 green.
- [X] T040 [US5] `crates/plumb-core/src/validate/markers.rs` `generated.marker`,
  `validate/generated.rs` (new) `generated.unknown` (FR-043, FR-044; data-model.md "Findings
  `generated.marker`, `generated.unknown`": `generated.marker` at the marker's line, `value` the
  marker as written; `generated.unknown` at `plumb.toml` on `generated_line`, `value` the glob); `Mention.generated`
  in `MentionIndex::mention` (data-model.md `Mention.generated`: `true` when the mentioning
  item is in a generated file, omitted when false), `ReviewLine.generated` (same), `render.rs`
  tail, `hook/mod.rs` generated line (FR-045); `crates/plumb-related/src/segments.rs`
  `Segment.generated`, `anchor_command`, `anchor_name_required` and `anchor_hint` (data-model.md
  "Flags": `generated` omitted when false; then `anchor_command` `None` (no member),
  `anchor_name_required` `false`, `anchor_hint` `None`, so no `anchor:` text line in `plumb
  related`, even for an unanchored heading; FR-045, replacing 010 FR-035 there);
  `crates/plumb-related/src/rank.rs` `Candidate.generated` (bool, `#[serde(default,
  skip_serializing_if = "std::ops::Not::not")]`, so omitted when false), set from
  `Segment.generated` in `Candidate::of`, so `plumb related` entries and `plumb sections`
  segments carry it; schemas regenerated (`mentions`, `related`, `sections`, `adopt`, `guide`,
  refusal enums). Rows G9–G15, G19
  green.
- [X] T041 [US5] `crates/plumb-core/src/draft.rs` `CORPUS_Q` (FR-046); `guide.rs`: a new
  `## Generated files` section directly after `## What plumb's results cover` (written in
  `scope_and_mentions`, before `## Unlinked mentions`), printed only when `[corpus] generated`
  is set: the globs and never to edit such files (G18; the other sections and their order
  unchanged); `docs/onboarding.md` (deciding `generated`), `docs/hooks.md` (the redirect
  line); `examples/schema/plumb.toml` (a commented `generated = [...]` in `[corpus]`); the skills
  in `crates/plumb-core/src/skills/` (research R14 budgets on the expanded bodies, measured
  before and after, numbers in the commit message): `onboard` net zero (8,999 at c1d5710, stays
  ≤ 8,999; preferably unchanged, since the `[corpus]` draft question itself names `generated`,
  FR-046; any sentence paid for by cutting or tightening at least as much), `maintain` (within
  ≤ 6,973: `generated` declared as globs, `generated.marker`/`generated.unknown`, a
  `generated.file` refusal means change the source and regenerate, rename after regenerating)
  and `edit` (within ≤ 8,190: never edit a generated file; the hook's generated line).
  Rows G17, G18 green; existing `init` and `guide` goldens updated (each diff only the new
  sentence).

**Checkpoint (build-review)**: T037/T038 green (G1–G20), T001/T003/T004 green; phase exit gate
green; independent review of the US5 diff against FR-040–FR-046 and G1–G20; US6 starts only after
it passes.

---

## Phase 8: User Story 6 — superseded items (P2)

**Goal**: spec FR-050–FR-055. **Independent test**: rows S1–S19 (S18, S19 added at US6). Starts after US5's
checkpoint.

- [X] T042 [P] [US6] Fixture `tests/fixtures/ab012-superseded/` (`[ref_types.supersedes]
  class = "soft"`, `replaces = true`; `requires` hard, `see-also` soft; `reg-dec` with B1–B5 as
  entries, `note-old` with an anchored `## Scope` (`note-old#scope`, S5), `note-new`,
  `note-ferry`, `note-quay` with the S-row references),
  `expected/{validate,impact,requirements,graph}.json` by hand, `ab012-superseded-errors/` for
  S12 and S15, in-memory variants: the S5 variant (`note-new` declares `supersedes` `note-old`)
  for S5 and S8, S7's hard `supersedes`, S10, S11 and S16 (the mutual soft `supersedes`, no
  cycle), `README.md` locating each row and naming each variant, excluded by `plumb.toml`.
- [X] T043 [P] [US6] `crates/plumb-core/tests/superseded.rs`: one test per row S1–S16, S18, S19
  (S17 in T044), failing first.
- [X] T044 [P] [US6] `crates/plumb/tests/cli_superseded.rs`: `validate`, `impact`,
  `requirements` and `graph` text and JSON goldens (the `(superseded by …)` suffix), the
  post-edit hook for `notes/ferry.md` (S17), S13 by running the guarded commands on the fixture
  with `replaces` removed and asserting no `superseded_by` member; failing first.
- [X] T045 [US6] `crates/plumb-core/src/superseded.rs` (new, `Superseded::build`, `of`;
  data-model.md `Superseded`) and `validate/superseded.rs` (new, `ref.superseded` with FR-052's
  exemptions; data-model.md "Finding `ref.superseded`": at `EdgeKind::Ref.loc`, `value` the
  target address, `message` naming every replacement, `suggestion` the first replacement,
  error) wired in `validate/mod.rs`. Rows S1, S5–S12, S15, S16 green.
- [X] T046 [US6] `superseded_by` on `ImpactEntry`/`ImpactResult` (`impact.rs`),
  `RequirementEntry` (`output.rs`) and `RequirementsResult` (`requirements.rs`), `ExportNode`
  (`export.rs`) (data-model.md `superseded_by`: addresses, the union over the node and its
  containers, sorted, each once, omitted when empty, so S13's schema without `replaces` shows
  no member); `render.rs` `entry_line`/`requirement_line` suffix (used by the hook);
  schemas regenerated (`impact`, `requirements`, `graph`). Rows S2–S4, S13, S14, S17 green.
- [X] T047 [US6] `guide.rs` `ref_type` (the replacing role named), `examples/schema/plumb.toml`
  (a `[ref_types.supersedes]` with `replaces = true`), `docs/` reference-type section (FR-055;
  no such page existed: `docs/reference-types.md` added at review 012-us6-1, linked from README),
  the `maintain` and `edit` skills (`replaces`; a hard reference to a superseded item:
  `ref.superseded`, point it to a replacement), within research R14's budgets (`maintain`
  ≤ 6,973, `edit` ≤ 8,190 after all of 012), bodies measured before and after, numbers in the
  commit message.

**Checkpoint (build-review)**: T043/T044 green (S1–S19), T001/T003/T004 green; phase exit gate
green; independent review of the US6 diff against FR-050–FR-055 and S1–S19; Polish starts only
after it passes.

---

## Phase 9: Polish & cross-cutting

- [X] T048 [P] (Superseded 2026-12-09 by the slim merge gate of PR #14: of the cases below only
  the gate's `anchor` case remains, at 200 files; the rest were dropped and their paths are
  measured by wall clock in docs/benchmarks.md.) Benchmarks (research R12): `crates/plumb-core/benches/instructions.rs`, each
  bench's header comment naming its class and, for `anchor`, its |A| (asserted once in setup;
  spec FR-009's boundary: single-file while A holds at most 10% of the documents, 200 at
  2,000):
  - single-file class, wall clock under 200 ms: `anchor_2000` (a small A; increase measured
    and recorded), new `anchor_2000_titles` (`{ headings = true }`, a title 199 other documents
    mention, A = 200, the bound);
  - corpus class, wall clock under 2 s: new `anchor_2000_whole` (a numbering whose `binds`
    names the address being anchored: A is the whole corpus, spec FR-009 (a)) and, next to it,
    new `anchor_2000_hub` (anchoring a heading of a document that every document mentions: the
    whole corpus through the inbound scan, FR-009 (b)), `mentions_full_local_keys`,
    `paths_other_candidates`, `validate_superseded`;
  - `mentions_full`, the post-edit benches, `validate` and `crates/plumb-related/benches`
    within the 3% `ir` gate against main.
  Wall clock at 2,000 files in `docs/benchmarks.md` for every command of spec FR-062, each in
  its class: under 200 ms `anchor` and `anchor --dry-run` with A at most 10% of the documents
  (`anchor_2000` and `anchor_2000_titles` recorded separately), `notlink <from> <to>`, `link`,
  `new`, `impact <id>`, `requirements <id>`, `related <id>`, the post-edit hook; under 2 s
  `anchor` with A above 10%, both whole-corpus cases (`anchor_2000_whole` and
  `anchor_2000_hub` recorded separately), `rename-id`, `adopt`, `plugin`, `guide`, `init`,
  `notlink --prune`, `mentions` (listing, `--all`, `--review`, `--apply` with the durable flush
  excluded as 006 FR-063 decided), `validate`, `check`, `status`, `lock`, `graph`, `sections`,
  `related --all`, the stop hook, `view` (unchanged from 004 FR-035).
- [X] T049 [P] `crates/plumb/tests/determinism.rs` `sweep_012` (research R13): shuffled file
  order, 1 and 8 threads, byte-identical (FR-062).
- [X] T050 [P] `CHANGELOG.md` `## 0.1.10` (FR-061: containment and its upgrade effect, the anchor
  report and `--dry-run`, title uniqueness and the 008 rows H4/H5 it replaces, common names and
  `quiet_names`, local labels and the `binds` override for trace matrices, `other_candidates`
  (no path outcome changes), suffix and table-row markers, `not-a-candidate` and the 008 rows
  P17 and U10 it moves, `guide` refusing a generated target, the effect on
  `plumb related` per story, `generated`, `replaces`, every
  new rule, refusal, schema error and JSON member); `README.md` command rows if a
  command line changed; `docs/mentions.md`, `docs/onboarding.md`, `docs/hooks.md` read through
  once; every skill's expanded body (`skills::body()`, `plumb skill <name>`) within its R14
  budget, `relate` ≤ 8,995 and `onboard` ≤ 8,999 (net zero), every body under 9,000;
  `relate_and_onboard_do_not_grow_in_012` (T015) green.
- [X] T051 Version 0.1.10 in `Cargo.toml` (`[workspace.package]`) and `Cargo.lock`; full phase
  exit gate; quickstart.md run on fixture copies; `guard_012.expected` checked: every listed
  hash moved by its story and no other; `guard_012_paths` green with only its listed elements
  differing; final independent review of the whole diff against every
  principle (constitution "Compliance review"); confidentiality grep empty.

---

## Dependencies

- Strictly sequential, in one worktree (`/Users/cemkalender/repos/plumb-012`, branch
  `012-ab-gaps`): Setup → Foundational → US1 → US2 → US3 → US4 → US5 → US6 → Polish. Each
  story is built, then reviewed at its checkpoint; the next starts only after that review
  passes. Inside a story, `[P]` tasks may run together.
- T001–T004 before any story change; T002's survey reviewed before T001 and T004 are blessed.
- T005 before US2 (T019) and US4 (T033 reads table rows from the same parse pass); T006 before
  T020, T039, T040, T045; T007 before T020, T039, T045.
- US1: T008–T010 (tests) → T011 → T012 → T013 → T014 → T015.
- US2: T016–T018 → T019 → T020 → T021 → T022.
- US3: T023–T025 → T026 → T027 → T028.
- US4: T029–T031 → T032 → T033 → T034 → T035.
- US5: T036–T038 → T039 → T040 → T041.
- US6: T042–T044 → T045 → T046 → T047.
- `mentions.rs`, `render.rs` and `schemas/mentions.schema.json` are shared by US1–US5: each
  story regenerates the schemas it changes on top of the previous story's state.
- T051 last.

## Parallel examples (inside one story only)

- US1: T008 ∥ T009 ∥ T010. US2: T016 ∥ T017 ∥ T018. US3: T023 ∥ T024 ∥ T025. US4: T029 ∥ T030 ∥
  T031. US5: T036 ∥ T037 ∥ T038. US6: T042 ∥ T043 ∥ T044.
- Polish: T048 ∥ T049 ∥ T050.

## Implementation strategy

US1 is the MVP: decisions survive anchoring and every anchor says what it changed, which makes
the discover loop safe. US2 and US3 (P1) remove the two largest sources of false suggestions
without adding any edge. US4–US6 (P2) close the remaining gaps: no hidden alternative path,
generated files protected, superseded rules visible. Each story stops at its build-review checkpoint; Polish,
version and CHANGELOG are reviewed with the PR.
