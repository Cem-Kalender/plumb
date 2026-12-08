---

description: "Task list for 011: 0.1.9 follow-ups"
---

# Tasks: 0.1.9 follow-ups

**Input**: `specs/011-followups/` (spec, plan, research, data-model, contracts, quickstart).
Conventions of 001–010 apply. Base: main at ca017e0 (0.1.8).

**Tests**: mandatory and first in every story (Principle VII); they fail before implementation.
Expectations are hand-written from the spec tables and contracts, never generated from the
implementation. Each story has one core test file with one test per row of its table, named
after the row (`r07_…` done, `p03b_…`, `t11_…`); US3 row T18 has its test in plumb-related
(T018), since plumb-core cannot depend on that crate, and row T19 (the rendered setting line)
in `crates/plumb/tests/cli_common_terms.rs` (T019), where the text rendering lives.

**One rule per concern**: each story implements the one rule its FRs state (research R2, R4,
R5); no special case for a fixture, a file name or a term. A review finding that a row fails is
fixed in the rule, never by a per-row branch.

**Phase exit gate**: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p plumb-core --features json-schema`, `cargo
bench --workspace --no-run`.

**Fixtures are synthetic**: invented names only (`Eis.md`, `Glas.md`, `Ledger`, `Batch`, the
010 river domain); run the lead's confidentiality grep before every commit.

## Format: `[ID] [P?] [Story] Description`

**[P]**: parallel-safe (different files, no dependency on an incomplete task).

---

## Phase 1: Setup

- [X] T001 `crates/plumb/tests/guard_011.rs` and `guard_011.golden`, blessed on the US1 head
  (`PLUMB_GUARD_011_BLESS=1`, harness as `guard_010`): for every fixture corpus with a
  `plumb.toml` (`semantic-*` and `followups-*` excluded) the JSON output and exit code of
  `validate`, `check`, `graph`, `lock` (temporary copy), `stale`, `status`, `coverage`,
  `mentions --all`, `guide`, and every host's post-edit and stop hook output, as FNV-1a hashes
  with the version normalized, after removing the advisory output 011 adds (research R7): JSON
  members `matches` and `hint` of every unresolved path, the `suggestion` of every
  `path.unresolved` finding (strict mode takes `hint`; no guarded corpus is strict today) and
  `common_terms`; text: the `; closest: …` tail and `matches:` line of unresolved paths, a
  `path.unresolved` finding's suggestion, the `Common term …` lines and the two setting lines
  (`… under [mentions]:` and `quiet_terms = [...]`). Green through every later phase without
  re-blessing.
- [X] T002 [P] Older guards never take in the new fixtures (research R7): `guard_006.rs`,
  `guard_007.rs`, `guard_008.rs` and `guard_010.rs` each skip `followups-*` explicitly, both when
  comparing and when re-blessing (a re-bless re-enumerates every fixture), so a later re-bless
  (T015, T026) cannot pull `followups-*` into an older golden; goldens unchanged, all four green.

**Checkpoint**: T001 green on unchanged code; T002 green.

---

## Phase 2: Foundational

None: US2 and US3 touch disjoint functions of `crates/plumb-core/src/mentions.rs` and need no
shared new code (plan.md "What US2 and US3 share").

---

## Phase 3: User Story 1 — `related` lists only relations the text does not state (P1) 🎯 MVP

**Goal**: spec FR-001–FR-006. **Independent test**: rows R1–R13 and the 010 gold floors.
Built and reviewed (d5fb454, 24a8b48); T008 is the review follow-up.

- [X] T003 [P] [US1] `crates/plumb-related/tests/related_mentions.rs`: one test per row R1–R13 on
  small in-memory corpora, written before the implementation (9 of 13 failed on 0.1.8),
  asserting data-model.md `Excluded.mentioned` and the absent `mention` family (24a8b48).
- [X] T004 [US1] `crates/plumb-related/src/signals.rs`: `unlinked` and `marked` mentions pair
  their ends for exclusion as references do (FR-001); `dismissed` mentions are not given to
  `Signals::build` (FR-002); the `mention` family removed (d5fb454).
- [X] T005 [US1] `crates/plumb-related/src/rank.rs` (exclusion predicate with mentions, counting
  order linked → notlinked → mentioned, fusion over four families; data-model.md
  `Excluded.mentioned`), `crates/plumb/src/commands/related.rs`, `cli.rs`, the text footer,
  `crates/plumb-core/src/mcp_tools.rs`, `schemas/related.schema.json` regenerated (FR-001,
  FR-003; d5fb454).
- [X] T006 [US1] `crates/plumb-core/src/skills/discover.md` (decide `mentions` first;
  `excluded.mentioned`), `crates/plumb/tests/skills_docs.rs`, `README.md` (FR-004; d5fb454).
- [X] T007 [US1] 010 tests and hand-written expectations updated where FR-001–FR-003 require
  (`crates/plumb-related/tests/related.rs`, `tests/fixtures/semantic-related/expected/
  related(-all).json` and `README.md`, `crates/plumb/tests/cli_related.rs`), gold floors
  (`crates/plumb/tests/semantic_eval.rs`) and `docs/semantic-linking.md` (FR-005),
  `specs/011-followups/contracts/json.md` (d5fb454).
- [X] T008 [P] [US1] Review follow-up (research R1), tests first:
  - F1: in `crates/plumb-related/tests/related.rs`, `evidence_lands_on_the_smallest_segment`
    keeps its note-ferry assertions (Pending not listed; `excluded` = (0, 0, 1)) and gains,
    on an in-memory copy of the fixture (`corpus()` plus inserted and changed files, so
    `expected/*.json` and the CLI goldens stay as they are): a line
    `<!-- plumb:see-also <target> -->` inside `### Pending` of `notes/decisions.md` and a
    third note `notes/dredge.md` (`note-dredge`) declaring a reference to the same target
    and no text naming note-decisions or `D3`; for subject `note-dredge` the Pending segment
    (`unanchored(&r, "notes/decisions.md", 17)`, `within` = `note-decisions#log`) is listed
    with `neighbourhood` naming the target and `by_address(&r, "note-decisions#log")` is
    `None`. Plus the defining side: `plumb sections` of note-decisions has key `D3` in the
    Pending segment's `signals` and not in the Log segment's. Fail-first check: the
    assertion fails when evidence is moved to the node's segment (state how it was checked
    in the commit message). The review's literal suggestion (a third note citing `D3`)
    cannot reach Pending: that citation is an open mention of `#log` and excludes both
    segments (research R1).
  - Nits: `crates/plumb-core/src/skills/discover.md` line 21: "counts the candidates with
    evidence such a mention kept out" (contracts/json.md wording), body still under the
    9,000-character cap (`shipped_bodies_stay_under_the_text_cap`); rewrap to ≤ 100 columns
    the doc comment at `crates/plumb-related/src/rank.rs:302` and the `PLUMB_EVAL_EMBEDDINGS`
    sentence at `docs/semantic-linking.md:161`. No version or CHANGELOG change here (T029,
    T030).

**Checkpoint (build-review)**: T008 reviewed on its own (small diff); US1 was reviewed at
d5fb454/24a8b48.

---

## Phase 4: User Story 2 — suffix hint for unresolved paths (P1)

**Goal**: spec FR-010–FR-013. **Independent test**: rows P1–P17 (P3b, P3c); a 0.1.8 agent
corpus with bare file names gets hints.

- [X] T009 [P] [US2] Fixture `tests/fixtures/followups-paths/` (`plumb.toml` with `[mentions]`,
  `include = ["**/*.md"]`; distinct invented file names per row: one file named once for P1,
  two same-named files for P3, four for P3b, one near-miss name for P9, a not-a-link record in
  `plumb.notlinks` for P11), `expected/mentions.json` written by hand, `README.md` locating
  each row.
- [X] T010 [P] [US2] `crates/plumb-core/tests/unresolved_hints.rs`: one test per row on
  in-memory corpora, named after the row (`p01_bare_file_name_names_one_file`,
  `p02_partial_path`, `p03_two_matches_listed_beside_the_0_1_8_hint`,
  `p03b_more_than_three_matches_no_list`,
  `p03c_partial_path_matches_exclude_the_mentioning_file`, `p04_components_not_characters`,
  `p05_leading_dotdot_dropped`, `p06_leading_dot_dropped`, `p07_case_sensitive`,
  `p08_partial_path_only_the_mentioning_file_ends_with_it`, `p09_edit_distance_unchanged`,
  `p10_fragment_dropped`, `p11_dismissed_keeps_its_hint`, `p12_written_from_the_root`,
  `p13_dot_component_dropped`,
  `p14_strict_two_matches_suggests_the_0_1_8_hint`, `p15_percent_decoded`,
  `p16_inner_dotdot_resolved_as_a_reading`, `p17_edit_distance_hint_may_name_the_mentioning_file`), each writing the
  path from the file the row names (default `notes/index.md`) and first asserting that the
  path is unresolved (P3c, P8, P16: no reading names a file), then data-model.md
  `UnresolvedPath.hint` (P3, P14: the edit-distance hint `a/Eis.md` beside `matches`),
  `UnresolvedPath.matches` and that `status` and the counts equal the hand-written expected
  status and counts (the hints change neither);
  plus `strict_suggestion_is_the_hint` (spec FR-011, research R2: under `unresolved_paths =
  "finding"`, for one match, 2–3 matches, none and more than 3, the finding's `suggestion`
  equals the path's default-mode `hint`; with 2–3 or none it equals 0.1.8's; `matches` not
  in the finding; which findings exist, rule, value, status and exit code unchanged); failing
  first.
- [X] T011 [US2] `crates/plumb/tests/cli_path_hints.rs` on T009 (written in parallel with T009
  and T010, but runs only after T009's fixture exists, so not [P]): text and JSON goldens of
  `plumb mentions` and `--all` (contracts/cli.md: the `matches:` line); the `result` of
  `plumb --format json mentions` on `followups-paths` equals `expected/mentions.json`, both
  parsed as JSON and compared structurally (serde_json `Value` equality, as
  `expected_lists_match_the_hand_written_file` in plumb-related's `related.rs` does), so the
  hand-written file, not a snapshot, is the oracle (Principle VII); the post-edit hook
  block of a host for the file with P3 (the `matches:` line before `or not a link:`), MCP
  `mentions` equal to the CLI JSON, `validate` exit code and `graph` bytes equal before and
  after a `plumb mentions` run on the fixture (FR-011); failing first.
- [ ] T012 [US2] `crates/plumb-core/src/hints.rs`: `SuffixIndex` (data-model.md
  `SuffixIndex.by_name`; operation `matches`, research R2 steps 2–3) with unit tests in the same
  file: the normalisation of `path_resolution::normalize_segments` (spec FR-010): the empty
  component of a leading `/` and `.` components anywhere dropped (`/x/./Eis.md` → `x/Eis.md`); an
  inner `..` removes the component before it (`x/../Eis.md` → `Eis.md`, `a/x/../Eis.md` →
  `a/Eis.md`); a `..` with nothing before it dropped where `normalize_segments` returns `None`
  (`../Eis.md`, `./../Eis.md` and `x/../../Eis.md` → `Eis.md`); whole-component compare, exclusion
  of the mentioning path (suffix matches only), sorted output. No test for undecodable text: an
  unresolved path always decodes (spec FR-011, research R2 step 1), and `unresolved_path` keeps the
  `decoded` `None` branch only as a defensive no-hint.
- [ ] T013 [US2] `crates/plumb-core/src/mentions.rs`: a `suffix_hints:
  OnceLock<hints::SuffixIndex>` next to `path_hints` in `MentionIndex`, built from
  `corpus_files` at the first hint (FR-013); `MentionIndex::unresolved_path` applies research
  R2 step 4 and data-model.md `UnresolvedPath.hint` (one match → `hint`; otherwise `hint` =
  the `NearIndex` hint or none, and with 2–3 matches also `matches`);
  `UnresolvedPath.matches` (data-model.md `UnresolvedPath.matches`, `skip_serializing_if`
  empty) with its doc comment, and `UnresolvedPath.hint`'s doc comment updated.
  `crates/plumb-core/src/validate/paths.rs` unchanged: the strict finding already takes
  `hint` as its `suggestion`; covered by `strict_suggestion_is_the_hint` (T010) (FR-010,
  FR-011, row P14).
- [ ] T014 [US2] `crates/plumb/src/render.rs` `unresolved_path_line` (the `  matches: …` line,
  contracts/cli.md) and every caller that prints it; `crates/plumb/src/hook/mod.rs`
  unresolved-paths block (the same line before `or not a link:`); `schemas/mentions.schema.json`
  regenerated via `cargo test -p plumb-core --features json-schema` (FR-012).
- [ ] T015 [US2] Existing goldens whose fixture now gets a suffix hint or `matches` (e.g.
  `crates/plumb/tests/snapshots/cli_resolution_paths__*`, `cli_resolution_unresolved.rs`
  expectations, host `expected/post_edit_*.out`): updated, each diff only the hint or the
  `matches` line, checked by the reviewer; T001 green unchanged; an older guard whose hash moved
  is re-blessed with the moved (fixture, command) pairs listed in the commit message (research
  R7).
- [ ] T016 [US2] `docs/mentions.md` "Missing files": the suffix rule (whole components after
  the lexical normalisation a reading gets: leading `/` and `.` components dropped, an inner `..`
  resolved, a `..` with nothing before it dropped; the mentioning file excluded from suffix
  matches only, the edit-distance hint unchanged; at most 3),
  `matches` beside the hint in JSON and text, the strict finding's suggestion (always the hint,
  FR-011), rows for a bare file name and two matches in the outcome table.

**Checkpoint (build-review)**: T010/T011 green, T001/T002 green; independent review of the US2
diff against FR-010–FR-013 and P1–P17; merge into the feature branch only after it passes.

---

## Phase 5: User Story 3 — common terms and `quiet_terms` (P2)

**Goal**: spec FR-020–FR-024. **Independent test**: rows T1–T23.

- [ ] T017 [P] [US3] Fixtures (data-model.md "Gold and fixtures"): `tests/fixtures/
  followups-terms/` (N = 9 documents with usable IDs, `[terms]` and `[mentions] terms`; terms
  for T1, T2, T3, T5; one `uses-term` reference for T14; `expected/mentions.json` by hand) and
  `tests/fixtures/followups-terms-errors/{undeclared,without-terms,duplicate,empty-entry,
  not-a-list}/` with `expected/errors.json` each (T11, T12, T15, T20, T21), written by hand;
  `undeclared/plumb.toml` writes `quiet_terms` below line 1, and its `errors.json` holds the
  finding at that real line (FR-024).
  No fixture term contains `"` (escaping is T024's unit test); row T19's variant is made in
  T019 on a temporary copy of `followups-terms`.
- [ ] T018 [P] [US3] `crates/plumb-core/tests/common_terms.rs`: one test per row T1–T17 and T20–T23,
  named after it (`t01_four_of_nine_is_common`, `t02_three_of_nine_is_not`,
  `t03_linked_and_dismissed_do_not_count`, `t04_terms_off_no_common_terms`,
  `t05_equal_d_ordered_by_term`, `t06_narrowed_without_its_mention_not_listed`,
  `t07_narrowed_with_its_mention_listed_corpus_wide`, `t08_single_document_never_common`,
  `t09_quiet_term_no_mentions_not_common`, `t10_quiet_entry_matched_normalized`,
  `t11_undeclared_quiet_term_is_a_finding`, `t12_quiet_terms_without_terms_is_a_schema_error`,
  `t13_duplicate_definition_unchanged`, `t14_uses_term_reference_unchanged`,
  `t15_listed_twice_is_a_schema_error`, `t16_quiet_term_hides_the_shorter_term_inside_it`,
  `t17_marker_covering_only_quiet_occurrences_is_unused`, `t20_empty_quiet_entry_is_a_schema_error`,
  `t21_quiet_terms_not_a_list_is_a_schema_error`, `t22_quiet_term_the_index_drops_changes_no_scan`:
  `batch job` declared in two documents and listed in `quiet_terms`, `batch` declared in one
  document; a third document (usable ID) writing `batch job` holds an `unlinked` mention of `batch`,
  exactly as without `quiet_terms`, and the `term.duplicate` finding for `batch job` is unchanged),
  `t23_spelling_is_the_first_declaration`: one file (usable ID) declares `Ledger` and on a later
  line `LEDGER`, the term is open-mentioned in enough documents to be common, and `quiet_terms =
  ["Ledgr"]`; `CommonTerm.term` is `Ledger` and the `quiet-term.unknown` suggestion is `Ledger`),
  asserting data-model.md `CommonTerm.term`, `CommonTerm.defined_in`, `CommonTerm.documents`,
  `CommonTerm.mentions`, `CommonTerm.scanned` (N, corpus-wide, also in a narrowed run),
  `MentionsResult.common_terms` order, `MentionsConfig.quiet_terms` errors (`invalid-value` for T20
  and T21) and the `quiet-term.unknown` finding fields exactly (T11: `line` the line of the
  `quiet_terms` key in the test's plumb.toml, which puts it below line 1, never 1; the suggestion in
  the declared spelling, e.g. entry `ledgr` → `Ledger`); that statuses, counts of other terms and
  exit codes are unchanged (FR-022). Row T18 in `crates/plumb-related/tests/related_quiet_terms.rs`
  (plumb-core cannot depend on plumb-related): `t18_quiet_term_counts_its_declaration_only`: `plumb
  related` vocabulary holds the quiet term for its declaring segment and for no segment that only
  writes it, and `plumb_core::status::status` counts and `mentions::post_edit` (the hook's data)
  hold no quiet occurrence. Failing first.
- [ ] T019 [US3] `crates/plumb/tests/cli_common_terms.rs` on T017 (written in parallel with
  T017 and T018, but runs only after T017's fixtures exist, so not [P]): text and JSON goldens of
  `plumb mentions` (common-term lines and the two setting lines, contracts/cli.md), plus
  `t19_setting_line_keeps_existing_entries_first` on a temporary copy of `followups-terms` with
  `[mentions] quiet_terms = ["Batch"]` (row T19: the line holds `"Batch"`, then the common
  terms in list order), a narrowed run (T6/T7), a `--touched` run (common terms with an open
  mention in the touched files only, `documents` and `scanned` corpus-wide) and an `--all` run
  (same lines as the default run), MCP `mentions` equal to the CLI, `validate` on each
  `followups-terms-errors/*` fixture compared with its `expected/errors.json` (exit 1 and the
  `findings` for `undeclared`, line included; exit 3 and the `errors` for the others; parsed
  as JSON and compared structurally, `Value` equality, as T011), the guide with
  `quiet_terms` set (one and two entries) and byte-identical without it; failing first.
- [ ] T020 [US3] `crates/plumb-core/src/schema/mod.rs` (`MentionsConfig.quiet_terms`,
  `MentionsConfig.quiet_terms_line`) and `schema/parse.rs` `mentions()`: key `quiet_terms` in
  the known keys; the key's line from the spanned parse, `draft_lines`' lookup generalized to
  a key name, run only when the list is non-empty (research R5 "line"); data-model.md
  `MentionsConfig.quiet_terms` rules: `invalid-value` (not a list of strings, T21; empty
  entry, T20),
  `quiet-terms-without-terms`, `duplicate-quiet-term` (normalized with
  `validate::terms::normalize_term`) (FR-024, research R5).
- [ ] T021 [US3] `crates/plumb-core/src/mentions.rs` `MentionIndex::new`: each term index entry
  carries a quiet flag (normalized entry match); the scanner's term match (the `offer(…,
  MentionKind::Term, …)` site) still competes as today, and a chosen quiet match is not added to
  the document's hits (research R5: consumes its text, T16; markers, T17), so `everything`,
  `post_edit`, narrowing and `status_of` agree (FR-024).
- [ ] T022 [US3] `crates/plumb-core/src/mentions.rs` `mentions()`: in the loop over
  `everything.mentions`, per normalized term the set of mentioning documents and the count of
  `unlinked` term mentions (whole corpus); N = documents with a usable ID; data-model.md
  `CommonTerm.term` (the declared spelling: the first declaration in (path, line) order, as
  `term.duplicate` sorts, row T23), `CommonTerm.defined_in`, `CommonTerm.documents`,
  `CommonTerm.scanned`, `CommonTerm.mentions` (corpus-wide); `MentionsResult.common_terms` (D·D > N,
  sorted, narrowed to terms with an open mention in scope, omitted when empty);
  `MentionsConfigView.quiet_terms` (FR-020, FR-021, FR-023; research R4).
- [ ] T023 [US3] `crates/plumb-core/src/validate/finding.rs` (`RuleCode::QuietTermUnknown`,
  `quiet-term.unknown`, error) and `crates/plumb-core/src/validate/terms.rs` (a new check beside
  `check`, called from `validate/mod.rs`): data-model.md `Finding quiet-term.unknown.line`
  (`MentionsConfig.quiet_terms_line`, T020), `.value`, `.message`, `.fix` (`<terms field>` filled in
  with the schema's terms field name, `TermsDef.field`), `.suggestion` (closest declared term via
  `hints::closest` over normalized terms, given in its declared spelling, the same rule as
  `CommonTerm.term`, row T23), at `plumb.toml`; `lock` refuses it as every error (FR-024, research
  R5).
- [ ] T024 [US3] `crates/plumb/src/render.rs` `mentions_summary`: the common-term lines (built from
  the `CommonTerm` members only, N from `scanned`) and the two setting lines (the line naming
  `[mentions]`, then `quiet_terms = [...]` alone: existing entries, then common terms, FR-021, row
  T19; contracts/cli.md; TOML basic-string escaping, with a unit test in `render.rs` on an in-memory
  `MentionsResult` holding the term `Sluice "B"\2` followed by a tab character: the line holds
  `"Sluice \"B\"\\2\u0009"`); `schemas/mentions.schema.json`, `validate.schema.json`,
  `check.schema.json` regenerated (additive) (FR-021).
- [ ] T025 [US3] `crates/plumb-core/src/guide.rs` (`scope_and_mentions`: the quiet-terms
  sentence only when the list is non-empty, contracts/cli.md); `docs/mentions.md` (`quiet_terms`
  in the `[mentions]` block and its errors; a "Common terms" subsection: rule D² > N, output,
  the fix); `examples/schema/plumb.toml` (a commented `[mentions]` example with `terms` and
  `quiet_terms`, research R6) (FR-024).
- [ ] T026 [US3] Existing goldens whose fixture now has common terms (fixtures with
  `[mentions] terms` where a term is open-mentioned in more than √N documents): updated, each
  diff only `common_terms` or the common-term and setting lines, checked by the reviewer; T001
  green unchanged; older guards re-blessed with the moved pairs listed (research R7).

**Checkpoint (build-review)**: T018 (rows T1–T18, T20–T23)/T019 (row T19) green, T001/T002
green; independent review of the US3 diff against FR-020–FR-024 and T1–T23; merge into the
feature branch only after it passes.

---

## Phase 6: Polish & cross-cutting

- [ ] T027 [P] Benchmarks (research R8): `crates/plumb-core/benches/instructions.rs` new
  `mentions_run_terms` (`mentions::mentions` on `plumb_fixtures::with_mentions(1, 2000)`, whole run
  with common terms), new `resolution_paths_hits` (the `resolution_paths` corpus with 25 of its 50
  unresolved paths replaced by suffix hits, bare file names or trailing components of existing files
  that no reading reaches, asserted in setup; `ir` within 3% of `resolution_paths` on the same
  build, research R8) and their header comments; `resolution_paths` (all 50 misses),
  `mentions_full`, the post-edit benches and `crates/plumb-related/benches/instructions.rs` within
  the 3% `ir` gate against main; wall-clock at 2,000 files in `docs/benchmarks.md`: `related <id>`
  and the post-edit hook under 200 ms, `related --all`, `mentions` and `validate` under 2 s (FR-006,
  FR-013).
- [ ] T028 [P] `crates/plumb/tests/determinism.rs` `sweep_011` (research R9): `mentions --all`
  text and JSON on `followups-paths` and `followups-terms`, `validate` on each
  `followups-terms-errors` case, `related` on `semantic-related`; shuffled file order, 1 and 8
  threads, byte-identical (FR-006).
- [ ] T029 [P] `CHANGELOG.md` `## 0.1.9` (US1 rule and `excluded.mentioned`, the suffix hint
  and `matches`, common terms, `quiet_terms`, `quiet-term.unknown`, every additive JSON member);
  `docs/semantic-linking.md` (US1 rule and the evaluation numbers checked against T008's
  state); `README.md` if a command line changed; `docs/mentions.md` read through once for both
  stories.
- [ ] T030 Version 0.1.9 in `Cargo.toml` (`[workspace.package]`) and `Cargo.lock`; full phase
  exit gate; quickstart.md run on fixture copies; final independent review of the whole diff
  against every principle (constitution "Compliance review"); confidentiality grep empty.

---

## Dependencies

- T001, T002 before any US2 or US3 change (T002 before T009 and T017 add `followups-*`).
- T008 is independent of US2 and US3 (different files).
- US2: T009–T011 (tests; T011 runs after T009) → T012 → T013 → T014 → T015 → T016.
- US3: T017–T019 (tests; T019 runs after T017) → T020 → T021 → T022 → T023 → T024 → T025 → T026;
  T021 and T023 need T020 (the parsed list).
- US2 and US3 both regenerate `schemas/mentions.schema.json` and touch `render.rs`: the
  second to merge regenerates and re-runs the goldens.
- Polish after every story checkpoint; T030 last.

## Parallel examples

- After T002: T008 ∥ T009, T010 (US2; T011 once T009 is done) ∥ T017, T018 (US3; T019 once
  T017 is done).
- US2: T009 ∥ T010, with T011 written alongside and run once T009's fixture exists (tests
  first; T012 starts after them).
- US3: T017 ∥ T018, with T019 written alongside and run once T017's fixtures exist.
- Polish: T027 ∥ T028 ∥ T029.

## Implementation strategy

US1 is the MVP and is built: `related` no longer repeats what `mentions` decides. T008 restores
the evidence test. US2 (P1) next: the 150 measured bare-file-name paths get hints with no
change to any result. US3 (P2) last: common terms reported, `quiet_terms` as the explicit fix.
Each story stops at its build-review checkpoint; Polish, version and CHANGELOG are reviewed with
the PR.
