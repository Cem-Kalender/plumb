---

description: "Task list for 007: register precision"
---

# Tasks: register precision (declared definition forms and sections, emphasis-line definitions, path roots)

**Input**: Design documents from `/specs/007-register-precision/` (plan.md, spec.md, research.md,
data-model.md, contracts/, quickstart.md). The conventions of 001–006 apply unchanged.

**Tests**: MANDATORY (Constitution Principle VII; the project is test-first). In every story phase
the test tasks come first and must fail before implementation. Expectations are hand-written from
the spec and contracts (expected JSON, text and exit codes), never generated from the
implementation and then accepted. Each story has clean and broken fixture cases, insta JSON
goldens, and coverage in the determinism sweep (`sweep_007` in
`crates/plumb/tests/determinism.rs`: shuffled listing, 1 and 8 threads).

**Phase exit gate** (every phase): `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`,
`cargo test -p plumb-core --features json-schema` (committed `schemas/` match), and
`cargo bench --workspace --no-run`.

**Fixtures are synthetic**: every name and text is invented (`ADR-`, `RFC-`, `docs/decisions.md`,
`services/billing/`). Before every commit run the confidentiality grep the lead specifies.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: user story from spec.md (US1–US3)
- **[LEAD]**: run by the project lead, not by a builder

## Path Conventions

`crates/plumb-core/` (IO-free core), `crates/plumb/` (CLI), `tests/fixtures/`, `schemas/`,
`docs/`. Core tests in `crates/plumb-core/tests/`, CLI tests in `crates/plumb/tests/`, insta
snapshots under each crate's `tests/snapshots/`.

---

## Phase 1: Setup — hand-written fixtures and truth set (Shared)

**Purpose**: one synthetic corpus reproducing the three evidence patterns (research R10), used by
every story through schema variants, and one broken fixture.

- [X] T001 Write the corpus `tests/fixtures/register-precision/` (about 25 files, every file with frontmatter; `README.md` excluded by the schema): root `CLAUDE.md`; root register `docs/decisions.md` (ID `decisions-log`: an ID needs a slug after its prefix, research R10 "IDs") with an anchored section `adr-log` (`<!-- plumb:anchor adr-log -->`) holding a table with header row and rows `ADR-1` … `ADR-30`, a later section "Open questions" whose table rows start with `ADR-3 (scope of …)` and at least 4 more cited keys, and a later unrelated list whose first item starts with `ADR-40` (defined nowhere else); root `docs/policies.md`; `policies/*.md` citing `ADR-` keys including `ADR-40` and 3 planted dangling keys (`ADR-31`, `ADR-77`, `ADR-500`); sub-project `services/billing/` with `CLAUDE.md` and register `services/billing/docs/decisions.md` (ID `billing-decisions`) whose keys `RFC-1` … `RFC-40` are emphasis-line paragraphs (`*RFC-12 · accepted*` followed by decision text, some with a second paragraph, a table that defines nothing, a thematic break, a level-3 sub-heading after one entry) under one heading; guides `services/billing/docs/guide/*.md` citing `RFC-` keys (with 3 planted dangling keys `RFC-41`, `RFC-90`, `RFC-404`) and writing at least 10 sub-project-relative paths in code spans and link destinations, at least 5 of which (`docs/decisions.md`, …) also exist at the corpus root, plus `` `docs/policies.md` `` (root only), `` `/docs/decisions.md` `` and a `../` path. No document references an entry (the US2 tests add that reference with `plumb link` in a temporary copy, so every variant validates without it). Add `tests/fixtures/register-precision/README.md` describing every planted item with its line.
- [X] T002 [P] Schemas for T001: `tests/fixtures/register-precision/plumb.toml` (all three features: `adr` with `forms = ["table-row"]`, `sections = ["decisions-log#adr-log"]`; `rfc` with `forms = ["emphasis-line"]`, `entries = true`; `path_roots = [{ dir = "services/billing", description = … }]`), and the variants per research R10: `variants/none.toml` (both numberings without `forms`, `sections` or `entries`, no `path_roots`: 0.1.2 behaviour), `variants/us1.toml` (`none.toml` plus `adr`'s `forms` and `sections`), `variants/us2.toml` (only the `rfc` numbering, with `forms = ["emphasis-line"]` and `entries = true`; no `adr` numbering, so its false duplicates cannot block `lock`), `variants/us3.toml` (no numberings, plus `path_roots`), per contracts/schema-toml.md.
- [X] T003 [P] Hand-written truth set `tests/fixtures/register-precision/expected/`: `duplicates-0.1.2.json` (every `numbering.duplicate` that `none.toml` produces: both lines per open-question key), `undefined.json` (the planted dangling citations per numbering, with path, line, column, key; plus, listed explicitly with path and line, the register-internal occurrences that become citations: the `ADR-40` list item in `docs/decisions.md` and every policy citation of `ADR-40` (undefined under `us1.toml` and `plumb.toml` only), and under `none.toml` the 40 `*RFC-n*` lines of the billing register themselves; each entry tagged with the variants it holds for, so a test can filter by variant and numbering), `key-mentions.json` (every `RFC-` and `ADR-` `key` mention with its target and numbering, under `plumb.toml`; `rfc` targets are the same under `us2.toml`), `path-mentions.json` (every path mention below `services/billing/` with its expected target under `us3.toml`, and the root target under `none.toml` for the planted ambiguous ones), `entries.json` (each `RFC-` entry's first and last line under `us2.toml`). Review every line by hand against the corpus text.
- [X] T004 [P] Broken fixture `tests/fixtures/register-precision-errors/`: `schemas/*.toml`, one per schema error of contracts/schema-toml.md (`forms` empty, repeated, unknown `emphasis-lin` with suggestion `emphasis-line`, not a list; `sections` empty, repeated, file address, entry address, bare `#adr-log`, invalid anchor; `path_roots` empty, not tables, `dir` with `/` prefix, trailing `/`, `..`, `.`, `*`, backslash, whitespace, duplicate `dir`, missing `dir`, missing and blank `description`, unknown key), each with its expected code in `expected/schema-errors.json`; and a corpus with `plumb.toml` producing exactly: two real `numbering.duplicate` pairs (`ADR-7` as two table rows inside the `adr` definition section, US1 scenario 4; `RFC-5` as an emphasis line and as a table row, both forms declared), `numbering.unknown-section` for an unknown ID, a non-register document and a missing anchor (with the hints of contracts/schema-toml.md for each reason), an anchor declared twice in a second `adr` register `decisions-archive` named by `sections` as `decisions-archive#log` (only `anchor.duplicate`; kept apart from `decisions-log#adr-log`, which holds the `ADR-7` pair, so that pair still counts), and `path-root.unknown` for `services/biling` (hint `services/billing`), in `expected/findings.json`.
- [X] T005 [P] Check that no existing fixture, example or eval schema uses `forms`, `sections` or `path_roots` and that no existing register has an emphasized paragraph that would become a definition only under an explicit `emphasis-line` opt-in (expected: none; the form is opt-in anyway); record the result in `specs/007-register-precision/research.md` R10.

**Checkpoint**: fixtures and truth set reviewed by hand; no code changed.

---

## Phase 2: Foundational (Blocking Prerequisites, no behaviour change)

**Purpose**: everything the three stories share, so they never edit the same schema or rule-code
files; all existing outputs stay byte-identical.

- [X] T006 Write `crates/plumb/tests/guard_007.rs` and its golden `crates/plumb/tests/guard_007.golden`, blessed from the code at the start of this phase (`PLUMB_GUARD_007_BLESS=1`, as `guard_006`): for every fixture corpus that existed before 007 (each `tests/fixtures/**` directory with a `plumb.toml`, `register-precision*` excluded), the JSON output and exit code of `validate`, `graph`, `mentions --all`, `status`, `guide` and `lock` (in a temporary copy, with the written `plumb.lock` and `plumb.snapshot`) as FNV-1a hashes. It must stay green through every later phase (spec FR-030, SC-006).
- [X] T007 Schema types in `crates/plumb-core/src/schema/mod.rs`: `DefiningForm` (data-model.md `DefiningForm`), `Numbering.forms` with the default set, `Numbering.sections` (data-model.md `Numbering.forms`, `Numbering.sections`), `PathRoot` (data-model.md `PathRoot.dir`, `PathRoot.description`), `MentionsConfig.path_roots` (data-model.md `MentionsConfig.path_roots`), sorted by `dir`.
- [X] T008 Parse `forms`, `sections` and `[mentions] path_roots` in `crates/plumb-core/src/schema/parse.rs` with every error code of contracts/schema-toml.md (suggestions for unknown form names), after T007; tests in `crates/plumb-core/tests/schema.rs` against `tests/fixtures/register-precision-errors/schemas/` and `expected/schema-errors.json` (T004), written first and failing.
- [X] T009 [P] Rule codes `NumberingUnknownSection` (`numbering.unknown-section`) and `PathRootUnknown` (`path-root.unknown`) in `crates/plumb-core/src/validate/finding.rs`, unused until US1 and US3; regenerate the committed JSON Schemas in `schemas/` (rule-code enumerations, contracts/cli.md "JSON Schemas") with `cargo test -p plumb-core --features json-schema`.

**Checkpoint**: T006 green; schemas parse; foundation ready. US1, US3 and US2's parser task (T019)
start in parallel.

---

## Phase 3: User Story 1 — A register declares which forms and sections define its keys (P1) 🎯 MVP

**Goal**: spec FR-001–FR-008. **Independent test**: spec US1 Independent Test (SC-001, SC-002).

### Tests (write first, must fail)

- [X] T010 [P] [US1] Core tests in `crates/plumb-core/tests/numbering.rs` (US1 only; US2 has its own file): definitions under each `forms` subset (a list item or heading starting with a key is a citation when its form is not listed); section filter (block start inside the named section's range, subsections included, header row never a definition, an anchor declared twice names no section, a register not named in `sections` is unrestricted); the default forms give exactly 006's definitions on the existing `tests/fixtures/numbering/` corpus; a real duplicate inside the section still `numbering.duplicate` at both lines.
- [X] T011 [P] [US1] CLI tests in `crates/plumb/tests/cli_register_precision.rs` (US1 module) on T001–T003 with insta goldens: `variants/none.toml` → `validate` findings equal `expected/duplicates-0.1.2.json`, `lock` refused; `variants/us1.toml` → 0 `numbering.duplicate`, `lock` exit 0, `lock --check` matches (SC-001, SC-002); the open-question keys produce no mention; `ADR-40` (list item, `forms = ["table-row"]`) is an undefined citation, and with `undefined = "finding"` a `citation.undefined`; US1 scenario 7 (with `entries = true` on `adr`: no entry node outside the section, `decisions-log@ADR-40` an unknown target whose fix names no containing address, since `ADR-40` has no counting definition); `tests/fixtures/register-precision-errors/` (US1 part, with `rfc`'s `emphasis-line` not yet matching): the `ADR-7` duplicate pair and the `numbering.unknown-section` findings with their hints equal the corresponding entries of `expected/findings.json`, and no `numbering.unknown-section` for the anchor declared twice.

### Implementation

- [X] T012 [US1] Recognizer in `crates/plumb-core/src/numbering.rs` (research R1, R2): `CompiledNumbering.forms` and `CompiledNumbering.sections` (data-model.md `CompiledNumbering.forms`, `CompiledNumbering.sections`), `defining_form(n, doc, block)` with form membership and the section filter, `Definition.defining_form` (data-model.md), used by `definitions_in`, `KeyIndex::build` and `containing_address`. `Definition.form` stays the `BlockForm` (no change in `mentions.rs` or `parse/mod.rs`). The `EmphasisLine` form is accepted by the type but matches nothing until T020.
- [X] T013 [US1] `numbering.unknown-section` in `crates/plumb-core/src/validate/numbering.rs` per contracts/schema-toml.md (once per (numbering, address), the three reasons with the contract's per-reason `Pending::closest` hint: unknown ID → corpus document IDs, not a register → the numbering's register document IDs, missing anchor → that document's anchors; no report for an anchor declared twice).
- [X] T014 [US1] Guide in `crates/plumb-core/src/guide.rs` `numbered_items`: the `Defined by:` line for non-default `forms` (all four form texts, including `emphasis-line`) and the `Definitions only in:` line for `sections`, per contracts/cli.md "Guide text"; insta golden of `plumb guide` with `plumb.toml` of T002; T006 stays green (default schemas unchanged).
- [X] T015 [US1] `docs/mentions.md` section "Numberings": `forms`, `sections`, which blocks define keys, `numbering.unknown-section`, with the open-questions example.

**Checkpoint**: US1 independently testable; SC-001 and SC-002 met on the fixture; exit gate
passes; T006 green.

---

## Phase 4: User Story 2 — A register defines keys by an emphasized line (P2)

**Goal**: spec FR-010–FR-015. **Independent test**: spec US2 Independent Test (SC-003, SC-005).
T016, T017 and T019 can start right after Phase 2 (in parallel with US1); T020–T022 start after
T012.

### Tests (write first, must fail)

- [X] T016 [P] [US2] Parser tests in `crates/plumb-core/tests/text_blocks.rs`: `TextBlock.lead_emphasis` (data-model.md) for every paragraph row of the contracts/syntax.md "Emphasis-line definitions" table (`*…*`, `_…_`, `**…**`, nested, code span and link inside, text before, link around, blockquote, list item, paragraph continuing after a line break), and `None` for headings, rows and list items.
- [X] T017 [P] [US2] Core tests in new `crates/plumb-core/tests/numbering_emphasis.rs`: every row of the contracts/syntax.md table under `forms = ["emphasis-line"]`; no emphasis-line definition without the form (opt-in, FR-011); `numbering.duplicate` across an emphasis line and a table row (FR-014); entry ranges (contracts/syntax.md "Emphasis-line entries"): ends at a heading of any level, at the next counting definition of another numbering sharing the register, at document end; a thematic break, a non-defining table and a second paragraph stay inside; without `entries`, a citation of an emphasis-line key resolves to the innermost anchored section or the file containing the paragraph (FR-015).
- [X] T018 [P] [US2] CLI tests in new `crates/plumb/tests/cli_register_precision_us2.rs` with insta goldens: `variants/none.toml` → every `RFC-` citation undefined; `variants/us2.toml` → undefined citations equal the `rfc` entries of `expected/undefined.json` for `us2` and `key` mentions equal the `rfc` entries of `expected/key-mentions.json` (SC-003); `us2.toml` with `entries` stripped → the same citations name the section or file (FR-015); entries equal `expected/entries.json`; in a temporary copy, `plumb link policy-<x> requires billing-decisions@RFC-12`, lock, edit the text of `RFC-13`, `stale` lists no dependent of `RFC-12`; edit `RFC-12` → exactly its dependents with old and new entry text; `requirements` of the dependent shows only `RFC-12`'s text (SC-005); `plumb link billing-decisions@RFC-12 requires <target>` writes the marker at the end of the defining paragraph's first line (exact bytes); an inline marker in a later paragraph of the entry is attributed to it; an HTML-block marker inside the entry is `marker.misplaced`; MCP `link` and `requirements` with the same entry give the same results (`crates/plumb/tests/mcp.rs`); `plumb link` on an entry whose first line ends in a backslash hard break keeps the hard break; with a numbering using `emphasis-line` and `entries = true`, the unknown-entry fix, the misplaced-marker fix and the guide's entries texts name emphasis-line entries (goldens), and with default forms they are unchanged (T006).

### Implementation

- [X] T019 [P] [US2] Record `TextBlock.lead_emphasis` (data-model.md `TextBlock.lead_emphasis`) in the text collector in `crates/plumb-core/src/parse/markdown.rs` (research R3): set when a paragraph's first inline event is `Start(Emphasis | Strong)`, end at the matching `End`; no change to block text or offsets (T006 green).
- [X] T020 [US2] `EmphasisLine` in `crates/plumb-core/src/numbering.rs` (after T012 and T019): `defining_form` maps a top-level paragraph with `lead_emphasis` to `EmphasisLine`; `defined_key` requires the key match to end within `lead_emphasis` (code-span case included).
- [X] T021 [US2] Entries in `crates/plumb-core/src/parse/mod.rs` (research R4, R5): keep the entries-only numbering list for creating entries and for the misplaced-marker condition, and pass the other compiled numberings too (both callers in that file), whose definitions are computed only for a document that is a register of an `entries = true` numbering with `emphasis-line` in its forms; compute the emphasis-line entry range from the next heading start and the next counting definition of any numbering of the document; entries still only for `entries = true`; form-aware fix text of the misplaced-marker issue and of `numbering::unknown_entry` (research R5), unchanged for every other numbering; inline markers attributed through `entry_at` unchanged; entry fingerprints, lock and snapshot lines through the existing 006 code.
- [X] T022 [US2] `crates/plumb-core/src/edit/link.rs` `entry_edit`: the existing end-of-key-line placement already covers an emphasis-line entry (contracts/syntax.md); add the hard-break case (a first line ending in `\`: insert the marker before the backslash, research R5); `link` refusals unchanged.
- [X] T023 [US2] Guide in `crates/plumb-core/src/guide.rs` `numbered_items`: the form-aware `- Entries:` line and entries paragraph for numberings with `entries = true` and `emphasis-line` (contracts/cli.md "Guide text"), golden with `plumb.toml` of T002; `docs/mentions.md`: the `emphasis-line` form (opt-in, rules, examples) and emphasis-line entries (range, markers).

**Checkpoint**: US2 independently testable; SC-003 and SC-005 met; exit gate passes; T006 green.

---

## Phase 5: User Story 3 — A sub-project's paths resolve against its own root (P3)

**Goal**: spec FR-020–FR-024. **Independent test**: spec US3 Independent Test (SC-004). Runs in
parallel with US1 and US2 after Phase 2.

### Tests (write first, must fail)

- [X] T024 [P] [US3] Core tests in `crates/plumb-core/tests/path_mentions.rs`: `resolve_path` with roots for every row of contracts/syntax.md "Path resolution" (step order, leading `/`, `..` leaving the root but not the corpus, nested roots `services` and `services/billing` use the nearest only, a root equal to the file's own directory, a root that is a prefix but not a whole segment, `services/billingx/`, is not containing); without roots, results equal 006's on the existing `path-mentions` fixture. Update the existing call at `crates/plumb-core/tests/path_mentions.rs` (`resolve_path(&index, from, c)`) to the new signature with no roots.
- [X] T025 [P] [US3] CLI tests in `crates/plumb/tests/cli_mentions.rs` (path roots) and `crates/plumb/tests/mentions_invariance.rs` (invariance) with insta goldens: `variants/none.toml` vs `variants/us3.toml` path mentions equal `expected/path-mentions.json` (0 wrong targets, SC-004); invariance (FR-024): `variants/us3.toml` with and without its `path_roots` key (stripped by the test), `validate`, `graph`, `lock`, `stale`, `impact` and `requirements` results and exit codes are identical apart from advisory mention lists; `path-root.unknown` with its hint from `tests/fixtures/register-precision-errors/` equals its entry in `expected/findings.json`; on a temporary copy of the clean fixture with `variants/us3.toml` and the root misspelled (its only error), `validate` exits 1 with exactly that finding and `plumb lock` refuses (FR-022).

### Implementation

- [X] T026 [US3] `crates/plumb-core/src/mentions.rs` (research R6): `MentionIndex.path_roots` sorted by descending `dir` length (data-model.md `MentionIndex.path_roots`), `resolve_path(index, roots, from, c)` with step 2; `path_target` passes the roots; the inbound prefilter stays keyed on the last segment.
- [X] T027 [P] [US3] `path-root.unknown` in new `crates/plumb-core/src/validate/path_roots.rs`, called from `crates/plumb-core/src/validate/mod.rs` (research R7, contracts/schema-toml.md: `dir` order, `Pending::closest` over directories containing corpus files).
- [X] T028 [US3] Guide paragraph "Paths in sub-projects" in `crates/plumb-core/src/guide.rs` (a new function, contracts/cli.md "Guide text"), insta golden with `variants/us3.toml`; `docs/mentions.md` path-mention section: resolution order with path roots, `path-root.unknown`, no automatic detection.

**Checkpoint**: US3 independently testable; SC-004 met; exit gate passes; T006 green.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [X] T029 [P] Determinism: `sweep_007` in `crates/plumb/tests/determinism.rs` over `register-precision` (all variants) and `register-precision-errors`, every command of contracts/cli.md "Commands" and the bytes `link` writes, shuffled listing, 1 and 8 threads (FR-033, SC-007).
- [X] T030 [P] Benchmarks in `crates/plumb-core/benches/instructions.rs`: `register_precision_emphasis` (the generated onboarding register's rows rewritten in the benchmark as emphasis-line paragraphs, with `sections` and `entries = true`; full validation and graph build) and `register_precision_path_roots` (mentions scan of the 2,000-file `--onboarding` corpus with two path roots); wallclock numbers on reference hardware in `docs/benchmarks.md` "Register precision (007)"; the `bench-gate` job passes (3% `ir` against the merge base) on every existing case (FR-034, SC-007).
- [X] T031 [P] Docs: `README.md` (where schema features are listed: `forms`, `sections`, `path_roots`), `docs/mentions.md` complete, `CHANGELOG.md` entry `## 0.1.3 — spec 007: register precision` per spec FR-036 (new keys, 0.1.2 schemas unchanged apart from the entry fingerprint fix (FR-011) and its upgrade step, two new rule codes, a 0.1.2 plumb rejects schemas using the new keys with `unknown-key`, lock and snapshot formats unchanged).
- [X] T035 Full broken-fixture check in `crates/plumb/tests/cli_register_precision.rs`: `validate` on `tests/fixtures/register-precision-errors/` equals `expected/findings.json` exactly (both duplicate pairs, the three `numbering.unknown-section`, `anchor.duplicate` without an extra `numbering.unknown-section`, `path-root.unknown`), after US1–US3 (quickstart section 5).
- [X] T032 Release version 0.1.3: workspace `version` in `Cargo.toml`, `Cargo.lock`, and the version strings pinned in the plugin, host and hook tests and snapshots (`crates/plumb/tests/cli_plugin.rs`, `cli_plugin_hosts.rs`, `claude_guard.rs`, `cli_version.rs`, `parity_doc.rs`, `host_*.rs`, `hosts/*/expected/`, `snapshots/`), in one commit (contracts/cli.md "Version").
- [X] T033 Constitution review of `git diff main...HEAD` (Principles I–VIII, plan.md "Under strain") recorded in `specs/007-register-precision/plan.md` Complexity Tracking.
- [X] T034 Quickstart run (`specs/007-register-precision/quickstart.md` sections 1–6) on a scratch copy of the fixture; record the outcome in quickstart.md.

---

## Dependencies & Execution Order

- **Phase 1 → Phase 2 → stories.** Phase 1 tasks T002–T005 run in parallel after T001.
- **US1** depends only on Phase 2.
- **US3** depends only on Phase 2; it runs fully in parallel with US1 and US2 (files: `mentions.rs`,
  `validate/path_roots.rs`, `validate/mod.rs`, its own function in `guide.rs`).
- **US2**: T016, T017, T018 and T019 depend only on Phase 2 and run in parallel with US1; T020
  depends on T012 (US1 recognizer) and T019; T021 and T022 depend on T020.
- `guide.rs` is edited by T014 and T023 (US1 then US2, `numbered_items`, same builder in sequence)
  and T028 (US3, a new function): different functions, merged in either order.
- **Polish** after the last delivered story; T035 needs US1–US3; T032 last before T033 and T034.

## Parallel Example: Wave after Phase 2

```text
Builder A: T010–T015 (US1), then T020–T023 (US2 recognizer and entries)
Builder B: T016–T019 (US2 tests and parser, in US2's own test files), then hands over to Builder A at T020
Builder C: T024–T028 (US3)
```

Within a story, all test tasks marked [P] run in parallel; implementation tasks touching the same
file are sequential.

## Implementation Strategy

1. **MVP**: Phase 1–2 and US1: the false duplicates gone, `plumb lock` works on the evidence's
   register shape (SC-001, SC-002).
2. **Coverage**: US2: emphasis-line registers defined; undefined citations meaningful again
   (SC-003, SC-005).
3. **Sub-projects**: US3: path suggestions name the right file (SC-004), built in parallel.
4. Each story ends at a checkpoint reviewed before its work is merged into the feature branch.

## Notes

- Task counts: Setup 5, Foundational 4, US1 6, US2 8, US3 5, Polish 7 — 35 in total.
- No task changes behaviour for schemas without `forms`, `sections` and `path_roots` (T006
  guard, spec FR-030), except the version strings of T032 and FR-011's entry fingerprint fix.
