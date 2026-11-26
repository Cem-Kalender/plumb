# Implementation Plan: plumb — Knowledge Base Consistency CLI

**Branch**: `001-plumb-consistency-cli` | **Date**: 2026-11-26 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/001-plumb-consistency-cli/spec.md`

**Note**: This template is filled in by the `/speckit-plan` command; its definition describes the execution workflow.

## Summary

plumb is a single Rust binary that validates a markdown knowledge base against one schema
(`plumb.toml`), builds a graph from explicitly declared references (frontmatter `refs` and
`<!-- plumb:… -->` markers), and tells agents deterministically which files to review after an edit.

- **Crates**: an IO-free core library (`plumb-core`) does all parsing, canonical fingerprinting,
  validation, graph analysis, staleness and edit planning on an in-memory corpus. A thin CLI
  (`plumb`) handles file discovery, writes, git-free baselines (`--baseline`), output rendering and
  Claude Code hook adapters.
- **Testing**: correctness rests on seeded generated corpora with error manifests, hand-written
  edge-case fixtures, golden JSON snapshots and a determinism test.
- **Performance**: gated by instruction-count benchmarks.

## Technical Context

**Language/Version**: Rust, stable (toolchain 1.100 in the dev environment), edition 2024

**Primary Dependencies**: pulldown-cmark 0.13, saphyr-parser (saphyr 0.4), blake3 1.8,
petgraph 0.8, serde/serde_json, toml 1.x, strsim 0.11, rayon 1.12, clap 4.6, walkdir 2.5,
globset 0.4, schemars 1.2 (behind a feature). One-line reasons in [research.md](research.md) R17.

**Storage**: plain files in the corpus: `plumb.toml`, `plumb.lock`, `plumb.acks` (JSON Lines); no
cache unless benchmarks require one (`.plumb/`, gitignored)

**Testing**: `cargo test`; insta 1.49 (JSON snapshots); `plumb-fixtures` crate (ChaCha8 seeded
generator with error manifests); hand-written corpora in `tests/fixtures/`; determinism test;
gungraun 0.20 (instruction counts, Linux) and criterion 0.8 (wall-clock, local)

**Target Platform**: CLI on Linux (musl, static), macOS (links libSystem only), Windows (MSVC,
`crt-static`); x86_64 and aarch64

**Project Type**: CLI tool plus library (Cargo workspace)

**Performance Goals**: full validate and graph of 2,000 files < 2 s; single-file impact / hook check
< 200 ms on reference laptop hardware (SC-008); no instruction-count regression above the documented
threshold (proposed 3%)

**Constraints**: byte-identical output for identical input (Principle I); no network, no git, no
services; every command has JSON output with `plumb_format` version; stable exit codes 0–5

**Scale/Scope**: corpora of 1,000–2,000+ files; 4 document types in the example schema; 12
subcommands (10 user commands, 2 hook adapters); ~35 finding rule codes

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Pre-design check (2026-11-26):

- [x] **I. Determinism**: no LLM, embeddings or heuristics in results. Hints (edit distance) are
  computed after findings are final (R14). Sorted collections and HashMap ban (R8). No
  timestamps or absolute paths.
- [x] **II. Schema single source**: validation, `new`, `link`, graph classes, cycle policy,
  constraints and `guide` all read `plumb.toml`. Descriptions are mandatory.
- [x] **III. Fail loudly**: malformed references and markers are errors; `complete: false` plus
  exit 5 on unreadable input; partial writes reported (R15).
- [x] **IV. Machine-first**: JSON on every command, `plumb_format` version, generated JSON Schema
  files, exit code table ([contracts/](contracts/)).
- [x] **V. Explicit over inferred**: references come only from `refs` and markers; links in prose
  are ignored (FR-008).
- [x] **VI. Performance**: instruction-count gate on Linux CI against the merge base; criterion for
  local budgets; threshold in `docs/benchmarks.md`.
- [x] **VII. Realistic corpora**: generated 1,000/2,000-file corpora with broken variants and
  manifests; hand-written edge-case fixtures; bug fixes add fixtures.
- [x] **VIII. Minimal footprint**: single binary, no services; each dependency has a one-line
  reason (R17); none affects output determinism.

Post-design re-check (after Phase 1): all items still pass. The design adds no services, keeps
hints out of results, and the IO-free core makes every gate testable in memory. Deviations from the
user's input (not from the constitution) are listed under Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/001-plumb-consistency-cli/
├── plan.md              # This file
├── research.md          # Phase 0: decisions R1–R17
├── data-model.md        # Phase 1: entities, graph, lock/acks lifecycle
├── quickstart.md        # Phase 1: end-to-end validation guide
├── contracts/
│   ├── cli.md           # commands, exit codes, hook adapters
│   ├── output-json.md   # JSON envelope and per-command results
│   ├── findings.md      # stable rule codes
│   ├── markers.md       # frontmatter and marker syntax
│   ├── schema-toml.md   # plumb.toml format + example schema
│   └── lock-format.md   # plumb.lock and plumb.acks
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
Cargo.toml                    # workspace; shared lints; clippy.toml bans HashMap/HashSet in core
clippy.toml
crates/
├── plumb-core/               # library, no IO
│   ├── src/
│   │   ├── lib.rs            # public API: Corpus → results / EditPlan
│   │   ├── schema/           # plumb.toml model + schema validation
│   │   ├── parse/            # frontmatter (saphyr events), markdown events, markers, sections
│   │   ├── canon.rs          # canonical token stream + BLAKE3 fingerprints (R3)
│   │   ├── model.rs          # Document, Section, Address, Reference
│   │   ├── graph.rs          # petgraph build, propagation graph, SCC + example cycle (R7)
│   │   ├── validate/         # rules, constraints, terms; findings sorted
│   │   ├── hints.rs          # edit-distance suggestions, applied last (R14)
│   │   ├── impact.rs         # 0-1 BFS, ordering per FR-017
│   │   ├── stale.rs          # baseline comparison, statuses
│   │   ├── lockfile.rs       # plumb.lock read/write
│   │   ├── acks.rs           # plumb.acks read/write/prune
│   │   ├── edit/             # EditPlan for new, link, rename-id (R15)
│   │   ├── guide.rs          # skill generation from descriptions
│   │   ├── export.rs         # graph export
│   │   └── output.rs         # serde output types (+ schemars feature)
│   ├── tests/                # fixture-driven integration tests, insta snapshots
│   └── benches/              # instructions.rs (gungraun), wallclock.rs (criterion)
├── plumb/                    # binary
│   ├── src/
│   │   ├── main.rs, cli.rs   # clap definitions, exit codes
│   │   ├── fs.rs             # discovery (walkdir+globset, sorted RelPaths), atomic writes
│   │   ├── render.rs         # text output
│   │   └── hook.rs           # Claude Code adapters
│   └── tests/                # CLI tests (temp dirs), determinism test, hook golden tests
└── plumb-fixtures/           # publish = false; generator, mutation catalog, manifest compare
tests/fixtures/               # hand-written corpora (markers-in-code, heading-levels, cycles,
                              # renames, moved-sections, formatting-only, ack-expiry,
                              # lock-merge, policy-small, …)
schemas/                      # generated JSON Schema files (committed, checked by test)
docs/                         # exit-codes, canonicalization, lock-format, hooks, ci, benchmarks
examples/
├── schema/plumb.toml         # policy example schema (FR-043)
├── claude-code/settings.json
└── github-actions/plumb.yml  # validate, stale --baseline, lock --check, bench gate
.github/workflows/            # ci.yml (tests, clippy, determinism, Linux bench gate), release.yml
```

**Structure Decision**: a Cargo workspace with the two crates the user specified plus a dev-only
fixture crate. Everything testable runs in `plumb-core` on in-memory corpora; the CLI crate is
kept thin enough that its tests mostly cover discovery, writes, exit codes and hook formats.

## Confirmed Conditions (2026-11-26)

- Hook adapters live in the CLI crate and only translate. Truncation is always announced (count
  omitted, full-list command) and golden-tested.
- Minimum Claude Code version 2.1.143 is documented. Every block reason states three options:
  update, acknowledge with a reason, or report to the user.
- `plumb.acks` canonical form: `validate` reports `acks.not-canonical`, `acks.conflict` and
  `acks.malformed`; every writer rewrites canonically; `ack --normalize` repairs. Union-merge
  fixtures included.
- `new` refuses an existing generated ID and requires `--id`; no suffixes.
- The single-file impact benchmark (2,000 files, no cache) comes before any feature that assumes no
  cache.

## Analysis Remediation (2026-11-26)

- Hook adapters support `--format json` (plumb envelope) next to Claude Code's format (Principle
  IV), and never fail open: errors are reported in the payload and the stop hook blocks on them
  (Principle III).
- `lock` and the stop hook share one rule (FR-024, FR-032): refuse or block on unresolved stale
  dependents and on findings in touched files only. A touched file is absent from the committed lock
  or has a different source hash (`src`, new in file lock entries, computed over normalized content). `plumb validate` still
  fails on every finding.
- Hooks are project-level only and take `--root` when the corpus is not the project root; without a
  lock, post-edit falls back to all sections of the edited file.
- Determinism tests run through the CLI layer with a shuffled listing and 1/8 rayon threads.
- SC-009 is measured by golden hook tests plus the CI stale check, within Claude Code's block cap.

## Complexity Tracking

No constitution violations. Deviations from the planning input, all confirmed by the user on
2026-11-26:

| Deviation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Two extra subcommands: `plumb hook claude post-edit` / `stop` | Claude Code only passes context through `hookSpecificOutput.additionalContext` (10,000-character cap), and Windows hooks deliver backslash paths. An adapter formats and truncates deterministically and is golden-tested. | Shell scripts with `jq`: an extra tool, platform-dependent, untested output format. |
| Completion check = `hook claude stop` (lock's rule, then `lock`) | FR-032 requires a check that runs lock when it passes. `lock` and the stop hook share one rule (unresolved dependents, findings in touched files), so no separate `check` command is needed. | A separate `plumb check` command: duplicates lock's refusal logic. |
| `impact --changed` | The post-edit hook must report the edit's impact, not every dependent of the whole file. | Whole-file impact: floods the agent after every small edit. |
| gungraun instead of iai-callgrind | iai-callgrind was renamed to gungraun (same project). | Pinning the old name: no further releases. |
| Stop hook blocks even when `stop_hook_active` is true | The spec requires the agent cannot finish with unresolved dependents. Claude Code's eight-consecutive-block limit prevents infinite loops; CI is the backstop. | Honoring `stop_hook_active`: lets the agent finish on the second try. |
| macOS binary links libSystem | macOS does not support fully static binaries. | None available. |
