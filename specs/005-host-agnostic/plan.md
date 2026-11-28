# Implementation Plan: plumb works with any agent host, with no loss of functionality

**Branch**: `005-host-agnostic` | **Date**: 2026-11-28 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/005-host-agnostic/spec.md`

## Summary

005 makes plumb's hooks, MCP server and skill work in Codex CLI, Gemini CLI, GitHub Copilot and
Cursor with the meaning they have in Claude Code, and states every gap. Host facts and every
design decision are in [research.md](research.md) (R0–R19).

- **One hook core** (`crates/plumb/src/hook/core.rs`): today's post-edit and stop logic returns
  a host-neutral `HookResult` (texts, block flag, outcome, truncation, errors) instead of Claude
  JSON (R5). The Claude Code adapter renders it byte-identically to today (R6).
- **Adapters** (`hook/hosts/*.rs`): per host, parse the documented payload (edited paths, project
  directory, continued-stop flag) and render the documented output (R1–R4, R8).
- **Host table** (`plumb-core/src/hosts.rs`, IO-free): per host the caps (R7), markers (R10),
  route confirmation (R9), files (R13), minimum versions (R19) and parity entries (R12) — the
  single source for docs, generated gap lines and the plugin result.
- **No loss** (R9): on hosts whose post-edit or user route is not confirmed (Codex, Copilot,
  Cursor), the post-edit digest of every file changed since the lock goes into every block
  reason, plus one delivery continuation, keyed on the host's documented continued-stop flag.
- **Generation**: `plumb plugin --host …` writes each host's files with the shared writer; new
  managed-block editing for Markdown, TOML and shell (R13); `--git-hook` writes the pre-commit
  fallback (R15); `--git-project-dir` anchors the project directory where hosts give none (R11).
- **Evidence**: per-host contract tests from documented payloads with hand-written expectations
  (R16); goldens for every host's generated files; e2e scripts per host marked "not yet run"
  (R17); the vendor-neutral Claude eval on `002-agent-eval` (R18).

## Technical Context

**Language/Version**: Rust stable (toolchain 1.100), edition 2024, same workspace.

**Primary Dependencies**: unchanged (serde_json, toml, clap, globset, …). The `toml` crate is
already a dependency and is used to parse `.codex/config.toml` before and after the managed-block
edit. **No new dependency.**

**Storage**: none new. Writes the project files listed in contracts/hosts/*.md and
`.git/hooks/pre-commit` (only with `--git-hook`).

**Testing**: `cargo test`: contract tests per host (`crates/plumb/tests/host_<host>.rs`, payload
fixtures under `crates/plumb/tests/hosts/<host>/`), plugin goldens per host and for `all`
(`cli_plugin_hosts.rs`), the Claude Code byte-identity guard (existing hook and plugin goldens plus
`claude_guard.rs`), the parity-table check (`parity_doc.rs`), the determinism gate extended to the
new outputs; pre-commit tests in a scratch git repository (`git_hook.rs`, needs `git`). The e2e
scripts `tests/e2e/hosts/*/run.sh` are not run in CI.

**Target Platform**: as 001–004. Generated hook commands are single command lines without shell
syntax except documented `${…}` expansions (Claude Code unchanged; Cursor MCP
`${workspaceFolder}`); the pre-commit block is POSIX `sh`.

**Project Type**: CLI tool plus library (Cargo workspace), unchanged.

**Performance Goals**: post-edit hook within 001's single-file budget (< 200 ms incremental); the
stop hook's digest computes impact for every file changed since the lock, bounded by the number
of changed files; the instruction-count benchmark gains a stop-with-digest case on the 2,000-file
corpus with 10 changed files.

**Constraints**: Claude Code output byte-identical (FR-025); no user-level or global file is ever
written (decision 11); no network; adapters exit 0; stdout JSON-only for every host.

**Scale/Scope**: 4 new hosts × 2 hook events = 8 adapter commands; `--host` and `--git-hook` on
`plumb plugin`; 1 new global option (`--git-project-dir`); about 17 generated file kinds; 44 FRs;
at least 36 contract tests.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Pre-design check (2026-11-28):

- [x] **I. Determinism**: adapter output is a function of stdin, corpus, arguments and the
  documented environment inputs (`GEMINI_PROJECT_DIR`, `CURSOR_PROJECT_DIR`, the git work-tree
  search); the delivery continuation is keyed on a payload field, not on hidden state (R9);
  generation depends only on schema, root, hosts and version; ordering is defined (patch order,
  path order).
- [x] **II. Schema single source**: no rule outside the schema; the guide stays generated from the
  schema plus fixed text, with one host-neutral wording variant (R14).
- [x] **III. Fail loudly**: every error reaches the agent in the host's format; stop never fails
  open; damaged managed blocks, unparseable shared files and symlinks are refused (exit 5); every
  gap is stated (FR-027).
- [x] **IV. Machine-first**: `--format json` envelopes for the new hook commands (as 002's);
  `plugin` result additive (`hosts`, `gaps`); exit codes unchanged.
- [x] **V. Explicit over inferred**: nothing is inferred; FR-012's fallback uses the lock's
  recorded state, not a guess about which file was edited.
- [x] **VI. Performance**: hook paths unchanged; the digest is benchmarked.
- [x] **VII. Realistic corpora**: the invoicing fixture for all contract tests; broken inputs
  (malformed payloads, damaged blocks, unparseable TOML/JSON, symlinks) asserted exactly.
- [x] **VIII. Minimal footprint**: no new dependency, no service, single binary.

**Under strain (no violation; reviewers confirm at the checkpoints)**:
- **I — payload markers and the continued-stop flag** (R9, R10) make output depend on two input
  fields; both are documented host inputs, which the principle allows ("explicit, overridable
  input"); tests pin both values.
- **I — `--git-project-dir`** reads the filesystem upward from the working directory, the same
  kind of input as 001's `plumb.toml` search.
- **III — "delayed to stop"** is weaker than immediate feedback; it is stated as a gap, never as
  equivalent (FR-044), which is what Principle III asks of partial results.
- **002/FR-032 deviation** (one delivery continuation on gap hosts) is a spec decision by the lead
  (FR-042), not a constitution issue; recorded in Complexity Tracking.
- **Evidence honesty**: "confirmed" means an official source plus a contract test against that
  source, not a run in the real host; no capability on Codex, Gemini, Copilot or Cursor is
  verified end to end in this spec, and the docs say so (FR-028, R17).

Post-design re-check (after Phase 1): all items still pass. The design adds no dependency and no
state file, and every new output has a contract and a golden plan.

## Project Structure

### Documentation (this feature)

```text
specs/005-host-agnostic/
├── plan.md              # This file
├── research.md          # R0–R4 host facts (sources, 2026-11-28), R5–R19 decisions
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1: validation guide
├── contracts/
│   ├── cli.md           # plumb plugin --host/--git-hook, plumb hook <host> …, --git-project-dir
│   ├── parity.md        # capability × host: route, evidence, gap, fallback
│   └── hosts/
│       ├── claude-code.md  # unchanged behaviour + FR-015 no-op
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
│   ├── hosts.rs           # NEW: host table: caps, markers, routes, files, versions, parity entries
│   ├── plugin.rs          # CHANGED: bundle per host; managed-block ops (Markdown/TOML/shell)
│   ├── managed_block.rs   # NEW: find/insert/replace a block, damage detection
│   ├── guide.rs           # CHANGED: Wording::Neutral (R14); Claude text unchanged
│   └── output.rs          # CHANGED: PluginResult gains per-path hosts and per-host gaps (additive)
├── plumb/src/
│   ├── hook.rs → hook/mod.rs, hook/core.rs, hook/digest.rs   # REFACTOR (R5)
│   ├── hook/hosts/{claude,codex,gemini,copilot,cursor}.rs    # NEW adapters (claude: moved)
│   ├── commands/hook.rs   # CHANGED: dispatch per host; version notice per host
│   ├── commands/plugin.rs # CHANGED: --host, --git-hook, TOML/Markdown/shell edits, check
│   ├── settings.rs        # CHANGED: managed-block read/edit, executable bit for the git hook
│   ├── context.rs         # CHANGED: --git-project-dir, host project-dir variables
│   └── cli.rs             # CHANGED: HookAgent variants, PluginHost, flags
└── plumb/tests/
    ├── hosts/<host>/payloads/*.json, expected/*.out, SOURCE.md   # NEW contract fixtures
    ├── host_codex.rs, host_gemini.rs, host_copilot.rs, host_cursor.rs   # NEW
    ├── claude_guard.rs    # NEW: FR-015 both directions + byte identity
    ├── cli_plugin_hosts.rs # NEW: goldens per host, all, existing user content, --check
    ├── git_hook.rs        # NEW: pre-commit fallback in a scratch repo
    └── parity_doc.rs      # NEW: docs/hosts.md table == hosts.rs
examples/hosts/<host>/     # NEW: generated example files per host (golden-checked like examples/claude-code)
examples/ci/github-actions.yml  # NEW (documentation)
tests/e2e/hosts/<host>/run.sh, README.md; tests/e2e/hosts/STATUS.md   # NEW, not yet run
docs/hosts.md              # NEW: setup per host, parity table (generated section), gaps, trust, versions, the unmeasured-model statement
docs/ci.md                 # CHANGED: "stands in for" column, Actions example
docs/hooks.md, docs/claude-code.md  # CHANGED only by a link to docs/hosts.md
```

Eval (branch `002-agent-eval`, lead task): `evals/agent/README.md` (setup `neutral`),
`evals/agent/run.sh` (`EVAL_SETUP=neutral`), `evals/agent/results/neutral.md`.

**Structure Decision**: no new crate. Host facts and generation in `plumb-core` (IO-free,
testable in memory); IO (stdin, files, git directory checks) in the CLI crate, as 002.

## Order of work (for /speckit-tasks)

1. **Guard first**: Claude Code byte-identity goldens for every existing hook and plugin output
   (most exist; add the missing ones), committed before the refactor.
2. **Foundation**: `HookResult` refactor (Claude adapter only, goldens unchanged); host table and
   parity entries; digest; managed-block editor; `--git-project-dir`; `--host` plumbing with
   `claude-code` only (default unchanged); contract-test harness and payload fixtures.
3. **US1 Gemini** (MVP: all routes confirmed), then **US2 Codex**, **US3 Copilot**, **US4
   Cursor**: each with adapter, contract tests, generated files, goldens and pointer gap lines.
   US2–US4 include the digest and the delivery continuation (FR-041–FR-043), US3/US4 the FR-015
   no-op in the Claude adapter.
4. **US5** pre-commit and CI fallback (in parallel with US2–US4 after the foundation).
5. **US6** `--host all`, shared files, `--check` across hosts.
6. **US7** docs/hosts.md with the generated parity table, e2e scripts, STATUS.md.
7. **US8** vendor-neutral Claude eval on `002-agent-eval` (lead task, after US5 and US6).
8. Polish: benchmark, determinism sweep, CHANGELOG, constitution review.

## Decisions made at plan time

1. **`--git-project-dir`** (R11) for Codex and Copilot hooks and all non-Claude MCP entries except
   Cursor's: no host documents a project-dir variable for MCP servers.
2. **Codex hooks in `.codex/hooks.json`**, not inline TOML (R13): JSON keeps the shared-JSON
   editor; TOML is touched only for the MCP block.
3. **Copilot and Cursor post-edit always use the FR-012 fallback** (R8): their edit-tool arguments
   are undocumented; Cursor's hook is registered for `Write` only, so it does not fire after every
   read or shell call.
4. **Copilot cap in bytes** (9,000 bytes), Codex `additionalContextLimit: 9000` (R7).
5. **Copilot marker `timestamp`**, Cursor marker `cursor_version` (R10), with the stated risk.
6. **One delivery continuation** keyed on `stop_hook_active` / `loop_count` (R9).
7. **Pre-commit refusals** for worktrees, submodules and `core.hooksPath` (R15).
8. **Eval reduced set** S1, S4, S5, S7 × 2 (R18).

## Complexity Tracking

No constitution violations. Deviations from earlier specs:

| Deviation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| One delivery continuation on gap hosts, deviating from 002/FR-032 (stop never blocks when complete or waiting) | Lead's no-loss rule: post-edit information and user messages must reach the agent on hosts without a confirmed route. | Dropping the information when nothing blocks loses functionality; blocking on every stop never lets a waiting-on-user turn finish. |
| Managed-block editing of Markdown, TOML and shell files | Decision 8: never overwrite user content in `AGENTS.md`, `GEMINI.md`, `.codex/config.toml`, `.git/hooks/pre-commit`. | Owning whole files: these files are routinely user-written. |
| `--git-project-dir` global option | MCP servers and two hosts' hooks have no documented project-directory variable (R11). | `sh -c` with `git rev-parse` needs git and a POSIX shell at run time. |
