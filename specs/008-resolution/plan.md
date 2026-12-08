# Implementation Plan: four resolution fixes

**Branch**: `008-resolution` (plan of spec 008, from commit 231c327) | **Date**: 2026-11-30 | **Spec**: [spec.md](spec.md)

## Summary

Four independent fixes, one per story, each in its own module; no new command, file or
dependency. US1 ranks path readings (`path_resolution.rs`); US2 reports paths with no candidate
inside the corpus domain (`scope::CorpusPatterns`, `validate/paths.rs`, notlinks and review); US3
adds `binds` and `ambiguous` to numberings (`bindings.rs`); US4 adds heading titles and code-span
matching (`heading_names.rs`). US2 builds on US1's readings; nothing else is shared. Test-first as
001–007: one synthetic fixture per story with a truth set, one test file per story asserting every
edge-case row (`resolution_{paths,unresolved,keys,titles}.rs`), `guard_008` pinning byte identity
of pre-008 fixtures, a determinism sweep and gungraun cases.

## Technical Context

**Language/Version**: Rust stable 1.100, edition 2024; same workspace.
**Primary Dependencies**: unchanged (`globset` already in `plumb-core`).
**Storage**: no new file; `plumb.notlinks` accepts target `path:` (US2).
**Testing**: `cargo test`, insta goldens, `determinism.rs` (`sweep_008`), `guard_008.rs`.
**Project Type**: CLI plus library (Cargo workspace).
**Performance Goals**: 006/FR-063 budgets; `bench-gate` 3% `ir` (research R7).
**Constraints**: spec FR-040–FR-043.
**Scale/Scope**: 5 schema keys, 4 rule codes, 3 refusal codes, FR-001–FR-046.

## Constitution Check

- [x] **I. Determinism**: set operations over readings, candidates and regions; sorted output.
- [x] **II. Schema single source**: bindings, strictness, titles and code spans come only from
  `plumb.toml`; the domain is `[corpus]` itself.
- [x] **III. Fail loudly**: removes two silent outcomes (dropped self mention, dangling path); an
  empty bind region is an error.
- [x] **IV. Machine-first**: additive optional members; format 1.
- [x] **V. Explicit over inferred**: ranking follows declared structure; prose is never read;
  heading-title mentions are opt-in advisory text evidence that create no edge.
- [x] **VI. Performance**: budgets unchanged; benchmark cases added.
- [x] **VII. Realistic corpora**: synthetic per-story fixtures.
- [x] **VIII. Minimal footprint**: no new dependency.

**Under strain (no violation)**: advisory mention output changes by default in the FR-040 classes;
every result stays byte-identical and `guard_008` pins both. Post-design re-check: passes;
Complexity Tracking empty.

**Constitution review (T034, lead, 2026-12-07, on `git diff main...HEAD` at fbc2cb5)**: passes.
- I: new modules (`path_resolution.rs`, `bindings.rs`, `heading_names.rs`, `scope.rs`, `validate/paths.rs`) use no hash-order iteration, clock, environment or randomness; output sorted; `sweep_008` pins shuffled inputs at 1 and 8 threads. The unresolved-path hint (`hints::NearIndex`, edit distance) is advisory output added after the result, as Principle I allows.
- II: every new behaviour is opt-in or derived from `plumb.toml` (`binds`, `ambiguous`, `unresolved_paths`, `{ headings = true }`, `code_spans`); the corpus domain is `[corpus]` itself (one `CorpusPatterns` shared by discovery and the domain test).
- III: two silent outcomes removed (dropped self tie, unreported missing file); `unresolved_paths = "finding"` makes both errors with file, line, value and rule.
- IV: additive JSON members only, omitted when empty; format 1; new rule codes appended to `RuleCode::ALL`; schemas regenerated.
- V: no edges created; title and code-span mentions are advisory evidence only.
- VI: US4's first build broke the budget (O(N³) per common title, 120 s at 2,000 files); rejected in review and reworked to near-linear (0.59 s at 4,000 files); case-ignore names reworked to be tried only where a match can start (status 997 → 270 ms on the 2,000-file onboarding corpus, output identical on 198 corpora); both pinned by counted-work tests and the three new instruction-count benches. Pre-existing: `plumb check` measured 0.36 s at 2,000 files on the reviewer's synthetic corpus, before and after 008 (not a 008 regression; noted for follow-up).
- VII: synthetic per-story fixtures with broken variants (`resolution-keys-errors`, `errors/`, strict variants) and exact expected findings; JSON goldens.
- VIII: no new dependency.

## Project Structure

```text
specs/008-resolution/  plan.md research.md data-model.md quickstart.md tasks.md
  contracts/{schema-toml,syntax,cli}.md  checklists/requirements.md
crates/plumb-core/src/
  path_resolution.rs (NEW, US1; domain flags US2)   mentions.rs (path scan US1/US2, resolve_key US3, names and spans US4)
  scope.rs CorpusPatterns (US2)   validate/paths.rs (NEW, US2)   notlinks.rs, review.rs (US2)
  bindings.rs (NEW, US3)   numbering.rs, validate/numbering.rs, edit/rename.rs (US3)
  heading_names.rs (NEW, US4)   schema/{mod,parse}.rs (each story its own keys)
  validate/finding.rs (US2, US3 codes)   status.rs, guide.rs (per story, separate functions)
  skills/{relate,edit,onboard}.md (shipped skill text, T036)
crates/plumb/src/  render.rs, hook/ (US1, US2)   fs.rs load_corpus_files/is_corpus_path delegate to CorpusPatterns (US2)
crates/plumb/tests/  guard_008.rs, determinism.rs, cli_resolution_*.rs, shipped_text_commands.rs, skills_docs.rs
crates/plumb-core/tests/  resolution_{paths,unresolved,keys,titles}.rs
crates/plumb-core/benches/instructions.rs
tests/fixtures/resolution-{paths,keys,titles}/   schemas/ (regenerated)
docs/mentions.md, docs/onboarding.md (only if onboard.md changes), docs/benchmarks.md, README.md,
CHANGELOG.md (0.1.7), Cargo.toml 0.1.7
```

**Rebase on 0.1.6 (spec 009; refreshed 2026-12-02)**: 008 builds on 0.1.6 and releases as 0.1.7.
What 009 put next to 008's edits, and how 008 treats it:

- `fs.rs`: 009 added `TreeEntry`, `Lister::list_tree` and `walk_tree` (the no-follow walk of
  `plumb init`, with its own dot-folder and `.gitignore` pruning). US2 changes only the
  `[corpus]` matching of `load_corpus_files` and `is_corpus_path`; `list_tree` and init's walk stay
  as they are (init matches no `[corpus]` patterns; adopt's patterns are its own).
- `validate/finding.rs`: `RuleCode::ALL` is 46 with `SchemaDraft` last; 008 appends its four
  codes after it (50).
- `status.rs`: 009's next-step kinds `decide-schema` and `adopt` come before `fix-findings`; 008
  adds counts and a text line, no next-step kind.
- `guide.rs`: 009 added `ONBOARD_POINTER` and made `WORKFLOW`, `RULES` and
  `mention_review_steps` shared with the shipped skills (`skills/mod.rs` expands them). FR-042
  keeps them unchanged; `skills_docs.rs` `repository_skill_gained_only_the_pointer` pins the
  default repository skill to `tests/fixtures/guide/pre-009-SKILL.md` plus the pointer, so any
  008 text for undeclared keys goes into `skills/*.md`, never into those shared passages.
- `schema/{mod,parse}.rs`: 009's `draft` key is accepted only in `[corpus]`, `[doc_types.*]`,
  their fields and `[ref_types.*]`; 008's keys live in `[mentions]` and `[numberings.*]`, which
  take no `draft`, and `plumb init` writes neither table.
- MCP `outputSchema` is `include_str!` of `schemas/`: regenerating the schemas updates it.

**Parallel building**: after Setup, US1, US3 and US4 run in parallel (different modules; shared
files `schema/*.rs`, `mentions.rs`, `guide.rs`, `status.rs`, `schemas/` are edited in different
functions, merged story by story with schemas regenerated after each merge). US2's tests start
with US1; its implementation starts when US1's readings land (T006).

## Order of work

1. Setup: `guard_008` blessed on unchanged code; survey confirmed (research R1).
2. US1, US3, US4 in parallel; US2 after US1's readings.
3. Each story ends at a build-review checkpoint: an independent reviewer checks the story's diff
   against its FRs and table; the story merges into the feature branch only after it passes.
4. Polish: benchmarks, determinism sweep, docs, shipped skill text, CHANGELOG, version 0.1.7.

## Decisions made at plan time

1. Each story owns its schema keys, rule codes and output members; no shared resolution module.
2. `guard_006`/`guard_007` goldens are re-blessed only in the commits that change path output (US1
   for C1, C3; US2 for C4), with the reviewed differences named (research R6).
3. No measurement spike (research R7).

## Complexity Tracking

None.
