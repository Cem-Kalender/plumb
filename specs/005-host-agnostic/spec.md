# Feature Specification: plumb works with any agent host, with no loss of functionality

**Feature Branch**: `005-host-agnostic`

**Created**: 2026-11-28

**Status**: Draft

**Input**: User description: "Feature 005: plumb works with any agent host, with no loss of
functionality" — full text in the feature description handed to `/speckit-specify` (owner
decisions 1–5 and lead decisions 6–11 are binding), narrowed by the owner's instruction of
2026-11-28: **"Don't come up with new functionality."** The host facts this spec relies on are in
[research.md](research.md) (official sources, checked 2026-11-28); the capability-by-host table is
[contracts/parity.md](contracts/parity.md).

## Overview

plumb keeps a large knowledge base consistent while an agent edits it. Its strongest guarantees
reach the agent through **hooks** that the agent's host program runs: right after an edit the
agent is told what depends on the changed text, and it cannot finish while flagged dependents are
neither updated, acknowledged nor escalated. Today plumb generates this setup (hooks, MCP server,
skill) for Claude Code only.

The owner's requirement: **plumb must be agnostic of model and vendor without sacrificing any
current functionality**, and this spec **only ports existing functionality** to four more hosts; it
adds no new behaviour. Hooks, skills and MCP servers are run by the host, not by the model, so
porting is a **host-adapter problem**: the existing hook logic stays in one place, per host an
adapter reads the host's hook input and writes the host's hook output, and `plumb plugin`
packages the existing hooks, MCP server and guide in that host's own project files. Where a host
cannot deliver an existing guarantee, plumb states the gap exactly, never calls it equivalent, and
points to the existing CI checks (`plumb validate`, `plumb check`, `plumb lock --check`,
`plumb stale --baseline`; docs/ci.md) as the fallback.

**Users**: agents working in OpenAI Codex CLI, Gemini CLI, GitHub Copilot (Copilot CLI and VS Code
agent mode) and Cursor (primary); the humans who set up those hosts for a repository and read the
stated gaps; Claude Code users, who must see no change; CI.

**Terms used in this spec** (in addition to 001's–004's):

- **Host**: a program that runs an agent and runs plumb's hooks, MCP server and skill: Claude Code
  (the reference host), Codex CLI (`codex`), Gemini CLI (`gemini`), GitHub Copilot (`copilot`;
  Copilot CLI and VS Code agent mode share one hook runtime since VS Code 1.143, research R3) and
  Cursor (`cursor`).
- **Capability**: one of plumb's existing guarantees as listed in FR-001.
- **Host adapter**: the code that turns one host's hook input into the input of the existing hook
  logic and its result into that host's hook output. It decides nothing.
- **Evidence level** of a capability on a host: **confirmed** (an official source states the route
  and a contract test checks plumb's output against that source), **unverified** (no official
  source, an unclear one, or one contradicted by open bug reports), **verified end to end** (an
  end-to-end script ran in the real host and passed; none yet), or **gap** (the host has no route).
- **Gap**: an existing capability a host cannot deliver, or whose route is unverified. Stated,
  never hidden; unverified counts as a gap until an end-to-end run proves it (decision 6).
- **Fallback**: the existing CI checks, documented in docs/ci.md and the example workflow
  `examples/github-actions/plumb.yml`. No new fallback code.
- **Host files**: the project-level files `plumb plugin --host <host>` writes: hook configuration,
  MCP entry, the guide as a skill, an instructions pointer.
- **Managed block**: a region of a shared text file (`AGENTS.md`, `GEMINI.md`,
  `.codex/config.toml`) delimited by plumb's begin and end markers; plumb writes only inside it.
- **Parity table**: per host, capability → delivery route → evidence (contract test, source) →
  gap; Claude Code is the reference column (contracts/parity.md, docs/hosts.md).

## Clarifications

### Session 2026-11-28 (product lead)

- Q: Copilot and Cursor also run the hooks in `.claude/settings.json`; how is a double run
  prevented? → A: `plumb hook claude …` does nothing (no output, no write) only when the payload
  carries another host's documented marker **and** that host's own plumb hook for the same event
  is present in the project; real Claude Code payloads carry no such marker, so Claude goldens are
  unchanged; contract tests cover both directions. This is a correctness guard (without it the
  existing behaviour runs twice), not a feature (FR-013).
- Q: Does the stop hook keep blocking when the host reports a continued stop? → A: Yes, always
  while something is open, as the existing Claude Code adapter does; Cursor's `loop_limit` is
  written as 5 explicitly; the parity table states that Codex and Gemini document no cap (FR-012).
- Q: Where does Copilot's MCP entry go, given root `.mcp.json` is Claude Code's? → A:
  `.github/mcp.json`; root `.mcp.json` stays Claude Code's and byte-identical; the VS Code side is
  unverified (FR-017).
- Lead confirmations: Copilot is one host with two surfaces (the deprecated VS Code Local harness
  is not targeted; the cloud agent is noted); no session-start hook (Claude Code's setup has none);
  one `AGENTS.md` pointer block for Codex, Cursor and Copilot and a `GEMINI.md` block for Gemini;
  one host-neutral guide at `.agents/skills/plumb/SKILL.md` for the non-Claude hosts; `--layout`,
  `--project`, `--out` with a non-Claude host exit 2; timeouts as Claude Code's in each host's
  unit; adapters always exit 0.

### Owner instruction 2026-11-28: "Don't come up with new functionality"

Overrides earlier answers where they conflict:
- Q (edited file not in the payload) → **B**: when no edited path can be read from documented
  payload fields, there is no post-edit feedback and the gap is stated; no "all changed files"
  mode (FR-010). Hosts whose edit payload documents no path get no post-edit hook at all
  (Copilot, Cursor).
- The generated git pre-commit hook (`plumb plugin --git-hook`) is **removed**; the fallback is the
  existing CI path, documented (FR-025, FR-026).
- The lead's "delayed to stop" rule is **removed**: the stop output carries exactly what the
  existing stop hook carries. Messages for the user that a host cannot show are a stated gap.
- Also removed as new behaviour (lead, applying the instruction): a new `--git-project-dir`
  option (generated commands use the existing `--project-dir` and `CLAUDE_PROJECT_DIR`, research
  R9), new per-host project-directory variables in plumb, and new per-host gap fields in the
  `plumb plugin` result.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Gemini CLI agent gets the same feedback and the same block (Priority: P1) 🎯 MVP

As a developer whose agent runs in Gemini CLI, I run `plumb plugin --host gemini` once. After the
agent edits a knowledge file it sees the same text a Claude Code agent sees (dependents,
requirements, unlinked mentions, old and new text of what changed); when it tries to finish with
something open it is sent back with the same reason and options; when everything open is escalated
it finishes and I see the waiting-on-you message; when nothing is open, `plumb.lock` is written.

**Why this priority**: Gemini CLI documents every route plumb uses (research R2): an after-tool
hook whose context is appended to the tool result, an after-agent hook that rejects the answer and
re-prompts with a reason, a user-only message, project MCP and skills. It proves the port end to
end with no gap.

**Independent Test**: contract tests feed Gemini's documented `AfterTool` and `AfterAgent`
payloads into `plumb hook gemini post-edit|stop` on the invoicing fixture and compare stdout byte
for byte with hand-written expectations in Gemini's format; the text inside equals what
`plumb hook claude …` produces for the same state. `plumb plugin --host gemini` is golden-tested.

**Acceptance Scenarios**:

1. **Given** the invoicing fixture with a lock and an edit to `rules/payment-terms.md` that changes
   `#limits`, **When** Gemini's `AfterTool` payload for tool `replace` runs through
   `plumb hook gemini post-edit`, **Then** stdout is one JSON object whose
   `hookSpecificOutput.additionalContext` is byte-identical to the `additionalContext` of
   `plumb hook claude post-edit` for the same change; exit 0.
2. **Given** an unresolved dependent, **When** Gemini's `AfterAgent` payload runs through
   `plumb hook gemini stop`, **Then** stdout is `{"decision":"deny","reason":<the Claude Code block
   reason>}`; exit 0.
3. **Given** every open item escalated, **Then** the output is `{"systemMessage":<the Claude Code
   waiting-on-user text>}` with no decision; **Given** nothing open, **Then** the lock and snapshot
   are written and the output is `{}` or the caveat `systemMessage`.
4. **Given** `--expect-version` different from the running version, **Then** the version notice is
   the first line of the delivered text, as in Claude Code.
5. **Given** malformed input (not JSON, no `tool_input.file_path`), **Then** post-edit reports the
   error to the agent and stop blocks with the error; exit 0, never failing open.
6. **Given** `plumb plugin --host gemini`, **Then** `.gemini/settings.json` holds plumb's
   `AfterTool` and `AfterAgent` hooks and the `plumb` MCP server, the guide is at
   `.agents/skills/plumb/SKILL.md`, `GEMINI.md` has plumb's managed block, and every other byte of
   those files is kept.

---

### User Story 2 - Codex CLI agent gets the same feedback and the same block (Priority: P1)

As a developer whose agent runs in Codex CLI, I run `plumb plugin --host codex`. The agent gets the
post-edit text after `apply_patch` edits and is sent back with the same reason when it tries to
finish with something open. Because open bug reports say `PostToolUse` does not fire for
`apply_patch` in some versions, post-edit feedback is stated as unverified.

**Independent Test**: contract tests feed Codex's documented `PostToolUse` (`apply_patch`, patch in
`tool_input.command`) and `Stop` payloads into `plumb hook codex post-edit|stop`; byte-for-byte
comparison with hand-written expectations; generation golden-tested, including the managed block
in `.codex/config.toml`.

**Acceptance Scenarios**:

1. **Given** an `apply_patch` payload that updates `rules/payment-terms.md`, **Then**
   `hookSpecificOutput.additionalContext` equals the Claude Code post-edit text for that file.
2. **Given** a patch that updates two corpus files, **Then** the context holds the Claude Code
   post-edit text of each, in patch order, under one cap (FR-011); a patch touching only files
   outside the corpus, or only deleting files, prints `{}`.
3. **Given** an unresolved dependent, **Then** `plumb hook codex stop` prints
   `{"decision":"block","reason":<the Claude Code block reason>}`; **Given** waiting on the user or
   caveats, **Then** `{"systemMessage":<text>}` (its display to the user is unverified, R1).
4. **Given** `plumb plugin --host codex`, **Then** `.codex/hooks.json`, the `.codex/config.toml`
   managed block, the skill and the `AGENTS.md` block are written, and docs and the pointer block
   state: post-edit feedback unverified for `apply_patch`; the project and each hook must be
   trusted, and trusted again after regeneration.

---

### User Story 3 - GitHub Copilot agent gets the same block (Priority: P1)

As a developer using Copilot CLI or VS Code agent mode, I run `plumb plugin --host copilot`. When
the agent tries to finish with something open it is sent back with the same reason. Copilot's hook
input does not document which file an edit changed, and its stop hook has no route to the user, so
post-edit feedback and the message to the user on finishing are stated gaps.

**Independent Test**: contract tests feed Copilot's documented `agentStop` payloads into
`plumb hook copilot stop`; outputs compared byte for byte with hand-written expectations
(`{"decision":"block","reason":…}`, `{}`).

**Acceptance Scenarios**:

1. **Given** an unresolved dependent, **Then** `agentStop` output is
   `{"decision":"block","reason":<the Claude Code block reason>}`.
2. **Given** waiting on the user, or complete with caveats, **Then** stdout is `{}` (the agent
   finishes; the user message has no route: stated gap); the lock is written only when complete.
3. **Given** `plumb plugin --host copilot`, **Then** `.github/hooks/plumb.json` (owned by plumb,
   stop hook only), the `plumb` entry in `.github/mcp.json`, the skill and the `AGENTS.md` block
   are written; root `.mcp.json` is not touched.

---

### User Story 4 - Cursor agent gets the same block (Priority: P1)

As a developer using Cursor's agent, I run `plumb plugin --host cursor`. When the agent tries to
finish with something open, Cursor submits plumb's reason as the next message, so the agent
continues. Cursor's edit hook cannot send text to the agent, its tool hook documents no edited
path, and its stop hook has no route to the user: stated gaps.

**Independent Test**: contract tests for Cursor's documented `stop` payloads; outputs compared
byte for byte (`{"followup_message":…}`, `{}`).

**Acceptance Scenarios**:

1. **Given** an unresolved dependent, **When** Cursor's `stop` payload runs through
   `plumb hook cursor stop`, **Then** stdout is `{"followup_message":<the Claude Code block
   reason>}`.
2. **Given** waiting on the user, or complete with caveats, **Then** stdout is `{}`; the lock is
   written only when complete.
3. **Given** `plumb plugin --host cursor`, **Then** `.cursor/hooks.json` (version 1, plumb's stop
   entry with `loop_limit` 5), the `plumb` entry in `.cursor/mcp.json`, the skill and the
   `AGENTS.md` block are written.

---

### User Story 5 - One command sets up several hosts and keeps them in sync (Priority: P2)

As a maintainer whose team uses several hosts, I run `plumb plugin --host all` (or a list) once;
`plumb plugin --host all --check` in CI tells me when a generated host file is out of date. Shared
files are written once and no user content is lost.

**Independent Test**: golden tests for `--host all` on an empty project and on a project with
existing user files, plus `--check` after a schema change.

**Acceptance Scenarios**:

1. **Given** no `--host`, **Then** the output is byte-identical to today's `plumb plugin`.
2. **Given** `--host all`, **Then** every host's files are written, the skill once, the `AGENTS.md`
   block once (with the Codex, Copilot and Cursor lines), and the result lists every path with its
   state, as today.
3. **Given** a symbolic link on a target path, an unparseable shared file, or damaged block
   markers, **Then** nothing is written and the command exits 5 naming the path.
4. **Given** `--check` after a schema change, **Then** exit 1 naming every out-of-date path; after
   regeneration, exit 0.

---

### User Story 6 - Anyone can see what each host gets, and prove it later (Priority: P2)

As a maintainer or reviewer, I read one parity table: for each host and capability, how it is
delivered, the evidence (contract test, official source and date) and the gap if any, with Claude
Code as the reference, and for every gap the existing CI check that stands in for it. For each host
there is a documented end-to-end script marked "not yet run". The documentation says plainly that
how well non-Anthropic models act on plumb's feedback is not measured.

**Independent Test**: a test checks that every (host, capability) pair has one parity entry in the
docs, that every named contract test exists, and that every e2e script exists and is marked "not
yet run".

---

### User Story 7 - The vendor-neutral path is measured with Claude (Priority: P3)

As the product lead, I want to know what an agent keeps when it gets only the vendor-neutral parts
(skill + MCP + instructions, no hooks, the CI checks run after the session). A reduced set of the
existing agent-eval scenarios runs on branch `002-agent-eval` with Claude in that setup; the result
is reported next to the Claude Code setup. Measurement, not a gate.

**Independent Test**: the eval README documents the setup variant and the reduced set; the results
file reports per-scenario outcomes for both setups.

### Edge Cases

- **Cross-host reading of Claude Code files**: Cursor and Copilot also run hooks found in
  `.claude/settings.json` (research R3, R4). With Claude Code's hook and the host's own plumb hook
  for the same event both present, the existing behaviour would run twice (FR-013). Where the host
  has no own plumb hook for an event (post-edit on Cursor and Copilot), the Claude hook still runs
  under that host exactly as today; whether its text reaches the agent there is unverified.
- **Multi-file patches** (Codex): one entry per changed corpus file that exists after the patch;
  deleted files and old paths of moves get none, as a missing file gets none in Claude Code.
- **Edits outside the corpus**, non-markdown, excluded files: nothing to say, as in Claude Code.
- **Stop loops**: plumb blocks every time something is open, also when the host reports a
  continued stop (`stop_hook_active`, `loop_count`), as in Claude Code; the hosts' own caps
  (Copilot 8, Cursor `loop_limit` 5, Claude Code's) are stated.
- **Cursor `status: aborted` or `error`**: translated like any stop (the existing check runs and its
  result is rendered); whether Cursor submits a follow-up then is not documented (unverified).
- **Untrusted folder or hook**: Gemini, Codex and Copilot skip project hooks, MCP servers or skills
  until trusted; plumb cannot detect it; the docs and pointer blocks state it.
- **Pure-JSON stdout**: every new adapter prints exactly one JSON object; `{}` when there is
  nothing to say.
- **Existing `AGENTS.md` / `GEMINI.md`**: without plumb's block → appended; with it → only the block
  replaced; damaged markers → refused (exit 5).
- **Generated path inside the corpus** (e.g. `AGENTS.md` at a corpus root that includes `*.md`):
  refused with `plugin-in-corpus`, as 002.
- **MCP server working directory** not documented by Codex, Gemini or Copilot: the existing
  relative-root rule applies (against `CLAUDE_PROJECT_DIR` if set, else the server's working
  directory); stated as unverified (research R9).

## Requirements *(mandatory)*

Requirement numbers are new in this spec. "002/FR-0xx" etc. refer to earlier specs. Every
requirement of 001–004 stays in force except where "Changes to 001–004" says otherwise. **No
requirement adds plumb behaviour beyond translating and packaging what exists.**

### Functional Requirements

**Capabilities and parity (decision 2)**

- **FR-001**: The existing capabilities to port are:
  - **C1 post-edit feedback** to the agent: 002/003's post-edit text (findings of the edited file,
    dependents, requirements, unlinked mentions, old and new text);
  - **C2 completion check**: finishing blocked while something is open (002/FR-010) with the
    reason and options in 002/FR-011 order; never failing open; lock and snapshot written when
    complete;
  - **C3 message to the user on finishing**: the waiting-on-user message (002/FR-012) and new
    caveats, shown to the user without blocking;
  - **C4 MCP tools**: the full tool set of 002/003;
  - **C5 skill**: the generated guide as an Agent Skill (`SKILL.md`);
  - **C6 guide**: the guide's text (002/FR-048–FR-051, 003, 004 additions);
  - **C7 status, next step and version notice**: the `status` tool, the next step in every
    result, and the version notice (002/FR-046) first in every hook text and tool result.
- **FR-002**: For every host, each capability MUST have one parity entry: delivery route, evidence
  level, evidence (contract test name; official source URL and date checked) and, unless
  confirmed, the gap statement and the CI check that stands in for it. No capability is stated as
  delivered without a cited source and a contract test (decision 6).

**One hook logic, per-host adapters (decision 7)**

- **FR-003**: The existing post-edit and stop logic MUST stay the single place of every decision
  (what changed, what is affected, what is open, the outcome, whether to write the lock). Adapters
  only parse input and render output; no host-specific decision logic.
- **FR-004**: plumb MUST provide `plumb hook codex post-edit`, `plumb hook codex stop`,
  `plumb hook gemini post-edit`, `plumb hook gemini stop`, `plumb hook copilot stop` and
  `plumb hook cursor stop`. `plumb hook claude …` stays as it is (plus FR-013).
- **FR-005**: The text that reaches the agent (post-edit context, block reason) and the user
  (waiting-on-user, caveats) MUST be byte-identical to Claude Code's for the same corpus state and
  edit; only the envelope differs.
- **FR-006**: Each adapter MUST render exactly the host's documented output format (the field that
  carries context to the agent, the blocking form, the user-message field where one exists, one
  JSON object on stdout, `{}` when there is nothing to say) and exit 0, reporting errors inside the
  output as the Claude Code adapter does.
- **FR-007**: The text cap is the existing 9,000 characters with 002's truncation line, for every
  host; the generated Codex handler raises Codex's own context limit so 9,000 characters fit
  (research R7).
- **FR-008**: The version notice MUST be the first line of the delivered text as in Claude Code;
  where the outcome is otherwise silent and the host has no user-message route, it is a stated gap.
- **FR-009**: Input errors (stdin not JSON, missing documented fields) MUST be reported in the
  host's format: as context to the agent for post-edit, as a block for stop.
- **FR-010**: Edited file paths MUST come from documented payload fields only: Gemini
  `tool_input.file_path`; Codex the patch headers in `tool_input.command` (grammar from the Codex
  source, research R8). When no path can be read, there is no post-edit feedback (`{}`). Copilot
  and Cursor document no edited path, so plumb registers no post-edit hook for them and C1 is a
  stated gap there.
- **FR-011**: When one tool call edits several corpus files (a Codex patch), the post-edit context
  MUST be the existing post-edit text of each file that exists after the edit, in order of first
  appearance, joined under the one cap.
- **FR-012**: The stop adapters MUST block whenever the existing check blocks, also when the host
  reports a continued stop, as the Claude Code adapter does; host caps are stated, not overridden
  (Cursor's `loop_limit` is written as 5 explicitly).
- **FR-013** (correctness guard): When a host also runs the hooks in `.claude/settings.json`
  (Cursor, Copilot), `plumb hook claude <event>` MUST print nothing and write nothing exactly when
  the payload carries that host's documented marker (contracts/hosts/*.md) **and** that host's own
  plumb hook for the same event is present in the project; otherwise it behaves as today.
  Contract tests cover Claude payloads (act), foreign payloads with the host's own hook (silent)
  and without it (act).
- **FR-014**: Adapters MUST resolve the project directory and a relative `--root` with the existing
  rules (002/FR-029, FR-030): `--project-dir`, else `CLAUDE_PROJECT_DIR` (set by Claude Code, and by
  Gemini and Cursor for compatibility), else the working directory. Generated commands always pass
  `--root`, and pass `--project-dir` where the host offers a documented way to name the project
  directory (research R9).

**Generation (decision 8)**

- **FR-015**: `plumb plugin` MUST accept `--host <host>[,<host>…]` with `claude-code`, `codex`,
  `gemini`, `copilot`, `cursor` and `all`. Without `--host` the output MUST be byte-identical to
  today's. `--layout`, `--project` and `--out` apply to `claude-code` only (exit 2 otherwise).
- **FR-016**: For each selected host, `plumb plugin` MUST write that host's project-level files
  (contracts/hosts/*.md): hook configuration for the events of FR-004, the MCP server entry, the
  guide as a skill, an instructions pointer. It MUST NOT write user-level or global configuration.
- **FR-017**: A file needed by several selected hosts (the skill, `AGENTS.md`) MUST be written once
  with content valid for all of them. No two hosts share an MCP entry: Copilot's is in
  `.github/mcp.json`; root `.mcp.json` stays Claude Code's.
- **FR-018**: Files MUST be written with the shared atomic writer, refusing symbolic links, reading
  and checking everything before writing anything (002/FR-045c). Shared JSON files: plumb's keys
  only (002). Shared Markdown and TOML files: only inside plumb's managed block; damaged markers,
  unparseable TOML, or `mcp_servers.plumb` outside the block are refused (exit 5).
- **FR-019**: `plumb plugin --check` MUST cover every selected host's files with 002's per-path
  states and exit 1 on any mismatch.
- **FR-020**: The guide text MUST be shared; only the wording that names Claude Code's directory
  differs in the host-neutral copy (research R12). The Claude Code guide stays byte-identical.
- **FR-021**: Each pointer block MUST name the skill path and the corpus root and, per generated
  host, each gap and the conditions (trust) in one line each (decision 3: the generated config
  states the missing guarantee).
- **FR-022**: Generated hook commands MUST carry `--expect-version` and `--root` as Claude Code's
  do, with Claude Code's timeouts (30 s post-edit, 60 s stop) in each host's unit.
- **FR-023**: The `plumb plugin` result format is unchanged (002): paths with kind and state.

**Claude Code must not regress (decision 9)**

- **FR-024**: Every existing Claude Code golden, hook test and plugin output MUST stay
  byte-identical; a guard test pins them before any refactor. The existing agent-eval scenarios on
  the Claude Code setup MUST still pass (lead, branch `002-agent-eval`).

**Gaps and fallback (decision 3)**

- **FR-025**: Each gap MUST be stated in docs/hosts.md and in the generated pointer block, naming
  the capability, host (and version where relevant) and the existing CI check that stands in for
  it; never described as equivalent. Unverified routes are stated as "unverified: <reason>" with
  the e2e script that would verify them.
- **FR-026**: docs/ci.md MUST state for each existing CI check which hook guarantee it stands in for
  on a host with a gap (documentation only).
- **FR-027**: The documentation MUST state plainly that how well non-Anthropic models act on
  plumb's feedback is not measured.

**Evidence (decision 4)**

- **FR-028**: Every adapter MUST have contract tests from documented host payloads covering the
  applicable situations: post-edit content, blocking, allowing, waiting-on-user, caveat, version
  mismatch, input errors; byte-for-byte against hand-written expectations; deterministic, in CI.
- **FR-029**: `plumb plugin --host <h>` output MUST be golden-tested for every host and for `all`.
- **FR-030**: Each host MUST have a documented, runnable end-to-end script marked "not yet run"
  with the host version it targets.
- **FR-031**: The vendor-neutral Claude eval (decision 10) MUST be run and reported on
  `002-agent-eval`; not a gate.

**General**

- **FR-032**: All new outputs MUST be deterministic (Principle I): adapter output depends only on
  the payload, the corpus, the arguments and the existing environment inputs; generation only on
  schema, corpus root, hosts and plumb version.
- **FR-033**: Hosts MUST be listed in exactly one registry in the code; each host is one module
  implementing the host interface (payload parsing, output rendering, generated files, marker,
  parity entries). The accepted `--host` values, the `plumb hook <host>` names, the generated-file
  planning and the parity table MUST be derived from the registry. Verified by a structural test: a
  test-only host module added to the registry (and nowhere else) is dispatched, generates its files
  and appears in the parity table, and no host name occurs as a literal outside the registry and the
  host modules.

### Changes to 001–004

| Item | Change |
|------|--------|
| 002 contracts/cli.md | New hook commands of FR-004. |
| 002 contracts/plugin.md | New `--host`; per-host files. Default and result format unchanged. |
| 002/FR-048 (guide) | A host-neutral wording of the same guide for `.agents/skills`; the Claude Code guide unchanged. |
| docs | New docs/hosts.md; docs/ci.md gains the "stands in for" column. |

### Key Entities

- **Host module**: name, payload mapping, output rendering, marker, generated files, minimum
  versions, parity entries.
- **Parity entry**: host, capability, route, evidence level, contract tests, source URL and date,
  gap text, CI fallback.
- **Managed block**: file, begin and end marker, content.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For each of the four hosts, every capability C1–C7 has a parity entry with evidence
  or a stated gap (100%; checked by a test).
- **SC-002**: Contract tests cover every applicable FR-028 situation for each adapter command (at
  least 30 tests over the six commands and the FR-013 guard); all pass; each expected output is
  hand-written from the host's documented format.
- **SC-003**: The agent- and user-facing texts equal Claude Code's in 100% of contract tests.
- **SC-004**: 100% of existing Claude Code goldens and hook tests pass unchanged; `plumb plugin`
  without `--host` is byte-identical.
- **SC-005**: `plumb plugin --host all` on a project with existing user content changes 0 bytes
  outside plumb's keys and managed blocks, and is byte-identical across runs.
- **SC-006**: Every gap appears in docs/hosts.md and in the pointer block (100%; checked by a test).
- **SC-007**: One end-to-end script per host exists and is marked "not yet run".
- **SC-008**: The vendor-neutral Claude eval reports per-scenario outcomes for the reduced set in
  both setups.

## Assumptions

- **Binding decisions** (owner 1–5, lead 6–11, owner instruction of 2026-11-28) are fixed.
- **Host facts** are as of 2026-11-28 (research.md); every fact carries its source and date.
- **Copilot** is one host with two surfaces; the deprecated VS Code "Local" harness is not targeted;
  the cloud agent reads the same hook file and is noted, not targeted.
- **Session-start hooks** are not needed: Claude Code's setup has none; status and the next step
  reach the agent through the MCP `status` tool and every result.
- **Constitution constraints** (Principle VIII, enforced by the phase gate and review, not
  restated as requirements): no network access, no LLM, no runtime service; no new dependency is
  planned (plan.md Technical Context), and any that is added needs its one-line reason.
- **Trust** (folder, project, hook) is a per-developer step in the hosts; plumb documents it and
  does not perform it (decision 11).

### Non-goals

- Any new plumb behaviour (owner instruction): no pre-commit hook generation, no "changed since the
  lock" feedback mode, no extra stop content, no relaying of user messages through the agent, no
  new global options, no new fields in the `plumb plugin` result.
- Editing hosts' global or user-level configuration; a plumb-hosted service; cross-vendor model
  quality evals; hosts beyond the four plus Claude Code; the deprecated VS Code Local harness.
