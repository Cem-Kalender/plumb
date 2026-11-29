---

description: "Task list for 006: onboarding an existing knowledge base"
---

# Tasks: onboarding an existing knowledge base (instruction files, path mentions, bulk review, numbering, entries)

**Input**: Design documents from `/specs/006-corpus-onboarding/` (plan.md, spec.md, research.md,
data-model.md, contracts/, quickstart.md). The conventions of 001–005 apply unchanged.

**Tests**: MANDATORY (Constitution Principle VII; the project is test-first). In every story phase
the test tasks come first and must fail before implementation. Expectations are hand-written from
the spec and contracts (expected JSON, text and exit codes), never generated from the
implementation and then accepted. Each story has clean and broken fixture corpora, insta JSON
goldens, committed JSON Schemas and coverage in the determinism sweep (`sweep_006` in
`crates/plumb/tests/determinism.rs`: shuffled listing, 1 and 8 threads).

**Phase exit gate** (every phase): `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`,
`cargo test -p plumb-core --features json-schema` (committed `schemas/` match), and
`cargo bench --workspace --no-run`.

**Fixtures are synthetic**: every name and text is invented (ADR-12, `docs/decisions.md`,
`policies/`). Before every commit run the confidentiality grep the lead specifies.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: user story from spec.md (US1–US6)
- **[LEAD]**: run by the project lead, not by a builder
- **[LAST]**: lowest priority, built last, not optional (US6)

## Path Conventions

`crates/plumb-core/` (IO-free core), `crates/plumb/` (CLI), `crates/plumb-fixtures/`,
`tests/fixtures/`, `schemas/`, `docs/`, `examples/`. Core tests in `crates/plumb-core/tests/`, CLI
tests in `crates/plumb/tests/`, insta snapshots under each crate's `tests/snapshots/`.

---

## Phase 1: Setup — onboarding generator and performance spike (Shared)

**Purpose**: a seeded synthetic onboarding corpus for fixtures, benchmarks and the A/B run, and an
early measurement of the new scans and the bulk apply (research R13).

**⚠️ STOP-AND-REPORT RULE**: if T004 measures the full mentions scan (with paths and keys) above
300 ms, the post-edit path above 150 ms, or a 1,500-decision apply above 1.5 s on the 2,000-file
corpus, the builder stops and reports the numbers to the lead before any later task starts.

- [ ] T001 Add an `--onboarding` mode to `crates/plumb-fixtures/src/generate.rs` and `crates/plumb-fixtures/src/main.rs` on its own RNG stream (`seed ^ ONBOARDING_STREAM`; seed-1 output of `generate` unchanged, `seed_one_is_stable` still passes): an `instructions` document type, root and nested `CLAUDE.md`/`AGENTS.md`/`GEMINI.md` with frontmatter whose text points to documents by backticked paths (with distractors: globs, `:line` suffixes, fenced blocks, outside paths), markdown links between documents, a `docs/decisions.md` register (table rows `ADR-1`…`ADR-n`, scalable to 10,000 lines), two registers reusing `B1`, `B2`, … with scoped numberings, planted undefined citations, a glossary with a common-word `label` name field, and no declared references for the onboarding links. Output byte-identical per seed (extend the generator's determinism test).
- [ ] T002 [P] Generate and commit `tests/fixtures/onboarding/` (seed 6, about 300 files, including the 10,000-line `docs/decisions.md` register with keys `ADR-1`…`ADR-1999` and planted undefined citations outside that range) with the exact regeneration command in `tests/fixtures/onboarding/README.md`, and write the hand-checked truth set `tests/fixtures/onboarding/expected/` (`hub-links.txt`, `path-negatives.txt`, `false-suggestions.jsonl`, `undefined.json`, `b-numbering.json`, `decisions.jsonl` with one accept/reject per suggestion). Review every expected line by hand against the corpus text.
- [ ] T003 Spike (adds `regex` to `crates/plumb-core/Cargo.toml` with its one-line reason): prototype path-source recording (`CodeSpan`, `LinkDest`, data-model.md `CodeSpan.text`, `LinkDest.dest`) in `crates/plumb-core/src/parse/markdown.rs`, the path resolver (research R5) and a numbering scan with `regex` (R6) behind a non-public function; add wallclock cases to `crates/plumb-core/benches/wallclock.rs` (paths + keys full scan, post-edit inbound, apply of 1,500 decisions in memory) on the generated 2,000-file `--onboarding` corpus.
- [ ] T004 Measure T003 and record the numbers in `docs/benchmarks.md` (new "Onboarding (006)" section) and in `specs/006-corpus-onboarding/research.md` R13 ("Measured"). **Stop** per the rule above.
- [ ] T005 [P] Check that no existing fixture, example or eval schema uses `@` in a reference target, a `[numberings]` table, a file named `plumb.notlinks`, or the table form of `[mentions] names`; record the result in research.md R12.

**Checkpoint**: budgets confirmed (or the lead has decided).

---

## Phase 2: Foundational (Blocking Prerequisites, no behaviour change)

**Purpose**: shared types and refactors that every story needs; all existing goldens stay
byte-identical.

- [ ] T006 Write the failing guard test `crates/plumb/tests/guard_006.rs`: every existing fixture's `validate`, `graph`, `mentions --all`, `lock` (in a temp copy) and `status` JSON stays byte-identical to the committed goldens after the foundational refactors (Phase 2 changes no output; SC-010's additive differences start in the stories).
- [ ] T007 [P] Add `crates/plumb-core/src/record_file.rs`: generic JSON-lines record file (header, `line()`, `key()`, conflict predicate, read with `Malformed`, check → not-canonical/conflicts/malformed, canonical render), with unit tests mirroring `acks.rs`'s cases; acks and escalations are not migrated (research R10).
- [ ] T008 [P] Extend `TextBlock` in `crates/plumb-core/src/parse/markdown.rs` with `form` and `range` (data-model.md `TextBlock.form`, `TextBlock.range`; research R7), tracking list-item starts on `Tag::Item` and table header rows; unit tests for tight/loose lists, nested lists, header rows.
- [ ] T009 Record `CodeSpan` (after T008, same file) and `LinkDest` (data-model.md `CodeSpan.block`, `CodeSpan.at`, `LinkDest.fragment`) in the same pass, with owners via `assign_owners` in `crates/plumb-core/src/parse/mod.rs` (promote the T003 prototype); the 003 `\0` boundaries stay as they are.
- [ ] T010 Schema types (after T011) in `crates/plumb-core/src/schema/mod.rs`: `NameSource`, `Scope`, `CaseRule`, `Numbering` (data-model.md `Numbering.pattern`, `Numbering.undefined`, `Numbering.entries`), `MentionsConfig.names: Vec<NameSource>`; the 003 string form maps to `NameSource { scope: All, case: Exact }`. Parsing comes per story.
- [ ] T011 [P] Add `crates/plumb-core/src/scope.rs` (compiled `GlobSet` + doc types, per-document membership bitset, research R9) and add `globset` to `crates/plumb-core/Cargo.toml` with a one-line reason in the commit message (`regex` comes with T003).
- [ ] T012 Split `crates/plumb-core/src/edit/link.rs` into local checks and a pure text edit (research R11); `link` keeps its exact behaviour (existing `cli_edit.rs` goldens unchanged).
- [ ] T013 Add the new rule codes to `crates/plumb-core/src/validate/finding.rs` (`marker.in-managed-block`, `managed-block.damaged`, `notlinks.not-canonical`, `notlinks.conflict`, `notlinks.malformed`, `numbering.duplicate`, `numbering.unknown-register`, `citation.undefined`) and `InputErrorKind::Notlinks` in `crates/plumb-core/src/lib.rs`, unused until their stories.

**Checkpoint**: T006 passes; foundation ready. US1, US2 and US5 can start in parallel; US3 after
T007 and T010; US4 after US3.

---

## Phase 3: User Story 1 — Instruction files are corpus documents; plumb's block is plumb's own (P1) 🎯 MVP

**Goal**: FR-001–FR-009. **Independent test**: spec US1 Independent Test.

### Tests (write first, must fail)

- [ ] T014 [P] [US1] Fixtures `tests/fixtures/instruction-files/` (root `CLAUDE.md`, `AGENTS.md` with frontmatter, text and a managed block; nested `GEMINI.md`; a CRLF `AGENTS.md` variant; a block-only `AGENTS.md`; a block before frontmatter) and `tests/fixtures/managed-block-broken/` (each `Damage` case; a `plumb:requires` marker inside the block), with hand-written expected findings.
- [ ] T015 [P] [US1] Canon fixture pairs in `crates/plumb-core/tests/canon_managed_block.rs`: block added, changed, removed → identical file and section fingerprints, `src` and snapshot text; block change plus a text change elsewhere → only that change (FR-002).
- [ ] T016 [P] [US1] CLI tests (including `plumb plugin` exit 5 `managed-block` on each damaged fixture, FR-005) in `crates/plumb/tests/cli_instruction_files.rs`: validate goldens; `plumb plugin --host all` not refused and frontmatter preserved byte for byte (FR-007, FR-007a); lock, regenerate with another `--expect-version`, `lock --check` matches and `stale` is empty (SC-006); `plugin-in-corpus` still raised for the skill and settings paths (snapshot `claude_guard__plugin_in_corpus.snap` unchanged); `mentions --all` lists nothing from the block; 0.1.1 schema behaves as before.

### Implementation

- [ ] T017 [US1] Public `locate_range` in `crates/plumb-core/src/managed_block.rs` over the private `locate` (research R1); plugin behaviour unchanged.
- [ ] T018 [US1] In `crates/plumb-core/src/parse/mod.rs`: compute `Document.managed` (data-model.md `Document.managed`), `managed-block.damaged` findings, `src` without the block, and the plumb-owned file rule (counted in `Corpus.plumb_owned_files`, data-model.md; FR-006).
- [ ] T019 [US1] In `crates/plumb-core/src/parse/markdown.rs`: skip events inside the managed range (no text blocks, headings, markers, code spans, link destinations); `marker.in-managed-block` for `plumb:` comments there (FR-003, FR-004).
- [ ] T020 [US1] In `crates/plumb-core/src/canon.rs`: drop tokens in the managed range for file and section fingerprints; in `crates/plumb-core/src/snapshot.rs`: cut the block from `node_text` (FR-002).
- [ ] T021 [US1] In `crates/plumb/src/commands/plugin.rs` `in_corpus`: skip Markdown managed-block paths (research R3; FR-007); update the refusal docs in `docs/hosts.md` and `docs/exit-codes.md`.
- [ ] T022 [US1] Example schema `examples/schema/plumb.toml` and example corpus: drop `AGENTS.md`, `CLAUDE.md`, `GEMINI.md` from exclude, add the `instructions` type, add `CLAUDE.md` with frontmatter (FR-008; contracts/schema-toml.md); `frontmatter.missing` fix shows the frontmatter to add and lists the schema's declared document types, with no file-name-based guess (FR-001a, US1 scenario 9; Principle II).
- [ ] T023 [US1] JSON: `plumb_owned_files` in the validate result (`crates/plumb-core/src/output.rs`), schemas regenerated; text rendering in `crates/plumb/src/render.rs`.
- [ ] T024 [US1] Migration docs: README "Set up", `CHANGELOG.md` (unreleased: instruction files back in the example, how to adopt from 0.1.1, FR-009), `docs/hosts.md`.
- [ ] T025 [US1] Determinism: add instruction-file fixtures and the plugin-in-corpus case to `sweep_006`.

**Checkpoint**: US1 independently testable; exit gate passes; reviewer confirms FR-007a with a
frontmatter-bearing `AGENTS.md` written by every host combination.

---

## Phase 4: User Story 2 — File paths in code and link targets count as mentions (P1)

**Goal**: FR-010–FR-014. **Independent test**: spec US2 Independent Test (SC-001).

### Tests (write first, must fail)

- [ ] T026 [P] [US2] Fixture `tests/fixtures/path-mentions/` covering every positive and negative of contracts/syntax.md (relative to file, relative to root, leading `/`, `..`, fragment = anchor, fragment ≠ anchor, percent-encoding, reference links, images, `:12`, globs, trailing `/`, case mismatch, backslash, URL, whitespace, fenced block, excluded target, outside root, self mention, `plumb:` comment in a code span) with a hand-written expected mention list.
- [ ] T027 [P] [US2] Core tests `crates/plumb-core/tests/path_mentions.rs` (resolution order, linked/marked by 003 rules, self rule) and the invariance test extension in `crates/plumb/tests/mentions_invariance.rs`: adding/removing path mentions changes no result or exit code of validate, check, stop hook, lock, stale, impact, requirements (FR-014; `ordinary-links` fixture result unchanged).
- [ ] T028 [P] [US2] Onboarding acceptance `crates/plumb/tests/onboarding_paths.rs`: on `tests/fixtures/onboarding/`, path mentions from instruction files cover ≥ 90% of `expected/hub-links.txt` and none of `expected/path-negatives.txt` (SC-001).

### Implementation

- [ ] T029 [US2] `PathIndex` and resolver in `crates/plumb-core/src/mentions.rs` (data-model.md `PathIndex`; research R5); `MentionKind::Path` hits from `CodeSpan`/`LinkDest`, with the mentioning item = the span's owner.
- [ ] T030 [US2] Wire path mentions through every 003 output: `mentions`, post-edit hook block (`crates/plumb/src/hook/mod.rs`), `impact`/`requirements` advisory lists, `status` counts, MCP `mentions` (`crates/plumb/src/mcp/tools.rs`); the inbound prefilter in the post-edit path includes path mentions of the edited file.
- [ ] T031 [US2] JSON `kind: "path"` (schemas regenerated), text rendering, `docs/mentions.md` section "Paths".
- [ ] T032 [US2] Determinism: path fixtures in `sweep_006`.

**Checkpoint**: US2 independently testable; SC-001 met on the onboarding fixture.

---

## Phase 5: User Story 3 — Not-a-link records, scoped names, case (P1)

**Goal**: FR-020–FR-028. **Independent test**: spec US3 Independent Test (SC-002).

### Tests (write first, must fail)

- [ ] T033 [P] [US3] Fixtures `tests/fixtures/notlinks-basic/` (records applying, dismissed status, unused records), `tests/fixtures/notlinks-union-merge/` (unsorted, duplicates, conflict), `tests/fixtures/notlinks-malformed/` (each malformed case) with hand-written findings and exit codes (contracts/files.md table).
- [ ] T034 [P] [US3] Fixture `tests/fixtures/names-scoped/` (two documents sharing a name with disjoint scopes; a scope by `type:`; `case = "ignore"` with three spellings; a value ambiguous in one scope only) and schema-error cases in `tests/fixtures/mentions-schema-errors/` (`empty-scope`, bad `case`, unknown `type:`, duplicate field in string and table form).
- [ ] T035 [P] [US3] CLI tests `crates/plumb/tests/cli_notlink.rs`: `notlink` add/refuse/prune/normalize goldens; record survives an unrelated edit of the same section (FR-023) and becomes unused when the text is removed; `rename-id` rewrites records in one step (`crates/plumb/tests/cli_edit.rs` extension); MCP `notlink` tool in `crates/plumb/tests/mcp.rs`; invariance: adding records and scopes changes no result or exit code of non-mention commands (extend `crates/plumb/tests/mentions_invariance.rs`, US3 scenario 8, FR-062).
- [ ] T035a [P] [US3] Onboarding acceptance `crates/plumb/tests/onboarding_notlinks.rs`: record every line of `tests/fixtures/onboarding/expected/false-suggestions.jsonl` with `plumb notlink`; none is listed by `plumb mentions`, also after an unrelated edit to each mentioning section; every other planted mention is still listed (SC-002).

### Implementation

- [ ] T036 [US3] `crates/plumb-core/src/notlinks.rs` on `record_file.rs` (data-model.md `Notlink.reason` non-empty, key `(from, to, text)`): read, check, render, prune, normalize; findings in `crates/plumb-core/src/validate/` (`notlinks.*`), input error kind `notlinks`.
- [ ] T037 [US3] `EditPlan.notlinks` in `crates/plumb-core/src/edit/mod.rs`, `fs::apply_plan` and `load_state_files` in `crates/plumb/src/fs.rs`; `rename_in_notlinks` in `crates/plumb-core/src/edit/rename.rs`.
- [ ] T038 [US3] `MentionStatus::Dismissed` and `notlink_command` in `crates/plumb-core/src/mentions.rs`; dismissed mentions excluded from hooks, impact, requirements, status counts and next step; `--all` lists dismissed and `unused_notlinks`.
- [ ] T039 [US3] Parse the `[mentions] names` table form with scope and case in `crates/plumb-core/src/schema/parse.rs` (contracts/schema-toml.md errors); scoped resolution and case folding in `MentionIndex` (FR-028), ambiguity per scope set.
- [ ] T040 [US3] Command `notlink` in `crates/plumb/src/cli.rs` and `crates/plumb/src/commands/notlink.rs`; MCP tool `notlink` (`crates/plumb-core/src/mcp_tools.rs`, `crates/plumb/src/mcp/tools.rs`); JSON results and schemas; text rendering; `.gitattributes` line in setup docs and `docs/lock-format.md`.
- [ ] T041 [US3] Determinism: notlinks and scoped-name fixtures in `sweep_006`.

**Checkpoint**: US3 independently testable; SC-002 met for the onboarding fixture's planted false
suggestions recorded by `notlink`.

---

## Phase 6: User Story 4 — Review all suggestions and apply them in one command (P1)

**Goal**: FR-040–FR-047. **Independent test**: spec US4 Independent Test (SC-004).

### Tests (write first, must fail)

- [ ] T042 [P] [US4] Fixture `tests/fixtures/review-apply/` with a review file deciding every suggestion and `bad-reviews/` (one file per refusal code of contracts/files.md except `review.accept-undefined`, which is tested in T057, plus a file with several bad lines, plus a re-apply of an already-applied file with rejects → counted, nothing written), hand-written expected results.
- [ ] T043 [P] [US4] Equivalence test `crates/plumb/tests/review_apply_equivalence.rs`: applying the review file produces byte-identical files to the sequence of `plumb link` (in key order) and `plumb notlink` calls, on `review-apply` and on `tests/fixtures/onboarding/` with `expected/decisions.jsonl`; second apply writes nothing; partial files leave undecided suggestions untouched; no reference exists without an accept line (FR-045).
- [ ] T044 [P] [US4] Refusal tests `crates/plumb/tests/cli_mentions_review.rs`: every bad review → exit 1, nothing written (files and `plumb.notlinks` byte-identical), every bad line listed sorted; spec US4 scenario 7: a combined `constraint.max` violation from two accepts, each acceptable alone, is refused with `review.link-refused` on both lines and nothing written (research R11); MCP `mentions_apply` same results.

### Implementation

- [ ] T045 [US4] `crates/plumb-core/src/review.rs`: review lines (data-model.md `ReviewLine.locations`, `ReviewLine.decision` always null), decision parsing (`Decision`), all checks of contracts/files.md, in-memory application with the split link (T012), one validation, refusal attribution (`LineRefusal`), `ApplyOutcome` counts.
- [ ] T046 [US4] CLI `mentions --review` and `mentions --apply <file|->` in `crates/plumb/src/cli.rs` and `crates/plumb/src/commands/mentions.rs` (mutual exclusion exit 2), writes through `fs::apply_plan`.
- [ ] T047 [US4] MCP: `review` option on `mentions` and the `mentions_apply` tool with an input schema that forbids a null decision (contracts/mcp.md); guidance `fix-review`.
- [ ] T048 [US4] Guide sections "Onboarding an existing knowledge base", "Not a link" and "plumb's block in instruction files" in `crates/plumb-core/src/guide.rs` (contracts/mcp.md); guide and plugin goldens; `guide --check` / `plugin --check`.
- [ ] T049 [US4] JSON schemas `schemas/mentions-review.schema.json`, `schemas/mentions-apply.schema.json`; text rendering; `docs/mentions.md` section "Review and apply".
- [ ] T050 [US4] Determinism: review output and apply edits in `sweep_006` (shuffled listing, 1 and 8 threads).

**Checkpoint**: US4 independently testable; the onboarding fixture is fully linked by review +
apply + validate + lock (SC-004).

---

## Phase 7: User Story 5 — Undefined citations; scoped numberings (P2)

**Goal**: FR-030–FR-036. **Independent test**: spec US5 Independent Test (SC-003, SC-005).

### Tests (write first, must fail)

- [ ] T051 [P] [US5] Fixture `tests/fixtures/numbering/`: register `docs/decisions.md` (table rows, a header row, emphasis around keys, a row citing another key), a list-based register, a heading-based register, two scoped `B` numberings, planted undefined citations (`ADR-100` against keys `ADR-1`…`ADR-99`; `ADR-7a` as an expected non-citation, no token boundary), a duplicate key, `case = "ignore"`, an intentional undefined citation recorded in `plumb.notlinks`; variant with `undefined = "finding"`; hand-written expected mentions, citations and findings.
- [ ] T052 [P] [US5] Fixture `tests/fixtures/numbering-schema-errors/`: invalid pattern (lookaround, backreference, anchor), pattern matching empty, missing description, unknown register type, empty scope, bad name; unknown register ID as a finding (`numbering.unknown-register`).
- [ ] T053 [P] [US5] Onboarding acceptance `crates/plumb/tests/onboarding_numbering.rs`: `expected/undefined.json` and `expected/b-numbering.json` matched exactly (SC-003, SC-005); invariance: advisory citations change no exit code; with `undefined = "finding"` validate exits 1 with exactly those findings.

### Implementation

- [ ] T054 [US5] `crates/plumb-core/src/numbering.rs`: pattern-subset lexical check and compilation with `regex` (`unicode(false)`, research R6), definitions from `TextBlock.form` (FR-031; data-model.md `Definition.form`), `KeyIndex`, `numbering.duplicate`, `numbering.unknown-register`.
- [ ] T055 [US5] Parse `[numberings.<name>]` in `crates/plumb-core/src/schema/parse.rs` with every error code of contracts/schema-toml.md.
- [ ] T056 [US5] Citations in `crates/plumb-core/src/mentions.rs`: fourth candidate source with tie order Address > Key > Name > Term, resolution per FR-033 with scopes (T011), `key` mentions, `UndefinedCitation` with deterministic hint, `ambiguous_keys`, dismissal via `plumb.notlinks` (`to = <numbering>:<key>`), `citation.undefined` findings for `undefined = "finding"` in `crates/plumb-core/src/validate/`.
- [ ] T057 [US5] Outputs: `mentions` fields `undefined`, `ambiguous_keys`, counts; status `mentions.undefined`; post-edit block with the undefined citations of the edited file only (hook test: an undefined citation in another file, even one citing a key of the edited register, is not listed; FR-036); MCP; review lines with `kind: "undefined"` (reject-only; the `review.accept-undefined` bad-review fixture and test are written first in this task); schemas and rendering.
- [ ] T058 [US5] Guide section "Numbered items" (schema-derived) in `crates/plumb-core/src/guide.rs`; `docs/mentions.md` section "Numberings".
- [ ] T059 [US5] Determinism: numbering fixtures in `sweep_006`.

**Checkpoint**: US5 independently testable; exit gate passes.

---

## Phase 8: User Story 6 — Address a single entry of a large register (P3) [LAST]

**Goal**: FR-050–FR-055. **Independent test**: spec US6 Independent Test (SC-008). Starts after the
US5 checkpoint passes; lowest priority but part of this spec (lead decision 2026-11-29).

### Tests (write first, must fail)

- [ ] T060 [P] [US6] [LAST] Fixture `tests/fixtures/entries/` (table, list and heading registers with `entries = true`; references to entries from frontmatter and markers; an inline reference marker in a row; a marker in a non-entry row → `marker.misplaced`; a key outside the alphabet → `entries-key-alphabet`), with expected graph, lock and snapshot lines.
- [ ] T061 [P] [US6] [LAST] Staleness tests `crates/plumb/tests/cli_entries.rs` on the 10,000-line register of the onboarding generator: change `ADR-13` → nothing stale; change `ADR-12` → exactly its dependents, old/new text of the row only; `requirements` shows the row only (SC-008); `impact` of an entry includes owner dependents; `rename-id` of an entry address; link from an entry source writes the inline marker.

### Implementation

- [ ] T062 [US6] [LAST] `Address` entry form `<doc-id>@<key>` in `crates/plumb-core/src/model.rs` (data-model.md `Address`, key alphabet `[A-Za-z0-9._-]+`; schema error `entries-key-alphabet` in `crates/plumb-core/src/schema/parse.rs`), parsing everywhere addresses are accepted (CLI targets, markers, frontmatter refs, MCP).
- [ ] T063 [US6] [LAST] Entry nodes and `Contains` edges in `crates/plumb-core/src/graph.rs`; entry fingerprints in `crates/plumb-core/src/canon.rs`; lock lines in `crates/plumb-core/src/lockfile.rs`; `stale::current_fingerprints`; snapshot `node_text` entry branch.
- [ ] T064 [US6] [LAST] Inline reference markers inside entries (`crates/plumb-core/src/parse/markdown.rs`) and `link` with an entry source (`crates/plumb-core/src/edit/link.rs`); `rename-id` for entry addresses (`crates/plumb-core/src/edit/rename.rs`), rewriting the key in the definition.
- [ ] T065 [US6] [LAST] `key` mentions target entries; `coverage` node kind `entry`; `view` shows entries; JSON `kind: "entry"`; schemas; guide addressing text.
- [ ] T066 [US6] [LAST] Determinism and benchmark: entries fixtures in `sweep_006`; gungraun case for a 10,000-line register.

**Checkpoint**: US6 independently testable; exit gate passes.

---

## Phase 9: Polish & Cross-Cutting Concerns

- [ ] T067 [P] gungraun benchmarks in `crates/plumb-core/benches/instructions.rs` (full validation and graph build on the `--onboarding` corpus with register and numberings, path + key scan, post-edit with mentions, apply of 1,500 decisions) and wallclock numbers on reference hardware in `docs/benchmarks.md` "Onboarding (006)"; confirm FR-063 / SC-009.
- [ ] T068 [P] Full determinism sweep `sweep_006` over every new fixture and output; a golden-diff test asserting that, for pre-006 fixtures, the only differences from the 0.1.1 goldens are the additive fields and guide text listed in contracts/cli.md and contracts/mcp.md, and no exit code or finding changed (SC-010).
- [ ] T069 [P] Docs: `docs/mentions.md` complete, README commands table (`notlink`, `mentions --review|--apply`), `docs/lock-format.md` (`plumb.notlinks`), `docs/exit-codes.md`, `CHANGELOG.md` entry for 006 (additive within format 1; new kind and status values; forward-compatibility note: a lock with entry lines, produced only by schemas with `entries = true`, is rejected by plumb older than 006).
- [ ] T070 Constitution review of `git diff main...HEAD` (Principles I–VIII, plan.md "Under strain") recorded in plan.md Complexity Tracking.
- [ ] T071 Quickstart run (`specs/006-corpus-onboarding/quickstart.md` sections 1–5) on a scratch copy of the onboarding fixture; record the outcome in quickstart.md.

---

## Phase 10: Acceptance — A/B agent evaluation ([LEAD], eval repository branch `002-agent-eval`)

- [ ] T072 [LEAD] Add scenario `onboard` to the eval harness (research R14): the synthetic onboarding fixture without references, task "declare the references this knowledge base relies on and lock it", truth set from `tests/fixtures/onboarding/expected/`, scripted grading (plumb tool calls, cost, recall, precision, references without an accept line).
- [ ] T073 [LEAD] Run Claude only, same model, prompt and budget: arm A plumb 0.1.1 plugin, arm B plumb with 006, 3 runs each; write `evals/agent/results/after-006.md` and judge SC-004 and SC-007; report to the owner before any merge to main.

---

## Dependencies & Execution Order

- **Phase 1 → Phase 2 → stories.** T004 can stop the feature (stop-and-report rule).
- **US1** and **US2** depend only on Phase 2; they can run in parallel.
- **US3** depends on Phase 2 (T007, T010, T011).
- **US4** depends on US3 (rejections write `plumb.notlinks`) and T012; accepts alone could be
  tested earlier, but the story is delivered whole.
- **US5** depends on Phase 2 (T008, T010, T011) and, for undefined-citation dismissal and review
  lines, on US3/US4; its core (numbering, citations) can start in parallel with US3.
- **US6** [LAST] depends on US5 (definitions); starts after the US5 checkpoint passes.
- **Polish** after the last delivered story; **Acceptance** after Polish.

## Parallel Example: Wave after Phase 2

```text
Builder A: T014–T025 (US1)
Builder B: T026–T032 (US2)
Builder C: T051–T055 (US5 core: fixtures, numbering.rs, schema parse)
Builder D: T033–T041 (US3), then T042–T050 (US4)
```

Within a story, all test tasks marked [P] run in parallel; implementation tasks touching the same
file (`mentions.rs`, `schema/parse.rs`) are sequential.

## Implementation Strategy

1. **MVP**: Phase 1–2, US1 + US2: instruction files in the corpus and their hub links visible.
2. **Onboarding cost**: US3 + US4: false suggestions cleared, one-command apply (SC-002, SC-004).
3. **Correctness signal**: US5 (SC-003, SC-005).
4. **Depth**: US6 after the US5 checkpoint; the A/B run (Phase 10) uses the build with US6.
5. Each story ends at a checkpoint reviewed before the next one starts.

## Notes

- Task counts: Setup 5, Foundational 8, US1 12, US2 7, US3 10, US4 9, US5 9, US6 7 [LAST],
  Polish 5, Acceptance 2 — 74 in total.
- No task changes 001–005 behaviour for corpora without the new inputs (T006 guard).
