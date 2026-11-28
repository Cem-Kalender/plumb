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
output must stay byte-identical (FR-025). A task that would change one stops and reports to the
lead.

**Phase exit gate** (every phase): `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`,
`cargo test -p plumb-core --features json-schema` (committed `schemas/` match),
`cargo bench --workspace --no-run`.

**Organization**: tasks are grouped by user story (spec.md US1–US8).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: user story from spec.md (US1–US8)
- **[LEAD]**: run or reviewed by the project lead, not by a builder

## Path Conventions

As 002–004: `crates/plumb-core/` (IO-free core), `crates/plumb/` (CLI), `tests/fixtures/`,
`examples/`, `docs/`, `schemas/`. CLI tests in `crates/plumb/tests/`, insta snapshots under
`crates/plumb/tests/snapshots/`. New: `crates/plumb/tests/hosts/<host>/`, `examples/hosts/<host>/`,
`tests/e2e/hosts/<host>/`.

---

## Phase 1: Setup — Claude Code guard and contract-test harness (Shared)

**Purpose**: freeze today's Claude Code behaviour before anything moves (research R6), and create
the harness every host story uses (R16).

- [ ] T001 Inventory every Claude Code output under test (hook stdout for each input in `crates/plumb/tests/hooks.rs`, `hooks_cwd.rs`, `hook_cap.rs`; `plumb plugin` outputs in `crates/plumb/tests/cli_plugin.rs` and `examples/claude-code/`) and list the ones without a byte-exact assertion in `crates/plumb/tests/claude_guard.rs` (module doc comment)
- [ ] T002 Add byte-exact golden assertions for every listed output without one (insta snapshots of current stdout, taken on the unchanged code at the phase-1 commit) in `crates/plumb/tests/claude_guard.rs`
- [ ] T003 Add a test that runs `plumb plugin` with no `--host` on the `examples/claude-code/` projects and asserts zero diff against the committed files in `crates/plumb/tests/claude_guard.rs`
- [ ] T004 [P] Create the contract-test harness: a helper that copies `tests/fixtures/invoicing` to a temp project (`kb/` below a `git init` directory), writes the lock, applies a named edit (`payment-terms-limits`, `new-file`, `delete-file`, `outside-corpus`), feeds a payload file to `plumb hook <host> <event>` with given env vars, and returns stdout, exit code and the files written, in `crates/plumb/tests/common/hosts.rs`
- [ ] T005 [P] Add a helper `claude_text(stdout)` / `host_text(host, stdout)` that extracts the agent and user texts from each host's documented output shape, for the "text identical to Claude Code" assertions (FR-006), in `crates/plumb/tests/common/hosts.rs`

**Checkpoint**: Claude Code fully pinned; harness ready.

---

## Phase 2: Foundational — hook core, host table, digest, editors, options (Blocking)

**Purpose**: the host-neutral core (R5), the single host table (R12), the digest (R9), managed
blocks (R13), `--git-project-dir` (R11) and `--host` plumbing. No user-visible change yet: Claude
Code stays byte-identical, `--host claude-code` equals no `--host`.

### Tests for the foundation (write first)

- [ ] T006 [P] Unit tests for `managed_block`: absent → created, no block → appended after one blank line, block → replaced, damaged (begin without end, end without begin, two begins, end before begin) → error; bytes outside the block unchanged for CRLF files, files without a final newline and non-ASCII text; Markdown and `#` styles; hand-written inputs and outputs in `crates/plumb-core/src/managed_block.rs` (test module), per data-model.md `ManagedBlock.style` and its states
- [ ] T007 [P] Unit tests for the host table: every `HostDefinition` has seven parity entries C1–C7 in order; every non-confirmed route has `ParityEntry.gap` and `ParityEntry.fallback`; every `Confirmed` entry has at least one `ParityEntry.tests` name and one `ParityEntry.sources` URL with a date; `HostDefinition.cap`, `HostDefinition.continued_flag`, `HostDefinition.marker` match contracts/hosts/*.md, in `crates/plumb-core/src/hosts.rs` (test module), per data-model.md `HostDefinition` and `ParityEntry`
- [ ] T008 [P] Tests for the digest on the invoicing fixture: nothing changed → empty; two changed files → entries in path order, each equal to `plumb hook claude post-edit`'s text for that file; over the cap → whole-entry cut with the truncation line naming `plumb impact --changed <file>` for each cut file, in `crates/plumb/tests/hook_digest.rs`, per data-model.md `PostEditDigest`
- [ ] T009 [P] Tests for `--git-project-dir`: from the repository root, `kb/` and `kb/rules/` a relative `--root kb` resolves to the same corpus; a `.git` file (worktree) counts; no `.git` up to the root → the root error naming the working directory and `--git-project-dir` (contracts/cli.md); with `--project-dir` → exit 2, in `crates/plumb/tests/cli_paths.rs`
- [ ] T010 [P] Tests for `--host` parsing in `plumb plugin`: unknown name → exit 2 listing the valid names; `all` expands to the five hosts; duplicates merged; `--layout`/`--project`/`--out` without `claude-code` selected → exit 2 `host-options`; `--host claude-code` output byte-identical to no `--host`, in `crates/plumb/tests/cli_plugin_hosts.rs`

### Implementation

- [ ] T011 Split `crates/plumb/src/hook.rs` into `crates/plumb/src/hook/mod.rs`, `hook/core.rs` (post-edit and stop returning `HookResult` per data-model.md `HookResult.agent_text`, `HookResult.user_text`, `HookResult.block`, `HookResult.outcome`, `HookResult.truncated`, `HookResult.omitted`, `HookResult.complete`, `HookResult.errors`) and `hook/hosts/claude.rs` (renders today's JSON); `crates/plumb/src/commands/hook.rs` dispatches through it; T001–T003 stay green unchanged
- [ ] T012 Make the text cap a parameter of `hook::cap` (`Chars(n)` or `Bytes(n)`, data-model.md `HostDefinition.cap`), Claude Code keeping 9,000 characters, in `crates/plumb/src/hook/core.rs`
- [ ] T013 [P] Implement `crates/plumb-core/src/managed_block.rs` (T006) and export it from `crates/plumb-core/src/lib.rs`
- [ ] T014 [P] Implement the host table `crates/plumb-core/src/hosts.rs` with all five `HostDefinition`s and their `ParityEntry`s exactly as contracts/parity.md and contracts/hosts/*.md (T007); `HostDefinition.post_edit_route`, `HostDefinition.user_route`, `HostDefinition.project_dir_env`, `HostDefinition.own_hook_probe`, `HostDefinition.min_versions` per data-model.md
- [ ] T015 Implement the digest in `crates/plumb/src/hook/digest.rs` reusing the post-edit path per file and the changed-file rule of `plumb stale` (T008); expose `HookResult.digest` and `HookResult.deliver` computation per data-model.md rules (`deliver` ⇔ …; lock only when complete ∧ ¬deliver ∧ ¬silent) in `crates/plumb/src/hook/core.rs`
- [ ] T016 Implement `--git-project-dir` in `crates/plumb/src/cli.rs` and `crates/plumb/src/context.rs` (nearest ancestor with a `.git` entry; error text per contracts/cli.md) (T009)
- [ ] T017 Implement the FR-011 project-directory order for adapters (option, host variable from `HostDefinition.project_dir_env`, `CLAUDE_PROJECT_DIR`, payload-provided directory, working directory) in `crates/plumb/src/context.rs`; Claude Code behaviour unchanged
- [ ] T018 Add `--host <list>` and `--git-hook` to `plumb plugin` (clap, `PluginHost` enum, `host-options` refusal) in `crates/plumb/src/cli.rs` and `crates/plumb/src/commands/plugin.rs`; with only `claude-code`, call today's bundle unchanged (T010)
- [ ] T019 Extend the bundle model: `PluginFile`/`JsonEdit` carry the hosts that need them; add a `ManagedBlockEdit` kind and an `UpsertEntry` JSON op (array entry identified by a command marker, for Cursor and Gemini arrays) in `crates/plumb-core/src/plugin.rs`; merging of a path selected by several hosts per data-model.md "FileSpec and edits"
- [ ] T020 Extend `crates/plumb/src/settings.rs` with managed-block read/check/write through the shared atomic writer (symlink refusal unchanged) and `managed-block` errors (exit 5)
- [ ] T021 Extend `PluginResult` additively with `paths[].hosts` and `hosts[]` (data-model.md `PluginResult`), omitted without `--host`/`--git-hook`; regenerate `schemas/` in `crates/plumb-core/src/output.rs`; text rendering of host brackets and gap lines in `crates/plumb/src/render.rs`
- [ ] T022 Add the host-neutral guide wording `Wording::Neutral` (research R14) in `crates/plumb-core/src/guide.rs`; a test asserts the Claude Code guide is byte-identical and the neutral guide differs only in the R14 phrases, in `crates/plumb/tests/cli_guide.rs`
- [ ] T023 Add the hook JSON envelope for new hosts (`result.output`, `deliver`, `silent`; `hook claude` keeps `result.claude`) in `crates/plumb-core/src/output.rs` and `crates/plumb/src/commands/hook.rs`, per data-model.md "Hook envelope"

**Checkpoint**: core refactored, Claude Code byte-identical (T001–T003 green), host table and
editors ready. User stories can start.

---

## Phase 3: User Story 1 — Gemini CLI (Priority: P1) 🎯 MVP

**Goal**: post-edit feedback, completion block, user messages, MCP, skill and pointer for Gemini
CLI with no gap (contracts/hosts/gemini.md).

**Independent Test**: `cargo test --test host_gemini --test cli_plugin_hosts gemini`.

### Tests for User Story 1 (write first)

- [ ] T024 [P] [US1] Record Gemini payload fixtures from the documented schema (research R2): `after_tool_replace.json`, `after_tool_write_file.json`, `after_tool_outside_corpus.json`, `after_tool_no_file_path.json`, `after_agent_first.json`, `after_agent_continued.json`, `not_json.txt`, and `SOURCE.md` (URLs, 2026-11-28, "documented") in `crates/plumb/tests/hosts/gemini/payloads/`
- [ ] T025 [P] [US1] Write the expected outputs by hand per contracts/hosts/gemini.md (one JSON object each; `hookSpecificOutput.hookEventName: "AfterTool"`; `decision: "deny"`; `systemMessage`; `{}`) in `crates/plumb/tests/hosts/gemini/expected/`
- [ ] T026 [US1] Write the contract tests listed in contracts/hosts/gemini.md (`post_edit_changed_section` … `json_envelope`), including `text_identical_to_claude` (T005) and the lock being written only on complete, in `crates/plumb/tests/host_gemini.rs`
- [ ] T027 [P] [US1] Write the generation goldens by hand: `examples/hosts/gemini/` (`.gemini/settings.json`, `.agents/skills/plumb/SKILL.md`, `GEMINI.md`) for the invoicing project with corpus root `kb`; and the existing-content case (a `.gemini/settings.json` with the user's own hooks, MCP servers and other keys; a `GEMINI.md` with user text) asserting zero bytes changed outside plumb's keys and block, in `crates/plumb/tests/cli_plugin_hosts.rs`

### Implementation for User Story 1

- [ ] T028 [US1] Implement the Gemini adapter (parse per contracts/hosts/gemini.md "Input mapping", render per "Output") in `crates/plumb/src/hook/hosts/gemini.rs`; add `HookAgent::Gemini` in `crates/plumb/src/cli.rs`
- [ ] T029 [US1] Version notice for Gemini (agent text, else `systemMessage`) via the shared notice function in `crates/plumb/src/commands/hook.rs`
- [ ] T030 [US1] Generate Gemini's files (`.gemini/settings.json` hooks and `mcpServers.plumb`, the neutral skill, the `GEMINI.md` block with the Gemini lines) from the host table in `crates/plumb-core/src/plugin.rs`
- [ ] T031 [US1] Add Gemini outputs and generated files to the determinism test in `crates/plumb/tests/determinism.rs`
- [ ] T032 [US1] Write `examples/hosts/gemini/` via `plumb plugin --host gemini` and confirm it equals the hand-written goldens of T027 (fix code, never the goldens, unless the contract was wrong — then fix the contract first)

**Checkpoint**: Gemini at parity; the one-core design is proven.

---

## Phase 4: User Story 2 — Codex CLI (Priority: P1)

**Goal**: contracts/hosts/codex.md, including multi-file patches, the digest in every block, the
one delivery continuation and the TOML managed block.

**Independent Test**: `cargo test --test host_codex --test cli_plugin_hosts codex`.

### Tests for User Story 2 (write first)

- [ ] T033 [P] [US2] Payload fixtures (research R1, R8): `post_tool_apply_patch_update.json`, `…_multi_file.json` (update + add, order), `…_move_delete.json`, `…_outside_corpus.json`, `…_command_not_string.json`, `…_no_header.json`, `stop_first.json`, `stop_continued.json`, `not_json.txt`, `SOURCE.md` in `crates/plumb/tests/hosts/codex/payloads/`
- [ ] T034 [P] [US2] Hand-written expected outputs per contracts/hosts/codex.md (digest after the block options; delivery text of research R9; `systemMessage` on continued waiting-on-user) in `crates/plumb/tests/hosts/codex/expected/`
- [ ] T035 [US2] Contract tests listed in contracts/hosts/codex.md (`post_edit_patch_update` … `json_envelope`) in `crates/plumb/tests/host_codex.rs`
- [ ] T036 [P] [US2] Unit tests for the patch-header parser (headers trimmed; order of first appearance; move gives old and new; non-header lines starting with `***` inside hunks ignored only when not one of the four headers) in `crates/plumb/src/hook/hosts/codex.rs` (test module)
- [ ] T037 [P] [US2] Generation goldens by hand: `examples/hosts/codex/` (`.codex/hooks.json` with `additionalContextLimit: 9000`, `.codex/config.toml` block, skill, `AGENTS.md` block with the Codex lines); existing-content cases (user hooks in `.codex/hooks.json`; a `.codex/config.toml` with other tables and comments; `mcp_servers.plumb` outside the block → exit 5; unparseable TOML → exit 5) in `crates/plumb/tests/cli_plugin_hosts.rs`

### Implementation for User Story 2

- [ ] T038 [US2] Implement the Codex adapter with the patch-header parser and the FR-012 fallback in `crates/plumb/src/hook/hosts/codex.rs`; `HookAgent::Codex` in `crates/plumb/src/cli.rs`
- [ ] T039 [US2] Implement the stop rendering for unconfirmed routes (block reason + digest; delivery continuation keyed on `HookRequest.continued`; relay text; Codex `systemMessage` copy), shared by US2–US4, in `crates/plumb/src/hook/core.rs` (rules of data-model.md `HookResult.deliver`)
- [ ] T040 [US2] Generate Codex's files, with the TOML block parsed by the existing `toml` dependency before and after the edit, in `crates/plumb-core/src/plugin.rs` and `crates/plumb/src/settings.rs`
- [ ] T041 [US2] Add Codex outputs and files to `crates/plumb/tests/determinism.rs`; write `examples/hosts/codex/` and confirm it equals T037's goldens

**Checkpoint**: Codex delivers everything; post-edit stated as "delayed to stop".

---

## Phase 5: User Story 3 — GitHub Copilot (Priority: P1)

**Goal**: contracts/hosts/copilot.md; FR-015 no-op for Copilot in the Claude adapter.

**Independent Test**: `cargo test --test host_copilot --test claude_guard copilot --test cli_plugin_hosts copilot`.

### Tests for User Story 3 (write first)

- [ ] T042 [P] [US3] Payload fixtures (research R3): camelCase `post_tool_use_edit.json`, `post_tool_use_create.json`, PascalCase `post_tool_use_pascal.json`, `agent_stop_first.json`, `agent_stop_continued.json`, `not_json.txt`, `SOURCE.md` in `crates/plumb/tests/hosts/copilot/payloads/`
- [ ] T043 [P] [US3] Hand-written expected outputs (top-level `additionalContext` with the FR-012 head line; `decision: block` + digest; delivery text; `{}`), including a non-ASCII corpus edit that hits the 9,000-byte cap, in `crates/plumb/tests/hosts/copilot/expected/`
- [ ] T044 [US3] Contract tests listed in contracts/hosts/copilot.md in `crates/plumb/tests/host_copilot.rs`
- [ ] T045 [P] [US3] Claude-adapter tests for Copilot (contracts/hosts/claude-code.md §2: `copilot_marker_with_copilot_hooks_is_silent`, `copilot_marker_without_copilot_hooks_acts`, `marker_with_unparseable_probe_acts`, and `claude_payload_acts` with Copilot's hook file present) in `crates/plumb/tests/claude_guard.rs`
- [ ] T046 [P] [US3] Generation goldens by hand: `examples/hosts/copilot/` (`.github/hooks/plumb.json`, `.github/mcp.json`, skill, `AGENTS.md` block); root `.mcp.json` untouched (asserted absent / unchanged), in `crates/plumb/tests/cli_plugin_hosts.rs`

### Implementation for User Story 3

- [ ] T047 [US3] Implement the Copilot adapter (camelCase and PascalCase; byte cap) in `crates/plumb/src/hook/hosts/copilot.rs`; `HookAgent::Copilot` in `crates/plumb/src/cli.rs`
- [ ] T048 [US3] Implement the FR-015 probe and no-op (`HookRequest.foreign_marker`, `HookResult.silent`; probe per `HostDefinition.own_hook_probe`) in `crates/plumb/src/hook/hosts/claude.rs`; T001–T003 stay green
- [ ] T049 [US3] Generate Copilot's files in `crates/plumb-core/src/plugin.rs`; add outputs to `crates/plumb/tests/determinism.rs`; write `examples/hosts/copilot/` and confirm it equals T046's goldens

**Checkpoint**: Copilot delivers everything; double runs via `.claude/settings.json` prevented.

---

## Phase 6: User Story 4 — Cursor (Priority: P1)

**Goal**: contracts/hosts/cursor.md; FR-015 no-op for Cursor.

**Independent Test**: `cargo test --test host_cursor --test claude_guard cursor --test cli_plugin_hosts cursor`.

### Tests for User Story 4 (write first)

- [ ] T050 [P] [US4] Payload fixtures (research R4): `post_tool_use_write.json`, `stop_completed_first.json` (`loop_count` 0), `stop_completed_continued.json` (`loop_count` 2), `stop_aborted.json`, `stop_error.json`, `not_json.txt`, `SOURCE.md` in `crates/plumb/tests/hosts/cursor/payloads/`
- [ ] T051 [P] [US4] Hand-written expected outputs (`additional_context`; `followup_message` with digest; delivery text; `{}` for aborted/error and continued finish) in `crates/plumb/tests/hosts/cursor/expected/`
- [ ] T052 [US4] Contract tests listed in contracts/hosts/cursor.md in `crates/plumb/tests/host_cursor.rs`
- [ ] T053 [P] [US4] Claude-adapter tests for Cursor (`cursor_marker_with_cursor_hooks_is_silent`, `cursor_marker_without_cursor_hooks_acts`) in `crates/plumb/tests/claude_guard.rs`
- [ ] T054 [P] [US4] Generation goldens by hand: `examples/hosts/cursor/` (`.cursor/hooks.json` with `version: 1` and `loop_limit: 5`, `.cursor/mcp.json` with `${workspaceFolder}`, skill, `AGENTS.md` block); existing `.cursor/hooks.json` with user hooks kept; `version: 2` → refused, in `crates/plumb/tests/cli_plugin_hosts.rs`

### Implementation for User Story 4

- [ ] T055 [US4] Implement the Cursor adapter (`loop_count`, `status`, `workspace_roots`) in `crates/plumb/src/hook/hosts/cursor.rs`; `HookAgent::Cursor` in `crates/plumb/src/cli.rs`; Cursor marker probe in `crates/plumb/src/hook/hosts/claude.rs`
- [ ] T056 [US4] Generate Cursor's files in `crates/plumb-core/src/plugin.rs`; add outputs to `crates/plumb/tests/determinism.rs`; write `examples/hosts/cursor/` and confirm it equals T054's goldens

**Checkpoint**: all four hosts at the parity of contracts/parity.md.

---

## Phase 7: User Story 5 — Pre-commit and CI fallback (Priority: P1)

**Goal**: `plumb plugin --git-hook` (contracts/cli.md, research R15) and the CI documentation.

**Independent Test**: `cargo test --test git_hook`.

### Tests for User Story 5 (write first)

- [ ] T057 [P] [US5] Tests in a scratch git repository with the invoicing fixture (skipped with a message when `git` is missing): blocked → `git commit` refused and stderr holds `plumb check`'s items and options; waiting on the user → allowed and the questions printed; complete with an outdated lock → refused with the `plumb lock` / `git add` instruction; complete with a current lock → allowed; plumb error (broken `plumb.toml`) → refused, in `crates/plumb/tests/git_hook.rs`
- [ ] T058 [P] [US5] Generation tests: absent hook file → created with `#!/bin/sh`, the block of research R15 (hand-written expected text) and mode 0755; existing user hook → block appended, user bytes unchanged, executable bit added; damaged block → exit 5; `.git` as a file (worktree) → `git-hook-location`; `core.hooksPath` in `.git/config` → `git-hook-location`; `--check` states, in `crates/plumb/tests/git_hook.rs`

### Implementation for User Story 5

- [ ] T059 [US5] Implement `--git-hook` (block text from the host table's corpus root and version, `git-hook-location` refusals, mode handling) in `crates/plumb/src/commands/plugin.rs`, `crates/plumb/src/settings.rs` and `crates/plumb-core/src/plugin.rs`
- [ ] T060 [P] [US5] Update `docs/ci.md` with the "stands in for" column per check (FR-032) and add `examples/ci/github-actions.yml` (documentation; `plumb validate`, `plumb lock --check`, `plumb stale --baseline` against the target branch's lock)

**Checkpoint**: every host has the commit-time and CI fallback.

---

## Phase 8: User Story 6 — Several hosts at once, kept in sync (Priority: P2)

**Goal**: `--host all`, shared files written once, `--check` across hosts (FR-016–FR-020, FR-024).

**Independent Test**: `cargo test --test cli_plugin_hosts all`.

### Tests for User Story 6 (write first)

- [ ] T061 [P] [US6] Hand-written golden `examples/hosts/all/` for `--host all` (Claude Code default layout plus the four hosts; one skill; one `AGENTS.md` block with the Codex, Copilot and Cursor lines in host order; `GEMINI.md` block) and the text and JSON result (every path with its hosts, every host's gaps) in `crates/plumb/tests/cli_plugin_hosts.rs`
- [ ] T062 [P] [US6] Tests: `--check` after a schema change → exit 1 naming every out-of-date path, after regeneration exit 0; user text added outside a block → still `match`; a symlink on any planned path → nothing written, exit 5; corpus root = project directory with `**/*.md` included → `plugin-in-corpus` naming `AGENTS.md`; byte-identical across repeated runs, in `crates/plumb/tests/cli_plugin_hosts.rs`

### Implementation for User Story 6

- [ ] T063 [US6] Implement path merging across hosts (pointer block from the union of selected hosts, single skill write), ordered output, and `--check` for managed blocks and owned files in `crates/plumb-core/src/plugin.rs` and `crates/plumb/src/commands/plugin.rs`
- [ ] T064 [US6] Extend `plugin-in-corpus` to every planned path in `crates/plumb/src/commands/plugin.rs`

**Checkpoint**: one command sets up a mixed team; CI can check all hosts.

---

## Phase 9: User Story 7 — Parity table, docs, end-to-end scripts (Priority: P2)

**Goal**: one honest parity table, per-host docs with gaps, trust and versions, and runnable e2e
scripts marked "not yet run" (FR-002, FR-003, FR-027–FR-029, FR-036).

**Independent Test**: `cargo test --test parity_doc`.

### Tests for User Story 7 (write first)

- [ ] T065 [P] [US7] Test that the section of `docs/hosts.md` between `<!-- plumb:parity:begin -->` and `<!-- plumb:parity:end -->` equals the table rendered from `plumb_core::hosts` (data-model.md `ParityEntry`); every `ParityEntry.tests` name exists as a test function in `crates/plumb/tests/`; every host has `tests/e2e/hosts/<host>/run.sh` and `README.md` and a "not yet run" row in `tests/e2e/hosts/STATUS.md`; the docs contain the unmeasured-model sentence (FR-029), in `crates/plumb/tests/parity_doc.rs`

### Implementation for User Story 7

- [ ] T066 [US7] Write `docs/hosts.md`: per host setup (`plumb plugin --host …`), trust steps, minimum versions (research R19), the gap list with fallbacks, the generated parity section, the double-run note (FR-015), "delayed to stop" and "relayed by the agent" explained, and the statement that non-Anthropic model behaviour is not measured; link it from `docs/hooks.md`, `docs/claude-code.md` and `README.md` (links only)
- [ ] T067 [P] [US7] Add a parity-table renderer (Markdown) in `crates/plumb-core/src/hosts.rs` used by T065 and by a `cargo xtask`-free regeneration test helper
- [ ] T068 [P] [US7] Write `tests/e2e/hosts/codex/run.sh` and `README.md` (scratch repo from the invoicing fixture, `plumb plugin --host codex`, trust steps, `codex exec` task editing `rules/payment-terms.md` and finishing, checks: plumb text in the transcript after the patch or at stop, the block, the lock; target version 0.172.0)
- [ ] T069 [P] [US7] Write `tests/e2e/hosts/gemini/run.sh` and `README.md` (`gemini -p … --skip-trust`; target v0.71.1)
- [ ] T070 [P] [US7] Write `tests/e2e/hosts/copilot/run.sh` and `README.md` (`copilot -p`, CLI 1.0.117; a manual VS Code checklist for the agent-mode surface, including `.github/mcp.json` and `.agents/skills`)
- [ ] T071 [P] [US7] Write `tests/e2e/hosts/cursor/run.sh` and `README.md` (`cursor-agent -p`, CLI v2026.11.19; a manual IDE checklist, including whether `postToolUse` fires for edits)
- [ ] T072 [P] [US7] Write `tests/e2e/hosts/claude-code/run.sh` and `README.md` re-checking the reference (`claude -p`, 2.1.332) including the FR-015 marker assumption (no `timestamp`, no `cursor_version` in Claude Code's payload)
- [ ] T073 [US7] Write `tests/e2e/hosts/STATUS.md`: one row per script, "not yet run", target host version, what a pass changes in the parity table (contracts/parity.md "Changing an entry")

**Checkpoint**: everything stated, nothing claimed beyond the evidence.

---

## Phase 10: User Story 8 — Vendor-neutral path measured with Claude (Priority: P3)

**Goal**: research R18 on branch `002-agent-eval`; reported, not a gate (FR-037).

- [ ] T074 [LEAD] [US8] On branch `002-agent-eval`: add `EVAL_SETUP=neutral` to `evals/agent/run.sh` (no hooks; the neutral guide as `.claude/skills/plumb/SKILL.md`; `.mcp.json`; the pointer block text in `CLAUDE.md`; `plumb plugin --git-hook` installed) and document it in `evals/agent/README.md` "Setup variants"
- [ ] T075 [LEAD] [US8] Run S1, S4, S5, S7 × 2 with `EVAL_SETUP=neutral` and the same scenarios with `EVAL_SETUP=plugin` on the same plumb build (16 runs, ≤ $6 each); write `evals/agent/results/neutral.md` with per-scenario outcomes, the rubric scores and what the agent kept or lost without hooks
- [ ] T076 [LEAD] Re-run the full existing scenario set on the Claude Code `plugin` setup with the 005 build and confirm no regression against the last recorded results (FR-026); record in `evals/agent/results/`

---

## Phase 11: Polish & Cross-Cutting

- [ ] T077 [P] Instruction-count benchmark: stop hook with digest on the 2,000-file corpus with 10 changed files, in `crates/plumb-core/benches/instructions.rs` (or the CLI bench harness used by 002's hooks); record in `docs/benchmarks.md`
- [ ] T078 [P] Extend `crates/plumb/tests/determinism.rs` to `--host all` generation and every host's stop outputs with shuffled listing, 1 and 8 threads
- [ ] T079 [P] Update `docs/exit-codes.md` (new refusal codes `managed-block`, `git-hook-location`, `host-options`) and `CHANGELOG.md`
- [ ] T080 Constitution review of the whole feature against plan.md "Constitution Check" (including the "Under strain" items) and record the result in `specs/005-host-agnostic/plan.md`
- [ ] T081 Run quickstart.md steps 1–6 end to end on a release build and record the outcome in `specs/005-host-agnostic/quickstart.md` (a dated "Validation" note)
- [ ] T082 [LEAD] Final Claude Code guard: confirm T001–T003 and every existing golden unchanged on the merged branch before merging to main

---

## Dependencies & Execution Order

- **Phase 1** → **Phase 2** (blocking) → user stories.
- **US1 (Gemini)** first (MVP; proves the core). **US2** introduces the shared unconfirmed-route
  stop rendering (T039) that **US3** and **US4** reuse, so US3/US4 start after T039; their other
  tasks are independent of each other.
- **US5** depends only on Phase 2 (T016, T018, T020) and can run in parallel with US1–US4.
- **US6** after US1–US4 (needs every host's files).
- **US7** after US1–US6 (the parity table names their tests; e2e scripts use `--host`).
- **US8** after US5 and US6 (lead, on `002-agent-eval`).
- **Polish** last; T082 at the very end.

## Parallel Examples

- Phase 2 tests: T006, T007, T008, T009, T010 together; then T013 and T014 in parallel.
- US1: T024, T025, T027 in parallel, then T026; implementation T028 → T029/T030.
- US2: T033, T034, T036, T037 in parallel.
- US3 and US4 test tasks (T042–T046, T050–T054) in parallel once T039 is done.
- US7: T068–T072 in parallel.

## Implementation Strategy

1. **MVP**: Phases 1–3 (guard, core, Gemini): one host at full parity, Claude Code unchanged.
2. **All hosts**: US2–US4, each a review-loop checkpoint with an independent reviewer.
3. **Fallback and sync**: US5, US6.
4. **Honesty layer**: US7 (docs, parity table, e2e scripts not yet run).
5. **Measurement**: US8 (lead).

Each story ends at its checkpoint with the phase exit gate green and is reviewed before the next
starts (build-review loop, decision 5).
