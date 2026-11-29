# Implementation Plan: onboarding an existing knowledge base (instruction files, path mentions, bulk review, numbering, entries)

**Branch**: `006-corpus-onboarding` | **Date**: 2026-11-29 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/006-corpus-onboarding/spec.md`

## Summary

006 extends the 0.1.1 binary; apart from `plumb plugin`'s write loop (R3) it restructures nothing.

- **Core additions** (`plumb-core`, IO-free):
  - managed-block awareness in parsing, canon, source hash and snapshot (R1, R2): the block is
    located by the parser (top-level HTML only), sharing `managed_block.rs`'s marker text and
    damage cases;
  - code-span and link-destination records in the text collector and a `path` mention kind with
    in-memory path resolution (R4, R5);
  - name sources with scope and case (R9); `[numberings]` with a regex subset, definitions from
    table rows, list items and headings, `key` mentions and undefined citations (R6–R8);
  - `plumb.notlinks` on a small generic record-file module (R10); `dismissed` status;
  - review lines and bulk apply on one parse with a split `link` (R11);
  - entries: a third address form `<doc-id>@<key>`, entry nodes, entry lines in lock and snapshot,
    inline reference markers in entries (R12), built last.
- **CLI additions** (`plumb`, thin): `mentions --review|--apply`, `notlink`, the narrowed
  `plugin-in-corpus` check and the first-write lock/snapshot refresh in `plumb plugin` (R3, a
  restructuring of its write loop), MCP `mentions_apply` and `notlink`, post-edit block
  additions.
- **Dependencies**: `regex` (direct, plumb-core; already in `Cargo.lock`) and `globset` (added to
  the core's dependencies; already a workspace dependency of the CLI). One-line reasons in
  research R6, R9. No `regex-syntax` (R6 uses plumb's own subset parser).
- **Testing**: test-first as 001–005: hand-written fixtures and goldens (insta), determinism
  sweep `sweep_006`, gungraun gate, a seeded synthetic onboarding fixture, and an agent A/B run
  as final acceptance.

## Technical Context

**Language/Version**: Rust stable (toolchain 1.100), edition 2024; same workspace.

**Primary Dependencies**: unchanged plus `regex` and `globset` in `plumb-core` (R6, R9).

**Storage**: new corpus-root file `plumb.notlinks` (JSON Lines, contracts/files.md). Lock and
snapshot gain entry lines only when a schema enables entries.

**Testing**: `cargo test`, insta goldens, `crates/plumb/tests/determinism.rs`. New fixtures:
`instruction-files` (block, frontmatter, CRLF), `managed-block-broken`, `path-mentions`
(positives and every negative of contracts/syntax.md), `names-scoped`, `notlinks-basic`,
`notlinks-union-merge`, `notlinks-malformed`, `review-apply` with `bad-reviews/`, `numbering`
(scoped reuse, duplicates, undefined, `undefined = "finding"`), `numbering-schema-errors`,
`entries` (US6), and the generated `onboarding` fixture (seed 6, about 300 files) with a
hand-written `expected/` truth set.

**Target Platform**: as before (five release targets).

**Project Type**: CLI tool plus library (Cargo workspace), unchanged.

**Performance Goals**: FR-063 on the 2,000-file generated corpus with `--onboarding` (one
10,000-line register, 2,000 definitions, 1,000 path references): validation and graph < 2 s,
post-edit hook < 200 ms, `mentions` and `mentions --apply` (1,500 decisions) < 2 s, the apply
budget excluding the operating system's per-file flush (FR-063, amended in Polish). Measured
first (Phase 1 of tasks; R13 stop-and-report thresholds).

**Constraints**: byte-identical output and edits; no git, network or daemon in the core;
additive JSON format 1; no change to any existing finding or exit code, and no result change
beyond SC-010's listed additive differences, for corpora without the new inputs.

**Scale/Scope**: 1 new subcommand (`notlink`) and 2 new modes of `mentions`; 2 new MCP tools;
5 new finding rule codes plus 3 `notlinks.*` problem codes reported outside validate; 1 new
schema table; 1 new corpus-root file; 1 new address form (US6); 2 new plugin result kinds
(`lock`, `snapshot`); 53 FRs.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Pre-design check (2026-11-29):

- [x] **I. Determinism**: path resolution is lexical on the loaded corpus (no filesystem, no case
  folding); regexes are finite automata; review keys, record order and apply order are sorted;
  scopes are fixed sets.
- [x] **II. Schema single source**: scopes, case, numberings, undefined severity and entries come
  from `plumb.toml`; the instruction-file type is ordinary schema; guide text names schema values
  only.
- [x] **III. Fail loudly** (re-run after analysis round 4; passes with one recorded deviation): damaged blocks, markers in blocks,
  duplicate definitions and unknown register IDs are validation findings; a malformed
  `plumb.notlinks` line is the input error `notlinks` (exit 5, `complete: false`, result still
  printed) in every command whose primary result is the mention state (`mentions` in all modes,
  `status`, `notlink`, MCP `mentions`/`status`/`mentions_apply`); review files are refused as a
  whole with every bad line; an unreadable lock or snapshot makes `plumb plugin` refuse before a
  first block write; plumb-owned files are counted, not hidden. **One deviation**: in `impact`,
  `requirements` and the post-edit hook a malformed `plumb.notlinks` line sets `complete: false`
  but does not change the exit code; recorded in Complexity Tracking.
- [x] **IV. Machine-first**: every new output has JSON and a schema; additive within format 1; no
  new exit code.
- [x] **V. Explicit over inferred**: paths, names and keys only produce advisory mentions; a
  reference exists only after `link` or an explicit `accept` line; no default decision.
- [x] **VI. Performance**: budgets unchanged; measured first; new gungraun benchmarks.
- [x] **VII. Realistic corpora**: synthetic onboarding fixture reproducing the evidence's
  patterns, plus broken fixtures.
- [x] **VIII. Minimal footprint**: two dependencies, both already in the lock file,
  deterministic, with one-line reasons.

**Under strain (no violation)**:
- **V / 001 FR-008**: markdown link destinations become mention evidence. They still never create
  an edge; 001/FR-008 is unchanged and tested (the `ordinary-links` fixture result is unchanged).
- **III**: undefined citations are advisory by default (clarification FR-034). A citation in prose
  is not a declared reference, so Principle III's "unresolved reference is an error" does not
  apply; a numbering opts into `undefined = "finding"` where it should fail loudly.
- **I**: entry recognition depends on table and list structure from pulldown-cmark, already the
  parser of record; canon uses the same `options()` (research R1).

Post-design re-check (after Phase 1): all items pass; III with the one deviation recorded in
Complexity Tracking. The design adds one committed state file
(`plumb.notlinks`), which is input, not a cache (Technical Constraints: state).

## Project Structure

### Documentation (this feature)

```text
specs/006-corpus-onboarding/
├── plan.md              # This file
├── research.md          # Phase 0: R1–R16
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1: end-to-end validation incl. the A/B run
├── contracts/
│   ├── syntax.md        # managed block in corpus files, path mentions, citations, entries
│   ├── schema-toml.md   # names table form, scopes, numberings, example schema
│   ├── files.md         # plumb.notlinks, review file format and apply checks
│   ├── cli.md           # commands, JSON results, findings, status, hook
│   └── mcp.md           # mentions_apply, notlink, changed tools, guide sections
├── checklists/requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
├── plumb-core/src/
│   ├── managed_block.rs     # CHANGED: public locate_range for plugin's disagreement check; shared marker text and Damage (R1)
│   ├── parse/mod.rs         # CHANGED: managed range, src without block, plumb-owned files, owners for spans/dests
│   ├── parse/markdown.rs    # CHANGED: parser-aware block location, skip block; CodeSpan/LinkDest, close() keeps span blocks; BlockForm + ranges (R4, R7); inline ref markers in entries (US6)
│   ├── canon.rs             # CHANGED: drop tokens in the managed range; entry ranges (US6)
│   ├── snapshot.rs          # CHANGED: cut block; entry text (US6)
│   ├── schema/{mod,parse}.rs# CHANGED: NameSource, Scope, CaseRule, Numbering (+ errors)
│   ├── scope.rs             # NEW: compiled scopes, per-document membership (R9)
│   ├── numbering.rs         # NEW: pattern subset parser, ASCII regex printing, longest-at-position matching, definitions, KeyIndex (R6, R7)
│   ├── mentions.rs          # CHANGED: Path, Key kinds; undefined citations; dismissed; scoped names
│   ├── record_file.rs       # NEW: generic JSON-lines record file (R10)
│   ├── notlinks.rs          # NEW: plumb.notlinks read/check/render/prune/normalize
│   ├── review.rs            # NEW: review lines, decision parsing, apply planning (R11)
│   ├── edit/link.rs         # CHANGED: split into local checks + text edit (R11); entry sources (US6)
│   ├── edit/new.rs          # CHANGED: dir = "." writes at the corpus root (R16)
│   ├── edit/mod.rs          # CHANGED: EditPlan.notlinks; FileEdit raw-content variant (R3)
│   ├── edit/rename.rs       # CHANGED: notlinks; entry addresses (US6)
│   ├── validate/*.rs        # CHANGED: new rule codes (finding.rs), numbering and block findings
│   ├── model.rs, graph.rs, lockfile.rs, stale.rs   # CHANGED (US6): entry address, nodes, lock lines, fingerprints
│   └── status.rs, guide.rs, mcp_tools.rs, output.rs # CHANGED: counts, guide sections, tools, result types
├── plumb/src/
│   ├── cli.rs               # CHANGED: mentions --review/--apply, notlink
│   ├── commands/{mentions,notlink}.rs # CHANGED/NEW (thin)
│   ├── commands/plugin.rs   # CHANGED: in_corpus skips Markdown blocks; all refusal checks before any write; non-corpus paths via settings::write as 005 (first); corpus block files + plumb.lock + plumb.snapshot last, in one fs::apply_plan batch rooted at the corpus root (R3)
│   ├── fs.rs                # CHANGED: load_notlinks (FR-025 readers only); plumb.notlinks in apply_plan; raw-content file kind (absent stays absent, else equal to raw disk bytes; written unchanged, R3); test-only fault injection behind the `fault-injection` cargo feature (declared in crates/plumb/Cargo.toml, off by default; CI step `cargo test -p plumb --features fault-injection`; T016)
│   ├── hook/mod.rs          # CHANGED: post-edit block additions
│   ├── mcp/tools.rs         # CHANGED: mentions review, mentions_apply, notlink
│   └── render.rs            # CHANGED: text for new outputs
└── plumb-fixtures/src/generate.rs # CHANGED: --onboarding mode on its own RNG stream (seed-1 output unchanged)
tests/fixtures/              # new corpora (Technical Context)
schemas/                     # mentions, mentions-review, mentions-apply, notlink; changed validate, status, graph
examples/schema/plumb.toml   # instruction files included, `instructions` type (FR-008)
docs/                        # mentions.md (paths, review, notlinks, numberings), hosts.md, benchmarks.md, lock-format.md; README, CHANGELOG
```

**Structure Decision**: no new crate. Semantics in `plumb-core`, testable in memory; the CLI adds
arguments, rendering, file IO and the plugin check.

## Agent eval harness (acceptance, not part of this repository's build)

Research R14: eval repository branch `002-agent-eval`, scenario `onboard` on the synthetic
fixture without references; arm A plumb 0.1.1, arm B plumb with 006; Claude only; 3 runs per arm;
scripted grading against the truth set; results in `evals/agent/results/after-006.md`.

## Order of work (for /speckit-tasks)

1. Phase 1: generator `--onboarding` + measurement spike (path scan, numbering scan, apply on
   1,500 decisions); stop-and-report per R13.
2. Foundation: record-file module, schema types (NameSource, Scope, Numbering), TextBlock form
   and ranges, CodeSpan/LinkDest records, link split (no behaviour change, goldens unchanged).
3. US1 (block + plugin) and US2 (path mentions) in parallel.
4. US3 (notlinks + scopes + case), then US4 (review/apply; needs US3 for rejections).
5. US5 (numberings): its core after the foundation; undefined-citation dismissal and review lines need US3/US4.
6. US6 (entries), lowest priority, not optional: starts after the US5 checkpoint passes.
7. Polish: docs, migration notes, determinism sweep, benchmarks; then the A/B run ([LEAD]).

## Decisions made at plan time

1. **Managed block stripped by offset filter**, not by byte removal, so line numbers and section
   ranges stay aligned (R1); the source hash excludes the block (spec Assumptions).
2. **Path sources recorded in the existing single pass** (R4); 003 text mentions unchanged.
3. **Path resolution is lexical and in memory**, byte-exact (R5).
4. **Numbering patterns**: own subset parser, compiled to an anchored `regex` with ASCII-only
   classes (two-case classes for `case = "ignore"`), longest match at each position (R6).
5. **Entry address `<doc-id>@<key>`**; no key/anchor collision is possible (R12, FR-055).
6. **Bulk apply = one parse, sequential in-memory text edits, one validation** (R11), with
   combined-finding attribution to every contributing line.
7. **`plumb.notlinks` on a new generic record-file module**; acks and escalations are not
   migrated (R10).
8. **`numbering.unknown-register` is a finding** (unknown register *types* stay schema errors):
   the schema is valid without a corpus (contracts/schema-toml.md); listed in FR-062.
9. **Undefined-citation suppression** reuses `plumb.notlinks` with `to = <numbering>:<key>`, for
   advisory numberings only; strict numberings refuse records for their undefined citations (FR-035).
10. **`plumb.notlinks` is read only by the FR-025 readers**; a malformed line is the input error
    `notlinks` in the mention-state readers and `complete: false` (exit code unchanged) in
    impact/requirements/post-edit; validate, lock, stale, check and the stop hook never read it.
11. **First block write refreshes `src` in `plumb.lock` and the file's `plumb.snapshot` records**
    of an untouched corpus file (rename-id rule), because no plumb-owned range can make the
    first write hash-neutral (research R3).
12. **`instructions` uses `dir = "."`**, with a `plumb new` fix; fixtures follow the example
    schema (research R16).

## Complexity Tracking

One constitution deviation (Principle III, first row) and deviations from the planning input:

| Deviation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| **Principle III**: `impact`, `requirements` (CLI and MCP) and the post-edit hook keep their exit code when `plumb.notlinks` has a malformed line; they set `complete: false` and list it in `notlinks_problems` (the hook: one notice line, exit 0 as all hooks) | They read the file only to hide dismissed mentions in an advisory list; their primary result (dependents, requirements, the hook's impact text) does not depend on it. 003/FR-008's exit-code clause (advisory mention state never changes exit codes) is kept; its completion clause is amended (spec changes table, FR-062 exception), so the output says the result is incomplete. | Exit 5, as for a malformed `plumb.acks`: a bad advisory record would block the primary impact answer, requirements and agent hooks, which 003/FR-008 forbids. |
| Generic `record_file` module for a third JSON-lines file | One implementation of `plumb.notlinks`'s canonical/conflict/malformed rules. | A third copy of the acks code: three places for the same bugs. |
| `link` split into checks + text edit | Bulk apply within budget with byte-identical edits. | Calling `link` per accept: 1,500 parses and 3,000 validations. |
| New address form (US6) | Entries must be addressable without an anchor in every row. | Per-row anchor markers: thousands of hand edits per register; markers cannot sit on their own line inside a table row. |
| `plumb plugin` writes `plumb.lock`/`plumb.snapshot` on a first block write | A first write changes bytes outside the block; without the refresh the first `plumb plugin` run makes `lock --check` fail (research R3). | A larger plumb-owned range: impossible (different originals give identical bytes); narrowing FR-007 to rewrites: breaks CI for every adopter. |

### Constitution review of `git diff main...HEAD` (T070, Polish, 2026-11-29)

Reviewed after all six stories and the Polish changes (749 files, mostly fixtures and goldens).

- **I. Determinism**: pass. No hash maps, clocks or randomness in the new code (the only
  environment read is the test-only `PLUMB_FAULT_TEMP_WRITE` behind the `fault-injection`
  feature); `sweep_006` covers every new fixture and output under shuffled listings and 1/8
  threads, including the bytes `mentions --apply`, `notlink`, `link` and `rename-id` write. The
  Polish change that writes temporary files in parallel collects results in target order, so the
  reported failure and the cleanup are those of the sequential loop.
- **II. Schema single source**: pass. Scopes, case rules, numberings, `undefined` and `entries`
  come from `plumb.toml`; the guide's new sections are fixed text.
- **III. Fail loudly**: pass with the one deviation in the table above (malformed
  `plumb.notlinks` in the advisory lists of `impact`, `requirements` and the post-edit hook).
- **IV. Machine-first**: pass. Every new result is JSON with a schema, additive within format 1;
  `sc010_only_additive_differences_from_0_1_1` pins that on every pre-006 fixture no exit code or
  other field changed against the 0.1.1 binary. No new exit code.
- **V. Explicit over inferred**: pass. Path, key and name mentions stay advisory; a reference
  exists only after `link` or an `accept` line; `suggested_type` is never applied.
- **VI. Performance**: pass, with one recorded scoping decision. The instruction-count gate is
  green again after Polish (the 006 scanner, parse and address work cost less than main on corpora
  without 006 features; docs/benchmarks.md "T067"), and validation, `mentions` and the post-edit
  hook are far below FR-063's budgets. `mentions --apply` of 1,500 decisions takes 2.5 s end to
  end on the reference machine: 444 ms of plumb's work and about 2 s of `F_FULLFSYNC`, one per
  written file (730 files). Decision (lead, 2026-11-29): keep the per-file durable write that every
  other plumb write has (no platform-specific flush, no weaker sync for bulk writes); FR-063's
  apply budget excludes the operating system's flush. Rejected: a single full flush after plain
  `fsync` calls (needs a platform call and a new dependency, Principle VIII) and dropping the
  per-file sync (weaker atomicity guarantee than `plumb link`).
- **VII. Realistic corpora**: pass. Every fixture is synthetic; the onboarding corpus reproduces
  the evidence's patterns (instruction files, backticked paths, a 10,000-line register, two `B`
  registers) with hand-written expectations.
- **VIII. Minimal footprint**: pass. Two dependencies (`regex`, `globset`), both already in the
  lock file, with one-line reasons in `Cargo.toml`; the spike module is removed.
