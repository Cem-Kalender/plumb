# Implementation Plan: register precision (declared definition forms and sections, emphasis-line definitions, path roots)

**Branch**: `007-register-precision` | **Date**: 2026-11-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/007-register-precision/spec.md`

## Summary

007 narrows and extends two 006 mechanisms; it adds no command, no output field and no file.

- **Core changes** (`plumb-core`, IO-free):
  - numberings gain `forms` and `sections` (schema types and parsing), and the definition
    recognizer (`numbering::defining_form`, `defined_key`, `definitions_in`,
    `containing_address`) decides per numbering instead of by fixed position (R1, R2);
  - the markdown text collector records, for a paragraph, the block-text range of a leading
    emphasis or strong element, which the recognizer uses for the `emphasis-line` form (R3);
    entries of that form get their range from the next heading or counting definition (R4),
    and accept inline reference markers within that range (R5);
  - `[mentions] path_roots` (schema) and a three-step `mentions::resolve_path` (R6);
  - two validation rules, `numbering.unknown-section` and `path-root.unknown` (R7);
  - guide text for declared forms, sections and path roots only (R8).
- **CLI**: no new argument; JSON Schemas regenerated (rule-code enumerations gain two values).
- **Dependencies**: none added.
- **Testing**: test-first as 001–006: a new hand-written fixture `register-precision` with schema
  variants and a truth set, a broken fixture `register-precision-errors`, insta goldens, a
  `guard_007` byte-identity test over every pre-007 fixture, `sweep_007` in the determinism
  tests, and gungraun benchmark cases.

## Technical Context

**Language/Version**: Rust stable (toolchain 1.100), edition 2024; same workspace.

**Primary Dependencies**: unchanged (pulldown-cmark, regex, globset, …).

**Storage**: no new file. Lock and snapshot formats unchanged; entry lines appear for
emphasis-line entries only when a schema opts in (`emphasis-line` and `entries = true`).

**Testing**: `cargo test`, insta goldens, `crates/plumb/tests/determinism.rs`
(`sweep_007`), `crates/plumb/tests/guard_007.rs` (pre-007 fixtures byte-identical, FR-030).
New fixtures: `tests/fixtures/register-precision/` (clean; `variants/` for the 0.1.2-equivalent
schema and one schema per story) and `tests/fixtures/register-precision-errors/` (schema errors
and the two new findings, a real duplicate).

**Target Platform**: as before (five release targets).

**Project Type**: CLI tool plus library (Cargo workspace), unchanged.

**Performance Goals**: 006/FR-063 targets unchanged (spec FR-034); instruction-count gate
`bench-gate` at 3% `ir` against the merge base (docs/benchmarks.md). The recognizer adds one
membership test per candidate block and one range check per section restriction; path
resolution adds at most one lookup per candidate path. No measurement spike is needed (R9).

**Constraints**: byte-identical output and exit codes for schemas without the new keys, apart
from the entry fingerprint fix (FR-011, FR-030);
additive JSON Schemas within format 1; no new exit code.

**Scale/Scope**: 3 new schema keys (`forms`, `sections`, `path_roots`), 1 new defining form, 2
new rule codes, 26 FRs (FR-001–FR-037, numbered in groups).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Pre-design check (2026-11-30):

- [x] **I. Determinism**: forms and sections are fixed sets; the nearest path root is the longest
  whole-segment prefix (unique); every new list is sorted; hints use the existing deterministic
  closest-name rule.
- [x] **II. Schema single source**: forms, sections and path roots come only from `plumb.toml`;
  path roots carry a required description; forms and sections are explained by the numbering's
  description; the guide renders them.
- [x] **III. Fail loudly**: a section address or path root that names nothing is an error
  finding, never a silently empty restriction; invalid values are schema errors.
- [x] **IV. Machine-first**: no new output field; rule-code enumerations gain two values
  (additive, format 1).
- [x] **V. Explicit over inferred**: this feature replaces positional inference with declared
  forms and sections, and adds no automatic sub-project detection (spec FR-023).
- [x] **VI. Performance**: budgets unchanged; gate at 3%; new benchmark cases.
- [x] **VII. Realistic corpora**: synthetic fixtures reproducing the evidence's three patterns,
  plus a broken fixture.
- [x] **VIII. Minimal footprint**: no new dependency.

**Under strain (no violation)**:
- **I / FR-030**: changing what counts as a definition changes results for schemas that opt in;
  for schemas without the new keys `guard_007` pins byte identity on every pre-007 fixture.
- **III**: a former definition that becomes an undefined citation is advisory by default (006's
  clarified rule), not an error; a numbering opts into `undefined = "finding"` where it should fail.

Post-design re-check (after Phase 1): all items pass; no deviation, Complexity Tracking empty.

## Project Structure

### Documentation (this feature)

```text
specs/007-register-precision/
├── plan.md              # This file
├── research.md          # Phase 0: R1–R10
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── schema-toml.md   # forms, sections, path_roots: keys, values, error codes
│   ├── syntax.md        # emphasis-line definitions, entry range and markers, path resolution order
│   └── cli.md           # new rule codes, findings, guide text, JSON Schema changes
├── checklists/requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
├── plumb-core/src/
│   ├── schema/{mod,parse}.rs   # CHANGED: Numbering.forms, Numbering.sections, MentionsConfig.path_roots (+ errors)  [Foundation]
│   ├── validate/finding.rs     # CHANGED: rule codes numbering.unknown-section, path-root.unknown  [Foundation]
│   ├── numbering.rs            # CHANGED: per-numbering defining forms, section filter, emphasis-line key  [US1, then US2]
│   ├── validate/numbering.rs   # CHANGED: numbering.unknown-section  [US1]
│   ├── parse/markdown.rs       # CHANGED: TextBlock.lead_emphasis (block-text range of a leading emphasis)  [US2]
│   ├── parse/mod.rs            # CHANGED: emphasis-line entry ranges; definitions of all numberings for entry ends  [US2]
│   ├── edit/link.rs            # CHANGED: inline marker position for an emphasis-line entry source  [US2]
│   ├── mentions.rs             # CHANGED: resolve_path with path roots (step 2)  [US3]
│   ├── validate/path_roots.rs  # NEW: path-root.unknown  [US3]
│   ├── validate/mod.rs         # CHANGED: call the new check  [US3]
│   └── guide.rs                # CHANGED: forms/sections lines in "Numbered items" [US1]; path-roots paragraph [US3]
├── plumb/tests/                # guard_007.rs, determinism sweep_007, cli_register_precision.rs
└── plumb-core/benches/instructions.rs  # new gungraun cases (Polish)
tests/fixtures/register-precision{,-errors}/
schemas/                        # regenerated: rule-code enums (Foundation)
docs/mentions.md, README.md, CHANGELOG.md (0.1.3), Cargo.toml version 0.1.3
```

**Structure Decision**: no new crate; one new module `validate/path_roots.rs`; semantics in
`plumb-core`, testable in memory.

### Which stories touch the same code (parallel building)

| Story | Files it changes | Overlaps |
|-------|------------------|----------|
| US1 (forms, sections) | `numbering.rs` (recognizer: forms filter, section filter, `containing_address`), `validate/numbering.rs`, `guide.rs` (`numbered_items`) | `numbering.rs` with US2 |
| US2 (emphasis-line) | `parse/markdown.rs`, `numbering.rs` (`defined_key` for the emphasis form), `parse/mod.rs` (entry range, marker attribution), `edit/link.rs` | `numbering.rs` with US1 |
| US3 (path roots) | `mentions.rs` (`resolve_path`, `MentionIndex`), `validate/path_roots.rs`, `validate/mod.rs`, `guide.rs` (new paragraph function) | `guide.rs` with US1, in different functions |

The shared schema types and parsing, both rule codes and the regenerated JSON Schemas are done
once in Foundation, so the stories never edit `schema/*.rs` or `finding.rs`. **US3 runs fully in
parallel with US1 and US2.** **US2's `parse/markdown.rs` work and its tests run in parallel with
US1**; US2's `numbering.rs` and `parse/mod.rs` tasks start after US1's recognizer task lands,
because both rewrite the recognizer's signature. US1 and US3 both edit `guide.rs` in different
functions (merge without conflict expected).

## Order of work (for /speckit-tasks)

1. Setup: the hand-written fixtures and truth set (shared by all stories; schema variants per
   story).
2. Foundation: schema types and parsing for all three keys (with every schema error), the two
   rule codes, regenerated JSON Schemas, `guard_007` (pre-007 fixtures byte-identical).
3. US1 (P1) and US3 (P3) in parallel; US2's parser part in parallel with US1, its recognizer and
   entry part after US1's recognizer task.
4. Polish: benchmarks, determinism sweep, docs, CHANGELOG 0.1.3 and version bump, constitution
   review, quickstart run.

## Decisions made at plan time

1. **Recognizer takes the compiled numbering** (`defining_form(n, doc, block)`), not a global
   rule; the default forms reproduce 006 exactly (R1).
2. **Sections compiled per register ID** into anchor sets; a block counts when its start lies in
   one of the named sections' ranges; anchors declared twice name no section (R2).
3. **Leading emphasis recorded by the collector** as a block-text range on `TextBlock`, set only
   when a paragraph's first inline event is `Start(Emphasis | Strong)` (R3).
4. **Emphasis-line entry range** computed in document assembly from the next heading start and
   the next counting definition of any numbering of which the document is a register (R4).
5. **Inline reference markers anywhere in an emphasis-line entry's range** are its markers
   (the existing `entry_at` range lookup); `link` writes at the end of the first line (R5).
6. **Path roots sorted by descending `dir` length** once per `MentionIndex`; the nearest
   containing root is the first whole-segment prefix (R6).
7. **No measurement spike**: the added work is a constant per block or path (R9); the gate and
   new cases confirm it in Polish.

## Complexity Tracking

No constitution deviation and no deviation from the planning input.

**T033 constitution review of `git diff main...HEAD` (2026-11-30, after US1–US3 and Polish):**

- **I. Determinism**: pass. Forms are a fixed set held as a bit set; `sections` compile into
  `BTreeMap`/`BTreeSet`; path roots are sorted by descending length, then bytes, so the nearest
  root is unique. The closest-name hints of `numbering.unknown-section` and the closest-directory
  hint of `path-root.unknown` are advisory and computed after the result. `sweep_007` (T029) pins
  every 007 output under shuffled listings and 1/8 threads, including the bytes `link`,
  `rename-id` and `lock` write.
- **II. Schema single source**: pass. `forms`, `sections` and `path_roots` come only from
  `plumb.toml`; path roots require a description; the guide renders forms, sections,
  emphasized-line entries and path roots from the schema and says nothing for schemas without
  them.
- **III. Fail loudly**: pass. A section address or path root that names nothing is an error
  finding (blocks `lock`); every invalid value is a schema error (exit 3). An anchor declared twice
  names no section and adds no `numbering.unknown-section`, but `anchor.duplicate` (an error) is
  reported, so the corpus still fails. `rename-id` refuses, changing nothing, where it would
  leave a `sections` address naming nothing (it never edits `plumb.toml`). Under strain as
  planned: a former definition that becomes an undefined citation is advisory unless the
  numbering sets `undefined = "finding"`.
- **IV. Machine-first**: pass. No new field, command or exit code; the 15 JSON Schemas that
  enumerate rule codes gain exactly the two values (additive, format 1).
- **V. Explicit over inferred**: pass. Positional inference is replaced by declared forms and
  sections; sub-projects are only the declared roots (no detection from instruction files or
  layout); path mentions stay advisory and never become edges.
- **VI. Performance**: pass, pending CI. Two new gungraun cases (T030); the work on the default
  path (schemas without the new keys) is one state-machine step per markdown event for the
  leading emphasis, a 12-byte field per text block, a bit test per candidate block and an empty
  root list in path resolution. Valgrind is not available locally; the `bench-gate` job decides
  the 3% `ir` budget on Linux.
- **VII. Realistic corpora**: pass. Hand-written synthetic fixtures `register-precision` (with a
  truth set and four schema variants) and `register-precision-errors` (30 error schemas plus `valid.toml`, and
  the corpus findings); no client material.
- **VIII. Minimal footprint**: pass. No dependency added (`Cargo.toml` and `Cargo.lock` differ
  from main only in the release version, T032).
- **FR-030 (byte identity)**: `guard_007` passes on every pre-007 fixture.

No deviation; nothing to track.
