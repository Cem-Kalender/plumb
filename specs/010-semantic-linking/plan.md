# Implementation Plan: semantic linking

**Branch**: `010-semantic-linking` (from 008's head e4bae1b, plumb 0.1.7) | **Date**: 2026-12-07 |
**Spec**: [spec.md](spec.md)

## Summary

Three commands, one skill, one evaluation. US1 `plumb anchor` is an edit in `plumb-core`
(`edit/anchor.rs`) next to `link`, sharing its plan/refusal machinery. US3 `plumb related` and US4
`plumb sections` live in a new crate `plumb-related` that depends on `plumb-core` and is called
only by the CLI and MCP layers (Principle V boundary, research R1); `plumb-core` gains one
read-only accessor for the mention scan's matched ranges (R3). US2 is shipped skill text
(`skills/discover.md`, pointers in `relate.md`/`onboard.md`) plus one static pointer line in the
post-edit hook (FR-027, research R11; no `plumb-related` call). `plumb related --all` (FR-037)
ranks pairs across the corpus from the same per-subject lists (R12). US5 is a synthetic gold corpus
and an integration test harness. Tests first, one per edge-case row (`a01_…`, `r07_…`, `x03_…`,
`e02_…`), goldens for every new JSON result, determinism sweep `sweep_010`, guard `guard_010`.

## Technical Context

**Language/Version**: Rust stable 1.100, edition 2024; same workspace plus `crates/plumb-related`.
**Primary Dependencies**: none new (R6); `plumb-related` uses `plumb-core`, `serde`, `rayon`.
**Storage**: `plumb.notlinks` gains records with `"kind": "related"` (D2); no index file.
**Testing**: `cargo test`, insta goldens, `determinism.rs` (`sweep_010`), `guard_010.rs`,
`semantic_eval.rs`, gungraun instruction benches.
**Target Platform**: the shipped release targets (Linux, macOS, Windows).
**Project Type**: CLI plus libraries (Cargo workspace).
**Performance Goals**: spec FR-063; `bench-gate` 3% `ir`.
**Constraints**: spec FR-060–FR-062 (byte identity, determinism across platforms).
**Scale/Scope**: 3 commands (`related` with `--all`), 3 MCP tools, 1 skill, 1 hook line, 10 refusal
codes, 1 record kind; FR-001–FR-064.

## Constitution Check

- [x] **I. Determinism**: integer counts, a basic-operation `ln` (R4), fixed summation order,
  sorted output; no hash-order iteration.
- [x] **II. Schema single source**: reference types and their descriptions come from the schema;
  the `schema` family reads `min` constraints only; no hardcoded type.
- [x] **III. Fail loudly**: every refusal names rule, location, value, hint; `related` reports
  `excluded`/`omitted` counts, `sections` reports `skipped`.
- [x] **IV. Machine-first**: three JSON results with format 1 and committed schemas; MCP equal.
- [x] **V. Explicit over inferred**: candidates live in `plumb-related`, outside `plumb-core`;
  no result reads them; an edge exists only after `plumb link`. The hook's FR-027 line is static
  text naming a command; the hook computes no candidate (R11).
- [x] **VI. Performance**: four benches (`related --all` included); targets FR-063.
- [x] **VII. Realistic corpora**: synthetic fixtures with broken variants (refusals) and a gold
  corpus.
- [x] **VIII. Minimal footprint**: no new dependency; no model, network or daemon.

Post-design re-check: passes; Complexity Tracking empty.

## Project Structure

```text
specs/010-semantic-linking/  plan.md research.md data-model.md quickstart.md tasks.md
  contracts/{cli,json}.md  checklists/requirements.md
crates/plumb-core/src/
  edit/anchor.rs (NEW, US1)   edit/mod.rs (register)   mentions.rs (pub matched_ranges, R3)
  notlinks.rs (related records, D2)   mcp_tools.rs (3 tool defs)   skills/{discover,relate,onboard}.md, skills/mod.rs
crates/plumb-related/ (NEW crate, US3, US4)
  src/lib.rs  segments.rs (segments, prose, words)  index.rs (inverted index, BM25)
  signals.rs (mention, vocabulary, neighbourhood, schema)  rank.rs (fusion, ties)  detln.rs (R4)
  sections.rs (US4 export)   benches/instructions.rs
crates/plumb/src/  cli.rs, commands/{anchor,related,sections}.rs (NEW), commands/notlink.rs (--related),
  mcp/tools.rs, render.rs, hook/mod.rs (FR-027 pointer line, R11)
crates/plumb/tests/  cli_anchor.rs cli_related.rs cli_sections.rs semantic_eval.rs guard_010.rs
  determinism.rs mcp_skill.rs skills_docs.rs shipped_text_commands.rs hooks_pointer_010.rs
  (hook goldens updated: snapshots/{claude_guard,hooks}__post_*.snap, hosts/*/expected/post_edit_*.out)
crates/plumb-core/tests/anchor.rs   crates/plumb-related/tests/{related,sections}.rs
tests/fixtures/{semantic-anchor,semantic-related,semantic-gold}/   schemas/{anchor,related,sections}.schema.json
docs/semantic-linking.md (NEW), docs/exit-codes.md, docs/benchmarks.md, README.md, CHANGELOG.md
```

**Rebase on 0.1.7 (spec 008)**: 010 starts from 008's head. What 008 put next to 010's edits:

- `mentions.rs`: 008 added path readings, unresolved/ambiguous paths, bindings, heading titles
  and code-span matching. R3's accessor exposes the final consumed ranges after all of them, so
  prose excludes exactly what 0.1.7 matches; 010 changes no resolution rule (spec Out of scope).
- `notlinks.rs`: 008 added `to = "path:"` records. A `related` record has its own key shape
  (from, to, kind) and is skipped by every mention-record reader, so 008's prune/unused logic
  stays as is.
- `skills/relate.md` and `onboard.md` are ~20 characters under the cap after 008's FR-046 text;
  the `discover` pointer is paid for by tightening their own wording (no rule dropped; reviewed
  sentence by sentence at the US2 checkpoint).
- `guard_008` stays green unchanged; `guard_010` pins byte identity of every pre-010 command
  output against 0.1.7 except the FR-060 list; for the post-edit hook it hashes every host's
  output with the FR-027 line removed, so the pointer is the only change (R11).
- `hook/mod.rs`: 009 left `post_edit` and `cap` as they are; 010 adds the pointer lines as a fixed
  tail outside the capped part, so 005's cap property and every truncation notice stay the same.

**Parallel building**: after Setup, US1 (core edit) and US3+US4 (new crate) run in parallel;
US4 shares `segments.rs` with US3 and starts when the segment builder lands. US2 text and the
hook pointer start in parallel (the pointer needs no US3 code); the commands test runs once US1
and US3 exist. `--all` is built on top of US3's single-subject ranking. US5's corpus starts in parallel; the
harness needs US3.

## Order of work

1. Setup: crate skeleton, `guard_010` blessed on unchanged code, R3 accessor.
2. US1 ∥ US3 (→ US4) ∥ US2 text ∥ US5 corpus.
3. Each story ends at a build-review checkpoint: an independent reviewer checks the story's diff
   against its FRs and table; it merges into the feature branch only after it passes.
4. Polish: benches, determinism sweep, docs, CHANGELOG, version per D5.

## Complexity Tracking

None.
