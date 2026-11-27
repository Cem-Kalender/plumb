# Implementation Plan: plumb gives a maintaining agent all critical context (agent context and MCP)

**Branch**: `002-agent-context` | **Date**: 2026-11-27 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/002-agent-context/spec.md`

## Summary

002 extends the 001 binary; it does not restructure it.

- **Core additions** (`plumb-core`, IO-free):
  - escalations (pairs and findings) and acknowledgements version 2 (caveat, origin);
  - passed-on review in staleness;
  - the snapshot (written by lock, read for old text);
  - the requirements (upstream) query;
  - the completion outcome shared by `check` and the stop hook;
  - the status report with its next-step rule;
  - guide decision rules;
  - MCP tool definitions derived from the schema;
  - the generated plugin bundle.
- **CLI additions** (`plumb`, thin): new commands `escalate`, `requirements`, `check`, `status`,
  `mcp` and `plugin`. Path resolution uses `--cwd` and `CLAUDE_PROJECT_DIR`. The stop adapter has
  three outcomes. The MCP server is a hand-written synchronous JSON-RPC loop over stdio.
- **No new crates**: one dependency change (a serde_json feature, research R14), with a fallback.
- **Testing**: 001's model is kept (fixtures, goldens, determinism test, gungraun gate). It is
  extended to MCP sessions, hook outcomes, the generated plugin, and an agent-eval re-run as final
  acceptance.

## Technical Context

**Language/Version**: Rust stable (toolchain 1.100), edition 2024. Same workspace as 001.

**Primary Dependencies**: unchanged from 001 R17. `serde_json` gains `preserve_order` for the
settings writer, with an audit or a fallback (research R14). MCP, line diff and snapshot are
in-house (R1, R2, R6).

**Storage**: committed files at the corpus root: `plumb.toml`, `plumb.lock`, `plumb.acks` (v1/v2),
plus new `plumb.snapshot` and `plumb.escalations` ([contracts/files.md](contracts/files.md)). Also
the generated plugin files under the project directory.

**Testing**: `cargo test`, insta goldens. New fixtures:
- the invoicing policy corpus from the eval;
- passed-on chains, including allowed cycles and multiple origins;
- union-merged, conflicting and malformed escalations files;
- missing, mismatched and malformed snapshots;
- acks v2.

Also new: recorded hook inputs for all three stop outcomes; recorded MCP sessions; plugin goldens;
determinism over all new outputs; gungraun and criterion benchmarks (R13).

**Target Platform**: as 001 (Linux musl, macOS, Windows; x86_64/aarch64). Claude Code ≥ 2.1.143
stays the hook minimum. The plugin and MCP were checked against the 2.1.332 docs; the minimum
version for plugin features is to be recorded after verification.

**Project Type**: CLI tool plus library (Cargo workspace), unchanged.

**Performance Goals**: post-edit hook with snapshot < 200 ms; `status`, `check` and `stale` (and
their MCP calls) < 2 s on the 2,000-file corpus; instruction-count gate as 001 (SC-016). Snapshot on
the seed-1 2,000-file corpus is ≈ 1.1 MB with 2,547 entries (research R2).

**Constraints**:
- byte-identical output;
- no git, network or daemon (the MCP server lives only for the client session);
- JSON and JSON Schema for every new output;
- exit codes 0–6;
- absolute paths only in path-resolution errors (R9).

**Scale/Scope**:
- 6 new subcommands (18 in total);
- 12 MCP tools;
- 3 new committed or generated file kinds;
- 3 new finding rule codes (`escalations.*`);
- 56 FRs + 6 lettered (FR-004a/b, FR-042a, FR-045a/b/c).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Pre-design check (2026-11-27):

- [x] **I. Determinism**:
  - Results (staleness incl. passed-on pairs, completion outcome, requirements) are pure functions
    of files, schema, lock, acks, escalations and arguments.
  - The line diff is advisory rendering only.
  - The working directory enters only through `--cwd` (default: process cwd), and the project
    directory through `--project-dir` (default: `CLAUDE_PROJECT_DIR` in hook and mcp); both are
    explicit, overridable inputs pinned in tests (R9).
  - MCP output is golden-tested as a byte stream; no IDs or timestamps are generated (request IDs
    are echoed).
- [x] **II. Schema single source**: guide rules, MCP tool descriptions and the plugin are generated
  from `plumb.toml` plus fixed text about plumb's own states (allowed by the spec's Principle II
  reading). No document type or reference type is hardcoded.
- [x] **III. Fail loudly**:
  - "Old text unavailable" always names the reason.
  - MCP results are never truncated silently (R11).
  - The stop hook never fails open.
  - Malformed escalations and snapshot files are errors.
- [x] **IV. Machine-first**: every new command has JSON and a schema. All changes are additive within
  format 1 ([contracts/output-json.md](contracts/output-json.md)). Exit code 6 is documented.
- [x] **V. Explicit over inferred**:
  - Passed-on review follows only declared hard references.
  - The S1 step-2 case is left to an explicitly declared edge (spec clarification, guide rule 6).
- [x] **VI. Performance**: budgets unchanged; new benchmarks under the same gate (R13).
- [x] **VII. Realistic corpora**: new fixture kinds listed above, broken variants for every new
  file, and the eval invoicing corpus as a fixture.
- [x] **VIII. Minimal footprint**: still a single binary with no service. rmcp was rejected for a
  hand-written server (R1). One feature flag was added, with a one-line reason (R14).

**Under strain (no violation)**:
- **I**: the absolute working directory in error messages is a deliberate amendment of 001's
  contract, limited to path-resolution errors and pinned through `--cwd`.
- **VIII**: the `preserve_order` feature unifies across the workspace. The audit covers 5 call
  sites; the fallback is a hand-written settings edit.
- **II**: the fixed decision rules in the guide and in tool descriptions are workflow text about
  plumb's own states; a reviewer must check that no domain rule slips in.

Post-design re-check (after Phase 1): all items still pass. The design adds no runtime service
(stdio MCP ends with the client). Hook, plugin and MCP configurations carry no machine-specific
paths (`${CLAUDE_PROJECT_DIR}`). Every new output has a contract and a golden plan.

## Project Structure

### Documentation (this feature)

```text
specs/002-agent-context/
├── plan.md              # This file
├── research.md          # Phase 0: R1–R14
├── data-model.md        # Phase 1: escalations, acks v2, passed-on pairs, snapshot, requirements, completion, status, MCP, plugin
├── quickstart.md        # Phase 1: end-to-end validation, incl. the eval re-run
├── contracts/
│   ├── cli.md           # new/changed commands, exit code 6, hook outcomes
│   ├── output-json.md   # new/changed JSON results
│   ├── files.md         # plumb.snapshot, plumb.escalations, plumb.acks v2
│   ├── mcp.md           # plumb mcp protocol, tools, results, limits
│   └── plugin.md        # plumb plugin layout and settings
├── checklists/requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
├── plumb-core/src/
│   ├── escalations.rs     # NEW: plumb.escalations read/write/normalize/prune, applies-rules
│   ├── acks.rs            # CHANGED: v2 fields (caveat, origin), header version, escalation removal
│   ├── snapshot.rs        # NEW: build from locked graph, block format read/write, lazy lookup
│   ├── stale.rs           # CHANGED: escalated status, passed-on worklist, TextChange, requirements per entry
│   ├── requirements.rs    # NEW: forward 0-1 BFS over hard edges (mirror of impact.rs)
│   ├── completion.rs      # NEW: Completion outcome (shared by check, stop hook, lock refusal)
│   ├── status.rs          # NEW: StatusReport + next-step rule
│   ├── textdiff.rs        # NEW: Myers line diff for rendering (R6)
│   ├── impact.rs          # CHANGED: queried flag, graph_findings
│   ├── lockfile.rs        # CHANGED: lock writes snapshot alongside; check compares both
│   ├── guide.rs           # CHANGED: corpus root, MCP vs CLI, decision rules 1–6
│   ├── mcp_tools.rs       # NEW: ToolDef list from schema (descriptions, enums, output schemas)
│   ├── plugin.rs          # NEW: PluginBundle (files + settings keys) from schema and root
│   ├── edit/              # CHANGED: rename-id rewrites escalations, re-keys snapshot
│   └── output.rs          # CHANGED: new result types (+ schemars)
├── plumb/src/
│   ├── cli.rs             # CHANGED: escalate, requirements, check, status, mcp, plugin; --cwd
│   ├── context.rs         # NEW: invocation context (cwd, project dir, root resolution, path errors)
│   ├── hook.rs            # CHANGED: root resolution, three stop outcomes, systemMessage
│   ├── mcp/               # NEW: jsonrpc.rs (framing, errors), server.rs (lifecycle, list_changed), tools.rs (dispatch → commands)
│   ├── settings.rs        # NEW: order-preserving edit of .claude/settings.json and marketplace.json
│   └── render.rs          # CHANGED: diffs, status, check, requirements text
└── plumb-fixtures/        # CHANGED: snapshot in generated corpora; passed-on chain generator
tests/fixtures/            # NEW corpora: invoicing (eval), passed-on, escalations-*, snapshot-*, acks-v2
tests/hooks/, tests/mcp/   # recorded inputs and goldens
schemas/                   # new and changed JSON Schemas
docs/                      # claude-code.md (NEW: plugin, MCP, trust), hooks.md, exit-codes.md, lock-format.md, benchmarks.md (snapshot size)
examples/claude-code/      # settings.json updated to ${CLAUDE_PROJECT_DIR}; generated plugin example
```

**Structure Decision**: no new crate. Core logic, including tool definitions and plugin contents,
lives in `plumb-core`, so it is testable in memory and golden-tested without IO. The CLI crate
adds only framing (`mcp/`), file edits (`settings.rs`) and context resolution (`context.rs`). This
matches 001's "thin CLI".

## Agent eval harness (acceptance, not part of this repository's build)

The eval harness lives on branch `002-agent-eval` (`evals/agent`) and stays there. For the re-run
it needs these changes:
- a setup variant that generates the plugin with the plumb version under test;
- headless runs started with `claude --plugin-dir <plugin> -p …` (repository marketplaces do not
  load in `-p`; research R10), with the MCP tools allowed;
- starting states locked by the new plumb, so the snapshot is committed;
- the `rule-late-interest#rate` off-by-one fixed.

Scenarios, prompts and rubric stay unchanged; the step-2 dependency stays undeclared (spec
clarification). SC-001 to SC-009 are graded on this run.

## Order of work (for /speckit-tasks)

1. Verification spikes (unverified facts in research R7, R10, R11):
   - relative `directory` marketplace path;
   - Stop `systemMessage` rendering next to the final message;
   - whether `structuredContent` reaches the model.

   The outcomes may switch the plugin to the fallback layout.
2. The `serde_json` `preserve_order` audit, or the decision to use the fallback (R14).
3. Core: acks v2 and escalations file → statuses (`escalated`) → snapshot write/read → TextChange
   → passed-on review → requirements → completion → status. Each step comes with fixtures and goldens.
4. CLI: context and path errors → new commands → stop and post-edit adapters → guide rules.
5. MCP server: framing and 001-command tools (US6a, can start after the foundation), then the
   new-command tools, `--expect-version`, plugin generation, docs and examples (US6b).
6. Benchmarks and snapshot size → determinism sweep → eval harness variant and re-run.

## Decisions on the plan's open questions (product lead, 2026-11-27)

1. **Plugin fallback**: accepted (FR-045b). The spike outcome is recorded in research R10.
2. **Subsections in requirements**: included, symmetric with impact (FR-025 amended).
3. **Passed-on pair identity**: the dependency is the address the dependent declares; the
   intermediate goes in `passed_on.reviewed` (FR-020 amended).
4. **Settings edits**: accepted, with constraints (FR-045c). If the `preserve_order` audit fails,
   use the hand-written edit (R14).

## Complexity Tracking

No constitution violations. Deviations from the planning input:

| Deviation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Hand-written MCP server instead of rmcp | Principle VIII: rmcp brings an async runtime and about 10 crates for a 5-method stdio loop. | rmcp: dependencies, IDs and timestamps we must not emit, and API churn. |
| Snapshot in a block format, not JSON Lines like lock and acks | Line-level diffs of section text in PRs (R2). | JSONL: one escaped line per section, so diffs are unreadable. |
| `--cwd` global option | Principle I: the working directory shown in errors must be an explicit, pinnable input. | Test-side redaction only: leaves the input implicit. |
| `serde_json` `preserve_order` | Edit user settings without reordering keys (R14). | Hand-written edit (kept as the fallback). |
