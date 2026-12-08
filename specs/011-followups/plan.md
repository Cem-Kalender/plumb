# Implementation Plan: 0.1.9 follow-ups

**Branch**: `011-followups` (from main at ca017e0, plumb 0.1.8) | **Date**: 2026-12-08 |
**Spec**: [spec.md](spec.md)

## Summary

Three fixes from the 0.1.8 A/B run, each one general rule with a test per edge-case row.
US1 (`plumb related` leaves textual traces to `plumb mentions`) is built and reviewed (d5fb454,
24a8b48); one follow-up task restores the FR-033 evidence assertion (review finding F1) and
fixes the review's nits (research R1). US2 adds a suffix rule to the unresolved-path hint: a
new `hints::SuffixIndex` (corpus paths by file name) consulted in
`MentionIndex::unresolved_path` before the existing `NearIndex`, and the additive
`UnresolvedPath.matches` (R2, R3). US3 counts, in the `plumb mentions` run that already scans
the whole corpus, the documents with an open mention of each term and reports the terms with
D² > N as `common_terms` (D, N and M as members, R4); it adds the schema setting
`[mentions] quiet_terms`, checked at parse time (shape) and at validation
(`quiet-term.unknown`, R5). A quiet term is still matched by the scanner and its occurrences
are left out of the scanner's hit list, so every consumer agrees (R5). Tests first, one per row (`r01_…` done, `p01_…`, `t01_…`), goldens for every
changed output, guard `guard_011` (R7), determinism sweep `sweep_011`.

## Technical Context

**Language/Version**: Rust stable, edition 2024; same workspace (no new crate).
**Primary Dependencies**: none new.
**Storage**: none new; `plumb.toml` gains `[mentions] quiet_terms` (contracts/cli.md).
**Testing**: `cargo test`, insta goldens, `determinism.rs` (`sweep_011`), `guard_011.rs`,
`semantic_eval.rs` (US1, done), `json_schema.rs` (`--features json-schema`), gungraun
instruction benches.
**Target Platform**: the shipped release targets (Linux, macOS, Windows).
**Project Type**: CLI plus libraries (Cargo workspace).
**Performance Goals**: single-file commands (`related <id>`, the post-edit hook) under 200 ms
and whole-corpus commands (`related --all`, `mentions`, `validate`) under 2 s at 2,000 files;
`bench-gate` 3% `ir` against main (R8).
**Constraints**: byte-identical output across runs, thread counts and file enumeration order;
format 1 additive only (`matches`, `common_terms`, `config.quiet_terms`, the rule code
`quiet-term.unknown`).
**Scale/Scope**: FR-001–FR-006 (done), FR-010–FR-013, FR-020–FR-024; rows R1–R13 (done),
P1–P17 with P3b and P3c, T1–T23; one schema key, one finding rule, two new schema error codes.
US2 has one hint rule for both modes: `hint` is the single suffix match, else the 0.1.8 hint;
`matches` adds to it; the strict finding's `suggestion` is `hint` (R2).

No NEEDS CLARIFICATION remains: the four owner answers are in spec.md; the plan-time decisions
are research R1–R9.

## Constitution Check

- [x] **I. Determinism**: the suffix match compares whole components over a sorted index;
  matches are sorted by path; D, N and M are integer counts and D² > N is compared in integers;
  common terms are sorted by (D descending, term). Hints stay advisory, computed after results.
- [x] **II. Schema single source**: `quiet_terms` is a schema key with its rules in the parser;
  the guide sentence is generated from it; no term is hardcoded.
- [x] **III. Fail loudly**: a quiet term that names no declared term is the error finding
  `quiet-term.unknown` with the closest declared term (R5), a finding (not a schema error) as
  007's `path-root.unknown` is for a `plumb.toml` value checked against the documents, but
  reported at the real line of the `quiet_terms` key, found by 009's spanned parse
  (`draft_lines`' lookup), which is better than that precedent's line 1; a malformed list, an
  empty entry, a duplicate or a list without `[mentions] terms` is a schema error (exit 3).
- [x] **IV. Machine-first**: every new output is a JSON member (additive, schemas regenerated);
  the text adds nothing the JSON lacks: each common-term line is built from its `CommonTerm`
  members (`documents` D, `scanned` N, `mentions` M), and the setting from `common_terms`
  and `config.quiet_terms`. The strict finding's `suggestion` is already in JSON.
- [x] **V. Explicit over inferred**: the suffix hint never resolves a path or changes a status
  (FR-011); plumb never quiets a term itself (FR-022); US1 removes inferred evidence.
- [x] **VI. Performance**: the suffix index is built once, at the first hint; common terms are
  counted in the existing loop over every mention; quieting removes work. Benches per R8.
- [x] **VII. Realistic corpora**: synthetic fixtures `followups-paths`, `followups-terms` and
  the broken `followups-terms-errors` with expected errors asserted exactly; JSON goldens.
- [x] **VIII. Minimal footprint**: no dependency, no service.

Post-design re-check: passes. Complexity Tracking empty.

## Project Structure

```text
specs/011-followups/  spec.md plan.md research.md data-model.md quickstart.md tasks.md
  contracts/{json,cli}.md
crates/plumb-core/src/
  hints.rs              SuffixIndex (US2, R2)
  mentions.rs           MentionIndex::unresolved_path and a suffix_hints OnceLock;
                        UnresolvedPath.matches (US2); the term index's quiet flag, quiet matches
                        left out of the scan's hits, common_terms in mentions(),
                        MentionsConfigView.quiet_terms (US3)
  schema/mod.rs, schema/parse.rs   MentionsConfig.quiet_terms and its schema errors; the
                        quiet_terms key line from the spanned parse (draft_lines' lookup) (US3)
  validate/terms.rs, validate/finding.rs, validate/mod.rs (call site)   quiet-term.unknown (US3, R5)
  (validate/paths.rs unchanged: the strict finding already takes the path's `hint`, so it
  follows FR-011 with no edit; test `strict_suggestion_is_the_hint`)
  guide.rs              the quiet-terms sentence when the list is non-empty (US3, R6)
crates/plumb/src/
  render.rs             unresolved_path_line and its matches line; mentions_summary's
                        common-term lines
  hook/mod.rs           the matches line in the unresolved-paths block
crates/plumb-related/   US1 (done); tests/related.rs F1, src/rank.rs nit (T008);
                        tests/related_quiet_terms.rs (row T18)
crates/plumb-core/tests/  unresolved_hints.rs (P rows), common_terms.rs (T rows but T18, T19)
crates/plumb/tests/  cli_path_hints.rs, cli_common_terms.rs (row T19), guard_011.rs and its golden,
  determinism.rs (sweep_011)
crates/plumb-core/benches/instructions.rs   mentions_run_terms, resolution_paths_hits (new);
                        resolution_paths, gated
tests/fixtures/{followups-paths,followups-terms,followups-terms-errors}/
schemas/{mentions,validate,check}.schema.json (regenerated, additive)
docs/mentions.md, docs/semantic-linking.md, docs/benchmarks.md, examples/schema/plumb.toml,
CHANGELOG.md, Cargo.toml (0.1.9)
```

**What US2 and US3 share**: both edit `mentions.rs`, in disjoint functions (`unresolved_path`
and its index field for US2; the term index, the scanner's term match and `mentions()` for
US3), and both
change `schemas/mentions.schema.json` and `render.rs`. They can be built in parallel worktrees;
the second to merge regenerates the schema and re-runs the goldens.

**Parallel building**: US1 is done; T008 (its follow-up) touches only `plumb-related` tests and
`rank.rs`, `discover.md` and `docs/semantic-linking.md`, so it runs in parallel with US2 and
US3. After Setup (`guard_011` blessed), US2 and US3 start together.

## Order of work

1. Setup: `guard_011` blessed on the US1 head; the older guards skip the new fixtures (R7).
2. T008 ∥ US2 ∥ US3.
3. Each story ends at a build-review checkpoint: an independent reviewer checks the story's diff
   against its FRs and table; it merges into the feature branch only after it passes.
4. Polish: benches and timings, `sweep_011`, docs, CHANGELOG, version 0.1.9; reviewed with the
   PR.

## Complexity Tracking

None.
