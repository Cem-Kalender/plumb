---

description: "Task list for 005: plumb works with any agent host, with no loss of functionality"
---

# Tasks: plumb works with any agent host, with no loss of functionality

**Input**: Design documents from `/specs/005-host-agnostic/` (plan.md, spec.md, research.md,
data-model.md, contracts/, quickstart.md). The conventions of 001–004 apply unchanged.

**Tests**: MANDATORY (Constitution Principle VII). In every story phase the test tasks come first
and must fail before the implementation. Expectations are **hand-written** from the host contracts
(contracts/hosts/*.md) and the hosts' documented formats (research.md R0–R4) — expected stdout,
files, exit codes — never generated from the implementation and then accepted. Each story has:
- contract tests from **documented** host payloads (fixtures in `crates/plumb/tests/hosts/<host>/
  payloads/`, each listed in that directory's `SOURCE.md` with the source URL, the date checked and
  "documented" or "recorded"), compared byte for byte with `expected/*.out`;
- goldens for every generated file (`examples/hosts/<host>/`, checked like `examples/claude-code/`);
- broken inputs asserted exactly (malformed payloads, damaged managed blocks, unparseable
  JSON/TOML, symbolic links);
- coverage in the determinism test (`crates/plumb/tests/determinism.rs`: shuffled listing, 1 and 8
  threads, repeated runs) for the new hook outputs and the generated files.

**Claude Code guard**: from T003 on, every existing Claude Code golden, hook test and plugin
output must stay byte-identical (FR-024). A task that would change one stops and reports to the
lead.

**Phase exit gate** (every phase): `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`,
`cargo test -p plumb-core --features json-schema` (committed `schemas/` match),
`cargo bench --workspace --no-run`.

**Scope rule** (owner, 2026-11-28): port existing functionality only. A task that would add plumb
behaviour beyond translating a host's input/output or packaging existing files stops and reports to
the lead.

**Organization**: tasks are grouped by user story (spec.md US1–US7).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: user story from spec.md (US1–US7)
- **[LEAD]**: run or reviewed by the project lead, not by a builder

## Path Conventions

As 002–004: `crates/plumb-core/` (IO-free core), `crates/plumb/` (CLI), `tests/fixtures/`,
`examples/`, `docs/`, `schemas/`. CLI tests in `crates/plumb/tests/`, insta snapshots under
`crates/plumb/tests/snapshots/`. New: `crates/plumb/tests/hosts/<host>/`, `examples/hosts/<host>/`,
`tests/e2e/hosts/<host>/`.

---

## Phase 1: Setup — Claude Code guard and contract-test harness (Shared)

**Purpose**: freeze today's Claude Code behaviour before anything moves (research R6), and create
the harness every host story uses (R14).

- [X] T001 Inventory every Claude Code output under test (hook stdout for each input in `crates/plumb/tests/hooks.rs`, `hooks_cwd.rs`, `hook_cap.rs`; `plumb plugin` outputs in `crates/plumb/tests/cli_plugin.rs` and `examples/claude-code/`) and list those without a byte-exact assertion in the module doc of `crates/plumb/tests/claude_guard.rs`
- [X] T002 Add byte-exact golden assertions (insta snapshots taken on the unchanged code) for every listed output in `crates/plumb/tests/claude_guard.rs`
- [X] T003 Add a test that runs `plumb plugin` with no `--host` on the `examples/claude-code/` projects and asserts zero diff against the committed files, in `crates/plumb/tests/claude_guard.rs`
- [X] T004 [P] Create the contract-test harness: copy `tests/fixtures/invoicing` to a temp project (`kb/` below a `git init` directory), write the lock, apply a named edit (`payment-terms-limits`, `two-files`, `new-file`, `delete-file`, `outside-corpus`), feed a payload file to `plumb hook <host> <event>` with given env vars, return stdout, exit code and written files, in `crates/plumb/tests/common/hosts.rs`
- [X] T005 [P] Add `host_text(host, stdout)` extracting the agent and user texts from each host's documented output shape, for the "identical to Claude Code" assertions (FR-005), in `crates/plumb/tests/common/hosts.rs`

**Checkpoint**: Claude Code pinned; harness ready.

---

## Phase 2: Foundational — hook output refactor, managed blocks, `--host` (Blocking)

**Purpose**: research R5, R12, R13 and `--host` plumbing. No user-visible change: Claude Code stays
byte-identical; `--host claude-code` equals no `--host`.

### Tests (write first)

- [X] T006 [P] Unit tests for `managed_block` per data-model.md `ManagedBlock.style` and its file states: absent → created; no block → appended after one blank line; block → replaced; damaged (begin without end, end without begin, two begins, end before begin) → error; bytes outside the block unchanged for CRLF files, no final newline, non-ASCII text; hand-written inputs and outputs, in `crates/plumb-core/src/managed_block.rs` (test module)
- [X] T007 [P] Tests for `--host` parsing in `plumb plugin`: unknown name → exit 2 listing valid names; `all` → five hosts; duplicates merged; `--layout`/`--project`/`--out` without `claude-code` → exit 2; `--host claude-code` byte-identical to no `--host`, in `crates/plumb/tests/cli_plugin_hosts.rs`
- [X] T008 [P] Test that the host-neutral guide equals the Claude Code guide except for the wording of research R12, and that the Claude Code guide is byte-identical to today's, in `crates/plumb/tests/cli_guide.rs`
- [X] T009 [P] Parity-entry validation test per data-model.md `ParityEntry` (seven entries C1–C7 per host in order; `ParityEntry.gap` and `ParityEntry.fallback` set unless `ParityEntry.level` is `Confirmed`; confirmed entries have `ParityEntry.tests` and `ParityEntry.sources`), in `crates/plumb/tests/parity_doc.rs`
- [X] T010 [P] Structural test for FR-033 (data-model.md "Host registry"): under `#[cfg(test)]` register a dummy `test_host` module (one stop event, one owned file, seven parity entries) only in `HOSTS`; assert that the dispatch runs it, `plumb plugin` planning generates its file, and the parity renderer lists it; and a source scan of `crates/plumb/src/` and `crates/plumb-core/src/` asserting that the literals `"codex"`, `"gemini"`, `"copilot"`, `"cursor"` occur only in `hook/hosts/` (the registry and the host modules), in `crates/plumb/src/hook/hosts/mod.rs` (test module)

### Implementation

- [X] T011 Refactor `crates/plumb/src/hook.rs` into `crates/plumb/src/hook/mod.rs` (the existing post-edit and stop logic returning `HookOutput`: data-model.md `HookOutput.agent_text`, `HookOutput.user_text`, `HookOutput.block`, `HookOutput.outcome`) and `crates/plumb/src/hook/hosts/claude.rs` (renders today's JSON); `crates/plumb/src/commands/hook.rs` renders through the host module, including the existing version notice; T001–T003 stay green unchanged
- [X] T012 [P] Implement `crates/plumb-core/src/managed_block.rs` (T006) and export it from `crates/plumb-core/src/lib.rs`
- [X] T013 Add `--host <list>` to `plumb plugin` (clap enum, exit-2 rules) in `crates/plumb/src/cli.rs` and `crates/plumb/src/commands/plugin.rs`; with only `claude-code`, call today's bundle unchanged (T007)
- [X] T014 Extend the bundle model with a managed-block edit kind and the Cursor flat-array entry upsert (data-model.md "Generated files"), and one-time planning of a path selected by several hosts, in `crates/plumb-core/src/plugin.rs`
- [X] T015 Managed-block read/check/write through the shared atomic writer (symlink refusal unchanged; damaged markers → exit 5) in `crates/plumb/src/settings.rs`
- [X] T016 Host-neutral guide wording (research R12) in `crates/plumb-core/src/guide.rs` (T008)
- [X] T017 Host registry `HOSTS` and the per-host module interface (`parse`, `render`, `parity`, `min_versions`, `marker`, `own_stop_probe` per data-model.md "Host registry" and "Host module") in `crates/plumb/src/hook/hosts/mod.rs`; `--host` values, hook dispatch and file planning derived from it; Claude Code's entries from contracts/parity.md (T009, T010)
- [X] T018 Hook JSON envelope for the new commands (`result.output`, data-model.md "Unchanged") in `crates/plumb/src/commands/hook.rs`

**Checkpoint**: Claude Code byte-identical; editors and plumbing ready.

---

## Phase 3: User Story 1 — Gemini CLI (Priority: P1) 🎯 MVP

**Goal**: contracts/hosts/gemini.md. **Independent Test**: `cargo test --test host_gemini --test cli_plugin_hosts gemini`.

### Tests (write first)

- [X] T019 [P] [US1] Payload fixtures from the documented schema (research R2): `after_tool_replace.json`, `after_tool_write_file.json`, `after_tool_outside_corpus.json`, `after_tool_no_file_path.json`, `after_agent.json`, `after_agent_continued.json`, `not_json.txt`, and `SOURCE.md` (URLs, 2026-11-28, "documented") in `crates/plumb/tests/hosts/gemini/payloads/`
- [X] T020 [P] [US1] Hand-written expected outputs per contracts/hosts/gemini.md in `crates/plumb/tests/hosts/gemini/expected/`
- [X] T021 [US1] Contract tests listed in contracts/hosts/gemini.md, including `text_identical_to_claude` (T005), in `crates/plumb/tests/host_gemini.rs`
- [X] T022 [P] [US1] Hand-written generation goldens `examples/hosts/gemini/` (`.gemini/settings.json`, `.agents/skills/plumb/SKILL.md`, `GEMINI.md`) and the existing-content case (user hooks, MCP servers and other keys in `.gemini/settings.json`; user text in `GEMINI.md`) asserting zero bytes changed outside plumb's keys and block, in `crates/plumb/tests/cli_plugin_hosts.rs`

### Implementation

- [X] T023 [US1] Gemini module (parse, render, parity entries, versions) in `crates/plumb/src/hook/hosts/gemini.rs`; registered in `HOSTS`; the `hook <host> <event>` dispatch comes from the registry (no host literal in `crates/plumb/src/cli.rs`)
- [X] T024 [US1] Gemini file specs (`.gemini/settings.json` ops, skill, `GEMINI.md` block) in `crates/plumb/src/hook/hosts/gemini.rs`, built with the generic bundle helpers of `crates/plumb-core/src/plugin.rs`
- [X] T025 [US1] Gemini outputs and files in `crates/plumb/tests/determinism.rs`; write `examples/hosts/gemini/` with `plumb plugin --host gemini` and confirm equality with T022 (fix code, never the goldens, unless the contract was wrong — then fix the contract first)

**Checkpoint**: Gemini at parity.

---

## Phase 4: User Story 2 — Codex CLI (Priority: P1)

**Goal**: contracts/hosts/codex.md. **Independent Test**: `cargo test --test host_codex --test cli_plugin_hosts codex`.

### Tests (write first)

- [X] T026 [P] [US2] Payload fixtures (research R1, R8): `post_tool_apply_patch_update.json`, `…_two_files.json`, `…_add_and_move.json`, `…_delete_only.json`, `…_outside_corpus.json`, `…_command_not_string.json`, `…_no_header.json`, `stop.json`, `stop_continued.json`, `not_json.txt`, `SOURCE.md` in `crates/plumb/tests/hosts/codex/payloads/`
- [X] T027 [P] [US2] Hand-written expected outputs per contracts/hosts/codex.md in `crates/plumb/tests/hosts/codex/expected/`
- [X] T028 [P] [US2] Unit tests for the patch-header reader (trimmed headers; order of first appearance; move gives the target only; deletions give nothing; hunk lines never read as headers) in `crates/plumb/src/hook/hosts/codex.rs` (test module)
- [X] T029 [US2] Contract tests listed in contracts/hosts/codex.md in `crates/plumb/tests/host_codex.rs`
- [X] T030 [P] [US2] Hand-written generation goldens `examples/hosts/codex/` (`.codex/hooks.json` with `additionalContextLimit: 9000`, `.codex/config.toml` block, skill, `AGENTS.md` block) and existing-content cases (user hooks in `.codex/hooks.json`; `.codex/config.toml` with other tables and comments; `mcp_servers.plumb` outside the block → exit 5; unparseable TOML → exit 5) in `crates/plumb/tests/cli_plugin_hosts.rs`

### Implementation

- [X] T031 [US2] Codex module with the patch-header reader in `crates/plumb/src/hook/hosts/codex.rs`; registered in `HOSTS`; the `hook <host> <event>` dispatch comes from the registry (no host literal in `crates/plumb/src/cli.rs`); joining several files' existing post-edit texts under the one cap (FR-011) in `crates/plumb/src/hook/mod.rs`
- [X] T032 [US2] Codex file specs in `crates/plumb/src/hook/hosts/codex.rs`; the TOML block parsed with the existing `toml` dependency before and after the edit in `crates/plumb/src/settings.rs`
- [X] T033 [US2] Codex outputs and files in `crates/plumb/tests/determinism.rs`; write `examples/hosts/codex/` and confirm equality with T030

**Checkpoint**: Codex ported; C1 stated as unverified.

---

## Phase 5: User Story 3 — GitHub Copilot (Priority: P1)

**Goal**: contracts/hosts/copilot.md and the guard (contracts/hosts/claude-code.md §2) for Copilot.
**Independent Test**: `cargo test --test host_copilot --test claude_guard copilot --test cli_plugin_hosts copilot`.

### Tests (write first)

- [X] T034 [P] [US3] Payload fixtures (research R3): camelCase `agent_stop.json`, `agent_stop_continued.json`, PascalCase `stop_pascal.json`, `not_json.txt`, plus Claude-format payloads carrying `timestamp` for the guard, `SOURCE.md`, in `crates/plumb/tests/hosts/copilot/payloads/`
- [X] T035 [P] [US3] Hand-written expected outputs per contracts/hosts/copilot.md in `crates/plumb/tests/hosts/copilot/expected/`
- [X] T036 [US3] Contract tests listed in contracts/hosts/copilot.md in `crates/plumb/tests/host_copilot.rs`
- [X] T037 [P] [US3] Guard tests for Copilot (`copilot_marker_with_copilot_stop_hook_is_silent`, `copilot_marker_without_copilot_hook_acts`, `marker_post_edit_always_acts`, `marker_with_unparseable_probe_acts`, `claude_payload_acts` with Copilot's hook file present) in `crates/plumb/tests/claude_guard.rs`
- [X] T038 [P] [US3] Hand-written generation goldens `examples/hosts/copilot/` (`.github/hooks/plumb.json` with the `bash` command, `.github/mcp.json`, skill, `AGENTS.md` block); root `.mcp.json` unchanged, in `crates/plumb/tests/cli_plugin_hosts.rs`

### Implementation

- [X] T039 [US3] Copilot module in `crates/plumb/src/hook/hosts/copilot.rs`; registered in `HOSTS`; the `hook <host> <event>` dispatch comes from the registry (no host literal in `crates/plumb/src/cli.rs`)
- [X] T040 [US3] The guard (data-model.md "Guard state": host `marker`, `own_stop_probe`) in `crates/plumb/src/hook/hosts/claude.rs`; T001–T003 stay green
- [X] T041 [US3] Copilot file specs in `crates/plumb/src/hook/hosts/copilot.rs`; outputs in `crates/plumb/tests/determinism.rs`; write `examples/hosts/copilot/` and confirm equality with T038

**Checkpoint**: Copilot block ported; gaps stated; no double run.

---

## Phase 6: User Story 4 — Cursor (Priority: P1)

**Goal**: contracts/hosts/cursor.md and the guard for Cursor.
**Independent Test**: `cargo test --test host_cursor --test claude_guard cursor --test cli_plugin_hosts cursor`.

### Tests (write first)

- [X] T042 [P] [US4] Payload fixtures (research R4): `stop_completed.json` (`loop_count` 0), `stop_continued.json` (`loop_count` 2), `stop_aborted.json`, `not_json.txt`, Claude-format payloads carrying `cursor_version`, `SOURCE.md`, in `crates/plumb/tests/hosts/cursor/payloads/`
- [X] T043 [P] [US4] Hand-written expected outputs per contracts/hosts/cursor.md in `crates/plumb/tests/hosts/cursor/expected/`
- [X] T044 [US4] Contract tests listed in contracts/hosts/cursor.md in `crates/plumb/tests/host_cursor.rs`
- [X] T045 [P] [US4] Guard tests for Cursor (`cursor_marker_with_cursor_stop_hook_is_silent`, `cursor_marker_without_cursor_hook_acts`) in `crates/plumb/tests/claude_guard.rs`
- [X] T046 [P] [US4] Hand-written generation goldens `examples/hosts/cursor/` (`.cursor/hooks.json` with `version: 1` and `loop_limit: 5`, `.cursor/mcp.json` with `${workspaceFolder}`, skill, `AGENTS.md` block); user entries kept; `version: 2` → exit 5, in `crates/plumb/tests/cli_plugin_hosts.rs`

### Implementation

- [X] T047 [US4] Cursor module in `crates/plumb/src/hook/hosts/cursor.rs`; registered in `HOSTS`; the `hook <host> <event>` dispatch comes from the registry (no host literal in `crates/plumb/src/cli.rs`); Cursor marker and probe in the guard
- [X] T048 [US4] Cursor file specs in `crates/plumb/src/hook/hosts/cursor.rs`; outputs in `crates/plumb/tests/determinism.rs`; write `examples/hosts/cursor/` and confirm equality with T046

**Checkpoint**: all four hosts ported as in contracts/parity.md.

---

## Phase 7: User Story 5 — Several hosts at once, kept in sync (Priority: P2)

**Goal**: FR-015–FR-019 across hosts. **Independent Test**: `cargo test --test cli_plugin_hosts all`.

- [X] T049 [P] [US5] Hand-written golden `examples/hosts/all/` for `--host all` (Claude Code default layout plus the four hosts; one skill; one `AGENTS.md` block with the Codex, Copilot and Cursor lines in host order; `GEMINI.md` block) and the result in 002's format, in `crates/plumb/tests/cli_plugin_hosts.rs`
- [X] T050 [P] [US5] Tests: `--check` after a schema change → exit 1 naming every out-of-date path, exit 0 after regeneration; user text outside a block → still `match`; a symlink on a planned path → nothing written, exit 5; corpus root = project directory with `**/*.md` included → `plugin-in-corpus` naming `AGENTS.md`; byte-identical across runs, in `crates/plumb/tests/cli_plugin_hosts.rs`
- [X] T051 [US5] Path merging across hosts, ordered output, `--check` for managed blocks and owned files, `plugin-in-corpus` for every planned path, in `crates/plumb-core/src/plugin.rs` and `crates/plumb/src/commands/plugin.rs`

**Checkpoint**: one command for a mixed team; CI can check all hosts.

---

## Phase 8: User Story 6 — Parity table, docs, end-to-end scripts (Priority: P2)

**Goal**: FR-002, FR-025–FR-027, FR-030. **Independent Test**: `cargo test --test parity_doc`.

- [X] T052 [P] [US6] Extend `crates/plumb/tests/parity_doc.rs`: the section of `docs/hosts.md` between `<!-- plumb:parity:begin -->` and `<!-- plumb:parity:end -->` equals the table rendered from the host modules; every `ParityEntry.tests` name exists as a test in `crates/plumb/tests/`; every gap line appears in the generated pointer block of its host; every host has `tests/e2e/hosts/<host>/run.sh`, `README.md` and a "not yet run" row in `tests/e2e/hosts/STATUS.md`; docs contain the unmeasured-model sentence and docs/ci.md the "stands in for" column
- [X] T053 [US6] Markdown renderer of the parity table from the host modules in `crates/plumb/src/hook/hosts/mod.rs` (used by T052)
- [X] T054 [US6] Write `docs/hosts.md`: per host setup (`plumb plugin --host …`), trust steps, minimum versions (research R17), the gap list with the CI fallback, the generated parity section, the guard (FR-013) as a correctness note, and the unmeasured-model statement; link it from `docs/hooks.md`, `docs/claude-code.md` and `README.md` (links only)
- [X] T055 [P] [US6] Add the "stands in for" column to `docs/ci.md` (documentation only; the workflow `examples/github-actions/plumb.yml` unchanged)
- [X] T056 [P] [US6] `tests/e2e/hosts/codex/run.sh` + `README.md` (scratch repo, `plumb plugin --host codex`, trust steps, `codex exec` task editing `rules/payment-terms.md` and finishing; checks: plumb text after the patch, the block, the lock; target 0.172.0)
- [X] T057 [P] [US6] `tests/e2e/hosts/gemini/run.sh` + `README.md` (`gemini -p … --skip-trust`; target v0.71.1)
- [X] T058 [P] [US6] `tests/e2e/hosts/copilot/run.sh` + `README.md` (`copilot -p`, CLI 1.0.117; records the `edit` tool's hook payload; manual VS Code checklist incl. `.github/mcp.json` and `.agents/skills`)
- [X] T059 [P] [US6] `tests/e2e/hosts/cursor/run.sh` + `README.md` (`cursor-agent -p`, CLI v2026.11.19; records the edit tool's `postToolUse` payload; manual IDE checklist)
- [X] T060 [P] [US6] `tests/e2e/hosts/claude-code/run.sh` + `README.md` re-checking the reference (`claude -p`, 2.1.332) and the guard's marker assumption (no `timestamp` or `cursor_version` in Claude Code's payload)
- [X] T061 [US6] `tests/e2e/hosts/STATUS.md`: one row per script, "not yet run", target host version, and what a pass changes (contracts/parity.md "Changing an entry")

**Checkpoint**: everything stated; nothing claimed beyond the evidence.

---

## Phase 9: User Story 7 — Vendor-neutral path measured with Claude (Priority: P3)

**Goal**: research R16 on branch `002-agent-eval`; reported, not a gate (FR-031).

- [X] T062 [LEAD] [US7] On `002-agent-eval`: add `EVAL_SETUP=neutral` to `evals/agent/run.sh` (no hooks; the host-neutral guide as `.claude/skills/plumb/SKILL.md`; `.mcp.json`; the pointer block text in `CLAUDE.md`; after the session record `plumb validate`, `plumb check`, `plumb lock --check`) and document it in `evals/agent/README.md`
- [X] T063 [LEAD] [US7] Run S1, S4, S5, S7 × 2 with `EVAL_SETUP=neutral` and with `EVAL_SETUP=plugin` on the same build (16 runs, ≤ $6 each); write `evals/agent/results/neutral.md` with per-scenario outcomes, rubric scores and what the agent kept or lost without hooks
- [X] T064 [LEAD] Re-run the full existing scenario set on the Claude Code `plugin` setup with the 005 build and confirm no regression against the last recorded results (FR-024); record in `evals/agent/results/`

---

## Phase 10: Polish & Cross-Cutting

- [X] T065 [P] Extend `crates/plumb/tests/determinism.rs` to `--host all` and every adapter's outputs (shuffled listing, 1 and 8 threads, repeated runs)
- [X] T066 [P] Update `docs/exit-codes.md` (exit 5 for damaged managed blocks, unparseable TOML, a foreign `.cursor/hooks.json` version) and `CHANGELOG.md`
- [X] T067 Scope review: confirm no task added plumb behaviour beyond translation and packaging (owner instruction; research R18) and record it in `specs/005-host-agnostic/plan.md`; constitution review against the plan's checklist
- [X] T068 Run quickstart.md steps 1–4 on a release build and record a dated "Validation" note in `specs/005-host-agnostic/quickstart.md`
- [X] T069 [LEAD] Final Claude Code guard: T001–T003 and every existing golden unchanged on the merged branch before merging to main

---

## Dependencies & Execution Order

- **Phase 1** → **Phase 2** (blocking) → user stories.
- **US1 (Gemini)** first (MVP; proves the refactor and the packaging). **US2–US4** are independent
  of each other after Phase 2; US3 introduces the guard (T040), which US4 extends (T047).
- **US5** after US1–US4. **US6** after US1–US5. **US7** after US5 (lead, on `002-agent-eval`).
- **Polish** last; T069 at the very end.

## Parallel Examples

- Phase 2 tests T006–T010 together; then T012 alongside T011.
- US1: T019, T020, T022 together, then T021.
- US2: T026, T027, T028, T030 together.
- US3 and US4 test tasks together once Phase 2 is done.
- US6: T055–T060 together.

## Implementation Strategy

1. **MVP**: Phases 1–3 (guard, refactor, Gemini).
2. **All hosts**: US2–US4, each a review-loop checkpoint with an independent reviewer.
3. **Sync**: US5. **Honesty layer**: US6. **Measurement**: US7 (lead).

Each story ends at its checkpoint with the phase exit gate green and is reviewed before the next
starts (build-review loop, decision 5).
