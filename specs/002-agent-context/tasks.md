---

description: "Task list for 002: plumb gives a maintaining agent all critical context"
---

# Tasks: plumb gives a maintaining agent all critical context (agent context and MCP)

**Input**: Design documents from `/specs/002-agent-context/` (plan.md, spec.md, research.md,
data-model.md, contracts/, quickstart.md). 001's conventions apply unchanged
(`specs/001-plumb-consistency-cli/plan.md`, `research.md`).

**Tests**: MANDATORY (Constitution Principle VII). In every story phase the test tasks come first.
Their expectations are hand-written (expected JSON, text and exit codes written by hand from the
spec and contracts, never generated from the implementation and then accepted). Each story has:
- fixture corpora, clean and deliberately broken, with expected errors asserted exactly;
- JSON golden tests;
- coverage in the determinism test (`crates/plumb/tests/determinism.rs`: shuffled listing, 1 and
  8 threads).

**Phase exit gate** (every phase, so each phase can merge on its own): `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`,
`cargo test -p plumb-core --features json-schema` (committed `schemas/` match), and
`cargo bench --workspace --no-run`. These are 001's CI gates (`.github/workflows/ci.yml`).

**Organization**: tasks are grouped by user story (spec.md US1–US9).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: user story from spec.md (US1–US9)
- **[LEAD]**: run by the project lead, not by a builder

## Path Conventions

Cargo workspace as in plan.md: `crates/plumb-core/` (IO-free core), `crates/plumb/` (CLI),
`crates/plumb-fixtures/` (generator), `tests/fixtures/` (hand-written corpora), `schemas/`,
`docs/`, `examples/`. Core tests live in `crates/plumb-core/tests/`, CLI tests in
`crates/plumb/tests/`, insta snapshots under each crate's `tests/snapshots/`.

---

## Phase 1: Setup — verification spikes (Shared)

**Purpose**: settle the unverified facts (research R7, R10, R11, R14) before code depends on them.

**⚠️ STOP-AND-REPORT RULE**: if a spike fails in a way the plan's fallback does not cover, the
builder stops and reports to the project lead before any later task starts. Covered fallbacks:
- T001/T002 → FR-045b layout;
- T005 → hand-written settings edit.

Anything else is a stop. Examples: Stop `systemMessage` not shown to the user at all, or
`CLAUDE_PROJECT_DIR` unavailable to hooks.

- [ ] T001 Spike: in a scratch repository with Claude Code 2.1.332, commit `.claude-plugin/marketplace.json` listing a plugin at `./.claude/plumb` and `.claude/settings.json` with `extraKnownMarketplaces.plumb-local = {"source":{"source":"directory","path":"."}}` and `enabledPlugins["plumb@plumb-local"] = true`. Check `claude plugin validate`, and an interactive session after trusting the folder (are the plugin's hooks, skill and MCP server active?). Record the outcome (relative path accepted yes/no; enabled after trust yes/no; chosen layout: plugin or FR-045b fallback) in `specs/002-agent-context/research.md` R10 "Spike outcome". Headless part recorded; interactive confirmation pending (lead/owner).
- [X] T002 Spike: confirm that `claude --plugin-dir <dir> -p` loads hooks, skill and MCP from a local plugin directory, and that a plugin hook command can use `${CLAUDE_PROJECT_DIR}` in `args`. Record in research.md R10. Done (headless verified, 2026-11-27).
- [ ] T003 [P] Spike: a Stop hook printing `{"systemMessage":"…"}` without `decision`. Check that (a) the stop proceeds, (b) the message is shown to the user in an interactive session next to the agent's final message, and (c) it appears in `--output-format stream-json` without replacing the final `result`. Also confirm that `CLAUDE_PROJECT_DIR` stays at the project root after the agent runs `cd`. Record in research.md R7. **Stop** if (a) or (b) fails. Headless part recorded; interactive confirmation pending (lead/owner).
- [X] T004 [P] Spike: a minimal stdio MCP server (a shell script replaying fixed JSON-RPC lines) answering `initialize` with `protocolVersion "2025-11-25"` and one tool returning both `content` and `structuredContent`. Check that Claude Code 2.1.332 accepts the version and lists the tool, and whether the model sees `structuredContent` or only `content`. Record in research.md R1/R11. **Stop** if the version is rejected and `2025-06-18` is rejected too. Done (headless verified, 2026-11-27).
- [X] T005 [P] Audit the 5 `serde_json::Value`/`json!` uses in `crates/plumb-core/src/output.rs`, `crates/plumb/src/hook.rs` and `crates/plumb/src/lib.rs` for order-dependence under `serde_json/preserve_order`. Record the decision (feature, or hand-written edit) in research.md R14 and, if the feature is used, in `Cargo.toml` `[workspace.dependencies]` with a one-line reason comment.

**Checkpoint**: research.md records every outcome; the plugin layout and the settings-edit
approach are fixed.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: shared types, files and fixtures every story builds on. Each story adds its own
module and wires it in at a single call site, so stories rarely touch the same lines.

**⚠️ CRITICAL**: no user story work starts before this phase is complete.

### Tests first

- [X] T006 [P] Write the invoicing fixture corpus `tests/fixtures/invoicing/`. It is the eval's knowledge base (`regulations/`, `rules/`, `procedures/`, `definitions/` exactly as in the eval's `kb/`, with the `rule-late-interest#rate` off-by-one fixed), plus `plumb.toml` (example schema), a committed `plumb.lock` and `plumb.acks`. It is the base fixture for US1–US5 and US8.
- [X] T007 [P] Write acks v2 tests in `crates/plumb-core/tests/acks_v2.rs` with hand-written files in `tests/fixtures/acks-v2/`:
  - v1 files read and written unchanged;
  - header `2` exactly when `origin`/`origin_fp`/`caveat` appear;
  - key order and sort;
  - `origin` without `origin_fp` and an empty `caveat` → `acks.malformed`;
  - a v1 header with a new key → `acks.malformed`.

  Covers data-model.md `Acknowledgement.origin`, `Acknowledgement.origin_fp`, `Acknowledgement.caveat` and contracts/files.md.
- [X] T008 [P] Write escalations-file tests in `crates/plumb-core/tests/escalations_file.rs` with hand-written files in `tests/fixtures/escalations-union-merge/`, `escalations-conflict/` and `escalations-malformed/`:
  - parse, canonical write and sort (pairs, then findings);
  - `escalations.not-canonical`, `escalations.conflict` and `escalations.malformed` asserted exactly (path, line, rule, value).

  Covers data-model.md `Escalation.question` (non-empty after trim), `Escalation.origin`/`Escalation.origin_fp` (both or neither) and contracts/files.md.
- [X] T009 [P] Write CLI tests for `--cwd` and path errors in `crates/plumb/tests/cli_paths.rs`, with hand-written expected messages. No `plumb.toml` found: the message names cwd, the searched directories and the fix, and JSON `errors[0]` has `cwd`/`resolved`. A relative `--root` resolves against `--cwd`. Non-path errors contain no absolute paths. Covers data-model.md `OutputError.cwd`, `OutputError.resolved`.

### Implementation

- [X] T010 Implement acks v2 in `crates/plumb-core/src/acks.rs`: optional `origin`, `origin_fp`, `caveat`; key (dependent, dependency, fp, origin, origin_fp); header version rule (research R4); prune compares `origin_fp` (data-model.md `Acknowledgement.*`).
- [X] T011 [P] Implement `crates/plumb-core/src/escalations.rs`: the `Escalation` enum (`Pair`, `Finding`), parse, canonical write, normalize, conflict and malformed detection, and `escalations.*` findings registered in `crates/plumb-core/src/validate/` (data-model.md `Escalation.*`; contracts/files.md).
- [X] T012 Extend `crates/plumb-core/src/stale.rs` and `crates/plumb-core/src/output.rs`:
  - `StaleStatus::Escalated`;
  - the precedence function (FR-004);
  - `StaleEntry` fields `passed_on`, `question`, `caveat`, `change` and `requirements`, defaulting to `None`/empty, serialized as in contracts/output-json.md.

  Stories fill these in. This task only adds the types and the defaults, so 001's goldens change only by the new keys (`null`/`[]`), and those changes are reviewed by hand.
- [X] T013 Add exit code 6 to `crates/plumb/src/exit.rs` with precedence 3 > 5 > 1 > 6 > 0 (contracts/cli.md), and document it in `docs/exit-codes.md`.
- [X] T014 Implement the invocation context in `crates/plumb/src/context.rs`. It covers `--cwd` and `--project-dir` (global options in `crates/plumb/src/cli.rs`; `--project-dir` overrides `CLAUDE_PROJECT_DIR`, which is read for `hook` and `mcp` only), and root resolution. Tests pin both options (FR-029; Principle I). Path errors carry `cwd`/`resolved` (data-model.md `InvocationContext.cwd`, `InvocationContext.project_dir`, `OutputError.cwd`, `OutputError.resolved`; research R9). Route every command through it.
- [X] T015 Load `plumb.escalations` (and the snapshot slot, empty for now) into `Corpus` in `crates/plumb/src/fs.rs` and `crates/plumb-core/src/lib.rs`. Use 001's symlink and atomic-write rules, and extend the `Lister`-based determinism hooks (data-model.md `Corpus.escalations`, `Corpus.snapshot`).
- [X] T016 Regenerate `schemas/` for the changed types. Update 001 goldens for the additive keys only, and review the diff for unintended changes.

**Checkpoint**: phase exit gate passes; 001's behavior is unchanged apart from additive JSON keys.

---

## Phase 3: User Story 1 — Escalate a decision to the user (P1) 🎯 MVP

**Goal**: an agent can record a waiting-on-the-user state for stale pairs and for findings in
touched files, finish its turn, and leave lock and CI failing (FR-001–FR-013, FR-004a/b).

**Independent test**: spec US1 "Independent Test", using `tests/fixtures/invoicing` (S5 state).

### Tests first (hand-written expectations)

- [X] T017 [P] [US1] Write the fixture `tests/fixtures/escalate-s5/`: the invoicing corpus locked, then `rule-retention#period` changed 7 → 5 years. Add the variants `escalated/` (an escalation entry for the archiving pair), `acked-after-escalation/`, `dependency-changed-again/`, and `finding-escalated/` (a new procedure with `constraint.min` plus a finding escalation).
- [X] T018 [P] [US1] Write core tests in `crates/plumb-core/tests/escalate.rs` for US1 acceptance scenarios 1–10 with hand-written expected results:
  - status precedence;
  - refusal codes `question`, `not-stale`, `not-unresolved`, `deleted-dependency`, `ambiguous-origin`, `no-finding`, `untouched`, `already-escalated`;
  - an ack removes the matching escalation;
  - a dependency change makes the escalation inert;
  - a finding escalation expires when the finding is gone;
  - prune and normalize.
- [X] T019 [P] [US1] Write completion tests in `crates/plumb-core/tests/completion.rs`: the three outcomes (FR-010) on each fixture variant, with hand-written `Completion` JSON (data-model.md `Completion.*`).
- [X] T020 [P] [US1] Write hand-written JSON goldens for `plumb escalate`, `plumb stale` (`escalated` status, `counts.escalated`, exit 6) and `plumb lock` (`refused_by.escalated`, `refused_by.escalated_findings`) in `crates/plumb/tests/cli_escalate.rs`.
- [X] T021 [P] [US1] Write stop-hook goldens in `crates/plumb/tests/hooks.rs` with recorded inputs `tests/fixtures/hooks/stop-waiting.json`, `stop-blocked-mixed.json` and `stop-complete-caveat.json`:
  - waiting → `{"systemMessage":…}` with the questions, no `decision`, no lock written;
  - blocked → options in FR-011 order (pairs and findings);
  - the 9,000-character cap with truncation.

  Expected outputs are written by hand from contracts/cli.md.

### Implementation

- [X] T022 [US1] Implement pair escalation and status computation in `crates/plumb-core/src/escalations.rs`, wired into `crates/plumb-core/src/stale.rs` through the precedence function: applies-while rules, inert detection (data-model.md `Escalation.fp`, `Escalation.origin_fp`; FR-002, FR-003).
- [X] T023 [US1] Implement finding escalation in `crates/plumb-core/src/escalations.rs`. The key is (path, rule, value); refuse for untouched files. Wire `Finding.escalation_question` into `crates/plumb-core/src/validate/` without changing counts or exit codes (FR-004a, FR-004b; data-model.md `Escalation.Finding`).
- [X] T024 [US1] Implement the edit plans for `escalate` (add, prune, normalize) and the ack→escalation removal in `crates/plumb-core/src/edit/` and `crates/plumb-core/src/acks.rs` (FR-006, FR-007).
- [X] T025 [US1] Make `rename-id` rewrite `plumb.escalations` entries (dependent, dependency, origin and finding paths when the file moves with the ID) in the same single step, in `crates/plumb-core/src/edit/`, with hand-written expectations in `crates/plumb-core/tests/edit.rs` (FR-055; data-model.md `Escalation.dependent`, `Escalation.origin`).
- [X] T026 [US1] Implement `crates/plumb-core/src/completion.rs`: the three outcomes with open-item rules (FR-010), and new caveats per research R8 (data-model.md `Completion.new_caveats`). Make `lock`'s refusal in `crates/plumb-core/src/lockfile.rs` use the same rule (FR-009).
- [X] T027 [US1] Add the `plumb escalate` command (pair and `--finding` forms, `--prune`, `--normalize`, `--origin`) and `ack --origin` in `crates/plumb/src/cli.rs`, `crates/plumb/src/commands/escalate.rs` (new) and `crates/plumb/src/commands/ack.rs`. Refusal codes follow contracts/cli.md. Covers data-model.md `Escalation.question` (non-empty after trim; refusal `question`).
- [X] T028 [US1] Update `plumb stale` exit codes (1, then 6) and `plumb lock` refusals in `crates/plumb/src/commands/stale.rs` and `crates/plumb/src/commands/lock.rs`. Render escalated items and questions in `crates/plumb/src/render.rs`.
- [X] T029 [US1] Rewrite the stop adapter in `crates/plumb/src/hook.rs` for the three outcomes. Translation only, from `Completion`: `systemMessage` for waiting and for new caveats; the block reason with the FR-011 options; "report to the user" removed (FR-011, FR-012; research R7 and the T003 outcome).
- [X] T030 [US1] Update `docs/hooks.md` (the three outcomes, escalation instead of "report to the user") and `docs/lock-format.md` (point to `plumb.escalations` in contracts/files.md). Add `plumb.escalations merge=union` to the recommended `.gitattributes` in `docs/ci.md`.
- [X] T031 [US1] Add US1 commands and fixtures to `crates/plumb/tests/determinism.rs`; regenerate `schemas/` for `escalate`.

**Checkpoint**: US1 independently testable; phase exit gate passes; mergeable on its own.

---

## Phase 4: User Story 2 — See what changed: old and new text (P1)

**Goal**: a committed snapshot written by lock; every stale pair shows old → new text
(FR-014–FR-019).

**Independent test**: spec US2 "Independent Test".

### Tests first

- [X] T032 [P] [US2] Write hand-written fixtures:
  - `tests/fixtures/snapshot-basic/` (locked corpus with `plumb.snapshot` written by hand per contracts/files.md, then rate 8% → 10%);
  - `snapshot-missing/` (no snapshot);
  - `snapshot-mismatch/` (entry fp ≠ lock fp);
  - `snapshot-malformed/` (line without `| ` prefix, duplicate address);
  - `snapshot-deleted-dependency/`;
  - `snapshot-baseline/` (an explicit baseline lock with its own snapshot next to it);
  - `snapshot-file-target/` (a file-level hard reference, so the entry holds the whole file).
- [X] T033 [P] [US2] Write snapshot format tests in `crates/plumb-core/tests/snapshot.rs`:
  - the exact expected bytes of the snapshot for `tests/fixtures/invoicing` after lock, written by hand (header, `@ address fp`, `| ` lines, empty `|`, sort);
  - byte-identical regeneration;
  - `lock --check` mismatch on a hand-edited snapshot;
  - `rename-id` re-keys entries.

  Covers data-model.md `SnapshotEntry.fp`, `SnapshotEntry.text`.
- [X] T034 [P] [US2] Write TextChange tests in `crates/plumb-core/tests/text_change.rs`:
  - old/new texts per pair;
  - `Unavailable` reasons `no-snapshot`, `no-entry` (a hard reference added after the lock), `fingerprint-mismatch` and `malformed`, each with its fix;
  - a deleted dependency → `deleted`;
  - staleness results unchanged in every case (FR-018).

  Covers data-model.md `TextChange.old`, `TextChange.new`.
- [X] T035 [P] [US2] Write line-diff tests in `crates/plumb-core/tests/textdiff.rs` with hand-written expected diffs: change in the middle, insertion, deletion, empty old, two context lines, deterministic tie-breaking (research R6).
- [X] T036 [P] [US2] Write goldens for `plumb stale` text and JSON, and for the post-edit and stop hooks with diffs (including truncation at the cap), in `crates/plumb/tests/cli_stale.rs` and `crates/plumb/tests/hooks.rs`. Include `--baseline` with a snapshot next to it and `--baseline-snapshot`.

### Implementation

- [X] T037 [US2] Implement `crates/plumb-core/src/snapshot.rs`:
  - build from the locked graph (every hard-reference target; section text = `Section.range`, file text = whole normalized file);
  - block-format write and read with lazy lookup (research R2, R13);
  - `rename-id` re-keying in `crates/plumb-core/src/edit/`.
  Covers data-model.md `SnapshotEntry.fp`, `SnapshotEntry.text`.
- [X] T038 [US2] Make `lock` write `plumb.snapshot` together with `plumb.lock` and `lock --check` compare both, in `crates/plumb-core/src/lockfile.rs` and `crates/plumb/src/commands/lock.rs`. Writes are atomic and refuse symlinks (FR-014, FR-015).
- [X] T039 [US2] Load the baseline snapshot in `crates/plumb/src/fs.rs`. Order: `--baseline-snapshot`, else next to `--baseline`, else committed. Add the option in `crates/plumb/src/cli.rs` (FR-017).
- [X] T040 [US2] Implement `TextChange` and fill `StaleEntry.change` in `crates/plumb-core/src/text_change.rs`, called from `crates/plumb-core/src/stale.rs` (FR-016, FR-018). Covers data-model.md `TextChange.old`, `TextChange.new`.
- [X] T041 [US2] Implement `crates/plumb-core/src/textdiff.rs` (Myers, line-based). Render diffs in `crates/plumb/src/render.rs` for `stale` and in `crates/plumb/src/hook.rs` for both hooks, within 001's caps.
- [X] T042 [US2] Extend `crates/plumb-fixtures/src/generate.rs` to write `plumb.snapshot` with the generated lock. Update `docs/lock-format.md` and `docs/ci.md`: CI copies the target branch's `plumb.snapshot` next to the baseline lock (`git show origin/main:plumb.snapshot`).
- [X] T043 [US2] Add snapshot and stale-with-text to `crates/plumb/tests/determinism.rs`; regenerate `schemas/`.

**Checkpoint**: US2 independently testable; gate passes.

---

## Phase 5: User Story 3 — Indirect dependents are not lost (P1)

**Goal**: acknowledging an intermediate passes review on to its hard dependents (FR-020–FR-024).

**Independent test**: spec US3 "Independent Test".

### Tests first

- [X] T044 [P] [US3] Write hand-written fixtures:
  - `tests/fixtures/passed-on-chain/` (A → B → C → D hard, with acks at each step);
  - `passed-on-scope/` (dependents of I, of I's enclosing section and of I's file);
  - `passed-on-cycle/` (allowed cycle);
  - `passed-on-origins/` (I acknowledged against two origins);
  - `passed-on-s1/` (invoicing: standard term 30 → 45, `rule-reminders#first-reminder` acknowledged).
- [X] T045 [P] [US3] Write core tests in `crates/plumb-core/tests/passed_on.rs` for US3 scenarios 1–6, with hand-written `StaleEntry` lists:
  - `dependency` is the declared address and `passed_on.reviewed` = I;
  - one pair per origin, each reported once in cycles;
  - an updated or escalated intermediate passes nothing on;
  - acks with `origin_fp` stop applying when the origin changes;
  - nothing remains after lock;
  - `ack --prune` uses `origin_fp`.

  Covers data-model.md `PassedOn.reviewed`, `PassedOn.origin`, `PassedOn.origin_fp`.
- [X] T046 [P] [US3] Write a linearity work-count test in `crates/plumb-core/tests/passed_on.rs`: 4× chain length costs < 6× the counted work (FR-023; pattern of 001 R14 `hint_resolution_work_is_linear`).

### Implementation

- [X] T047 [US3] Implement the passed-on worklist in `crates/plumb-core/src/passed_on.rs` (research R5; data-model.md "Computation"), called from `crates/plumb-core/src/stale.rs` after direct statuses. Skip a passed-on pair when the same (dependent, dependency) is already directly stale. Covers data-model.md `PassedOn.reviewed`, `PassedOn.origin`, `PassedOn.origin_fp`.
- [X] T048 [US3] Support passed-on pairs in `ack` and `escalate` (`--origin`, `ambiguous-origin`, recording `origin`/`origin_fp`) in `crates/plumb-core/src/acks.rs`, `crates/plumb-core/src/escalations.rs` and `crates/plumb/src/commands/ack.rs` (FR-022).
- [X] T049 [US3] Render passed-on entries ("reviewed because <origin> changed", with the origin's old → new text when US2 is present) in `crates/plumb/src/render.rs` and `crates/plumb/src/hook.rs`. Add JSON goldens in `crates/plumb/tests/cli_stale.rs`.
- [X] T050 [US3] Add passed-on fixtures to `crates/plumb/tests/determinism.rs`; regenerate `schemas/`.

**Checkpoint**: US3 independently testable (without US2, texts are `no-snapshot`); gate passes.

---

## Phase 6: User Story 4 — See what an item requires (upstream) (P1)

**Goal**: requirements query, and requirements on every stale pair and in the post-edit hook
(FR-025–FR-028).

**Independent test**: spec US4 "Independent Test".

### Tests first

- [X] T051 [P] [US4] Write the hand-written fixture `tests/fixtures/requirements/`: nested sections with subsections that declare their own requirements, file-level refs, soft refs, an allowed cycle, a deleted target.
- [X] T052 [P] [US4] Write core tests in `crates/plumb-core/tests/requirements.rs` with hand-written expected lists:
  - direct = item + subsections + enclosing sections + file (for a file: all its sections);
  - transitive ordered by (distance, address), with `via`;
  - text for distance-1 entries only;
  - soft only on request and not followed;
  - cycles reported as in impact.

  Covers data-model.md `RequirementEntry.distance`, `RequirementEntry.class`, `RequirementEntry.text`.
- [X] T053 [P] [US4] Write CLI goldens for `plumb requirements` (text and JSON; refused targets as impact) in `crates/plumb/tests/cli_requirements.rs`. Add stale-entry `requirements` goldens (S5: `reg-record-retention#article-2` with "7 years") and post-edit hook goldens in `crates/plumb/tests/hooks.rs`.

### Implementation

- [X] T054 [US4] Implement `crates/plumb-core/src/requirements.rs`: forward 0-1 BFS over hard edges from the item, its subsections, enclosing sections and file; via, cycles, soft (FR-025, FR-026). Covers data-model.md `RequirementEntry.distance`, `RequirementEntry.class`, `RequirementEntry.text`.
- [X] T055 [US4] Fill `StaleEntry.requirements` for the changed address (the origin for passed-on pairs) in `crates/plumb-core/src/stale.rs` (FR-027).
- [X] T056 [US4] Add the `plumb requirements <target> [--soft]` command in `crates/plumb/src/cli.rs` and `crates/plumb/src/commands/requirements.rs`. Render it in `crates/plumb/src/render.rs`, and add requirements to the post-edit hook in `crates/plumb/src/hook.rs` (FR-028).
- [X] T057 [US4] Add requirements to `crates/plumb/tests/determinism.rs`; regenerate `schemas/`.

**Checkpoint**: US4 independently testable; gate passes.

---

## Phase 7: User Story 5 — Hooks and errors that work wherever the agent is (P1)

**Goal**: hooks resolve the root against the project directory; path errors explain themselves;
the guide names the corpus root (FR-029–FR-033).

**Independent test**: spec US5 "Independent Test".

### Tests first

- [X] T058 [P] [US5] Write hook tests in `crates/plumb/tests/hooks_cwd.rs`: the same recorded post-edit and stop inputs run with process cwd = project dir, `kb/` and `kb/rules/`, with `CLAUDE_PROJECT_DIR` set and `--root kb`. Outputs must be byte-identical. Without `CLAUDE_PROJECT_DIR`, the fallback is stated in errors. A complete outcome blocks never (FR-032). The expected outputs are written by hand.
- [X] T059 [P] [US5] Write guide tests in `crates/plumb-core/tests/guide.rs`: the corpus root relative to the project directory for `--out .claude/skills/plumb/SKILL.md` from a project above `kb/`, and the guide-file-directory rule otherwise (FR-031). Expected guide text is written by hand.

### Implementation

- [X] T060 [US5] Resolve relative `--root` against `CLAUDE_PROJECT_DIR` in `hook` (and `mcp`) through `crates/plumb/src/context.rs`. Hook errors include cwd and resolved root (FR-029, FR-030).
- [X] T061 [US5] Add the corpus-root line and the working-directory note to `crates/plumb-core/src/guide.rs` (FR-031). Regenerate `tests/fixtures/guide/` expectations by hand review.
- [X] T062 [US5] Update `examples/claude-code/settings.json` to `plumb --root "${CLAUDE_PROJECT_DIR}/kb" hook claude …`. Update `docs/hooks.md` (root resolution, working-directory independence, minimum versions) (FR-033).

**Checkpoint**: US5 independently testable; gate passes.

---

## Phase 8: User Story 6a — MCP server: framing and tools for 001 commands (P2)

**Goal**: `plumb mcp` with the protocol, size limits, `list_changed`, and tools for the commands
that already exist in 001 (FR-040–FR-044, FR-042a). Can start right after Phase 2 and merge on its
own.

**Independent test**: recorded MCP sessions on `tests/fixtures/invoicing`; tool results equal the
CLI's JSON for the same input.

### Tests first

- [X] T063 [P] [US6] Write hand-written MCP session goldens in `tests/fixtures/mcp/`: `session-initialize.jsonl` (protocol version, capabilities, instructions), `session-validate.jsonl`, `session-errors.jsonl` (unknown method `-32601`, including the `server/discover` probe Claude Code sends before `initialize`, bad JSON `-32700`, bad params `-32602`, root error inside a tool result), `session-list-changed.jsonl` (`plumb.toml` changed between calls) and `session-truncated.jsonl` (serialized `structuredContent` over 40,000 characters: cut at whole entries with the `truncation` object). The test runner is `crates/plumb/tests/mcp.rs` (contracts/mcp.md).
- [X] T064 [P] [US6] Write tool-definition goldens in `crates/plumb-core/tests/mcp_tools.rs`: the expected `tools/list` JSON for the 001-command tools (`validate`, `impact`, `stale`, `ack`, `new`, `link`, `rename_id`, `lock`) on the example schema, written by hand (descriptions, `oneOf` enums for `doc_type`/`ref_type` with class, output schemas). Covers data-model.md `ToolDef.input_schema`, `ToolDef.description`.
- [X] T065 [P] [US6] Write equivalence tests in `crates/plumb/tests/mcp.rs`: for every 001-command tool on `tests/fixtures/invoicing`, `structuredContent` minus `exit_code`, `guidance` and `truncation` equals the CLI's `--format json` envelope, every fact in the text block is also in `structuredContent`, and write tools produce the same files (SC-017).

### Implementation

- [X] T066 [US6] Implement `crates/plumb-core/src/mcp_tools.rs`: tool definitions for the 001-command tools from fixed text and the schema, output schemas from `schemas/`, and the schema hash (research R12; data-model.md `ToolDef.*`).
- [X] T067 [US6] Implement JSON-RPC framing and errors in `crates/plumb/src/mcp/jsonrpc.rs`, and the lifecycle (initialize with the pinned version, ping, tools/list, `list_changed`, shutdown on EOF) in `crates/plumb/src/mcp/server.rs` (research R1).
- [X] T068 [US6] Implement tool dispatch for the 001-command tools in `crates/plumb/src/mcp/tools.rs`. It maps to the same command functions as the CLI, builds results (`structuredContent` = envelope + `exit_code` + `guidance` + `truncation` when capped, with the 40,000-character cap and whole-entry cutting on its serialized size; text block capped at 9,000 characters saying the same; second text block = serialized `structuredContent`; `isError` only for 2/3/5; contracts/mcp.md "Results"), and supports the `address`/`limit` narrowing (FR-042, FR-042a; research R11).
- [X] T069 [US6] Add the `plumb mcp` command in `crates/plumb/src/cli.rs`.
- [X] T070 [US6] Add the 001-command MCP sessions and their tool list to `crates/plumb/tests/determinism.rs`.

**Checkpoint**: US6a independently testable; gate passes.

---

## Phase 9: User Story 8 — Status at a glance and a manual completion check (P2)

**Goal**: `plumb check` (read-only, same rule as the stop hook) and `plumb status` with the
next-step rule (FR-034–FR-036, FR-039 display).

**Independent test**: spec US8 "Independent Test".

### Tests first

- [X] T071 [P] [US8] Write CLI goldens for `plumb check` in `crates/plumb/tests/cli_check.rs`: exit 0/6/1 on the US1 fixtures; writes nothing; the same items as the stop hook for the same fixture (SC-011 equality assertion against `hook claude stop --format json`).
- [X] T072 [P] [US8] Write status tests in `crates/plumb-core/tests/status.rs` and goldens in `crates/plumb/tests/cli_status.rs`. Cover the states clean, changed + unresolved, only escalated, touched findings, no lock, lock outdated, inert escalations and caveats until pruned. The next step is hand-written per FR-036 order. The text output contains no section text and the JSON has full texts. Covers data-model.md `StatusReport.next_step`, `StatusReport.caveats`.

### Implementation

- [X] T073 [US8] Implement `crates/plumb-core/src/status.rs` (`StatusReport`, next-step rule, caveats until prune, inert escalations) (FR-035, FR-036, FR-039, FR-013). Covers data-model.md `StatusReport.next_step`, `StatusReport.caveats`.
- [X] T074 [US8] Add the `plumb check` and `plumb status` commands in `crates/plumb/src/cli.rs`, `crates/plumb/src/commands/check.rs` and `crates/plumb/src/commands/status.rs`, with renderers in `crates/plumb/src/render.rs` (short status text).
- [X] T075 [US8] Add check and status to `crates/plumb/tests/determinism.rs`; regenerate `schemas/`. Document both in `docs/exit-codes.md` and `README.md`.

**Checkpoint**: US8 independently testable; gate passes.

---

## Phase 10: User Story 9 — Smaller output fixes (P3)

**Goal**: impact without "changed" labels, graph-affecting findings warning, caveats on acks
(FR-037–FR-039).

### Tests first

- [X] T076 [P] [US9] Write impact goldens in `crates/plumb/tests/cli_impact.rs` (new) with hand-written text:
  - no "changed" label without `--changed` (`queried: true`);
  - after `plumb new procedure`, no warning about the new document's `constraint.min`;
  - the warning still appears for a dropped reference (`graph_findings`).
- [X] T077 [P] [US9] Write `ack --caveat` tests in `crates/plumb/tests/cli_ack.rs`: an empty caveat is refused; the caveat is stored and shown (data-model.md `Acknowledgement.caveat`).

### Implementation

- [X] T078 [US9] Add `queried` and `graph_findings` in `crates/plumb-core/src/impact.rs`; update the text in `crates/plumb/src/render.rs` (FR-037, FR-038).
- [X] T079 [US9] Add `--caveat` to `plumb ack` in `crates/plumb/src/cli.rs` and `crates/plumb/src/commands/ack.rs` (FR-039); regenerate `schemas/`. Covers data-model.md `Acknowledgement.caveat`.

**Checkpoint**: US9 independently testable; gate passes.

---

## Phase 11: User Story 7 — Guide with decision rules (P2)

**Goal**: guide rules 1–6, MCP-vs-CLI instructions, the workflow with plumb's states
(FR-048–FR-051).

### Tests first

- [X] T080 [P] [US7] Write the hand-written expected guide `tests/fixtures/guide/decision-rules/.claude/skills/plumb/SKILL.md` for the example schema. Include a variant schema without hard types (rules present, no type names) and a variant with MCP configured. Tests go in `crates/plumb-core/tests/guide.rs`; `guide --check` detects drift.

### Implementation

- [X] T081 [US7] Add the workflow and decision rules 1–6 (with hard/soft types listed from the schema) and the MCP-or-CLI section to `crates/plumb-core/src/guide.rs` (FR-048–FR-051).
- [X] T082 [US7] Update the committed guide examples and `docs/` references; check `guide --check` in `examples/github-actions/plumb.yml`.

**Checkpoint**: US7 independently testable; gate passes.

---

## Phase 12: User Story 6b — MCP tools for new commands, plugin and version check (P2)

**Goal**: MCP tools `escalate`, `requirements`, `check`, `status`; `plumb plugin`; the
`--expect-version` check (FR-040, FR-041, FR-045–FR-047).

**Independent test**: spec US6 "Independent Test" (plugin install, full tool list).

**Depends on**: US6a, US1 (escalate), US4 (requirements), US8 (check, status), US7 (guide in the
plugin).

### Tests first

- [X] T083 [P] [US6] Write hand-written MCP session goldens `tests/fixtures/mcp/session-status.jsonl`, `session-check.jsonl`, `session-escalate.jsonl` and `session-requirements.jsonl` (including a narrowed call with `address` and `limit`), run by `crates/plumb/tests/mcp.rs`.
- [X] T084 [P] [US6] Extend the hand-written `tools/list` golden in `crates/plumb-core/tests/mcp_tools.rs` to all 12 tools, with the decision-rule sentences in the descriptions of `requirements`, `check`, `ack` and `escalate` (FR-041; data-model.md `ToolDef.description`, `ToolDef.input_schema`).
- [X] T085 [P] [US6] Extend the equivalence tests in `crates/plumb/tests/mcp.rs` to the new tools (SC-017).
- [X] T086 [P] [US6] Write plugin goldens in `crates/plumb/tests/cli_plugin.rs` with hand-written expected files for the layout chosen in T001:
  - `.claude/plumb/**`, `.claude-plugin/marketplace.json` and settings keys, or the FR-045b fallback;
  - `--check` match/mismatch;
  - settings edit preserving unrelated bytes;
  - refusals for invalid JSON, symlinks, `root-outside-project` and `plugin-in-corpus`;
  - user-level settings never touched (FR-045c).
- [X] T087 [P] [US6] Write version-check tests in `crates/plumb/tests/cli_version.rs` with hand-written outputs: `--expect-version` equal → no notice; different → the mismatch line first in post-edit `additionalContext`, in the stop `reason` or `systemMessage` (and a `systemMessage` on an otherwise silent complete outcome), and at the start of every MCP tool result's text, with `structuredContent` unchanged apart from an added `version_mismatch` field (FR-046; data-model.md `InvocationContext.expect_version`).

### Implementation

- [X] T088 [US6] Add the tools `escalate`, `requirements`, `check` and `status` to `crates/plumb-core/src/mcp_tools.rs` and `crates/plumb/src/mcp/tools.rs` (contracts/mcp.md).
- [X] T089 [US6] Implement `--expect-version` in `crates/plumb/src/cli.rs` and `crates/plumb/src/context.rs`, with the notice in `crates/plumb/src/hook.rs` and `crates/plumb/src/mcp/tools.rs` (contracts/cli.md global options; FR-046; data-model.md `InvocationContext.expect_version`). Never silent; the command otherwise runs normally.
- [X] T090 [US6] Implement `crates/plumb-core/src/plugin.rs` (`PluginBundle` for the layout chosen in T001: plugin, or FR-045b fallback). Implement `crates/plumb/src/settings.rs`: project `.claude/settings.json`, marketplace and `.mcp.json` edits limited to plumb's keys, preserving other bytes, refusing invalid JSON and symlinks, atomic, using the T005 approach (FR-045, FR-045a–c; contracts/plugin.md); every generated command carries `--expect-version`.
- [X] T091 [US6] Add the `plumb plugin [--project] [--out] [--check]` command in `crates/plumb/src/cli.rs` and `crates/plumb/src/commands/plugin.rs`.
- [X] T092 [US6] Write `docs/claude-code.md`: plugin or fallback install in one step; trust and MCP approval prompts (FR-045a); headless `--plugin-dir`; minimum plumb and Claude Code versions; separate binary install (FR-046). Add `examples/claude-code/plugin/`, generated from `examples/schema/plumb.toml`.
- [ ] T093 [US6] Manual check: `claude plugin validate` on the generated example, plus one interactive session confirming hooks, skill and MCP tools are active. Record the result in `docs/claude-code.md`.
- [X] T094 [US6] Add the new-command MCP sessions, the full tool list and the plugin bundle to `crates/plumb/tests/determinism.rs`; regenerate `schemas/`.

**Checkpoint**: US6 complete; gate passes.

---

## Phase 13: Polish & Cross-Cutting Concerns

- [X] T095 [P] Add gungraun benchmarks in `crates/plumb-core/benches/instructions.rs`: post-edit with snapshot, `status`, `check`, `stale` with passed-on pairs and texts, `lock` writing the snapshot, all on the 2,000-file corpus. Add the matching criterion budgets in `crates/plumb-core/benches/wallclock.rs` (< 200 ms; < 2 s), including an MCP `tools/call status` round trip under 2 s (SC-016; research R13).
- [X] T096 [P] Add an MCP round-trip benchmark (`tools/call status` on the 2,000-file corpus) in `crates/plumb/benches/mcp.rs`, add the `[[bench]]` entry and dev-dependencies to `crates/plumb/Cargo.toml`, and register it with the gate in `.github/workflows/ci.yml`.
- [X] T097 Measure and record in `docs/benchmarks.md`: the snapshot size and entry count on the seed-1 2,000-file corpus (FR-019, research R2), the new wall-clock results on reference hardware, and the instruction-count baselines. *(Done except the instruction counts: no Valgrind on the macOS reference machine; the first Linux `bench-gate` run records them.)*
- [X] T098 [P] Run the determinism sweep over every new and changed command, file and MCP session (`crates/plumb/tests/determinism.rs`). Confirm byte-identical output across shuffled listings and 1/8 threads (SC-013).
- [X] T099 [P] Update `README.md`, `docs/exit-codes.md`, `docs/lock-format.md` and `docs/ci.md` (CI: `validate`, `stale --baseline` with the target branch's snapshot, `lock --check`, `plugin --check`, `guide --check`) and `examples/github-actions/plumb.yml`.
- [X] T100 Add a changelog entry `CHANGELOG.md` covering: format-1 additive changes (status `escalated`, exit 6, new fields), acks v2 header rule, new files.
- [X] T101 Final phase exit gate on all three OSes in CI (`.github/workflows/ci.yml`). Review each Core Principle the change touches (constitution: Reviews MUST check compliance), especially II (no domain rule in the guide or tool descriptions) and I (absolute paths only in path-resolution errors). Confirm the CLI test suite runs without the plugin or MCP server (FR-047). *(Local gate on macOS and the principle review done; the CI run on Linux, macOS and Windows happens on the pull request.)*

---

## Phase 14: Acceptance — agent eval re-run

- [ ] T102 In the eval worktree (branch `002-agent-eval`, `evals/agent/`), add the setup variant:
  - `run.sh` gains `EVAL_SETUP=plugin`: generate the plugin (or fallback) with the plumb under test, run `claude --plugin-dir <plugin> -p …`, and add the plumb MCP tools to `--allowedTools`;
  - starting states are locked by the new plumb (snapshot committed);
  - fix the `rule-late-interest#rate` off-by-one in `evals/agent/kb/`;
  - `metrics.py` counts MCP tool calls, stop blocks and `systemMessage` events.

  Scenarios, prompts and rubric stay unchanged (DESIGN.md "Repetitions").
- [ ] T103 Smoke-run the variant on one scenario with `EVAL_SETUP_ONLY=1` and one full S7 run. Check that hooks, MCP and the snapshot are present in the starting state; record the result in `evals/agent/README.md`.
- [X] T104 [LEAD] Run the full eval (7 scenarios × 2) with the release build, grade against SC-001–SC-009, and record the results in `evals/agent/results/` on branch `002-agent-eval`. This is run by the project lead, not a builder.

---

## Dependencies & Execution Order

### Phase dependencies

- **Phase 1 (spikes)** blocks everything; stop-and-report on uncovered failures.
- **Phase 2 (foundational)** depends on Phase 1 and blocks all stories.
- **US1, US2, US3, US4, US5, US6a, US9** depend only on Phase 2.
  - US3's text display uses US2 when present and is testable without it (`no-snapshot`).
  - US1's stop-hook output gains diffs (US2) and requirements (US4) when those land; the later story
    updates the affected goldens.
  - US6a wraps only 001 commands, so it is independent of the other stories.
- **US8** depends on US1 (`completion.rs`). Its status shows whatever US2–US4 provide.
- **US7** depends on US5 (both edit `guide.rs`: US5 adds the root line, US7 the rules; run sequentially).
- **US6b** depends on US6a, US1, US4, US7 and US8.
- **Polish** depends on all stories; **Phase 14** on Polish and a release build.

### Parallelization plan

| Wave | Runs in parallel | Shared-file risk |
|------|------------------|------------------|
| 1 | T003, T004, T005 (spikes); T001 → T002 sequential | none |
| 2 | Phase 2 tests T006–T009 in parallel, then T010/T011 in parallel, then T012–T016 sequential | `stale.rs`, `output.rs` (T012 only) |
| 3 | US1 (T017–T031), US2 (T032–T043), US3 (T044–T050), US4 (T051–T057), US5 (T058–T062), US6a (T063–T070), US9 (T076–T079), one builder each | Each story adds its own module (`escalations.rs`, `snapshot.rs` + `text_change.rs` + `textdiff.rs`, `passed_on.rs`, `requirements.rs`, `context.rs`/`hook.rs`, `mcp/` + `mcp_tools.rs`, `impact.rs`) and wires in at one call site. Shared: `stale.rs` call sites, `render.rs`, `hook.rs`, `cli.rs` and the stale/hook goldens. Merge in the order US1 → US2 → US3 → US4 → US5 → US6a → US9 and rebase the rest. |
| 4 | US8 (T071–T075, after US1) and US7 (T080–T082, after US5) | `cli.rs`, `render.rs` |
| 5 | US6b (T083–T094) | `mcp/tools.rs`, `cli.rs` |
| 6 | Polish T095, T096, T098, T099 in parallel; then T097, T100, T101 | `docs/` |
| 7 | T102 → T103 → T104 [LEAD] | eval worktree only |

### Within each story

Tests (hand-written expectations, failing first), then core module, then CLI wiring and
rendering, then determinism and schema regeneration, then the phase exit gate.

---

## Parallel Example: User Story 1

```text
T017 fixture escalate-s5 | T018 core escalate tests | T019 completion tests | T020 CLI goldens | T021 stop-hook goldens
→ T022, T023 (escalations.rs) → T024 → T025 (rename-id) → T026 (completion.rs) → T027–T029 (CLI, hook) → T030, T031
```

## Parallel Example: Wave 3 across stories

```text
builder A: US1 (T017–T031)   builder B: US2 (T032–T043)   builder C: US3 (T044–T050)
builder D: US4 (T051–T057)   builder E: US5 (T058–T062)   builder F: US6a (T063–T070)
builder G: US9 (T076–T079)
```

---

## Implementation Strategy

### MVP first

Phases 1–2, then US1 (escalation and the three-outcome stop hook). This alone fixes the eval's
worst failure (the S5 block loop). Then US5, because the hooks must be delivered at all.

### Incremental delivery

1. MVP: US1 + US5.
2. Agent context: US2 (old → new text), US3 (passed-on review), US4 (requirements); US6a
   (MCP for 001 commands) alongside.
3. Human view and manual check: US8; small fixes: US9.
4. Guidance: US7.
5. MCP for the new commands and the plugin: US6b.
6. Polish, then the eval re-run (T102–T104).

Each phase ends at its exit gate and can merge on its own. US6b is the only phase that needs
several stories first.

## Notes

- Hand-written expectations: a golden produced by running the code and accepting it is not a
  test of the spec. When a golden must change because a later story adds fields, the diff is
  reviewed against the contracts.
- Every new dependency or feature flag needs a one-line reason in the commit message (Principle VIII).
- Commit after each task or logical group.
