---

description: "Task list for 010: semantic linking"
---

# Tasks: semantic linking

**Input**: `specs/010-semantic-linking/` (spec, plan, research, data-model, contracts, quickstart).
Conventions of 001–009 apply. Base: 0.1.7 (008's head e4bae1b).

**Tests**: mandatory and first in every story (Principle VII); they fail before implementation.
Expectations are hand-written from the spec tables and contracts, never generated from the
implementation. Each story has one core test file with one test per row of its table, named
after the row (`a07_…`, `r12_…`, `x03_…`, `e04_…`).

**Phase exit gate**: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p plumb-core --features json-schema`, `cargo
bench --workspace --no-run`.

**Fixtures are synthetic**: invented names only (`policy-retention`, `proc-archive`, tape and
cold storage); run the lead's confidentiality grep before every commit.

## Format: `[ID] [P?] [Story] Description`

**[P]**: parallel-safe (different files, no dependency on an incomplete task).

---

## Phase 1: Setup

- [X] T001 Create `crates/plumb-related/` (Cargo.toml with `plumb-core`, `serde`, `rayon`;
  `src/lib.rs` empty modules per plan.md) and add it to the workspace `Cargo.toml` members
  (research R1, R6).
- [X] T002 [P] `crates/plumb/tests/guard_010.rs` and `guard_010.golden`, blessed on unchanged code
  (`PLUMB_GUARD_010_BLESS=1`, as `guard_008`): for every fixture corpus with a `plumb.toml`
  (`semantic-*` excluded) the JSON output and exit code of `validate`, `check`, `graph`, `lock`
  (temporary copy), `stale`, `status`, `coverage`, `mentions --all`, `guide`, and the post-edit
  and stop hook output of every host (claude, codex, gemini, copilot, cursor) for one edited
  document per fixture with any line starting ``Semantic candidates: `plumb related `` removed
  (FR-027 is the only allowed change), as FNV-1a hashes with the version normalized (spec FR-060,
  SC-007). Green through every phase without re-blessing.
- [X] T003 [P] `crates/plumb/tests/boundary_010.rs`: asserts `plumb-core`'s `Cargo.toml` has no
  `plumb-related` dependency and that `crates/plumb/src/commands/` and `crates/plumb/src/mcp/`
  name `plumb_related` only in `related.rs`, `sections.rs` and the MCP dispatch of those two tools
  (spec FR-036, research R1).

**Checkpoint**: T002 green on unchanged code.

---

## Phase 2: Foundational

- [X] T004 `crates/plumb-core/src/mentions.rs`: `pub fn matched_ranges` (research R3) returning,
  per file and text block, the ranges consumed as address, key or path occurrences in every
  status; unit tests in the same file for an address, a key, a code-span ID (008 `code_spans`)
  and a self mention. No change to any existing output (T002 stays green).

**Checkpoint**: US1, US2, US3 and US5's corpus start in parallel.

---

## Phase 3: User Story 1 — anchor command (P1) 🎯 MVP

**Goal**: spec FR-001–FR-008. **Independent test**: spec US1.

- [X] T005 [P] [US1] Fixture `tests/fixtures/semantic-anchor/` (`plumb.toml`, `policies/retention.md`
  with duplicate `## Exceptions`, a blockquote heading, a level-1 heading, a setext heading, an
  80-character heading, a non-ASCII heading, a heading with reference markers and no anchor, a
  CRLF file, an ID-less file) with `expected/outcomes.json` for rows A1–A23, reviewed by hand.
- [X] T006 [P] [US1] `crates/plumb-core/tests/anchor.rs`: one test per row A1–A23 (on T005,
  each on a temporary copy), asserting the written bytes, data-model.md `AnchorResult.address`,
  `AnchorResult.created`, `AnchorResult.refused` (rule, value, hint, candidates), and for A22 the
  unchanged lock fingerprints and `stale` output; failing first.
- [X] T007 [P] [US1] `crates/plumb/tests/cli_anchor.rs`: text and JSON goldens for A1, A2, A6,
  A12; exit codes 0/1; MCP `anchor` equal to the CLI; `plumb validate` after each success reports
  no new finding (SC-001); `rename-id` of an anchor created by the command (FR-008).
- [X] T008 [US1] `crates/plumb-core/src/edit/anchor.rs` (research R8; data-model.md
  `AnchorResult.address`, `AnchorResult.path`, `AnchorResult.line`, `AnchorResult.created`,
  `AnchorResult.refused`): scope resolution, heading
  candidates by text and `--line`, name derivation and free suffix (FR-004), `--anchor`
  (FR-005), insertion through `EditPlan` (FR-006), refusals (FR-002, FR-003); register in
  `edit/mod.rs`.
- [X] T009 [US1] `crates/plumb/src/cli.rs`, `commands/anchor.rs`, `render.rs`: the command and
  text output (contracts/cli.md); `crates/plumb-core/src/mcp_tools.rs` and
  `crates/plumb/src/mcp/tools.rs`: tool `anchor`; `schemas/anchor.schema.json` regenerated
  (FR-007, FR-061 `anchor.*` refusal codes, contracts/json.md).

**Checkpoint (build-review)**: T006/T007 green; independent review of the US1 diff against
FR-001–FR-008 and rows A1–A23; merge into the feature branch only after it passes.

---

## Phase 4: User Story 2 — skill loop (P1)

**Goal**: spec FR-020–FR-027. **Independent test**: spec US2.

- [X] T010 [P] [US2] Tests first: `crates/plumb/tests/mcp_skill.rs` (`every_skill_is_served`
  names `discover`; `shipped_bodies_stay_under_the_text_cap` unchanged and covering it),
  `crates/plumb/tests/cli_skill.rs` (list order `onboard, relate, discover, edit, maintain`;
  `--install` writes `plumb-discover/SKILL.md`), `crates/plumb/tests/skills_docs.rs` (the
  `discover` body contains each FR-020–FR-025 step by a fixed phrase per step, including the
  FR-021 direction (link from the dependent side to the side it depends on); `relate` and
  `onboard` contain the pointer; `docs/onboarding.md` equals `onboard`).
- [X] T011 [US2] `crates/plumb-core/src/skills/discover.md` and its registry entry in
  `skills/mod.rs` (description per contracts/cli.md "Shipped skill"): the loop, rubric, verifier
  with self-check fallback, anchor step, `notlink --related`, priority order (FR-020–FR-025);
  the rubric's `plumb link` goes from the dependent side (source) to the side it depends on
  (target), whichever is the subject (FR-021).
- [X] T012 [US2] `crates/plumb-core/src/skills/relate.md`, `onboard.md`, `docs/onboarding.md`: the
  one-sentence pointer, tightening existing wording to stay under the cap with every rule kept;
  the reviewer compares old and new sentence by sentence (FR-026).
- [X] T033 [P] [US2] Tests first: `crates/plumb/tests/hooks_pointer_010.rs` (spec US2 scenario 4,
  FR-027, SC-002): for every host's post-edit hook, an edited `policies/retention.md` (ID
  `policy-retention`) ends with ``Semantic candidates: `plumb related policy-retention` (skill
  `discover`).`` and the exit code equals the run with the line stripped; an ID-less corpus file
  gets no line (and an edit of only such files stays silent); a two-file Codex patch gets one line
  per document in input order at the end; a truncated output keeps the notice before the lines
  and its total stays ≤ `CAP`; failing first.
- [X] T034 [US2] `crates/plumb/src/hook/mod.rs` `post_edit`: the pointer lines as a fixed tail after
  the capped text, `cap` budget reduced by their length (research R11); static text only, no
  `plumb_related` use (T003 stays green); `docs/hooks.md` and `docs/hosts.md` show the line.
- [X] T035 [US2] With T034, update every post-edit golden, each diff only the added pointer
  line(s), checked by the reviewer and by T002 staying green: `crates/plumb/tests/snapshots/
  claude_guard__post_*.snap`, `snapshots/hooks__post_edit_*.snap`,
  `crates/plumb/tests/hosts/{codex,copilot,cursor,gemini}/expected/post_edit_*.out` and
  `version_mismatch_post_edit*.out` where the edited file has a usable ID; `hook_cap.rs` unchanged
  and green.

**Checkpoint (build-review)**: T010, T033, T035 green (no US3 code needed: the skill text and the
pointer are static); review of the skill text against FR-020–FR-027, the tightened passages and
the golden diffs; merge only after it passes. That every command `discover` names passes `plumb
check` is T013 in Polish, once US1 and US3 exist.

---

## Phase 5: User Story 3 — `plumb related` (P2)

**Goal**: spec FR-030–FR-037. **Independent test**: spec US3.

- [ ] T014 [P] [US3] Fixture `tests/fixtures/semantic-related/` planting rows R1–R24, R26, R27, R29, R30 (a links-only
  file, shared anchor names, linked and notlinked pairs, boilerplate in most and in two
  documents, a German file, a CJK file, unanchored and duplicate headings, a `min` constraint)
  with `expected/related.json` per subject and `expected/related-all.json` (`--all`), reviewed by
  hand; a `README.md` locating each row.
- [ ] T015 [P] [US3] `crates/plumb-related/tests/related.rs`: one test per row R1–R25, asserting
  data-model.md `RelatedEntry.families` reasons and ranks, `RelatedEntry.address`/`within`/
  `anchor_command`, `RelatedResult.excluded`; failing first.
- [ ] T016 [P] [US3] `crates/plumb/tests/cli_related.rs`: text and JSON goldens for two subjects;
  `--limit` and `omitted`; `related.no-subject`; MCP `related` equal to the CLI; `validate`,
  `graph`, `lock --check` byte-identical before and after (US3 scenario 5).
- [ ] T017 [P] [US3] `crates/plumb-related/src/detln.rs` with tests against a table of exact
  values (research R4).
- [ ] T018 [P] [US3] `crates/plumb-core/src/notlinks.rs` related records (research R9;
  data-model.md `Notlink record.from`, `Notlink record.to`, `Notlink record.kind` = `"related"`,
  `Notlink record.reason`, key (from, to, kind)); `crates/plumb/src/commands/notlink.rs` `--related`; MCP
  `notlink.related`; `crates/plumb/tests/cli_notlink.rs` first: add, refuse unknown address,
  `--text` with `--related` is exit 2, `--prune` keeps a resolving record, mention readers ignore
  it (FR-024, FR-060).
- [ ] T019 [US3] `crates/plumb-related/src/segments.rs`: segments, owners, prose from T004's
  ranges, words with the name folding (spec Terms; research R2, R3); data-model.md
  `Segment.address`, `Segment.within`, `Segment.anchor_command` (with `--line` when the heading
  text repeats in `within`), `Segment.level`, `Segment.lines`, `Segment.heading` (`null` for a
  head segment), `Segment.heading_path`.
- [ ] T020 [US3] `crates/plumb-related/src/index.rs` (inverted index, stop words, boilerplate,
  BM25, two-word minimum; FR-032, research R6, R7) and `signals.rs` (mention, vocabulary,
  neighbourhood, schema; FR-033), exclusion (FR-031; related records from T018), filling
  data-model.md `RelatedEntry.families` and `RelatedResult.excluded`.
- [ ] T021 [US3] `crates/plumb-related/src/rank.rs` (fusion, tie-breaks, `--limit`; FR-034,
  FR-035): data-model.md `RelatedEntry.score` (6-decimal string), `RelatedResult.omitted`,
  `RelatedResult.link_hint`; `crates/plumb/src/commands/related.rs`, `cli.rs`, `render.rs`; MCP
  tool `related`; `schemas/related.schema.json`.

- [ ] T036 [P] [US3] Tests first for `--all`: in `crates/plumb-related/tests/related.rs` `r26_…`
  (A lists a segment of B and B one of A: one pair, the higher score, equal to that entry in
  `plumb related <A>` / `<B>`; tie to the subject path sorting first) and `r27_…` (linked or
  rejected pair absent, counted in `excluded`); in `crates/plumb/tests/cli_related.rs` `r28_…`
  (`related <subject> --all`, and `related` with neither, → `related.usage`, exit 2; MCP `all: true` with `subject`, and with
  neither, likewise), text and JSON goldens of `--all`, `--limit` default 50 and `omitted`, MCP
  `related {all: true}` equal to the CLI with `truncation` on `pairs`; data-model.md
  `RelatedPair`, `RelatedAllResult`; failing first.
- [ ] T037 [US3] After T021: `crates/plumb-related/src/rank.rs` `rank_all` (research R12; FR-037,
  FR-061 `related.usage`; data-model.md `RelatedPair.score` (6-decimal string),
  `RelatedPair.subject`, `RelatedPair.candidate`, `RelatedPair.families`,
  `RelatedAllResult.pairs`, `RelatedAllResult.excluded` (summed entries),
  `RelatedAllResult.omitted`):
  per-subject lists without `--limit`, pair key, winner and tie, sort, cut, summed `excluded`;
  `crates/plumb/src/cli.rs` `--all` (conflicts with the subject → `related.usage`, exit 2),
  `commands/related.rs`, `render.rs` (contracts/cli.md); MCP `related` `all`;
  `schemas/related.schema.json` with both shapes.

**Checkpoint (build-review)**: T015/T016/T018/T036 green, T002/T003 green; review against
FR-030–FR-037 and rows R1–R28; merge only after it passes.

---

## Phase 6: User Story 4 — section export (P3)

**Goal**: spec FR-040–FR-042. **Independent test**: spec US4. Starts when T019 lands.

- [X] T022 [P] [US4] `crates/plumb-related/tests/sections.rs`: one test per row X1–X10 on T014,
  asserting data-model.md `Segment.prose`, `Segment.signals`, `Segment.heading_path`,
  `SectionsResult.skipped`; and that every listed `anchor_command` succeeds on a temporary copy
  (SC-004); failing first.
- [X] T023 [P] [US4] `crates/plumb/tests/cli_sections.rs`: JSON golden, narrowing, `sections.unknown`,
  MCP `sections` equal to the CLI with `truncation`.
- [X] T024 [US4] `crates/plumb-related/src/sections.rs`: data-model.md `Segment.prose`,
  `Segment.signals`, `SectionsResult.skipped`; `crates/plumb/src/commands/sections.rs`, `cli.rs`,
  `render.rs`; MCP tool `sections`; `schemas/sections.schema.json` (FR-040, FR-041).
- [X] T025 [US4] `docs/semantic-linking.md`: the export and the embedding recipe (FR-042), no
  model or network in plumb.

**Checkpoint (build-review)**: T022/T023 green; review against FR-040–FR-042 and X1–X10.

---

## Phase 7: User Story 5 — evaluation (P3)

**Goal**: spec FR-050–FR-052. **Independent test**: spec US5.

- [ ] T026 [P] [US5] Fixture `tests/fixtures/semantic-gold/` (≥ 40 synthetic documents, invented
  domain) and `expected/gold.json` (data-model.md `Gold truth.planted[].class` ∈ E1|E2|E3 and
  `Gold truth.decoys[].class` ∈ E4|E5), classes E1–E5 with ≥ 3 instances
  each, no planted link declared; reviewed by hand (FR-050).
- [ ] T027 [US5] After T021: `crates/plumb/tests/semantic_eval.rs` (research R10): one test per
  row E1–E5 asserting the class expectation, the per-layer table printed, SC-005 floors asserted
  (L1 recall@10 for E1 and E2; over the E1 and E2 subjects every planted target above every
  listed E4 decoy and MRR ≥ 0.8, owner 2026-12-08; precision@5/@10 recorded; a must-fail check
  that a drop of any of them fails, US5 scenario 3),
  optional L2 from `PLUMB_EVAL_EMBEDDINGS`, agent judgments scored from `judgments.json` when
  present (FR-051).
- [ ] T033 [US3] (owner 2026-12-08) FR-032 distinctive words: row R34 test first
  (`crates/plumb-related/tests/related.rs`), then `index.rs`: lexical evidence needs a shared
  word with df² ≤ N; research R7.
- [ ] T028 [US5] `docs/semantic-linking.md`: the measured L0/L1 table (recall@5/@10, precision@5/@10
  recorded, MRR, decoy order)
  with plumb version; the
  owner-run agent evaluation procedure (FR-052).

**Checkpoint (build-review)**: T027 green; review against FR-050–FR-052 and E1–E5.

---

## Phase 8: Polish & cross-cutting

- [ ] T013 [US2] After T009, T018 and T021: `crates/plumb/tests/shipped_text_commands.rs` covers
  every command in `discover` (FR-026, SC-002).
- [ ] T029 [P] `crates/plumb-related/benches/instructions.rs` (and registration in the bench gate):
  `related` one subject, `related --all` and `sections` at 2,000 files; `crates/plumb-core/benches/
  instructions.rs`: `anchor` at 2,000 files; wall-clock numbers in `docs/benchmarks.md` (FR-063).
- [ ] T030 [P] `crates/plumb/tests/determinism.rs` `sweep_010`: `related`, `related --all`, `sections`, `anchor`
  on shuffled file order at 1 and 8 threads, byte-identical (FR-062, SC-007).
- [ ] T031 [P] `README.md` command table (`related --all`), `docs/exit-codes.md` (new refusal codes,
  `related.usage` exit 2), `docs/mentions.md` (the `related` not-a-link record), CHANGELOG entry
  with the FR-060 list (the hook pointer line included) and
  the 0.1.7 malformed-record note (FR-064).
- [ ] T032 Version per D5 in `Cargo.toml`; full phase exit gate; quickstart.md run on a copy;
  final independent review of the whole diff against every principle (constitution "Compliance
  review").

---

## Dependencies

- T001 → T003, T017–T024; T004 → T019; T018 → T020; T021 → T037; T002 before any story change.
- T034 and T035 land together (T034 changes every post-edit golden); neither needs US3.
- US1 (T005–T009) independent of US3; T013 (Polish) needs T009, T018 and T021.
- US4 needs T019 (segments); US5's T027 needs T021.
- Polish after every story checkpoint.

## Parallel examples

- After T004: T005, T006, T007 (US1) ∥ T010, T011, T033 (US2) ∥ T014, T015, T016, T017, T036 (US3) ∥ T026 (US5).
- US3: T017 ∥ T018 ∥ T019. US4: T022 ∥ T023 once T019 lands.
- Polish: T029 ∥ T030 ∥ T031.

## Implementation strategy

MVP = US1 (anchor) plus US2's skill text: agents can already anchor and link semantic relations
they find themselves. Then US3 (narrowing), US4 (external retrievers), US5 (measurement). Each
story stops at its build-review checkpoint.
