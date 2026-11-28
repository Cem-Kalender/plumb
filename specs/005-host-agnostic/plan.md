# Implementation Plan: plumb works with any agent host, with no loss of functionality

**Branch**: `005-host-agnostic` | **Date**: 2026-11-28 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/005-host-agnostic/spec.md`

## Summary

005 ports plumb's existing hooks, MCP server and guide to Codex CLI, Gemini CLI, GitHub Copilot and
Cursor, and states every gap. It adds **no new plumb behaviour** (owner instruction, 2026-11-28;
research R18 lists what was removed). Host facts and decisions: [research.md](research.md) R0–R18.

- **One hook logic** (R5): the existing post-edit and stop functions return their texts and
  outcome instead of Claude JSON; the Claude Code renderer reproduces today's bytes (R6).
- **Adapters** (`crates/plumb/src/hook/hosts/*.rs`): parse each host's documented payload and
  render its documented output: Codex post-edit + stop, Gemini post-edit + stop, Copilot stop,
  Cursor stop (R8: Copilot and Cursor document no edited path, so no post-edit hook).
- **Correctness guard** (R10): `plumb hook claude …` stays silent when Cursor or Copilot run it
  from `.claude/settings.json` while their own plumb hook for the same event exists.
- **Packaging**: `plumb plugin --host …` writes each host's files with the shared writer; Markdown
  and TOML managed blocks for `AGENTS.md`, `GEMINI.md`, `.codex/config.toml` (R13); the existing
  guide with a host-neutral wording at `.agents/skills/plumb/SKILL.md` (R12). Generated commands use
  the existing `--project-dir` / `CLAUDE_PROJECT_DIR` rules (R9).
- **Evidence**: contract tests from documented payloads with hand-written expectations (R14);
  goldens for every host's files; docs/hosts.md with the parity table checked against the code
  (R11); e2e scripts per host, "not yet run" (R15); the vendor-neutral Claude eval (R16).

## Technical Context

**Language/Version**: Rust stable (toolchain 1.100), edition 2024, same workspace.

**Primary Dependencies**: unchanged. The existing `toml` crate parses `.codex/config.toml` before
and after the managed-block edit. **No new dependency.**

**Storage**: none new. Writes only the project files of contracts/hosts/*.md.

**Testing**: `cargo test`: `crates/plumb/tests/host_<host>.rs` with payload fixtures under
`crates/plumb/tests/hosts/<host>/`; `claude_guard.rs` (byte identity and the R10 guard);
`cli_plugin_hosts.rs` (goldens per host and `all`, existing user content, `--check`);
`parity_doc.rs`; the determinism test extended to the new outputs. E2E scripts are not run in CI.

**Target Platform**: as 001–004. Codex and Copilot hook commands use `$(git rev-parse
--show-toplevel)` in a POSIX shell (R9); Windows for those two is a stated gap.

**Project Type**: CLI tool plus library (Cargo workspace), unchanged.

**Performance Goals**: unchanged; the adapters add only parsing and rendering to the existing hook
paths (001's < 200 ms single-file budget).

**Constraints**: Claude Code output byte-identical (FR-024); no user-level or global file written
(decision 11); no network, no LLM, no runtime service and no new dependency (Principle VIII; formerly
spec FR-034, moved here as a constitution constraint checked by the phase gate and review); adapters exit 0; one JSON object on stdout for every new adapter; no new
behaviour.

**Scale/Scope**: 6 new adapter commands; `--host` on `plumb plugin`; 10 generated file kinds;
33 FRs; at least 30 contract tests.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Pre-design check (2026-11-28):

- [x] **I. Determinism**: adapter output is a function of stdin, corpus, arguments and the existing
  environment input (`CLAUDE_PROJECT_DIR`); the R10 guard reads one payload field and one project
  file; generation depends only on schema, root, hosts and version; patch order is defined.
- [x] **II. Schema single source**: nothing outside the schema; the guide stays generated from the
  schema plus fixed text, with one wording variant (R12).
- [x] **III. Fail loudly**: every error reaches the agent in the host's format; stop never fails
  open; damaged blocks, unparseable files and symlinks are refused (exit 5); every gap is stated.
- [x] **IV. Machine-first**: the new hook commands support `--format json` with the existing
  envelope; exit codes unchanged; `plumb plugin` result unchanged.
- [x] **V. Explicit over inferred**: nothing inferred; an unknown edited path gives no feedback.
- [x] **VI. Performance**: hook paths unchanged.
- [x] **VII. Realistic corpora**: the invoicing fixture for all contract tests; broken inputs
  asserted exactly.
- [x] **VIII. Minimal footprint**: no new dependency, no service, single binary.

**Under strain (no violation; reviewers confirm at the checkpoints)**:
- **I — the R10 guard** makes the Claude adapter's output depend on a payload field and a project
  file; both are explicit inputs; tests pin both.
- **III — gaps**: Copilot and Cursor lose post-edit feedback and the user message on finishing;
  this is stated, not hidden, and CI is the documented fallback.
- **Evidence honesty**: "confirmed" means an official source plus a contract test, not a run in the
  real host; nothing on the four hosts is verified end to end in this spec, and the docs say so.

Post-design re-check (after Phase 1): all items still pass; no dependency, no state file, no new
behaviour; every new output has a contract and a golden plan.

Scope and constitution review (T067, 2026-11-28, after US1–US6): against the owner's instruction
(research R18) every change of the spec translates or packages existing behaviour:

- Host adapters (`hook gemini|codex|copilot|cursor …`) render the Claude Code texts and decisions
  of the shared hook logic in each host's documented format; the only Claude Code change is the
  FR-013 guard, which makes a stop that would run twice print nothing (no new outcome).
- `plumb plugin --host` plans each host's files from the same inputs as 002 (schema, root,
  version); US5 needed no code beyond what Phases 2–6 built (`plugin::merge`: each path once in
  host order; `--check` for managed blocks and owned files; `plugin-in-corpus` over every planned
  path); US5 added goldens and tests only.
- US6 added documentation (docs/hosts.md, docs/ci.md "Stands in for", links), a Markdown
  renderer of the parity entries used only by docs and tests (`hosts::parity_section`), the
  `parity_doc.rs` checks, and e2e scripts under `tests/e2e/hosts/` (test tooling, never shipped or
  run in CI; the recording hooks they add exist only in their scratch repositories).
- Removed items stay removed (R18): no `--git-hook`, no post-edit digest, no delivery
  continuation, no relayed user messages, no `--git-project-dir`, no `GEMINI_PROJECT_DIR` /
  `CURSOR_PROJECT_DIR` / `workspace_roots` reading, no per-host fields in the `plumb plugin`
  result, no Copilot byte cap, no Copilot or Cursor post-edit hook (checked by searching the
  sources).

Constitution re-check: I determinism (BTree collections; every new output in determinism.rs with
shuffled listings and 1/8 threads, `--host all` included); II schema single source (the guide is
still generated; the parity text comes from the host modules only); III fail loudly (every gap
in docs/hosts.md and the pointer blocks, checked by `parity_doc.rs`; refusals exit 5);
IV machine-first (result and envelopes unchanged); V explicit (no inference added);
VI performance (hook paths unchanged); VII realistic corpora (the invoicing fixture throughout);
VIII minimal footprint (no new dependency). Evidence honesty: no e2e run, so no entry is
"verified e2e" and STATUS.md says "not yet run" for every host.

## Project Structure

### Documentation (this feature)

```text
specs/005-host-agnostic/
├── plan.md              # This file
├── research.md          # R0–R4 host facts (sources, 2026-11-28), R5–R18 decisions
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1: validation guide
├── contracts/
│   ├── cli.md           # plumb plugin --host, plumb hook <host> …
│   ├── parity.md        # capability × host: route, evidence, gap, fallback
│   └── hosts/
│       ├── claude-code.md  # unchanged behaviour + FR-013 guard
│       ├── codex.md
│       ├── gemini.md
│       ├── copilot.md
│       └── cursor.md
├── checklists/requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
├── plumb-core/src/
│   ├── plugin.rs          # CHANGED: generic bundle helpers (owned files, JSON ops, managed blocks); Claude Code bundle unchanged
│   ├── managed_block.rs   # NEW: find/insert/replace a block, damage detection
│   └── guide.rs           # CHANGED: host-neutral wording (R12); Claude text unchanged
├── plumb/src/
│   ├── hook.rs → hook/mod.rs (existing logic returning HookOutput)   # REFACTOR (R5)
│   ├── hook/hosts/mod.rs  # NEW: registry HOSTS (FR-033), host interface, parity renderer
│   ├── hook/hosts/{claude,codex,gemini,copilot,cursor}.rs            # adapters (claude: moved), file specs, parity entries
│   ├── commands/hook.rs   # CHANGED: dispatch per host; existing version notice per host format
│   ├── commands/plugin.rs # CHANGED: --host, per-host planning, TOML/Markdown blocks, --check
│   ├── settings.rs        # CHANGED: managed-block read/check/write
│   └── cli.rs             # CHANGED: --host and hook <host> parsed from the registry (no host literals)
└── plumb/tests/
    ├── hosts/<host>/payloads/*.json, expected/*.out, SOURCE.md   # NEW contract fixtures
    ├── host_codex.rs, host_gemini.rs, host_copilot.rs, host_cursor.rs   # NEW
    ├── claude_guard.rs    # NEW: byte identity + R10 guard
    ├── cli_plugin_hosts.rs # NEW: goldens per host and all, user content, --check
    └── parity_doc.rs      # NEW: docs/hosts.md table == host modules
examples/hosts/<host>/, examples/hosts/all/   # NEW: generated example files (golden-checked)
tests/e2e/hosts/<host>/run.sh, README.md; tests/e2e/hosts/STATUS.md   # NEW, not yet run
docs/hosts.md              # NEW: setup per host, parity table, gaps, trust, versions, unmeasured-model statement
docs/ci.md                 # CHANGED: "stands in for" column (documentation only)
docs/hooks.md, docs/claude-code.md, README.md  # CHANGED only by a link to docs/hosts.md
```

Eval (branch `002-agent-eval`, lead task): `evals/agent/README.md` (setup `neutral`),
`evals/agent/run.sh` (`EVAL_SETUP=neutral`), `evals/agent/results/neutral.md`.

**Structure Decision**: no new crate. Generic, IO-free generation helpers (owned files, JSON ops,
managed blocks, the guide) in `plumb-core`; each host's file specs, adapter and parity entries in its
module under `crates/plumb/src/hook/hosts/`, listed once in the registry (FR-033); IO in the CLI
crate, next to the existing Claude Code adapter.

## Order of work (for /speckit-tasks)

1. **Guard first**: pin every Claude Code hook and plugin output byte for byte.
2. **Foundation**: `HookOutput` refactor with the Claude renderer only (goldens unchanged);
   managed-block editor; `--host` plumbing with `claude-code` only; host-neutral guide wording;
   contract-test harness.
3. **US1 Gemini** (MVP), **US2 Codex**, **US3 Copilot** (with the R10 guard), **US4 Cursor** (guard
   marker) — each: adapter, contract tests, files, goldens, pointer lines, parity entries.
4. **US5** `--host all`, shared files, `--check` across hosts.
5. **US6** docs/hosts.md, docs/ci.md column, e2e scripts, STATUS.md.
6. **US7** vendor-neutral Claude eval on `002-agent-eval` (lead).
7. Polish: determinism sweep, CHANGELOG, constitution review.

## Decisions made at plan time

1. **Copilot and Cursor get no post-edit hook** (R8, owner option B): no documented edited path.
2. **Codex hooks in `.codex/hooks.json`**, TOML only for the MCP block (R13).
3. **Codex `additionalContextLimit: 9000`** so the existing 9,000-character text fits (R7).
4. **Project directory from existing mechanisms** (R9): `CLAUDE_PROJECT_DIR` (Gemini, Cursor set
   it), `$(git rev-parse --show-toplevel)` in Codex and Copilot commands, `${workspaceFolder}` in
   Cursor's MCP entry.
5. **Guard markers** `cursor_version`, `timestamp`, per event (R10), with the stated risk.
6. **Eval reduced set** S1, S4, S5, S7 × 2 per setup (R16).

## Complexity Tracking

No constitution violations and no new behaviour. One structural addition:

| Addition | Why Needed | Simpler Alternative Rejected Because |
|----------|------------|-------------------------------------|
| Managed-block editing of Markdown and TOML | Decision 8: never overwrite user content in `AGENTS.md`, `GEMINI.md`, `.codex/config.toml`, which hold the hosts' instructions and MCP configuration. | Owning those files whole would overwrite user content. |
