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

- [X] T001 Add an `--onboarding` mode to `crates/plumb-fixtures/src/generate.rs` and `crates/plumb-fixtures/src/main.rs` on its own RNG stream (`seed ^ ONBOARDING_STREAM`; seed-1 output of `generate` unchanged, `seed_one_is_stable` still passes): an `instructions` document type, root and nested `CLAUDE.md`/`AGENTS.md`/`GEMINI.md` with frontmatter whose text points to documents by backticked paths (with distractors: globs, `:line` suffixes, fenced blocks, outside paths), markdown links between documents, a `docs/decisions.md` register (table rows `ADR-1`…`ADR-n`, scalable to 10,000 lines), two registers reusing `B1`, `B2`, … with scoped numberings, planted undefined citations, a glossary with a common-word `label` name field, and no declared references for the onboarding links. Output byte-identical per seed (extend the generator's determinism test). The generated schema is `EXAMPLE_SCHEMA` (`include_str!` of the example) plus additions: add `[doc_types.instructions]` only when the example lacks it, so the generator works before and after T022 (no duplicate TOML table; unit test for both cases). `seed_one_is_stable` fingerprints files and lock only, so the example-schema change does not move it.
- [X] T002 [P] Generate and commit `tests/fixtures/onboarding/` (seed 6, about 300 files, including the 10,000-line `docs/decisions.md` register with keys `ADR-1`…`ADR-1999` and planted undefined citations outside that range) with the exact regeneration command in `tests/fixtures/onboarding/README.md`, and write the hand-checked truth set `tests/fixtures/onboarding/expected/` (`hub-links.txt`, `path-negatives.txt`, `false-suggestions.jsonl`, `undefined.json`, `b-numbering.json`, `decisions.jsonl` with one accept/reject per suggestion). Review every expected line by hand against the corpus text.
- [X] T003 Spike (adds `regex` to `crates/plumb-core/Cargo.toml` with its one-line reason): prototype path-source recording (`CodeSpan`, `LinkDest`, data-model.md `CodeSpan.text`, `LinkDest.dest`) in `crates/plumb-core/src/parse/markdown.rs`, the path resolver (research R5) and a numbering scan with `regex` (R6) behind a non-public function; add wallclock cases to `crates/plumb-core/benches/wallclock.rs` (paths + keys full scan, post-edit inbound, apply of 1,500 decisions in memory) on the generated 2,000-file `--onboarding` corpus.
- [X] T004 Measure T003 and record the numbers in `docs/benchmarks.md` (new "Onboarding (006)" section) and in `specs/006-corpus-onboarding/research.md` R13 ("Measured"). **Stop** per the rule above.
- [X] T005 [P] Check that no existing fixture, example or eval schema uses `@` in a reference target, a `[numberings]` table, a file named `plumb.notlinks`, or the table form of `[mentions] names`; record the result in research.md R12.

**Checkpoint**: budgets confirmed (or the lead has decided).

---

## Phase 2: Foundational (Blocking Prerequisites, no behaviour change)

**Purpose**: shared types and refactors that every story needs; all existing goldens stay
byte-identical.

- [X] T006 Write the failing guard test `crates/plumb/tests/guard_006.rs`: every existing fixture's `validate`, `graph`, `mentions --all`, `lock` (in a temp copy) and `status` JSON stays byte-identical to the committed goldens after the foundational refactors (Phase 2 changes no output; SC-010's additive differences start in the stories).
- [X] T007 [P] Add `crates/plumb-core/src/record_file.rs`: generic JSON-lines record file (header, `line()`, `key()`, conflict predicate, read with `Malformed`, check → not-canonical/conflicts/malformed, canonical render), with unit tests mirroring `acks.rs`'s cases; acks and escalations are not migrated (research R10).
- [X] T008 [P] Extend `TextBlock` in `crates/plumb-core/src/parse/markdown.rs` with `form` and `range` (data-model.md `TextBlock.form`, `TextBlock.range`; research R7), tracking list-item starts on `Tag::Item` and table header rows; unit tests for tight/loose lists, nested lists, header rows.
- [X] T009 Record `CodeSpan` (after T008, same file) and `LinkDest` (data-model.md `CodeSpan.block`, `CodeSpan.at`, `LinkDest.fragment`) in the same pass, with owners by source offset (innermost section or file, the rule `assign_owners` uses, research R4) in `crates/plumb-core/src/parse/mod.rs` (promote the T003 prototype); change `TextCollector::close` (`parse/markdown.rs:134-143`) to keep a block that holds a code span or link destination (so a code-span-only list item has a `CodeSpan.block`); the 003 `\0` boundaries stay as they are, and T006 confirms no existing output changes.
- [X] T010 Schema types (after T011) in `crates/plumb-core/src/schema/mod.rs`: `NameSource`, `Scope`, `CaseRule`, `Numbering` (data-model.md `Numbering.pattern`, `Numbering.undefined`, `Numbering.entries`), `MentionsConfig.names: Vec<NameSource>`; the 003 string form maps to `NameSource { scope: All, case: Exact }`. Parsing comes per story.
- [X] T011 [P] Add `crates/plumb-core/src/scope.rs` (compiled `GlobSet` + doc types, per-document membership bitset, research R9) and add `globset` to `crates/plumb-core/Cargo.toml` with a one-line reason in the commit message (`regex` comes with T003).
- [X] T012 Split `crates/plumb-core/src/edit/link.rs` into local checks and a pure text edit (research R11); `link` keeps its exact behaviour (existing `cli_edit.rs` goldens unchanged).
- [X] T013 Add the new rule codes to `crates/plumb-core/src/validate/finding.rs` (`marker.in-managed-block`, `managed-block.damaged`, `numbering.duplicate`, `numbering.unknown-register`, `citation.undefined`), the `notlinks.*` problem codes in `crates/plumb-core/src/notlinks.rs` (not validate rules), and `InputErrorKind::Notlinks` in `crates/plumb-core/src/lib.rs` (raised only by the mention-state readers of spec FR-025 (a)), unused until their stories.

**Checkpoint**: T006 passes; foundation ready. US1, US2 and US5 can start in parallel; US3 after
T007 and T010; US4 after US3.

---

## Phase 3: User Story 1 — Instruction files are corpus documents; plumb's block is plumb's own (P1) 🎯 MVP

**Goal**: FR-001–FR-009. **Independent test**: spec US1 Independent Test.

### Tests (write first, must fail)

- [X] T014 [P] [US1] Fixtures `tests/fixtures/instruction-files/` (root `CLAUDE.md`, `AGENTS.md` with frontmatter, text and a managed block; nested `GEMINI.md`; a CRLF `AGENTS.md` variant; a block-only `AGENTS.md`; a block before frontmatter) and `tests/fixtures/managed-block-broken/` (each `Damage` case; a `plumb:requires` marker inside the block), with hand-written expected findings. Also: marker lines inside a fenced code block and inside a blockquote (content, no block, no finding; FR-002a) and a file whose fence contains marker lines plus a real block (plugin refusal case for T016).
- [X] T015 [P] [US1] Canon fixture pairs in `crates/plumb-core/tests/canon_managed_block.rs`: block changed or removed → identical file and section fingerprints, `src` and snapshot text; block added → identical fingerprints, and identical `src`/snapshot text only when the original already ends with a blank line (otherwise they change, which FR-007's refresh handles); block change plus a text change elsewhere → only that change (FR-002).
- [X] T016 [P] [US1] CLI tests (including `plumb plugin` exit 5 `managed-block` on each damaged fixture, FR-005) in `crates/plumb/tests/cli_instruction_files.rs`: validate goldens; `plumb plugin --host all` not refused and frontmatter preserved byte for byte (FR-007, FR-007a); lock, then rewrite the block with different content (as a newer plumb would), `lock --check` matches and `stale` is empty (SC-006); `plugin-in-corpus` still raised for the skill and settings paths (snapshot `claude_guard__plugin_in_corpus.snap` unchanged); `mentions --all` lists nothing from the block; 0.1.1 schema behaves as before. First write (H4/FR-007): a locked, untouched `AGENTS.md` ending with no newline, one newline and a blank line, each LF and CRLF → after `plumb plugin`, `plumb.lock` `src` refreshed in the same write, file not touched, `lock --check` matches; with the file already touched → stays touched, neither lock `src` nor snapshot records changed; without a lock → no lock written. Plugin refuses with `managed-block` (exit 5) when its line-based location and the corpus reading disagree (T014 fence case). Rewrite the 005/0.1.1 tests that assert refusal: `gemini_pointer_in_corpus_is_refused` (`crates/plumb/tests/cli_plugin_hosts.rs:744`) and `all_pointer_in_corpus_names_agents_md` (`:1273`) become "not refused, block written, frontmatter kept", with a new case that a skill path in the corpus is still refused; `schema_including_instruction_files()` (`:734`) follows the new example exclude line. Lock/snapshot refresh (FR-007): `AGENTS.md`'s file node and its last section are hard-reference targets of another document (snapshot records present); after the first write both `src` and those snapshot records are refreshed, fingerprints unchanged, `lock --check` matches (lock and snapshot); `--host all` writing first blocks into `AGENTS.md` and `GEMINI.md` in one run (one lock write, one snapshot write, both listed in `paths` with kinds `lock`/`snapshot`); an unreadable `plumb.lock` and an unparseable `plumb.snapshot` with a first corpus block write planned → refused before writing, exit 5, nothing written; the same broken lock with no corpus block file (e.g. only `.claude/…` and a non-corpus `AGENTS.md`) and with `--check` → plugin as 005, lock never read; a state file whose bytes do not change (no hard-reference target in the file) is not listed; `plumb plugin --check` lists neither file; a file ending inside an unclosed code fence, and one ending inside an open HTML comment → refused with `managed-block` (FR-005); a mixed-line-ending `AGENTS.md` (LF and CRLF lines) → every byte outside the block identical after first write and rewrite. Batch failure: the fault is injected through a test-only hook in `fs::apply_plan`, compiled only with the `fault-injection` cargo feature of the `plumb` crate (declared as `[features] fault-injection = []` in `crates/plumb/Cargo.toml`, off by default, so never in release builds; the test is gated `#[cfg(feature = "fault-injection")]` and CI gains a step `cargo test -p plumb --features fault-injection --test cli_instruction_files` next to the existing `--features json-schema` step in `.github/workflows/ci.yml`) and armed by the environment variable `PLUMB_FAULT_TEMP_WRITE=plumb.lock`, which makes the temporary write of that target fail; expected: the corpus block file is not replaced, `plumb.lock`/`plumb.snapshot` unchanged, the non-corpus paths written before stay `written` and the corpus paths are `not-written`, exit 5; a refusal found during checks (e.g. unreadable snapshot) leaves every path, non-corpus ones included, unwritten. A run without a corpus block file (corpus root not the project root) produces the same paths, bytes and states as 005 (golden).

### Implementation

- [X] T017 [US1] Public `locate_range` in `crates/plumb-core/src/managed_block.rs` over the private `locate`, and the marker text and `Damage` classification shared with the parser (research R1, R2); plugin behaviour unchanged until T021.
- [X] T018 [US1] (after T019) In `crates/plumb-core/src/parse/mod.rs`: compute (from T019's parser-aware location) `Document.managed` (data-model.md `Document.managed`), `managed-block.damaged` findings, `src` without the block, and the plumb-owned file rule (counted in `Parsed.plumb_owned_files`, data-model.md; FR-006).
- [X] T019 [US1] In `crates/plumb-core/src/parse/markdown.rs`: recognize the managed block from top-level HTML blocks only (FR-002a; marker lines in code, blockquotes or list items are content) and skip events inside its range (no text blocks, headings, markers, code spans, link destinations); `marker.in-managed-block` for `plumb:` comments there (FR-003, FR-004).
- [X] T020 [US1] In `crates/plumb-core/src/canon.rs`: drop tokens in the managed range for file and section fingerprints; in `crates/plumb-core/src/snapshot.rs`: cut the block from `node_text` (FR-002).
- [X] T021 [US1] In `crates/plumb/src/commands/plugin.rs` `in_corpus`: skip Markdown managed-block paths (research R3; FR-007); update the refusal docs in `docs/hosts.md` and `docs/exit-codes.md`. Also (research R3, contracts/cli.md "plumb plugin result additions"): restructure the write loop (today every path via `settings::write`, around lines 330-345): run every refusal check of the run before any write; keep 005's `settings::write` path, unchanged, for every path outside the corpus, written first in 005's order; add a raw-content file kind to `FileEdit`/`fs::apply_plan` (`crates/plumb-core/src/edit/mod.rs`, `crates/plumb/src/fs.rs`: `before: Option<raw>` — `None` must still be absent, `Some` must equal the raw bytes on disk — content written unchanged; data-model.md `FileEdit`); write the corpus batch last in one `fs::apply_plan` call rooted at the corpus root: raw-content block files inside the corpus, `plumb.lock` with that file's `src` and `plumb.snapshot` with that file's records' text, for files untouched against the committed lock; assert that corpus block paths have no directory component (they are at the corpus root, so the batch never creates directories); report a batch failure after the non-corpus writes as `ApplyError` (`written`/`not-written`) (research R3); read the lock and snapshot only when a first corpus block write is planned and refuse with exit 5 when an existing one cannot be read or parsed then (every other run, including `--check`, as 005); block files are written byte-exact through the raw-content kind (no CRLF re-encoding by `planned_bytes`); list `plumb.lock`/`plumb.snapshot` only when their bytes change; add `lock`/`snapshot` result kinds; parse the planned new text and refuse when the appended block would not be read as a block; compare `managed_block::locate_range` with the parser-aware location and refuse with `managed-block` when they differ. Docs to change: `docs/exit-codes.md:65` (plugin-in-corpus no longer for `AGENTS.md`/`GEMINI.md`; new refusal case), `docs/hosts.md:43-44`, `docs/claude-code.md:76`, README "Set up" (lines 76-78). Also (fault injection for T016): add the `#[cfg(feature = "fault-injection")]` hook in `fs::apply_plan` (`crates/plumb/src/fs.rs`) that fails the temporary write of the target named by `PLUMB_FAULT_TEMP_WRITE`, declare `[features] fault-injection = []` in `crates/plumb/Cargo.toml`, and add to `.github/workflows/ci.yml` the steps `cargo test -p plumb --features fault-injection --test cli_instruction_files` and `cargo clippy -p plumb --all-targets --features fault-injection -- -D warnings`.
- [X] T022 [US1] Example schema `examples/schema/plumb.toml`: drop `AGENTS.md`, `CLAUDE.md`, `GEMINI.md` from exclude, add the `instructions` type with `dir = "."` (FR-008; contracts/schema-toml.md); fix `plumb new` in `crates/plumb-core/src/edit/new.rs` so `dir = "."` writes `<slug>.md` at the corpus root instead of panicking on `RelPath::new` (bug fix with a fixture `tests/fixtures/new-root-dir/` and a CLI test in `crates/plumb/tests/cli_edit.rs`); `frontmatter.missing` fix shows the frontmatter to add and lists the schema's declared document types, with no file-name-based guess (FR-001a, US1 scenario 9; Principle II).
- [X] T022a [US1] Example-schema ripple (research R16): copy the new example TOML into the block of `specs/001-plumb-consistency-cli/contracts/schema-toml.md` (`example_schema_matches_contract`); update every fixture `plumb.toml` that extends the example (82 carry the exact exclude line today; `fixture_schemas_extend_the_example_schema` in `crates/plumb-core/tests/schema.rs`) with the new exclude line and the `instructions` type, no new `DELIBERATE_DEVIATIONS`; update `tests/fixtures/invoicing/README.md` ("byte copy" note) and `examples/hosts/*`; regenerate and review by hand every guide, skill and host golden derived from the example (`tests/fixtures/guide/example/expected-SKILL.md` and the plugin/host snapshots), whose only change is the `instructions` doc-type section (an allowed SC-010 difference, listed in T068's allow-list). Also update the tests that use the literal old exclude line: `crates/plumb/tests/cli_plugin.rs:572` and `:607`, `crates/plumb/tests/claude_guard.rs:789`, `crates/plumb/tests/cli_basics.rs:357` (each `.replace()`/`assert!(contains)` on it); after that update the `claude_guard__plugin_in_corpus.snap` guard snapshot stays unchanged (T016's claim holds only together with this).
- [X] T023 [US1] JSON: `plumb_owned_files` in the validate result (`crates/plumb-core/src/output.rs`), schemas regenerated; text rendering in `crates/plumb/src/render.rs`.
- [X] T024 [US1] Migration docs: README "Set up", `CHANGELOG.md` (unreleased: instruction files back in the example, how to adopt from 0.1.1, FR-009; `plumb plugin` may now write `plumb.lock`/`plumb.snapshot` on a first block write, new result kinds `lock`/`snapshot`), `docs/hosts.md`.
- [X] T025 [US1] Determinism: add instruction-file fixtures and the plugin-in-corpus case to `sweep_006`.

**Checkpoint**: US1 independently testable; exit gate passes; reviewer confirms FR-007a with a
frontmatter-bearing `AGENTS.md` written by every host combination.

---

## Phase 4: User Story 2 — File paths in code and link targets count as mentions (P1)

**Goal**: FR-010–FR-014. **Independent test**: spec US2 Independent Test (SC-001).

### Tests (write first, must fail)

- [X] T026 [P] [US2] Fixture `tests/fixtures/path-mentions/` covering every positive and negative of contracts/syntax.md (relative to file, relative to root, leading `/`, `..`, fragment = anchor, fragment ≠ anchor, percent-encoding (`my%20file.md` does not resolve to `my file.md`), a list item whose only content is a code span (path mention with an inline mention marker in the same item applying), a reference-style link (location = the link) and an unused reference definition (nothing), reference links, images, `:12`, globs, trailing `/`, case mismatch, backslash, URL, whitespace, fenced block, excluded target, outside root, self mention, `plumb:` comment in a code span) with a hand-written expected mention list.
- [X] T027 [P] [US2] Core tests `crates/plumb-core/tests/path_mentions.rs` (resolution order, linked/marked by 003 rules, self rule) and the invariance test extension in `crates/plumb/tests/mentions_invariance.rs`: adding/removing path mentions changes no result or exit code of validate, check, stop hook, lock, stale, impact, requirements (FR-014; `ordinary-links` fixture result unchanged).
- [X] T028 [P] [US2] Onboarding acceptance `crates/plumb/tests/onboarding_paths.rs`: on `tests/fixtures/onboarding/`, path mentions from instruction files cover ≥ 90% of `expected/hub-links.txt` and none of `expected/path-negatives.txt` (SC-001).

### Implementation

- [X] T029 [US2] `PathIndex` and resolver in `crates/plumb-core/src/mentions.rs` (data-model.md `PathIndex`; research R5); `MentionKind::Path` hits from `CodeSpan`/`LinkDest`, with the mentioning item = the span's owner. Mentioning item by source offset as recorded in T009; block-scoped inline mention markers apply through the kept block (research R4). No percent-decoding.
- [X] T030 [US2] Wire path mentions through every 003 output: `mentions`, post-edit hook block (`crates/plumb/src/hook/mod.rs`), `impact`/`requirements` advisory lists, `status` counts, MCP `mentions` (`crates/plumb/src/mcp/tools.rs`); the inbound prefilter in the post-edit path includes path mentions of the edited file.
- [X] T031 [US2] JSON `kind: "path"` (schemas regenerated), text rendering, `docs/mentions.md` section "Paths".
- [X] T032 [US2] Determinism: path fixtures in `sweep_006`.

**Checkpoint**: US2 independently testable; SC-001 met on the onboarding fixture.

---

## Phase 5: User Story 3 — Not-a-link records, scoped names, case (P1)

**Goal**: FR-020–FR-028. **Independent test**: spec US3 Independent Test (SC-002).

### Tests (write first, must fail)

- [X] T033 [P] [US3] Fixtures `tests/fixtures/notlinks-basic/` (records applying, dismissed status, unused records), `tests/fixtures/notlinks-union-merge/` (unsorted, duplicates, conflict), `tests/fixtures/notlinks-malformed/` (each malformed case; expected: input error `notlinks` with exit 5, `complete: false` and the result still printed for `mentions` (all modes), `status`, `notlink` and MCP `mentions`/`status`/`mentions_apply`; `complete: false`, a `notlinks_problems` entry and unchanged exit code for `impact` and `requirements` (CLI and MCP), one notice line in the post-edit hook's mention block with exit 0; `validate`, `lock`, `stale`, `check` and stop-hook results and exit codes identical to the same fixture without the file; `rename-id` keeps the malformed line byte for byte and lists it in `notlinks_problems`) with hand-written findings and exit codes (contracts/files.md table).
- [X] T034 [P] [US3] Fixture `tests/fixtures/names-scoped/` (two documents sharing a name with disjoint scopes; a scope by `type:`; `case = "ignore"` with three spellings; a value ambiguous in one scope only) and schema-error cases in `tests/fixtures/mentions-schema-errors/` (`empty-scope`, bad `case`, unknown `type:`, duplicate field in string and table form).
- [X] T035 [P] [US3] CLI tests `crates/plumb/tests/cli_notlink.rs`: `notlink` add/refuse/prune/normalize goldens; record survives an unrelated edit of the same section (FR-023) and becomes unused when the text is removed; `rename-id` rewrites records in one step (`crates/plumb/tests/cli_edit.rs` extension); MCP `notlink` tool in `crates/plumb/tests/mcp.rs`; invariance: adding records and scopes changes no result or exit code of non-mention commands (extend `crates/plumb/tests/mentions_invariance.rs`, US3 scenario 8, FR-062).
- [X] T035a [P] [US3] Onboarding acceptance `crates/plumb/tests/onboarding_notlinks.rs`: record every line of `tests/fixtures/onboarding/expected/false-suggestions.jsonl` with `plumb notlink`; none is listed by `plumb mentions`, also after an unrelated edit to each mentioning section; every other planted mention is still listed (SC-002).

### Implementation

- [X] T036 [US3] `crates/plumb-core/src/notlinks.rs` on `record_file.rs` (data-model.md `Notlink.reason` non-empty, key `(from, to, text)`): read, check, render, prune, normalize; `notlinks_problems` (`notlinks.*` codes) reported by the readers of spec FR-025, not by validate; input error kind `notlinks` for the mention-state readers (FR-025 (a)); in the advisory lists of `impact`/`requirements` (CLI and MCP) `complete: false` and `notlinks_problems` with the exit code unchanged, in the post-edit hook one notice line and incomplete output (FR-025 (b)).
- [X] T037 [US3] `EditPlan.notlinks` in `crates/plumb-core/src/edit/mod.rs`, `fs::apply_plan` in `crates/plumb/src/fs.rs` and a separate `load_notlinks` used only by the FR-025 readers (not `load_state_files`); `rename_in_notlinks` in `crates/plumb-core/src/edit/rename.rs` (keeps malformed lines byte for byte, lists them in `rename-id`'s result `notlinks_problems`, never refuses).
- [X] T038 [US3] `MentionStatus::Dismissed` and `notlink_command` in `crates/plumb-core/src/mentions.rs`; dismissed mentions excluded from hooks, impact, requirements, status counts and next step; `--all` lists dismissed and `unused_notlinks`.
- [X] T039 [US3] Parse the `[mentions] names` table form with scope and case in `crates/plumb-core/src/schema/parse.rs` (contracts/schema-toml.md errors); scoped resolution and case folding in `MentionIndex` (FR-028), ambiguity per scope set.
- [X] T040 [US3] Command `notlink` in `crates/plumb/src/cli.rs` and `crates/plumb/src/commands/notlink.rs`; MCP tool `notlink` (`crates/plumb-core/src/mcp_tools.rs`, `crates/plumb/src/mcp/tools.rs`); JSON results and schemas; text rendering; `.gitattributes` line in setup docs and `docs/lock-format.md`.
- [X] T041 [US3] Determinism: notlinks and scoped-name fixtures in `sweep_006`.

**Checkpoint**: US3 independently testable; SC-002 met for the onboarding fixture's planted false
suggestions recorded by `notlink`.

---

## Phase 6: User Story 4 — Review all suggestions and apply them in one command (P1)

**Goal**: FR-040–FR-047. **Independent test**: spec US4 Independent Test (SC-004).

### Tests (write first, must fail)

- [X] T042 [P] [US4] Fixture `tests/fixtures/review-apply/` with a review file deciding every suggestion and `bad-reviews/` (one file per refusal code of contracts/files.md except `review.accept-undefined` and `review.strict-numbering`, which need `[numberings]` and are tested in T057; precedence cases per contracts/files.md, plus a file with several bad lines, plus a re-apply of an already-applied file with rejects → counted, nothing written), hand-written expected results.
- [X] T043 [P] [US4] Equivalence test `crates/plumb/tests/review_apply_equivalence.rs`: applying the review file produces byte-identical files to the sequence of `plumb link` (in key order) and `plumb notlink` calls, on `review-apply` and on `tests/fixtures/onboarding/` with `expected/decisions.jsonl`; second apply writes nothing; partial files leave undecided suggestions untouched; no reference exists without an accept line (FR-045).
- [X] T044 [P] [US4] Refusal tests `crates/plumb/tests/cli_mentions_review.rs`: every bad review → exit 1, nothing written (files and `plumb.notlinks` byte-identical), every bad line listed sorted; spec US4 scenario 7: a combined `constraint.max` violation from two accepts, each acceptable alone, is refused with `review.link-refused` on both lines and nothing written (research R11); MCP `mentions_apply` same results.

### Implementation

- [X] T045 [US4] `crates/plumb-core/src/review.rs`: review lines (data-model.md `ReviewLine.locations`, `ReviewLine.decision` always null), decision parsing (`Decision`), all checks of contracts/files.md, in-memory application with the split link (T012), one validation, refusal attribution (`LineRefusal`), `ApplyOutcome` counts. Refusal attribution as research R11: inserted reference line → that accept; `constraint.*` → every accept with that source and type; any other introduced finding → every accept in a file the finding names, else every accept line.
- [X] T046 [US4] CLI `mentions --review` and `mentions --apply <file|->` in `crates/plumb/src/cli.rs` and `crates/plumb/src/commands/mentions.rs` (mutual exclusion exit 2), writes through `fs::apply_plan`.
- [X] T047 [US4] MCP: `review` option on `mentions` and the `mentions_apply` tool with an input schema that forbids a null decision (contracts/mcp.md); guidance `fix-review`.
- [X] T048 [US4] Guide sections "Onboarding an existing knowledge base", "Not a link" and "plumb's block in instruction files" in `crates/plumb-core/src/guide.rs` (contracts/mcp.md); guide and plugin goldens; `guide --check` / `plugin --check`.
- [X] T049 [US4] JSON schemas `schemas/mentions-review.schema.json`, `schemas/mentions-apply.schema.json`; text rendering; `docs/mentions.md` section "Review and apply".
- [X] T050 [US4] Determinism: review output and apply edits in `sweep_006` (shuffled listing, 1 and 8 threads).

**Checkpoint**: US4 independently testable; the onboarding fixture is fully linked by review +
apply + validate + lock (SC-004).

---

## Phase 7: User Story 5 — Undefined citations; scoped numberings (P2)

**Goal**: FR-030–FR-036. **Independent test**: spec US5 Independent Test (SC-003, SC-005).

### Tests (write first, must fail)

- [X] T051 [P] [US5] Fixture `tests/fixtures/numbering/`: register `docs/decisions.md` (table rows, a header row, emphasis around keys, a row citing another key), a list-based register, a heading-based register (level-2 headings define keys; a level-1 title starting with a key defines nothing), two scoped `B` numberings, planted undefined citations (`ADR-100` against keys `ADR-1`…`ADR-99`; `ADR-7a` as an expected non-citation, no token boundary), a duplicate key, `case = "ignore"`, an intentional undefined citation of an advisory numbering recorded in `plumb.notlinks`; variant with `undefined = "finding"`; hand-written expected mentions, citations and findings. Strict-numbering cases (FR-035): a numbering with `undefined = "finding"` and an existing `plumb.notlinks` record for one of its citations (expected: never applied, listed as unused); a numbering with `case = "ignore"` cited as `adr-12` (matches), and a numbering `kpi` with pattern `KPI-[0-9]+` and `case = "ignore"` cited with U+212A KELVIN SIGN in place of `K` (must not match; same for U+017F LONG S against an `s` pattern).
- [X] T052 [P] [US5] Fixture `tests/fixtures/numbering-schema-errors/`: invalid pattern (lookaround, backreference, anchor), pattern matching empty, missing description, unknown register **type** (schema error, exit 3), empty scope, bad name, each forbidden construct of the grammar (`\w`, `\s`, lazy quantifier, `{m,}`, non-ASCII) with its exact position; unknown register **ID** as a finding (`numbering.unknown-register`).
- [X] T053 [P] [US5] Onboarding acceptance `crates/plumb/tests/onboarding_numbering.rs`: `expected/undefined.json` and `expected/b-numbering.json` matched exactly (SC-003, SC-005); invariance: advisory citations change no exit code; with `undefined = "finding"` validate exits 1 with exactly those findings.

### Implementation

- [X] T054 [US5] `crates/plumb-core/src/numbering.rs`: subset parser per contracts/schema-toml.md grammar (exact `invalid-pattern` positions, `pattern-matches-empty`, character set and 64-character length bound from the AST), compilation to an anchored `regex` with ASCII-only classes, and leftmost-longest-at-position matching over token-boundary candidate ends (research R6; unit test: `ADR-1|ADR-12` matches `ADR-12`), definitions from `TextBlock.form` (FR-031; data-model.md `Definition.form`), `KeyIndex`, `numbering.duplicate`, `numbering.unknown-register`. With `case = "ignore"`, expand every ASCII letter in literals and classes into its two-case class; never emit `(?i)` (research R6; unit test: KELVIN SIGN does not match `k`). Class expansion order under `ignore`: take the member set as written, add the other case of letters only, then complement a negated class (unit tests: `[^a-c]` with `ignore` rejects `B` and `b`; `[Z-a]` with `ignore` matches `z` and `A` and not `b`).
- [X] T055 [US5] Parse `[numberings.<name>]` in `crates/plumb-core/src/schema/parse.rs` with every error code of contracts/schema-toml.md.
- [X] T056 [US5] Citations in `crates/plumb-core/src/mentions.rs`: fourth candidate source with tie order Address > Key > Name > Term, resolution per FR-033 with scopes (T011), `key` mentions, `UndefinedCitation` with deterministic hint, `ambiguous_keys`, dismissal via `plumb.notlinks` (`to = <numbering>:<key>`) for advisory numberings only (FR-035), `citation.undefined` findings for `undefined = "finding"` in `crates/plumb-core/src/validate/`.
- [X] T057 [US5] Outputs: `mentions` fields `undefined`, `ambiguous_keys`, counts; status `mentions.undefined`; post-edit block with the undefined citations of the edited file only (hook test: an undefined citation in another file, even one citing a key of the edited register, is not listed; FR-036); MCP; review lines with `kind: "undefined"` (reject-only; the `review.accept-undefined` bad-review fixture and test are written first in this task); schemas and rendering. Status: open undefined citations shown in their own advisory line, never selecting a next step; golden with touched undefined citations and no unlinked mention (next step as without them; FR-036). Strict numbering (FR-035): `plumb notlink` on an undefined citation of it → `notlink.strict-numbering`, exit 1, while a `key` mention of the same numbering is reviewed, linked and dismissed normally (accept and reject in `--apply` succeed); `mentions --review` writes no line for it; `mentions --apply` with a line naming it → `review.strict-numbering` (also for an `accept` line, which would match `review.accept-undefined` too; precedence per contracts/files.md), nothing written; an existing record → unused in `mentions --all`.
- [X] T058 [US5] Guide section "Numbered items" (schema-derived) in `crates/plumb-core/src/guide.rs`; `docs/mentions.md` section "Numberings".
- [X] T059 [US5] Determinism: numbering fixtures in `sweep_006`.

**Checkpoint**: US5 independently testable; exit gate passes.

---

## Phase 8: User Story 6 — Address a single entry of a large register (P3) [LAST]

**Goal**: FR-050–FR-055. **Independent test**: spec US6 Independent Test (SC-008). Starts after the
US5 checkpoint passes; lowest priority but part of this spec (lead decision 2026-11-29).

### Tests (write first, must fail)

- [X] T060 [P] [US6] [LAST] Fixture `tests/fixtures/entries/` (table, list and heading registers with `entries = true`; references to entries from frontmatter and markers; an inline reference marker in a row; a marker in a non-entry row → `marker.misplaced`; a key outside the alphabet → `entries-key-alphabet`; a heading-defined key with `entries = true`: no entry node and no address, so `decisions@ADR-7` is an unknown target (refused by `plumb link`, `impact`, `rename-id`, `ack`; a finding in frontmatter and markers; no address mention in prose) with a suggestion naming the containing address; a citation of `ADR-7` resolves to the innermost addressable item containing the heading (anchored section, enclosing section or file); markers under the heading stay section markers with 001's `anchor.required` unchanged; an existing anchored register heading keeps its edges and acks when `entries` is switched on), with expected graph, lock and snapshot lines. Also entry addresses in `ack`, `escalate` (stale pair on an entry), `coverage` (selector node kind `entry`), `graph` (node `kind: "entry"`), `view` (entry nodes) with hand-written expectations.
- [X] T061 [P] [US6] [LAST] Staleness tests `crates/plumb/tests/cli_entries.rs` on the 10,000-line register of the onboarding generator: change `ADR-13` → nothing stale; change `ADR-12` → exactly its dependents, old/new text of the row only; `requirements` shows the row only (SC-008); `impact` of an entry includes owner dependents; `rename-id` of an entry address; link from an entry source writes the inline marker. Plus CLI and MCP cases for every FR-054 command not covered above: `plumb ack <dependent> --on decisions@ADR-12`, `plumb escalate … --on decisions@ADR-12`, `plumb coverage` with `entry` selectors, `plumb graph`, `plumb view` data, and the MCP `link`, `impact`, `requirements`, `stale`, `ack`, `escalate`, `coverage` tools with entry addresses (`crates/plumb/tests/mcp.rs`).

### Implementation

- [X] T062 [US6] [LAST] `Address` entry form `<doc-id>@<key>` in `crates/plumb-core/src/model.rs` (data-model.md `Address`, key alphabet `[A-Za-z0-9._-]+`; schema error `entries-key-alphabet` in `crates/plumb-core/src/schema/parse.rs`, decided from T054's AST character set), parsing everywhere addresses are accepted (CLI targets, markers, frontmatter refs, MCP).
- [X] T063 [US6] [LAST] Entry nodes and `Contains` edges in `crates/plumb-core/src/graph.rs`; entry fingerprints in `crates/plumb-core/src/canon.rs`; lock lines in `crates/plumb-core/src/lockfile.rs`; `stale::current_fingerprints`; snapshot `node_text` entry branch.
- [X] T064 [US6] [LAST] Inline reference markers inside entries (`crates/plumb-core/src/parse/markdown.rs`) and `link` with an entry source (`crates/plumb-core/src/edit/link.rs`); `<doc-id>@<key>` without an entry node is an unknown target everywhere (no heading alias; 001/FR-007b unchanged, contracts/syntax.md); `rename-id` for entry addresses (`crates/plumb-core/src/edit/rename.rs`), rewriting the key in the definition.
- [X] T065 [US6] [LAST] `key` mentions target entries; `coverage` node kind `entry`; `view` shows entries; JSON `kind: "entry"`; schemas; guide addressing text.
- [X] T066 [US6] [LAST] Determinism and benchmark: entries fixtures in `sweep_006`; gungraun case for a 10,000-line register.

**Checkpoint**: US6 independently testable; exit gate passes.

---

## Phase 9: Polish & Cross-Cutting Concerns

- [X] T067 [P] gungraun benchmarks in `crates/plumb-core/benches/instructions.rs` (full validation and graph build on the `--onboarding` corpus with register and numberings, path + key scan, post-edit with mentions, apply of 1,500 decisions) and wallclock numbers on reference hardware in `docs/benchmarks.md` "Onboarding (006)"; confirm FR-063 / SC-009. Done: `onboarding_*` cases; validation, `mentions` and the post-edit hook pass; `mentions --apply` of 1,500 misses 2 s on macOS (2.5 s, per-file `F_FULLFSYNC`; 444 ms without the sync), durability decision: per-file sync kept, FR-063's apply budget excludes the OS flush (444 ms of plumb's work).
- [X] T068 [P] Full determinism sweep `sweep_006` over every new fixture and output; a golden-diff test asserting that, for pre-006 fixtures, the only differences from the 0.1.1 goldens are the additive fields and guide text listed in contracts/cli.md and contracts/mcp.md, and no exit code or finding changed (SC-010). Precondition as SC-010: the golden-diff test covers pre-006 fixtures without path references; fixtures with markdown links or code spans naming corpus files (at least `validate-clean`, `ordinary-links`; the full list found by a scan committed with the test) get hand-written expected path mentions instead. Allowed differences also include the example-schema lines in fixture schemas and the `instructions` guide section (T022a). Done: `sweep_006_polish` in `determinism.rs`; `sc010_only_additive_differences_from_0_1_1` in `guard_006.rs` against `sc010_0_1_1.golden`, blessed from the 0.1.1 release binary (both binaries read today's fixture inputs, so the example-schema lines and guide sections are the same input); path fixtures `ordinary-links`, `validate-clean` (scan asserted by the test).
- [X] T069 [P] Docs: `docs/mentions.md` complete, README commands table (`notlink`, `mentions --review|--apply`), `docs/lock-format.md` (`plumb.notlinks`), `docs/exit-codes.md`, `CHANGELOG.md` entry for 006 (additive within format 1; new kind and status values; forward-compatibility note: a lock with entry lines, produced only by schemas with `entries = true`, is rejected by plumb older than 006).
- [X] T070 Constitution review of `git diff main...HEAD` (Principles I–VIII, plan.md "Under strain") recorded in plan.md Complexity Tracking.
- [X] T071 Quickstart run (`specs/006-corpus-onboarding/quickstart.md` sections 1–5) on a scratch copy of the onboarding fixture; record the outcome in quickstart.md.

---

## Phase 10: Acceptance — A/B agent evaluation ([LEAD], eval repository branch `002-agent-eval`)

- [X] T072 [LEAD] Add scenario `onboard` to the eval harness (research R14): the synthetic onboarding fixture without references, task "declare the references this knowledge base relies on and lock it", truth set from `tests/fixtures/onboarding/expected/`, scripted grading (plumb tool calls, cost, recall, precision, references without an accept line). Done on `002-agent-eval` (scenario `onboard`, scripted grader, self-test).
- [X] T073 [LEAD] Run Claude only, same model, prompt and budget: arm A plumb 0.1.1 plugin, arm B plumb with 006, 3 runs each; write `evals/agent/results/after-006.md` and judge SC-004 and SC-007; report to the owner before any merge to main. Done: arm A 0.1.1 mean 276.7 plumb calls, $2.23, recall 1.0; arm B 0.1.2 mean 20.0 calls (−92.8%), $1.33, recall 1.0, 0 references without accept, 0 hub links missed. SC-007 met; SC-004 met as worded (scripted path 4 invocations; agents used 16–26). Results in `evals/agent/results/after-006.md`; reported to the owner.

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

- Task counts: Setup 5, Foundational 8, US1 13, US2 7, US3 10, US4 9, US5 9, US6 7 [LAST],
  Polish 5, Acceptance 2 — 75 in total.
- No task changes 001–005 behaviour for corpora without the new inputs beyond SC-010's listed
  additive differences and the `plumb new` `dir = "."` fix (T006 and T068 guards).
