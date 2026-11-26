---

description: "Task list for plumb — Knowledge Base Consistency CLI"
---

# Tasks: plumb — Knowledge Base Consistency CLI

**Input**: Design documents from `/specs/001-plumb-consistency-cli/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Tests are MANDATORY (Constitution Principle VII). Every user story phase includes, before
its implementation tasks: fixture corpora (clean and deliberately broken, with expected errors
asserted exactly), JSON golden-output tests (insta), and a determinism test that runs the core twice
with varied file enumeration order (Principle I).

**Organization**: Tasks are grouped by user story so each story can be implemented and tested
independently. References like "R3" point to research.md, "FR-017" to spec.md, and
"data-model.md `Entity.field`" to the canonical constraint definitions.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: Which user story this task belongs to (US1–US9)

## Path Conventions

Cargo workspace per plan.md: `crates/plumb-core/` (IO-free library), `crates/plumb/` (CLI),
`crates/plumb-fixtures/` (dev-only generator), `tests/fixtures/` (hand-written corpora), `schemas/`,
`docs/`, `examples/`.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Workspace, lint rules and CI skeleton

- [X] T001 Create the Cargo workspace in `Cargo.toml` with members `crates/plumb-core`, `crates/plumb`, `crates/plumb-fixtures` (`publish = false`), edition 2024, shared `[workspace.dependencies]` pinned to the versions in plan.md, and empty `lib.rs`/`main.rs` stubs
- [X] T002 Add `clippy.toml` banning `std::collections::HashMap` and `HashSet` via `disallowed-types` and enable `clippy::disallowed_types = "deny"` for both `crates/plumb-core` and `crates/plumb` (the renderer and hook adapters produce output) in `crates/plumb-core/Cargo.toml` and `crates/plumb/Cargo.toml` (R8)
- [X] T003 [P] Add `rustfmt.toml`, `.gitignore` (`target/`, `.plumb/`) and `.gitattributes` (`plumb.acks merge=union`, `* text=auto eol=lf` for `tests/fixtures/**`) at the repository root
- [X] T004 [P] Create `.github/workflows/ci.yml` running `cargo fmt --check`, `cargo clippy --workspace -- -D warnings` and `cargo test --workspace` on Linux, macOS and Windows
- [X] T005 [P] Write the example policy schema to `examples/schema/plumb.toml` exactly as in contracts/schema-toml.md (FR-043)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Schema, parsing, graph, CLI skeleton, fixture generator, and the early no-cache
performance check. No user story can start before this phase is complete.

**⚠️ CRITICAL**: T027 is a go/no-go gate on the no-cache design (R10).

### Core types and schema

- [X] T006 Implement `RelPath`, `DocId`, `AnchorId` and `Address` in `crates/plumb-core/src/model.rs` per data-model.md `Corpus.files` (RelPath rules: `/`-separated, UTF-8, no `.`/`..`) and data-model.md `Address` (byte-order total order, file before its sections), with unit tests for ordering
- [X] T007 Implement the schema model in `crates/plumb-core/src/schema/mod.rs`: data-model.md `Schema`, `DocType.id_prefix`, `DocType.dir`, `FieldDef.kind`, `FieldDef.required`, `RefType.class`, `RefType.allow_cycles`, `Constraint.kind`, `IdFormat.slug_max_len`, `AnchorFormat.max_len`, `TermsDef.field`
- [X] T008 Implement `plumb.toml` parsing and schema validation in `crates/plumb-core/src/schema/parse.rs`: unknown keys, missing descriptions (FR-002), duplicate `DocType.id_prefix`, reserved field names per data-model.md `FieldDef.name`, the reference-type name grammar and the reserved name `anchor` per data-model.md `RefType.name`, unique prefixes per data-model.md `DocType.id_prefix`, and constraint shape (exactly one of `min`/`max`/`forbid`) as schema errors
- [X] T009 [P] Create schema-error fixtures in `tests/fixtures/schema-errors/` (one subdirectory per error with an `expected.json`) and the test `crates/plumb-core/tests/schema.rs` asserting each error exactly
- [X] T010 Implement `Corpus` in `crates/plumb-core/src/lib.rs` per data-model.md `Corpus` (`files`, `schema`, `lock`, `baseline`, `acks`), with `\r\n` → `\n` normalization and removal of a leading UTF-8 byte order mark on construction (R8); all hashing and parsing see only this normalized content

### Parsing

- [X] T011 Implement the line table (byte offset → 1-based line) in `crates/plumb-core/src/parse/lines.rs`
- [X] T012 Implement restricted-YAML frontmatter parsing on saphyr-parser events in `crates/plumb-core/src/parse/frontmatter.rs`: ordered tree with line numbers; reject anchors/aliases, tags, complex keys, multiple documents and duplicate keys as raw parse issues (R2, contracts/markers.md)
- [X] T013 Implement the marker grammar parser in `crates/plumb-core/src/parse/markers.rs` per contracts/markers.md (whitespace-insensitive, `anchor` keyword, `<id>[#<anchor>]` argument), returning parsed markers or malformed-marker issues
- [X] T014 Implement the pulldown-cmark pass in `crates/plumb-core/src/parse/markdown.rs` with `ENABLE_TABLES` and `ENABLE_YAML_STYLE_METADATA_BLOCKS` and `into_offset_iter()`: headings, HTML blocks vs inline HTML vs code, marker blocks directly under headings (FR-007c), producing raw placement issues (R1)
- [X] T015 Implement section building in `crates/plumb-core/src/parse/sections.rs` per data-model.md `Section.level` (2–6), `Section.range` (to next heading of same or higher level), `Section.parent` (nearest anchored ancestor) and `Section.refs`; unanchored headings fold into the enclosing section
- [X] T016 Implement `Document` assembly in `crates/plumb-core/src/parse/mod.rs` per data-model.md `Document` and `Reference` (`file_refs` from frontmatter `refs`, `terms` from `TermsDef.field`, origin and location), collecting raw parse issues for validation
- [X] T017 Implement parallel parsing with rayon in `crates/plumb-core/src/parse/mod.rs`: parse into a `Vec` indexed by sorted `RelPath`, then sort documents by `DocId` before any further step (R8)
- [X] T018 Implement `plumb.lock` reading (JSONL, any order, duplicates tolerated, malformed lines reported) in `crates/plumb-core/src/lockfile.rs` per data-model.md `Lock` entries and contracts/lock-format.md (writing comes in US3)

### Graph and results

- [X] T019 Implement graph construction in `crates/plumb-core/src/graph.rs`: petgraph `DiGraph`, nodes inserted in `Address` byte order, `Ref{hard|soft}` and `Contains` edges, and the propagation-graph view per data-model.md Graph (R7)
- [X] T020 Implement `Finding` and its sort order in `crates/plumb-core/src/validate/finding.rs` per data-model.md `Finding.fix` (always present), `Finding.related` and the (`path`, `line`, `rule`, `value`) sort; add the stable `RuleCode` enum from contracts/findings.md
- [X] T021 Implement the output envelope and serde types in `crates/plumb-core/src/output.rs` per contracts/output-json.md (`plumb_format`, `command`, `complete`, `result`, `errors`, fixed key order), with schemars derives behind the `json-schema` feature

### CLI skeleton

- [X] T022 Implement the clap CLI skeleton in `crates/plumb/src/cli.rs` and `crates/plumb/src/main.rs`: global `--root` (nearest ancestor with `plumb.toml`) and `--format json|text`, subcommand stubs, and the exit code enum 0–5 from contracts/cli.md in `crates/plumb/src/exit.rs`
- [X] T023 Implement corpus discovery in `crates/plumb/src/fs.rs`: walkdir + globset include/exclude from the schema, conversion to `RelPath` (non-UTF-8 → `file.encoding`, exit 5), byte-order sort, file reads, and loading `plumb.lock`/`plumb.acks` if present. Discovery takes the directory listing through a `Lister` trait so tests can inject a shuffled listing (determinism gate)
- [X] T024 [P] Implement the text renderer scaffolding in `crates/plumb/src/render.rs` (same information as JSON, one line per item)

### Fixture generator and test harness

- [X] T025 Implement the seeded clean-corpus generator in `crates/plumb-fixtures/src/generate.rs` (ChaCha8Rng, fixed seed; `rand` and `rand_chacha` pinned to exact versions (`=0.10.4`, `=0.10.0`) in `crates/plumb-fixtures/Cargo.toml` so generated corpora — and the T116 benchmark comparison — never change on dependency updates, noted in `docs/benchmarks.md`; 1,000 and 2,000 files; ~10% regulations, 30% rules, 40% procedures, 20% definitions; `requires` and `uses-term` patterns per R13), plus a `generate` CLI in `crates/plumb-fixtures/src/main.rs` that writes to `--out`
- [X] T026 [P] Create the shared test harnesses: `crates/plumb-core/tests/common/mod.rs` (load a fixture directory into a `Corpus`, insta JSON snapshot helpers) and `crates/plumb/tests/common/mod.rs` (run a command end to end through the CLI layer with (a) a shuffled `Lister` and (b) rayon pools of 1 and 8 threads, and assert byte-identical output). A shuffle at `Corpus` level cannot fail, because `Corpus.files` is a `BTreeMap`

### Early performance confirmation (gate)

- [X] T027 Add the criterion benchmark `crates/plumb-core/benches/wallclock.rs` measuring, on the generated 2,000-file corpus with no cache, (a) parse + graph build, (b) reading a `plumb.lock` for that corpus with the T018 reader (the benchmark generates the lock content in setup), and (c) a single-target reverse lookup over hard edges (a stand-in for impact). Record the results and hardware in `docs/benchmarks.md`. **Gate**: if (a)+(b)+(c) exceeds 200 ms on reference hardware, stop and revisit the cache decision (R10) before US2/US5

**Checkpoint**: Foundation ready, no-cache design confirmed — user stories can begin.

---

## Phase 3: User Story 1 - Validate the knowledge base (Priority: P1) 🎯 MVP

**Goal**: `plumb validate` reports every schema violation, constraint violation and disallowed cycle
with file, line, rule, value, fix and deterministic suggestion; exit code 0/1.

**Independent Test**: Generated 1,000- and 2,000-file corpora: zero findings on clean, exactly the
manifest's findings on broken (SC-001, SC-014).

### Tests for User Story 1 (MANDATORY) ⚠️

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation**

- [X] T028 [P] [US1] Create the clean fixture corpus in `tests/fixtures/validate-clean/` (all four doc types, frontmatter refs, section markers, constraints satisfied)
- [X] T029 [P] [US1] Create the deliberately broken corpus in `tests/fixtures/validate-broken/` with one occurrence of every US1 rule code from contracts/findings.md (all except `acks.*` and `file.encoding`; `term.duplicate` was added with US7, T103) and the exact expected findings in `tests/fixtures/validate-broken/expected-errors.json`. `file.encoding` is asserted just as exactly in `crates/plumb/tests/cli_validate.rs`, which adds a non-UTF-8 file to a copy of this corpus at test time: a non-UTF-8 file is awkward to keep in git (editors and tooling re-encode it), and only discovery in the CLI layer can produce the finding
- [X] T030 [P] [US1] Create the marker edge-case fixtures `tests/fixtures/markers-in-code/` (markers in fenced, indented and inline code are content), `tests/fixtures/heading-levels/` (markers under `#` through `######`, two anchors under one heading, references without an anchor) `tests/fixtures/ordinary-links/` (markdown links create no references) and `tests/fixtures/moved-files/` (files moved and renamed after a lock, headings retitled: zero findings, SC-002), each with `expected-errors.json`
- [X] T031 [P] [US1] Create `tests/fixtures/constraints/` (cardinality min/max and `forbid` violations, frontmatter and marker references counted together) and `tests/fixtures/cycles/` (disallowed component, `allow_cycles = true` type, overlapping cycles, containment-step cycle) with `expected-errors.json`
- [X] T032 [P] [US1] Create `tests/fixtures/deleted-target/` with a `plumb.lock` listing an ID and an anchor that are now gone, expecting `ref.deleted-target` with the last path, and the moved-section case expecting the `plumb rename-id` suggestion (FR-009a, FR-005b)
- [X] T033 [P] [US1] Implement the mutation catalog and error manifest in `crates/plumb-fixtures/src/mutate.rs` (one mutation per US1 rule code, R13) and the `compare` subcommand in `crates/plumb-fixtures/src/main.rs`
- [X] T034 [US1] Write fixture-driven validation tests in `crates/plumb-core/tests/validate.rs`: every hand-written fixture against its `expected-errors.json`, and generated corpora (seeds 1–3, 1,000 and 2,000 files) against their manifests
- [X] T035 [P] [US1] Write the JSON golden-output test for `validate` on `tests/fixtures/validate-broken/` in `crates/plumb-core/tests/golden_validate.rs` (insta), plus a test that renders `tests/fixtures/validate-clean/` to HTML with pulldown-cmark and asserts no marker text is visible (FR-007d)
- [X] T036 [P] [US1] Write the determinism test for `validate` in `crates/plumb/tests/determinism.rs`: run every US1 fixture through the CLI-layer harness (shuffled listing; 1 and 8 rayon threads) and assert byte-identical JSON
- [X] T037 [P] [US1] Write CLI tests for `plumb validate` exit codes 0, 1, 3 and 5 in `crates/plumb/tests/cli_validate.rs`

### Implementation for User Story 1

- [X] T038 [P] [US1] Implement frontmatter, field, ID and type rules in `crates/plumb-core/src/validate/fields.rs` per data-model.md `FieldDef.kind`, `FieldDef.required`, `IdFormat.slug_max_len` and `DocType.id_prefix` (`frontmatter.*`, `field.*`, `id.*`, `type.*`)
- [X] T039 [P] [US1] Implement marker and anchor rules in `crates/plumb-core/src/validate/markers.rs` from the raw parse issues (`marker.*`, `anchor.*`, using data-model.md `AnchorFormat.max_len` and `Section.level`)
- [X] T040 [US1] Implement reference resolution in `crates/plumb-core/src/validate/refs.rs`: `ref.unknown-target`, `ref.deleted-target` (lock lookup with last path), `ref.unknown-anchor`, `ref.unknown-type`, `ref.malformed`, `ref.self`; unresolved references never become graph edges (FR-012)
- [X] T041 [US1] Implement reference constraints in `crates/plumb-core/src/validate/constraints.rs` per data-model.md `Constraint.kind` and `Constraint.selector`, evaluated on the finished graph (FR-013a, FR-013b)
- [X] T042 [US1] Implement SCC cycle detection and the example cycle in `crates/plumb-core/src/graph.rs` (SCC on the propagation graph — Kosaraju, iterative, since petgraph's recursive Tarjan overflows on long chains; error only if a component contains a hard reference whose `RefType.allow_cycles` is false; members sorted; shortest cycle through the smallest member with byte-order tie-break; `CycleComponent` per data-model.md) and the `cycle` finding in `crates/plumb-core/src/validate/cycles.rs` (FR-018a, FR-018b)
- [X] T043 [US1] Implement deterministic hints in `crates/plumb-core/src/hints.rs` (strsim Levenshtein; distance ≤ 2 and ≤ len/3; smallest distance then byte order; one suggestion; applied after findings are final) (R14)
- [X] T044 [US1] Implement the validate pipeline in `crates/plumb-core/src/validate/mod.rs`: run all rules, sort findings, attach hints, compute counts, set `complete`
- [X] T045 [US1] Wire `plumb validate` in `crates/plumb/src/commands/validate.rs` with JSON and text output and exit codes per contracts/cli.md

**Checkpoint**: `plumb validate` is fully functional — MVP.

### Real-corpus checkpoint (needs user input)

- [ ] T046 [US1] **STOP and ask the user** for a sample of real knowledge files from the target project. Run `plumb validate` on it with the example schema; record every finding that reveals a wrong schema or generator assumption as a new fixture under `tests/fixtures/real-sample/` (anonymized as the user directs) and add the case to `crates/plumb-core/tests/validate.rs`; adjust `examples/schema/plumb.toml` and `crates/plumb-fixtures/src/generate.rs` if needed. Record the outcome in `docs/real-corpus-check.md`. Do not start US2 until this is done — SKIPPED by owner decision 2026-11-26; US2 proceeds on the example schema

---

## Phase 4: User Story 2 - See what an edit affects (Priority: P1)

**Goal**: `plumb impact <target>` lists direct and transitive hard dependents (optionally direct soft
referrers) in FR-017 order, with cycle components.

**Independent Test**: On a fixture with a known graph, impact output equals the expected lists
exactly.

### Tests for User Story 2 (MANDATORY) ⚠️

- [X] T047 [P] [US2] Create the clean fixture `tests/fixtures/impact-graph/` with a documented dependency graph (multi-level chains, file-level and section-level targets, containment, soft-only targets) and `expected-impact/*.json` for chosen targets
- [X] T048 [P] [US2] Create the broken fixture `tests/fixtures/impact-errors/` (unknown target ID, unknown anchor, path outside the corpus) with expected errors and suggestions
- [X] T049 [P] [US2] Create `tests/fixtures/impact-cycles/` (hard cycle A → B → C → A, section-to-file containment cycle) with the expected impact output including the cycle components
- [X] T050 [US2] Write fixture-driven impact tests in `crates/plumb-core/tests/impact.rs` covering Story 2 scenarios 1–6 (ID, path and address inputs give identical results)
- [X] T051 [P] [US2] Write JSON golden-output tests for `impact` (default, `--soft`, with cycles) in `crates/plumb-core/tests/golden_impact.rs`
- [X] T052 [P] [US2] Add `impact` to the determinism test in `crates/plumb/tests/determinism.rs`

### Implementation for User Story 2

- [X] T053 [US2] Implement target resolution (file ID, corpus path, section address) in `crates/plumb-core/src/impact.rs`, with unknown targets as errors carrying suggestions
- [X] T054 [US2] Implement the 0-1 BFS over reversed propagation edges in `crates/plumb-core/src/impact.rs` per data-model.md `ImpactEntry.distance` (≥ 1, containment costs 0), `ImpactEntry.via` (all references reaching at shortest distance) and the (`distance`, `address`) sort; direct and transitive lists (FR-015–FR-017)
- [X] T055 [US2] Implement `--soft` (direct soft referrers of the changed item, its enclosing sections and file only; data-model.md `ImpactEntry.class`) and cycle-component reporting in impact output in `crates/plumb-core/src/impact.rs` (FR-016, FR-018)
- [X] T056 [US2] Wire `plumb impact` in `crates/plumb/src/commands/impact.rs` with JSON and text output
- [X] T057 [US2] Extend `crates/plumb-core/benches/wallclock.rs` with real single-file impact and a full `validate` (budget: under 2 s, SC-008) on the 2,000-file corpus and update `docs/benchmarks.md`

**Checkpoint**: US1 and US2 both work independently.

---

## Phase 5: User Story 3 - Detect stale knowledge (Priority: P2)

**Goal**: canonical fingerprints, `plumb lock` (with refusal and `--check`) and `plumb stale` against
the committed lock or an explicit `--baseline`.

**Independent Test**: Lock a fixture, change a hard dependency → exactly its dependents are stale;
formatting-only changes → nothing stale (SC-006).

### Tests for User Story 3 (MANDATORY) ⚠️

- [X] T058 [P] [US3] Create canonicalization fixture pairs in `tests/fixtures/canon/<rule>/{before,after}.md` with `expected.json` (`same` or `different`): one pair per FR-020a rule, per FR-020b rule and per FR-020c rule, the tight/loose list pair (R3 rule 3), and the FR-020d pairs (add, remove and rewrite an anchor marker, a reference marker and a frontmatter reference; a marker change combined with a text change)
- [X] T059 [P] [US3] Create `tests/fixtures/stale-basic/` (locked corpus plus `changes/` overlays: content change, formatting-only change, table-cell number, dependent updated, deleted dependency) with expected stale output per overlay
- [X] T060 [P] [US3] Create `tests/fixtures/stale-ci/` (base lock, PR lock that hides a change, PR without resolution) and `tests/fixtures/lock-merge/` (two lock variants after a conflict; regenerating from either gives the same bytes) (FR-025b, FR-025c)
- [X] T061 [P] [US3] Create `tests/fixtures/lock-lifecycle/` covering added, deleted and moved files and anchors (FR-025d), a pre-existing finding in an untouched file (lock succeeds, finding listed), a marker-only edit with an unknown target (file counts as touched, lock refused) (FR-024), and the line-ending case: the test derives a CRLF + BOM copy of the LF corpus in a temp directory (not committed, so git's eol rules cannot interfere) and asserts it counts as untouched against a lock written from the LF version, with the expected lock after `plumb lock`
- [X] T062 [US3] Write the canonicalization test `crates/plumb-core/tests/canon.rs` iterating all pairs in `tests/fixtures/canon/`
- [X] T063 [US3] Write fixture-driven stale and lock tests in `crates/plumb-core/tests/stale.rs` covering Story 3 scenarios 1–11
- [X] T064 [P] [US3] Write JSON golden-output tests for `stale` and `lock` (written, refused, check mismatch) in `crates/plumb-core/tests/golden_stale.rs`, and a golden test of the `plumb.lock` file bytes
- [X] T065 [P] [US3] Add `stale` and `lock` to the determinism test in `crates/plumb/tests/determinism.rs`
- [X] T066 [P] [US3] Write CLI tests for `plumb stale --baseline`, exit 4 (no baseline) and `plumb lock --check` in `crates/plumb/tests/cli_stale.rs`

### Implementation for User Story 3

- [X] T067 [US3] Implement the canonical token stream and fingerprints in `crates/plumb-core/src/canon.rs` per R3 rules 1–9 and data-model.md `Fingerprint` (128-bit BLAKE3, 32 hex chars), `Section.fingerprint` (includes subsections, markers removed) and `Document.fingerprint` (frontmatter without `id`/`refs`)
- [X] T068 [US3] Write `docs/canonicalization.md` documenting every rule with its fixture pair (FR-020)
- [X] T069 [US3] Implement `plumb.lock` writing in `crates/plumb-core/src/lockfile.rs` (header, node entries with path and fp for every file and anchored section, the source hash `src` on file nodes per data-model.md Lock `node` (over the normalized content from T010, never raw bytes), edge entries, fixed key order, sorted) per contracts/lock-format.md
- [X] T070 [US3] Implement staleness in `crates/plumb-core/src/stale.rs` per data-model.md `StaleEntry.status` (`unresolved` and `updated` here; `acknowledged` in US4): direct hard dependencies only, baseline = explicit or committed lock, deleted dependencies, "no baseline" result (FR-021–FR-023)
- [X] T071 [US3] Implement the lock operation in `crates/plumb-core/src/lockfile.rs`: refuse while unresolved stale entries exist or while findings exist in touched files (absent from the committed lock or with a different `src`), listing untouched findings without refusing (FR-024); expose the same rule as the completion check used by the stop hook (FR-032); and the check mode comparing regenerated bytes (FR-025b)
- [X] T072 [US3] Wire `plumb stale [--baseline]` and `plumb lock [--check]` in `crates/plumb/src/commands/stale.rs` and `crates/plumb/src/commands/lock.rs`, with atomic lock writes in `crates/plumb/src/fs.rs` (R15)

**Checkpoint**: staleness works with commit-based and CI baselines.

---

## Phase 6: User Story 4 - Acknowledge a review (Priority: P2)

**Goal**: `plumb ack` with mandatory reason tied to the dependency fingerprint; `--prune`;
`--normalize`; canonical-form checks on `plumb.acks`.

**Independent Test**: Acknowledge a stale dependent → `acknowledged`; change the dependency again →
`unresolved` (SC-005); prune changes no stale result (SC-013).

### Tests for User Story 4 (MANDATORY) ⚠️

- [X] T073 [P] [US4] Create `tests/fixtures/ack-expiry/` (stale edge, acknowledgement, second change re-flags) and `tests/fixtures/ack-prune/` (entries for old and current fingerprints, removed dependency) with expected outputs
- [X] T074 [P] [US4] Create union-merge fixtures in `tests/fixtures/acks-union-merge/{unsorted,duplicate,conflict,malformed,header-misplaced}/` with expected `acks.not-canonical`, `acks.conflict` and `acks.malformed` findings, and expected `--normalize` results (refused on conflict)
- [X] T075 [US4] Write fixture-driven ack tests in `crates/plumb-core/tests/acks.rs` covering Story 4 scenarios 1–7, "prune never changes stale results" (SC-013) and normalize/refusal behavior
- [X] T076 [P] [US4] Write JSON golden-output tests for `ack`, `ack --prune`, `ack --normalize` and `stale` with acknowledged entries, plus a golden test of `plumb.acks` bytes, in `crates/plumb-core/tests/golden_acks.rs`
- [X] T077 [P] [US4] Add `ack` operations to the determinism test in `crates/plumb/tests/determinism.rs`

### Implementation for User Story 4

- [X] T078 [US4] Implement `plumb.acks` reading and canonical writing in `crates/plumb-core/src/acks.rs` per data-model.md `Acknowledgement` (`dependent`, `dependency`, `fp`, `reason` non-empty) and contracts/lock-format.md (sorted by key, deduplicated, header first)
- [X] T079 [US4] Implement the `acks.not-canonical`, `acks.conflict` and `acks.malformed` validation rules in `crates/plumb-core/src/validate/acks.rs` and register them in the validate pipeline
- [X] T080 [US4] Implement ack creation (refuse if not currently stale against the dependency or reason empty, FR-026–FR-028), prune (FR-030) and normalize (refuse on conflicts) in `crates/plumb-core/src/acks.rs`
- [X] T081 [US4] Add the `acknowledged` status to `crates/plumb-core/src/stale.rs` (an acknowledgement applies only while the dependency fingerprint equals `Acknowledgement.fp`)
- [X] T082 [US4] Wire `plumb ack`, `--prune` and `--normalize` in `crates/plumb/src/commands/ack.rs` with atomic writes

**Checkpoint**: the full review loop (impact → stale → update or ack → lock) works from the CLI.

---

## Phase 7: User Story 5 - Enforce completion in agent loops (Priority: P2)

**Goal**: Claude Code adapters that only translate: post-edit context with announced truncation, and
a stop check whose block reason states three options.

**Independent Test**: Piping recorded hook inputs into the adapters gives the golden outputs; in a
scripted session, finishing is blocked until dependents are resolved (SC-009).

### Tests for User Story 5 (MANDATORY) ⚠️

- [X] T083 [P] [US5] Create `tests/fixtures/hooks/` with a locked corpus, edited-file overlays (small impact; impact larger than the 9,000-character cap; file outside the corpus; Windows backslash path; corpus without `plumb.lock`; pre-existing finding in an untouched file; invalid `plumb.toml`; unreadable file; working directory with no `plumb.toml` found) and recorded stdin JSON for PostToolUse and Stop (`stop_hook_active` false and true)
- [X] T084 [P] [US5] Create the broken variant `tests/fixtures/hooks-broken/` (edited file with validation findings; stop with findings and unresolved dependents)
- [X] T085 [US5] Write golden tests in `crates/plumb/tests/hooks.rs` for post-edit (normal, truncated — asserting the truncation line with omitted count and full-list command — outside corpus, backslash path) and stop (block reason listing update / acknowledge with reason / report to user, truncated block, passing run writes the lock, pre-existing untouched finding does not block), the error paths (post-edit `plumb: ERROR` context; stop blocks with the error for schema error, unreadable input and no corpus found; never a non-zero exit), the no-lock fallback, and both adapters with `--format json` (plumb envelope)
- [X] T086 [P] [US5] Write the impact `--changed` tests and golden output in `crates/plumb-core/tests/impact_changed.rs`
- [X] T087 [P] [US5] Add `impact --changed` and both adapters to the determinism tests in `crates/plumb/tests/determinism.rs` and `crates/plumb/tests/hooks.rs`

### Implementation for User Story 5

- [X] T088 [US5] Implement `impact --changed` in `crates/plumb-core/src/impact.rs`: changed items are the file's sections and file whose fingerprint differs from the baseline lock (all of them for a new file); exit 4 without a baseline for the CLI, while the post-edit adapter uses the all-sections fallback (contracts/cli.md). Then re-check the 200 ms budget on the real `impact --changed` path (corpus parse, lock read, fingerprinting of the edited file, impact) on the 2,000-file corpus in `crates/plumb-core/benches/wallclock.rs` and record it in `docs/benchmarks.md`. **Gate**: if it fails, stop and revisit the cache decision (R10)
- [X] T089 [US5] Implement the adapters in `crates/plumb/src/hook.rs` as pure translation (stdin parse → core calls already used by `impact --changed`, `validate`, `stale`, `lock` → output JSON): 9,000-character cap cut at whole entries with the mandatory truncation line; stop block reason with the three options; error paths reported in the payload with exit 0 (never fail open); `--format json` plumb envelope; the touched-file rule comes from the core (T071), not the adapter; no other logic (contracts/cli.md)
- [X] T090 [US5] Wire `plumb hook claude post-edit` and `plumb hook claude stop` in `crates/plumb/src/commands/hook.rs`
- [X] T091 [P] [US5] Write `examples/claude-code/settings.json` and `docs/hooks.md` (setup in project-level `.claude/settings.json` of the corpus repository only — never user-level settings, because outside a plumb corpus the hooks report an error by design; `--root` when the corpus is not the project root; matcher; minimum Claude Code version 2.1.143 for the Stop-hook block cap; `.gitattributes` union-merge line, behavior when blocks run out, CI as backstop)

**Checkpoint**: agents get impact automatically and cannot finish with unresolved dependents.

---

## Phase 8: User Story 6 - Scaffold correctly (Priority: P3)

**Goal**: `plumb new`, `plumb link` and `plumb rename-id` (IDs and section addresses) via core
`EditPlan`s.

**Independent Test**: Files and links created only through these commands validate cleanly
(SC-010); rename-id leaves zero findings and zero stale documents (SC-012).

### Tests for User Story 6 (MANDATORY) ⚠️

- [X] T092 [P] [US6] Create `tests/fixtures/scaffold/` (empty corpus with the example schema; existing IDs for collision; titles with non-ASCII and empty slugs) with expected files and refusals
- [X] T093 [P] [US6] Create `tests/fixtures/renames/` (ID rename touching frontmatter refs, markers, acks and lock; target ID already exists) and `tests/fixtures/moved-sections/` (anchor renamed within a file; section moved by hand across files, then `rename-id`) with expected outputs
- [X] T094 [US6] Write EditPlan tests in `crates/plumb-core/tests/edit.rs` covering Story 6 scenarios 1–7, idempotent `link`, and "rename alone causes no staleness"
- [X] T095 [P] [US6] Write JSON golden-output tests and golden file-content snapshots for `new`, `link` and `rename-id` in `crates/plumb-core/tests/golden_edit.rs`
- [X] T096 [P] [US6] Add `new`, `link` and `rename-id` EditPlans to the determinism test in `crates/plumb/tests/determinism.rs`

### Implementation for User Story 6

- [X] T097 [US6] Implement `EditPlan` and byte-range edits in `crates/plumb-core/src/edit/mod.rs` per data-model.md Edit plan
- [X] T098 [P] [US6] Implement `new` in `crates/plumb-core/src/edit/new.rs`: slug from title per R6 within `IdFormat.slug_max_len`, file in `DocType.dir`, all required `FieldDef`s present; refuse when the generated ID exists or the slug is empty and require `--id` (no suffixes)
- [X] T099 [P] [US6] Implement `link` in `crates/plumb-core/src/edit/link.rs`: frontmatter `refs` for file sources, a marker line in the heading's marker block for section sources, idempotent, refusals identical to validation findings
- [X] T100 [US6] Implement `rename-id` in `crates/plumb-core/src/edit/rename.rs` for IDs (FR-005a) and section addresses (FR-005b), rewriting markers, frontmatter refs, acks and lock entries in one plan; the lock keeps fingerprints under the new address and updates `src` of rewritten files only if they were untouched before the rename (FR-005a)
- [X] T101 [US6] Implement `EditPlan` application in `crates/plumb/src/fs.rs` (temp files, then renames, loud partial-failure report, exit 5) and wire `new`, `link` and `rename-id` in `crates/plumb/src/commands/edit.rs`

**Checkpoint**: agents never write reference syntax by hand.

---

## Phase 9: User Story 7 - Detect duplicate definitions (Priority: P3)

**Goal**: `term.duplicate` findings from explicit term declarations.

**Independent Test**: The same term declared in two files gives one finding listing both locations.

### Tests for User Story 7 (MANDATORY) ⚠️

- [X] T102 [P] [US7] Create `tests/fixtures/terms/clean/` and `tests/fixtures/terms/broken/` (case and whitespace variants, prose mentions without declaration) with `expected-errors.json`
- [X] T103 [P] [US7] Add `term.duplicate` to the mutation catalog in `crates/plumb-fixtures/src/mutate.rs`, extend `crates/plumb-core/tests/validate.rs` and the validate golden snapshot, and add the terms fixtures to the determinism test

### Implementation for User Story 7

- [X] T104 [US7] Implement duplicate-term detection in `crates/plumb-core/src/validate/terms.rs` per data-model.md `TermsDef` (case-fold plus whitespace collapse, nothing else) and register it in the validate pipeline

**Checkpoint**: each defined term lives in one file.

---

## Phase 10: User Story 8 - Generate agent guidance (Priority: P3)

**Goal**: `plumb guide` generates a Claude Code skill from schema descriptions; `--check` detects
drift.

**Independent Test**: Changing a description changes the generated guide; `--check` fails on
outdated guidance.

### Tests for User Story 8 (MANDATORY) ⚠️

- [X] T105 [P] [US8] Create `tests/fixtures/guide/` (example schema; a variant with one changed description; a committed outdated guide) with the expected generated skill file
- [X] T106 [P] [US8] Write golden tests of the generated skill and JSON output, the `--check` mismatch case, and a determinism case in `crates/plumb-core/tests/guide.rs`

### Implementation for User Story 8

- [X] T107 [US8] Implement guidance generation in `crates/plumb-core/src/guide.rs` from schema descriptions only: doc types, fields, reference types with class and cycle policy, constraints, frontmatter and marker syntax, and the commands to run after editing (FR-037)
- [X] T108 [US8] Wire `plumb guide [--out] [--check]` in `crates/plumb/src/commands/guide.rs` (default output `.claude/skills/plumb/SKILL.md`)

**Checkpoint**: guidance cannot drift from validation.

---

## Phase 11: User Story 9 - Export the graph (Priority: P3)

**Goal**: `plumb graph` exports nodes, edges and cycle components as JSON.

**Independent Test**: The export of a fixture equals the expected node and edge set.

### Tests for User Story 9 (MANDATORY) ⚠️

- [X] T109 [P] [US9] Reuse `tests/fixtures/impact-graph/` for the clean case and `tests/fixtures/validate-broken/` for the incomplete case; add `expected-graph.json` to each
- [X] T110 [P] [US9] Write golden and determinism tests for `graph` in `crates/plumb-core/tests/graph_export.rs`

### Implementation for User Story 9

- [X] T111 [US9] Implement the export in `crates/plumb-core/src/export.rs` per contracts/output-json.md (`nodes`, `edges`, `cycles`, sorted; `complete: false` when validation errors exist) (FR-039)
- [X] T112 [US9] Wire `plumb graph` in `crates/plumb/src/commands/graph.rs` (text format prints a summary)

**Checkpoint**: all user stories are independently functional.

---

## Phase 12: Polish & Cross-Cutting Concerns

**Purpose**: Output contract files, performance gate, CI and release

- [X] T113 [P] Generate JSON Schema files for every command's output into `schemas/` and add `crates/plumb-core/tests/json_schema.rs`, which fails if the committed files differ from the generated ones (R12)
- [X] T114 [P] Write `docs/exit-codes.md` (table from contracts/cli.md) and `docs/lock-format.md` (from contracts/lock-format.md)
- [X] T115 [P] Add instruction-count benchmarks with gungraun in `crates/plumb-core/benches/instructions.rs`: full validate and graph of the generated 2,000-file corpus, single-file impact, stale, and cycle detection on a cycle-heavy generated corpus at 1,000 and 2,000 files to confirm linear growth (SC-015; add the cycle-heavy option to `crates/plumb-fixtures/src/generate.rs`)
- [X] T116 Add the Linux benchmark gate job to `.github/workflows/ci.yml`: run the gungraun benchmarks on the merge base and on the PR in the same job, and fail on a regression above the threshold
- [ ] T117 Record the regression threshold (proposed 3% of total instructions per benchmark), reference hardware and current wall-clock results in `docs/benchmarks.md`, and check that the threshold is met on the current main branch (Principle VI) — PARTIAL 2026-11-26: threshold, reference hardware and wall-clock results recorded; the instruction-count check on main is open until the first Linux CI run (no Valgrind on the reference machine)
- [X] T118 [P] Write the CI example `examples/github-actions/plumb.yml` and `docs/ci.md`: `plumb validate`, `git show origin/main:plumb.lock > "$RUNNER_TEMP/base.lock"` then `plumb stale --baseline`, skip with a notice when the base has no lock, `plumb lock --check`, `plumb ack --prune` on main only, and the benchmark gate (R9)
- [X] T119 [P] Create `.github/workflows/release.yml` building static binaries for `x86_64`/`aarch64-unknown-linux-musl`, `x86_64`/`aarch64-apple-darwin` and `x86_64-pc-windows-msvc` with `+crt-static` (R16)
- [X] T120 [P] Write `README.md` (purpose, install, quickstart, links to docs and contracts)
- [X] T121 Run every step of `specs/001-plumb-consistency-cli/quickstart.md` end to end and fix any deviation

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none.
- **Foundational (Phase 2)**: depends on Setup. Blocks all stories. T027 gates the no-cache design.
- **US1 (Phase 3)**: depends only on Foundational. Ends with the real-corpus checkpoint T046, which
  needs the user's sample files.
- **US2 (Phase 4)**: depends on Foundational and on T046 (the schema and generator may change there).
- **US3 (Phase 5)**: depends on Foundational. Lock refusal (T071) uses validation from US1.
- **US4 (Phase 6)**: depends on US3 (staleness and lock).
- **US5 (Phase 7)**: depends on US2 (impact), US3 (stale, lock) and US4 (ack, named in block reasons).
- **US6 (Phase 8)**: `new` and `link` depend only on Foundational and US1; `rename-id` depends on US3
  (lock) and US4 (acks).
- **US7 (Phase 9)**: depends on US1 (validate pipeline).
- **US8 (Phase 10)**: depends on Foundational (schema) only.
- **US9 (Phase 11)**: depends on US1 (completeness) and the cycle reporting in T042.
- **Polish (Phase 12)**: after the desired stories; T115–T117 after US2 and US3.

### Within Each User Story

- Fixture corpora, golden and determinism tests are written first and must fail before
  implementation.
- Model and parse before rules; rules before pipeline; core before CLI wiring.
- Each story ends at its checkpoint, and is committed, before the next priority starts.

### Parallel Opportunities

- Setup: T003, T004, T005.
- Foundational: T009 alongside T010–T018; T024 and T026 alongside parsing work.
- US1 and US8 after the gate; US3 alongside US2 once T046 is done.
- Within each story, every fixture task marked [P] and the golden/determinism tasks.
- Within US1: T038 and T039 (different files).
- Within US6: T098 and T099.
- Polish: T113, T114, T115, T118, T119, T120.

---

## Parallel Example: User Story 1

```bash
# Fixtures and tests first, all in parallel:
Task: "Create clean fixture corpus in tests/fixtures/validate-clean/"
Task: "Create broken corpus with expected-errors.json in tests/fixtures/validate-broken/"
Task: "Create marker edge-case fixtures in tests/fixtures/markers-in-code/, heading-levels/, ordinary-links/"
Task: "Create tests/fixtures/constraints/ and tests/fixtures/cycles/"
Task: "Implement the mutation catalog in crates/plumb-fixtures/src/mutate.rs"
Task: "Golden test in crates/plumb-core/tests/golden_validate.rs"
Task: "Determinism test in crates/plumb/tests/determinism.rs"

# Then independent rule modules in parallel:
Task: "Frontmatter/field/ID/type rules in crates/plumb-core/src/validate/fields.rs"
Task: "Marker and anchor rules in crates/plumb-core/src/validate/markers.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1)

1. Phase 1 Setup, Phase 2 Foundational — including the T027 performance gate.
2. Phase 3 (US1): `plumb validate` on generated and hand-written corpora.
3. **Stop and validate**: SC-001 and SC-014 on the 1,000- and 2,000-file corpora; determinism passes.
4. **Real-corpus checkpoint (T046)**: ask the user for sample files, turn surprises into fixtures,
   adjust the example schema, then continue with US2.

### Incremental Delivery

1. US1 validate → MVP usable in CI.
2. US2 impact → agents can query dependents.
3. US3 stale + lock → CI catches unreviewed changes.
4. US4 ack → the review loop closes.
5. US5 hooks → enforcement inside agent sessions.
6. US6–US9 → scaffolding, terms, guidance, export.
7. Polish → contract files, benchmark gate, release.

### Parallel Team Strategy

After Foundational: one agent on US1, one on US8. After T046: US2 and US3 in parallel. US3 → US4 → US5 is a sequential chain;
US6–US7 and US9 follow once their dependencies land.

---

## Notes

- [P] tasks touch different files and have no dependency on incomplete tasks.
- Every bug fix adds or extends a fixture (Principle VII).
- Any new dependency needs a one-line reason in the PR or commit (Principle VIII).
- Determinism cases run through the CLI layer (`crates/plumb/tests/determinism.rs`) with a shuffled listing and 1 and 8 rayon threads. `crates/plumb/tests/determinism.rs` is extended by every story; keep its cases sorted by
  fixture name to avoid merge conflicts between parallel stories.
