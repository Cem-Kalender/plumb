---

description: "Task list for 008: four resolution fixes"
---

# Tasks: four resolution fixes

**Input**: `specs/008-resolution/` (spec, plan, research, data-model, contracts, quickstart). The
conventions of 001–007 and 009 apply. Base: 0.1.6 (plan.md "Rebase on 0.1.6"); release 0.1.7.
"0.1.4 form" below is the pre-008 form, which 0.1.6 produces.

**Tests**: mandatory and first in every story; they fail before implementation. Expectations are
hand-written from the spec tables and contracts, never generated from the implementation. Each
story has one core test file with one test per row of its table, named after the row (`p07_…`,
`u05_…`, `k09_…`, `h04_…`, `s03_…`).

**Phase exit gate**: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p plumb-core --features json-schema`, `cargo
bench --workspace --no-run`.

**Fixtures are synthetic**: invented names only (`ADR-`, `E`/`B` keys, `services/billing/`); run
the lead's confidentiality grep before every commit.

## Format: `[ID] [P?] [Story] Description`

**[P]**: parallel-safe. **[LEAD]**: run by the project lead.

---

## Phase 1: Setup

- [x] T001 `crates/plumb/tests/guard_008.rs` and `guard_008.golden`, blessed on unchanged code
  (`PLUMB_GUARD_008_BLESS=1`, as `guard_007`): for every pre-008 fixture corpus (`tests/fixtures/**`
  with a `plumb.toml`, `resolution-*` excluded) the JSON output and exit code of `validate`,
  `graph`, `mentions --all`, `status`, `guide` and `lock` (temporary copy) as FNV-1a hashes with
  the version string normalized, plus full `mentions --all` and `status` JSON for the fixtures in
  `guard_008.expected` (T002). It compares every hash except the `mentions --all` and `status`
  hashes of fixtures listed in `guard_008.expected`, whose JSON it compares entry by entry, byte
  for byte except at listed occurrences, which may have their 0.1.4 (= 0.1.6)
  or listed 0.1.7 form (spec FR-040, SC-005). Blessed on 0.1.6 code, so the corpora include
  009's `draft-schema/*` and the `guide/*` goldens with the onboard pointer. Green through every
  later phase without re-blessing; T030 makes it strict.
- [x] T002 Before T001: confirm research R1 on parsed corpora; write the hand-reviewed list (fixture,
  file, line, column, 0.1.4 (= 0.1.6) and 0.1.7 outcome, class C1–C6, derived fields) to
  `crates/plumb/tests/guard_008.expected`; update research R1 if it differs. Also survey the
  `agent-ready` corpus as `crates/plumb/tests/agent_ready_e2e.rs` builds it (`plumb init` plus
  `tests/fixtures/agent-ready/judgments/`): record any C1–C6 occurrence, and whether the
  asserted mention summaries (`0 unlinked mentions (12 linked, 0 marked, 1 not a link)` and the
  others) and `judgments/review.jsonl` still hold; a change is updated in the story that causes
  it, named in its commit.

**Checkpoint**: T001 green on unchanged code. US1, US3 and US4 start in parallel.

---

## Phase 2: User Story 1 — path ranking (P1) 🎯 MVP

**Goal**: spec FR-001–FR-006. **Independent test**: spec US1.

- [x] T003 [P] [US1] Fixture `tests/fixtures/resolution-paths/` per research R8 with `plumb.toml`
  (roots `services`, `services/billing`; `include = ["**/*.md"]`, `README.md` excluded),
  `README.md` locating every row, the `resolution-` prefix in the `impact.rs`/`requirements.rs`
  skip lists (research R8), and `expected/outcomes.json` for rows
  P1–P25 (U rows added by T010); reviewed by hand.
- [x] T004 [P] [US1] `crates/plumb-core/tests/resolution_paths.rs`: one test per row P1–P25 (on
  T003 or a minimal inline corpus), failing first.
- [x] T005 [P] [US1] `crates/plumb/tests/cli_resolution_paths.rs`: `mentions --all` JSON and text
  golden on T003; `status` count and line; post-edit hook list for the edited file only; MCP
  `mentions` equal to the CLI; no `--review` lines for ambiguous paths; narrowing by mentioning
  item.
- [x] T006 [US1] `crates/plumb-core/src/path_resolution.rs` (data-model US1): readings with
  decoding and ranking; candidates; occurrence-marker selection; nearest rank with the self tie;
  `resolve_path` moves here; `mentions.rs` path scan calls it; `inbound_hits` compares the decoded
  last segment, with a P20 assertion that `impact` of the target lists the mention (FR-001–FR-004,
  FR-006).
- [x] T007 [US1] Output: `ambiguous_paths`, counts, `status` (`status.rs`), hook block,
  `plumb/src/render.rs` text, regenerated `schemas/` (FR-005, contracts/cli.md US1).
- [x] T008 [US1] Update the US1 rows of research R6 (`path_mentions.rs`, `cli_mentions.rs`,
  `onboarding/expected/path-negatives.txt`); re-bless `guard_006`/`guard_007` goldens for the C1
  and C3 occurrences only, naming them in the commit; confirm `guide` unchanged for
  `register-precision` (FR-042).
- [x] T009 [US1] `docs/mentions.md` section "Path resolution" (rule, table examples, `/`, `./`,
  occurrence markers), replacing the statements of "## Paths" and "### Path roots" that US1 makes
  false: `my%20file.md` "is not decoded", "the first step that names a corpus file wins", "the
  file's own path is a self mention and not reported", "with nested roots only the nearest is
  used".

**Checkpoint**: T004–T005 green; T001 green. Build-review checkpoint (independent reviewer: FR-001–
FR-006 and rows P1–P25). US2 implementation may start.

---

## Phase 3: User Story 2 — missing files (P1)

**Goal**: spec FR-010–FR-014. **Independent test**: spec US2. Tests may be written during Phase 2.

- [x] T010 [US2] After T003: add rows U1–U14 to `tests/fixtures/resolution-paths/` (U15 is a core
  test), `variants/strict.toml` (`unresolved_paths = "finding"`), `expected/findings-strict.json`
  and `errors/` schemas for the `unresolved_paths` schema errors; reviewed by hand.
- [x] T011 [P] [US2] `crates/plumb-core/tests/resolution_unresolved.rs`: one test per row U1–U15,
  failing first; schema tests for `unresolved_paths` values in `crates/plumb-core/tests/schema.rs`.
- [x] T012 [P] [US2] `crates/plumb/tests/cli_resolution_unresolved.rs`: `mentions` list and text,
  MCP equal to the CLI, narrowing by mentioning item, absence from `impact`/`requirements`, guide
  `## File paths` text and position (CLI and MCP) under `"finding"`,
  `notlink path:` dismiss and refusals, `--review`/`--apply` lines and refusal codes, strict
  `validate`/`lock`, `status`, hook.
- [x] T013 [US2] `MentionsConfig.unresolved_paths` type and parsing; `scope::CorpusPatterns` with
  `plumb/src/fs.rs` `load_corpus_files` and `is_corpus_path` delegating; 009's `list_tree`,
  `walk_tree` and `plumb init`'s walk unchanged (unit test: agrees with discovery on every
  pre-008 fixture) (FR-010).
- [x] T014 [US2] Unresolved classification in `path_resolution.rs` and the `unresolved_paths`
  list with hint, counts, status, hook, `plumb/src/render.rs` text (FR-011, FR-012).
- [x] T015 [US2] `notlinks.rs` `path:` target, `review.rs` `unresolved` lines and the three
  refusal codes (FR-013, FR-014).
- [x] T016 [US2] `validate/paths.rs` and rule codes `path.unresolved`, `path.ambiguous` (appended
  to `RuleCode::ALL` after 009's `SchemaDraft`; T023 likewise); `lock`
  refusal; guide `## File paths` (FR-014, contracts/cli.md); regenerated `schemas/`.
- [x] T017 [US2] Update the US2 rows of research R6 (`guard_006.rs` `ADDED_KEYS`, `cli_mentions.rs` counts,
  `review_apply_equivalence.rs`, `onboarding/expected/decisions.jsonl`); re-bless the guard
  goldens for the C4 occurrences only; `docs/mentions.md` "Missing files".

**Checkpoint**: T011–T012 green; T001 green. Build-review checkpoint (FR-010–FR-014, rows U1–U15).

---

## Phase 4: User Story 3 — key bindings (P2)

**Goal**: spec FR-020–FR-027. **Independent test**: spec US3.

- [x] T018 [P] [US3] Fixture `tests/fixtures/resolution-keys/` per research R8 (rows K1–K8, K12,
  K15 (K12: `intake-steps` also binds `policies/escalation.md`); `variants/none.toml`, `variants/strict.toml`; `errors/` with every US3 schema error of
  contracts/schema-toml.md) and the sibling `tests/fixtures/resolution-keys-errors/` (K13, K14,
  `citation.ambiguous`, `expected/findings.json`); reviewed by hand.
- [x] T019 [P] [US3] `crates/plumb-core/tests/resolution_keys.rs`: one test per row K1–K15 and
  schema-error tests, failing first.
- [x] T020 [P] [US3] `crates/plumb/tests/cli_resolution_keys.rs`: `mentions`, `validate`
  (`numbering.unknown-bind`, `citation.ambiguous`), `rename-id` refusal, guide lines.
- [x] T021 [US3] `Numbering.binds`, `BindEntry`, `Numbering.ambiguous`: types and parsing (FR-020).
- [x] T022 [US3] `bindings.rs` regions and `read_at`; `key_candidates` adds numberings binding a
  region containing the token; `resolve_key` consults `read_at` first (FR-021–FR-023).
- [x] T023 [US3] Findings `numbering.unknown-bind`, `citation.ambiguous` in
  `validate/numbering.rs`; `rename-id` guard in `edit/rename.rs` (FR-024–FR-026); regenerated
  `schemas/`.
- [x] T024 [US3] Guide lines (FR-027); `docs/mentions.md` "Key bindings".

**Checkpoint**: T019–T020 green; T001 green. Build-review checkpoint (FR-020–FR-027, rows K1–K15).

---

## Phase 5: User Story 4 — section titles, section numbers, code spans (P3)

**Goal**: spec FR-030–FR-033. **Independent test**: spec US4.

- [x] T025 [P] [US4] Fixture `tests/fixtures/resolution-titles/` per research R8 (rows H1–H14,
  S1–S5, S7, S8; `variants/none.toml`, `variants/no-spans.toml`, `errors/`); reviewed by hand.
- [x] T026 [P] [US4] `crates/plumb-core/tests/resolution_titles.rs`: one test per row H1–H14 and
  S1–S10 and the schema errors of the two keys, failing first; guide `mention_kinds` and
  code-span sentence (CLI and MCP); CLI golden in
  `crates/plumb/tests/cli_resolution_titles.rs`.
- [x] T027 [US4] `MentionsConfig.headings: Option<HeadingNames>`, `MentionsConfig.code_spans`:
  types and parsing.
- [x] T028 [US4] `heading_names.rs` titles; section carriers in `MentionIndex`; resolution with
  own-document sections first; `ambiguous_names` `#heading` and `sections` (FR-030–FR-032).
- [x] T029 [US4] Whole-content code-span matching in the scan (FR-033); guide text for `headings`
  and `code_spans` (contracts/cli.md);
  regenerated `schemas/`; `docs/mentions.md` "Section titles and code spans".

**Checkpoint**: T026 green; T001 green. Build-review checkpoint (FR-030–FR-033, rows H1–H14,
S1–S10).

---

## Phase 6: Polish

- [x] T030 Switch `guard_008` to strict mode (each listed occurrence in its 0.1.7 form); `sweep_008`
  in `crates/plumb/tests/determinism.rs` (after `sweep_009`) over the three fixtures and their
  variants (shuffled listing and `path_roots`, `binds`, `names` order; 1 and 8 threads) (FR-043,
  SC-007).
- [x] T031 [P] Benchmarks `resolution_paths`, `resolution_binds`, `resolution_titles_spans` in
  `crates/plumb-core/benches/instructions.rs` (research R7); `bench-gate` passes (FR-044); a
  "Resolution fixes (008)" section in `docs/benchmarks.md`, as 009's.
- [x] T032 [P] `README.md` (the `mentions` and `notlink` rows of the command table: the new keys
  and `path:`), `CHANGELOG.md` `## 0.1.7 — spec 008: resolution fixes` in 0.1.6's layout: keys,
  rule codes, a **Compatibility** block ("output and exit codes are 0.1.6's apart from the version
  string and": classes C1–C6 with the upgrade step; `plumb skill --install --check` reports a
  mismatch until `plumb skill --install` is run again, when T036 changed a skill), 0.1.6 rejects
  new keys (`unknown-key`, exit 3) and reports `path:` records as malformed, and the
  `--expect-version 0.1.7` line with `plumb plugin` and `plumb skill --install` again (FR-040,
  FR-045). New keys in `docs/mentions.md`'s `[mentions]` block are annotated `0.1.7`.
- [x] T033 Version 0.1.7 in `Cargo.toml`, `Cargo.lock` and every pinned version string (what
  `git grep -l 0.1.6 -- . ':!specs' ':!CHANGELOG.md'` lists: `examples/`, host
  `expected/version_mismatch_*.out`, `claude_guard__version_*.snap`, `tests/fixtures/mcp/session-*.jsonl`,
  `cli_version.rs`, `parity_doc.rs`, …; as 009's 852c0f4), one commit.
- [x] T036 [P] (spec FR-046, SC-008) Shipped skill text for the delivered stories (`crates/plumb-core/src/skills/`),
  never in the passages shared with `guide.rs` (plan.md "Rebase on 0.1.6"):
  `relate.md` "Unlinked mentions": one sentence that `plumb mentions` also lists ambiguous paths
  (write `/`, `./` or a mention marker in the same block) and unresolved paths (correct the path,
  or `plumb notlink <from> path: --text <text> --reason <why>`); "Make plumb find more
  relations": one bullet each for `binds`/`ambiguous` (US3), `{ headings = true }` and
  `code_spans` (US4), `unresolved_paths` (US2); after `{{mention-review}}` in `relate.md` and
  `onboard.md`: a line of kind `unresolved` (or `undefined`) can only be rejected; `edit.md`: the
  `mentions --touched` bullet also names paths that name no file or several, and the moving-file
  bullet says `plumb mentions` lists the old path as unresolved. Regenerate `docs/onboarding.md`
  from `plumb skill onboard` when `onboard.md` changes.
- [x] T037 (spec FR-046, SC-008) Tests pinning shipped text: `crates/plumb/tests/skills_docs.rs` stays green
  (`onboarding_doc_is_the_onboard_skill`, `repository_skill_gained_only_the_pointer`,
  `toml_snippets_parse_as_schema`, whose `relate` counts change only if T036 extends the TOML
  example, then parsing every new key); `crates/plumb/tests/shipped_text_commands.rs` gains a
  test (as `us2_texts`) that every `link_command` and `notlink_command` in `ambiguous_paths` and
  `unresolved_paths` of the T003/T010 fixtures, and every command T036 adds, passes `check`;
  `crates/plumb/tests/agent_ready_e2e.rs` and `cli_skill.rs` green.
- [ ] T034 [LEAD] Constitution review of `git diff main...HEAD` (FR-043), recorded in plan.md.
- [x] T035 Quickstart run; record the outcome in quickstart.md.

---

## Dependencies & Execution Order

- T002, then T001, before any code change.
- US1, US3, US4 depend only on Setup and run in parallel. US2's tests (T010–T012) may start
  after T003; T013–T017 after T006 (readings and the path scan); T014 after T007.
- Shared files are edited in different functions and merged in story order: `schema/*.rs`
  (T013, T021, T027), `mentions.rs` (T006/T014, T022, T028/T029), `guide.rs` (T016, T024, T029),
  `status.rs` (T007, T014), `docs/mentions.md`; `schemas/` is regenerated after each merge.
- Polish after the last delivered story; T036 before T037 and T032; T033 before T034 and T035.

## Parallel example

```text
Builder A: T003–T009 (US1), then T013–T017 (US2)
Builder B: T018–T024 (US3), then T010–T012 (US2 tests, after T003)
Builder C: T025–T029 (US4)
```

Each story ends at its build-review checkpoint; it merges into the feature branch only after an
independent review passes.

## Notes

Task counts: Setup 2, US1 7, US2 8, US3 7, US4 5, Polish 8 — 37 in total.
