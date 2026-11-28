# Feature Specification: plumb works with any agent host, with no loss of functionality

**Feature Branch**: `005-host-agnostic`

**Created**: 2026-11-28

**Status**: Draft

**Input**: User description: "Feature 005: plumb works with any agent host, with no loss of
functionality" — full text in the feature description handed to `/speckit-specify` (owner
decisions 1–5 and lead decisions 6–11 are binding). The host facts this spec relies on are in
[research.md](research.md) (official sources, checked 2026-11-28); the capability-by-host table is
[contracts/parity.md](contracts/parity.md).

## Overview

plumb keeps a large knowledge base consistent while an agent edits it. Its strongest guarantees
reach the agent through **hooks** that the agent's host program runs: right after an edit the
agent is told what depends on the changed text, and it cannot finish while flagged dependents are
neither updated, acknowledged nor escalated. Today plumb generates this setup (hooks, MCP server,
skill) for Claude Code only.

The owner's requirement is binding: **plumb must be agnostic of model and vendor without
sacrificing any current functionality.** Hooks, skills and MCP servers are run by the host, not by
the model, so parity is a **host-adapter problem**: one hook core, and per host an adapter that
reads the host's hook input and writes the host's hook output, plus generated project files in
that host's own formats. Where a host technically cannot deliver a guarantee, plumb says so
exactly, never calls it equivalent, and ships the strongest fallback (a git pre-commit check and
CI).

**Users**: agents working in OpenAI Codex CLI, Gemini CLI, GitHub Copilot (Copilot CLI and VS Code
agent mode) and Cursor (primary); the humans who set up those hosts for a repository and read the
stated gaps; Claude Code users, who must see no change; CI.

**Terms used in this spec** (in addition to 001's–004's):

- **Host**: a program that runs an agent and runs plumb's hooks, MCP server and skill: Claude Code
  (the reference host), Codex CLI (`codex`), Gemini CLI (`gemini`), GitHub Copilot (`copilot`;
  two surfaces, Copilot CLI and VS Code agent mode, which share one hook runtime since VS Code
  1.143, research R3) and Cursor (`cursor`).
- **Capability**: one of plumb's current guarantees as listed in FR-001 (post-edit feedback,
  completion check, user message on finishing, MCP tools, skill, guide, status / next step,
  version notice).
- **Host adapter**: the code that turns one host's hook input into the host-neutral hook request
  and the host-neutral hook result into that host's hook output. It decides nothing.
- **Hook result**: the host-neutral outcome of a post-edit or stop hook run: what to tell the
  agent, what to tell the user, whether finishing is blocked, the completion outcome, truncation
  and errors (data-model.md).
- **Delivery route**: how a host carries a piece of the hook result to its destination, e.g.
  Gemini's `hookSpecificOutput.additionalContext` appended to the tool result.
- **Evidence level** of a capability on a host: **confirmed** (an official source states it and a
  contract test checks plumb's output against that source), **unverified** (no official source,
  an unclear one, or an official source contradicted by open bug reports), **verified end to
  end** (an end-to-end script ran in the real host and passed), or **gap** (the host has no route
  for it).
- **Gap**: a capability that a host cannot deliver, or whose evidence level is unverified. A gap
  is stated, never hidden; unverified counts as a gap until an end-to-end run proves it
  (decision 6).
- **Fallback**: what plumb ships to cover a gap: the generated git pre-commit check and the CI
  checks (FR-030–FR-033).
- **Host files**: the project-level files `plumb plugin --host <host>` writes for a host: hook
  configuration, MCP entry, skill, instructions pointer.
- **Managed block**: a region of a shared text file (e.g. `AGENTS.md`, `.codex/config.toml`,
  `.git/hooks/pre-commit`) delimited by plumb's begin and end markers; plumb writes only inside
  it and never changes a byte outside it.
- **Parity table**: per host, capability → delivery route → evidence (contract test, source) →
  gap; Claude Code is the reference column (contracts/parity.md, docs).

## Clarifications

### Session 2026-11-28 (product lead)

- Q: Copilot and Cursor also run the hooks in `.claude/settings.json`; how is a double run
  prevented? → A: `plumb hook claude …` does nothing (no output, no write) only when the payload
  carries another host's documented marker **and** that host's own plumb hooks are present in the
  project; real Claude Code payloads carry no such marker, so Claude goldens are unchanged;
  contract tests cover both directions (FR-015).
- Q: What does post-edit do when no edited path can be read from documented payload fields? → A:
  It reports the impact of every corpus file changed since the last lock, with a head line saying
  so; unverified until an end-to-end run (FR-012).
- Q: Where does the pre-commit fallback live? → A: `plumb plugin --git-hook` writes a managed
  block into `.git/hooks/pre-commit`; the CI example is the shared backstop. Semantics: blocked →
  refuse; waiting on the user → allow and print the questions; complete → refuse if
  `plumb lock --check` fails, naming `plumb lock` and the files to stage; error → refuse
  (FR-030, FR-031).
- Q: Does the stop hook keep blocking when the host reports a continued stop? → A: Yes, always
  while something is open, never failing open; Cursor's `loop_limit` is written as 5 explicitly;
  the parity table states that Codex and Gemini document no cap (FR-014).
- Q: Where does Copilot's MCP entry go, given root `.mcp.json` is Claude Code's? → A:
  `.github/mcp.json`; root `.mcp.json` stays Claude Code's and byte-identical; the VS Code side is
  unverified and a gap until an end-to-end run (FR-019).
- Lead rule (binding, no loss of functionality): wherever a host's post-edit channel is
  unverified or missing (Codex `apply_patch`, Cursor edit tool, Copilot path arguments), the stop
  output for that host carries the full post-edit information (impact, requirements, mentions,
  old and new text) for every corpus file changed since the lock, so the agent still receives
  everything, delayed to the end of the turn; the parity table shows "delayed to stop" as the gap,
  never "equivalent". User-facing messages a host cannot show go where the agent will relay them,
  and the gap is stated (FR-041–FR-044).
- Lead confirmations of the draft's own choices: Copilot is one host with two surfaces (the
  deprecated VS Code Local harness is not targeted, the cloud agent is noted); no session-start
  hook; one `AGENTS.md` pointer block for Codex, Cursor and Copilot and a `GEMINI.md` block for
  Gemini; one host-neutral guide at `.agents/skills/plumb/SKILL.md` for all non-Claude hosts; one
  entry per changed corpus file of a Codex patch, in patch order; `--git-hook`; `--layout`,
  `--project`, `--out` with a non-Claude host exit 2; timeouts as Claude Code's in each host's
  unit; adapters always exit 0.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Gemini CLI agent gets the same feedback and the same block (Priority: P1) 🎯 MVP

As a developer whose agent runs in Gemini CLI, I run `plumb plugin --host gemini` once in my
repository. From then on, after the agent edits a knowledge file it sees the same impact text a
Claude Code agent sees (dependents, requirements, unlinked mentions, old and new text of what
changed), and when it tries to finish while a dependent is open it is sent back with the same
reason and the same options. When everything open is escalated, it finishes and I see the
waiting-on-you message; when nothing is open, `plumb.lock` is written.

**Why this priority**: Gemini CLI documents every route plumb needs (an after-tool hook whose
context is appended to the tool result, an after-agent hook that rejects the answer and re-prompts
with a reason, a user-only message, project MCP and skills; research R2). It proves the one-core,
many-adapters design end to end with no gap.

**Independent Test**: Contract tests feed Gemini's documented `AfterTool` and `AfterAgent`
payloads (from research R2, recorded as fixtures) into `plumb hook gemini post-edit` and
`plumb hook gemini stop` on the invoicing fixture and compare stdout byte for byte with
hand-written expectations in Gemini's documented output format; the text inside equals the text
`plumb hook claude …` produces for the same corpus state. `plumb plugin --host gemini` output is
golden-tested.

**Acceptance Scenarios**:

1. **Given** the invoicing fixture with a lock and an edit to `rules/payment-terms.md` that changes
   `#limits`, **When** Gemini's `AfterTool` payload for tool `replace` with that file runs
   through `plumb hook gemini post-edit`, **Then** stdout is one JSON object whose
   `hookSpecificOutput.additionalContext` is byte-identical to the `additionalContext` of
   `plumb hook claude post-edit` for the same change, and the exit code is 0.
2. **Given** an unresolved dependent, **When** Gemini's `AfterAgent` payload runs through
   `plumb hook gemini stop`, **Then** stdout is `{"decision":"deny","reason":<the block reason>}`
   with the reason byte-identical to the Claude Code block reason, and exit code 0.
3. **Given** every open item escalated, **Then** the output carries the waiting-on-user text in
   `systemMessage` (user-only on Gemini) and no `decision`; **Given** nothing open, **Then** the
   lock and snapshot are written and the output is empty or the caveat `systemMessage`.
4. **Given** `--expect-version` different from the running version, **Then** the version notice
   is the first line of the text that reaches the agent or the user, as in Claude Code.
5. **Given** malformed input (not JSON, no tool input, no file path), **Then** post-edit reports
   the error to the agent and stop blocks with the error, exit 0, never failing open.
6. **Given** `plumb plugin --host gemini`, **Then** `.gemini/settings.json` holds plumb's
   `AfterTool` (matcher for the edit tools) and `AfterAgent` hooks and the `plumb` MCP server,
   the skill is at the shared skill path, `GEMINI.md` has plumb's managed block pointing to the
   skill and stating Gemini's gaps (none for hooks; folder trust required), and every other byte
   of those files is kept.

---

### User Story 2 - Codex CLI agent gets the same feedback and the same block (Priority: P1)

As a developer whose agent runs in Codex CLI, I run `plumb plugin --host codex`. The agent gets
the post-edit impact after `apply_patch` edits (one entry per changed knowledge file in the patch)
and is sent back with the same reason when it tries to finish with open dependents.

**Why this priority**: Codex documents `PostToolUse` for `apply_patch` with `additionalContext`
and a `Stop` block that continues the agent with the reason (research R1), but open bug reports
say `PostToolUse` does not fire for `apply_patch` in some versions; the stated gap and the
fallback matter here.

**Independent Test**: Contract tests feed Codex's documented `PostToolUse` (`apply_patch` with
the patch in `tool_input.command`) and `Stop` payloads into `plumb hook codex post-edit|stop` and
compare byte for byte with hand-written expectations; generation is golden-tested, including the
managed block in `.codex/config.toml`.

**Acceptance Scenarios**:

1. **Given** an `apply_patch` payload whose patch updates `rules/payment-terms.md` and adds
   `rules/new.md`, **When** it runs through `plumb hook codex post-edit`, **Then**
   `hookSpecificOutput.additionalContext` holds the Claude Code post-edit text of each changed
   corpus file, in patch order of first appearance, under one cap.
2. **Given** a patch that touches only files outside the corpus, **Then** nothing is printed.
3. **Given** an unresolved dependent, **Then** `plumb hook codex stop` prints
   `{"decision":"block","reason":<the block reason followed by the post-edit digest of every
   corpus file changed since the lock>}` (FR-041), because Codex's post-edit route is unverified.
4. **Given** waiting on the user (or complete with caveats, or a non-empty digest) and
   `stop_hook_active: false`, **Then** the stop is continued once with the digest and the
   messages to relay to the user (FR-042, FR-043), also copied to `systemMessage`; **Given** the
   same state with `stop_hook_active: true`, **Then** the agent may finish (waiting on the user)
   or the lock is written (complete).
5. **Given** `plumb plugin --host codex`, **Then** `.codex/hooks.json` holds plumb's hooks (with
   `additionalContextLimit` large enough for plumb's cap), `.codex/config.toml` holds the `plumb`
   MCP server inside plumb's managed block, `AGENTS.md` holds the pointer block, and the output
   and docs state: post-edit feedback is unverified for `apply_patch` (open reports), the
   project must be trusted and each hook trusted again after it changes.

---

### User Story 3 - GitHub Copilot agent gets the same feedback and the same block (Priority: P1)

As a developer using Copilot CLI or VS Code agent mode, I run `plumb plugin --host copilot`. The
agent gets the post-edit impact appended to the edit tool's result and is sent back with the
block reason when it tries to finish with open dependents.

**Why this priority**: One hook file serves both surfaces (and the Copilot cloud agent). Copilot
has no documented route for a message to the user on finishing, so the waiting-on-user and caveat
messages are a stated gap with a fallback.

**Independent Test**: Contract tests feed Copilot's documented camelCase `postToolUse` and
`agentStop` payloads into `plumb hook copilot post-edit|stop`; outputs are compared byte for byte
with hand-written expectations in Copilot's format (top-level `additionalContext`;
`{"decision":"block","reason":…}`).

**Acceptance Scenarios**:

1. **Given** a `postToolUse` payload for tool `edit` on a knowledge file, **Then** stdout is
   `{"additionalContext":<the Claude Code post-edit text>}` within Copilot's documented 10 KB cap.
2. **Given** a `postToolUse` payload whose arguments name no file path in a documented field,
   **Then** the context is the post-edit text of every corpus file changed since the lock, with
   the FR-012 head line.
3. **Given** an unresolved dependent, **Then** `agentStop` output is
   `{"decision":"block","reason":<the block reason followed by the post-edit digest>}`.
4. **Given** waiting on the user and `stop_hook_active: false`, **Then** the stop is continued
   once with the escalated questions and the instruction to relay them to the user (Copilot has
   no user-message route: gap "relayed by the agent"); with `stop_hook_active: true` the agent
   finishes.
5. **Given** `plumb plugin --host copilot`, **Then** `.github/hooks/plumb.json` (owned by plumb),
   the `plumb` entry in `.github/mcp.json`, the shared skill and the `AGENTS.md` pointer block are
   written; root `.mcp.json` is not touched.

---

### User Story 4 - Cursor agent gets the same block, and the feedback where Cursor allows it (Priority: P1)

As a developer using Cursor's agent, I run `plumb plugin --host cursor`. When the agent tries to
finish with open dependents, Cursor submits plumb's reason as the next message, so the agent
continues. Post-edit feedback is delivered through Cursor's `postToolUse` additional context; it
is stated as unverified until an end-to-end run proves that hook fires for Cursor's edit tools.

**Why this priority**: Cursor's `afterFileEdit` hook cannot send anything to the agent, and the
documented tool hook lists no edit tool by name besides `Write` (research R4). The block works
through `followup_message`. Stating precisely what is and isn't delivered is the point.

**Independent Test**: Contract tests for `postToolUse` (tool `Write`) and `stop` payloads from
Cursor's documentation; outputs compared byte for byte with hand-written expectations
(`{"additional_context":…}`, `{"followup_message":…}`).

**Acceptance Scenarios**:

1. **Given** an unresolved dependent, **When** Cursor's `stop` payload (`status: "completed"`)
   runs through `plumb hook cursor stop`, **Then** stdout is `{"followup_message":<the block
   reason followed by the post-edit digest>}`.
2. **Given** waiting on the user, or complete with caveats or a non-empty digest, and
   `loop_count: 0`, **Then** stdout is one `followup_message` with the digest and the messages to
   relay to the user (FR-042, FR-043); with `loop_count` above 0, stdout is `{}` and the lock is
   written only when complete.
3. **Given** a `postToolUse` payload for an edit of a knowledge file, **Then** stdout is
   `{"additional_context":<the Claude Code post-edit text>}`.
4. **Given** `plumb plugin --host cursor`, **Then** `.cursor/hooks.json` (version 1), the `plumb`
   entry in `.cursor/mcp.json`, the shared skill and the `AGENTS.md` pointer block are written,
   and the generated files and docs state that post-edit feedback on Cursor is unverified.

---

### User Story 5 - A stated gap always has a fallback at commit time and in CI (Priority: P1)

As a developer on a host with a gap (or a host plumb does not know), I can install a git
pre-commit check generated by plumb that refuses a commit while the knowledge base is blocked, and
I have a documented CI job that fails the same way. The documentation and generated files never
describe the fallback as equivalent to the hook.

**Why this priority**: Owner decision 3; it is the only guarantee left where a host cannot block.

**Independent Test**: In a scratch git repository with the invoicing fixture, install the
generated pre-commit check, create an unresolved dependent, and confirm `git commit` is refused
with the completion check's reason; resolve it and confirm the commit goes through.

**Acceptance Scenarios**:

1. **Given** the pre-commit check installed and an unresolved dependent, **When** `git commit`
   runs, **Then** the commit is refused and the completion check's items and options are printed.
2. **Given** every open item escalated, **Then** the commit is allowed and the escalated questions
   are printed (as the stop hook's waiting-on-user outcome).
3. **Given** nothing open but `plumb.lock` out of date, **Then** the commit is refused with the
   instruction to run `plumb lock` and stage `plumb.lock` and `plumb.snapshot`.
4. **Given** an existing user pre-commit hook, **Then** plumb's check is added in a managed block
   and the user's content is kept byte for byte.
5. **Given** the CI documentation, **Then** it lists `plumb validate`, `plumb lock --check` and
   `plumb stale --baseline …` and states which hook guarantee each one stands in for.

---

### User Story 6 - One command sets up several hosts and keeps them in sync (Priority: P2)

As a repository maintainer whose team uses several hosts, I run `plumb plugin --host all` (or a
list) once; `plumb plugin --host all --check` in CI tells me when any generated host file is out
of date. Files shared by several hosts are written once, and no user content is lost.

**Independent Test**: Golden tests for `--host all` on an empty project and on a project with
existing user files (hooks, MCP servers, instructions), plus `--check` after a schema change.

**Acceptance Scenarios**:

1. **Given** no `--host`, **Then** the output is byte-identical to today's `plumb plugin` (Claude
   Code, the current default layout).
2. **Given** `--host all`, **Then** every host's files are written, the shared skill once, the
   `AGENTS.md` block once (listing each generated host's gaps), and the result lists every path
   with its state and host(s).
3. **Given** a symbolic link anywhere on a target path, an unparseable shared file, or a managed
   block whose markers are damaged, **Then** nothing is written and the command exits 5 naming
   the path.
4. **Given** `--check` after a schema change, **Then** exit 1 and every out-of-date path is named;
   after regeneration, exit 0.

---

### User Story 7 - Anyone can see what each host gets, and prove it later (Priority: P2)

As a maintainer or reviewer, I read one parity table: for each host and capability, how it is
delivered, the evidence (contract test name, official source and date), and the gap if any, with
Claude Code as the reference. For each host there is a documented end-to-end script marked
"not yet run"; running it later turns an "unverified" into "verified end to end" or a confirmed
gap. The documentation says plainly that how well non-Anthropic models act on plumb's feedback is
not measured.

**Independent Test**: A test checks that every (host, capability) pair has exactly one parity
entry, that every "confirmed" entry names an existing contract test, and that every e2e script
exists and is marked not yet run.

---

### User Story 8 - The vendor-neutral path is measured with Claude (Priority: P3)

As the product lead, I want to know what an agent keeps when it gets only the vendor-neutral
parts (skill + MCP + instructions, with the pre-commit check instead of hooks). A reduced set of
the existing agent-eval scenarios runs on branch `002-agent-eval` with Claude in that setup; the
result is reported next to the Claude Code baseline. It is not a gate.

**Independent Test**: The eval README documents the setup variant and the reduced scenario set;
the results file reports per-scenario outcomes for both setups.

### Edge Cases

- **Cross-host reading of Claude Code files**: Cursor and Copilot also run hooks found in
  `.claude/settings.json` (research R3, R4). With Claude Code files and their own files both
  generated, plumb's hooks would run twice per event (FR-015).
- **Multi-file edits**: a Codex `apply_patch` can add, update, delete and move several files; each
  changed corpus file gets its entry, deleted files report their dependents as removed targets,
  a move counts as the old and the new path.
- **Edits outside the corpus**, non-markdown files, excluded files: no output, as in Claude Code.
- **An edit whose file path is not in the payload** (an undocumented tool argument shape): FR-012.
- **Host caps lower than plumb's 9,000-character cap**: the text is capped to the host's limit
  with the same truncation line; the cap per host is in the adapter contract.
- **Non-ASCII text against a byte cap** (Copilot's 10 KB): the cap is applied in bytes for that
  host, cutting at whole entries.
- **Delivery continuation and real blocks**: when the first stop attempt is already blocked by
  open items, the block reason carries the digest and the relay messages, so no extra
  continuation is needed later; the one delivery continuation happens only when the check alone
  would let the agent finish (FR-042).
- **Cursor `status: aborted` or `error`**: the user stopped the agent or it failed; plumb prints
  `{}` (no follow-up), writes no lock, and the parity table states it (behaviour of
  `followup_message` for these is not documented).
- **Stop loops**: plumb blocks every time something is open, also when the host reports a
  continued stop (`stop_hook_active`, `loop_count`), as in Claude Code; the host's own loop caps
  (Copilot 8, Cursor `loop_limit` 5, Claude Code's) are stated in the parity table.
- **Untrusted folder or untrusted hook**: Gemini, Codex and Copilot skip project hooks, MCP
  servers or skills until the folder (Codex: also each hook) is trusted; plumb cannot detect this
  from inside, so the docs and the pointer block state it, and `plumb status` / CI are the
  fallback.
- **Hook output with stray text**: hosts that need pure JSON on stdout get only JSON; diagnostics
  never go to stdout.
- **Host versions older than the minimum**: the docs name the minimum per host and capability;
  plumb cannot detect the host version in every host and does not refuse to run.
- **Existing `AGENTS.md` / `GEMINI.md` without plumb's block**: the block is appended at the end;
  with the block: only the block is replaced; two begin markers or a missing end marker: refused
  (exit 5).
- **Generated path inside the corpus** (e.g. `AGENTS.md` at a corpus root that includes `*.md`):
  refused with `plugin-in-corpus`, as in 002.
- **Project directory detection** for hosts that do not set `CLAUDE_PROJECT_DIR`: FR-011.

## Requirements *(mandatory)*

Requirement numbers are new in this spec. "002/FR-0xx" etc. refer to earlier specs. Every
requirement of 001–004 stays in force except where "Changes to 001–004" says otherwise.

### Functional Requirements

**Capabilities and parity (decision 2)**

- **FR-001**: The capabilities that MUST reach every supported host with the same meaning are:
  - **C1 post-edit feedback** to the agent: the impact of the edit (findings of the edited file,
    dependents), the direct requirements of each changed item, the unlinked mentions and the old
    and new text of what changed — the text of 002/003's post-edit hook;
  - **C2 completion check**: finishing is blocked while something is open (002/FR-010), with the
    reason and the options in 002/FR-011 order; never failing open; the lock and snapshot written
    when complete;
  - **C3 message to the user on finishing**: the waiting-on-user message (002/FR-012) and the new
    caveats, shown to the user without blocking;
  - **C4 MCP tools**: the full tool set of 002/003 with identical results;
  - **C5 skill**: the generated guide as an Agent Skill (`SKILL.md`, open format);
  - **C6 guide**: the guide's text (002/FR-048–FR-051, 003, 004 additions), shared;
  - **C7 status, next step and version notice**: the `status` tool and command, the next step in
    every result, and the version-mismatch notice (002/FR-046) first in every hook text and tool
    result.
- **FR-002**: For every host, each capability MUST have one parity entry: delivery route,
  evidence level (confirmed / unverified / verified end to end / gap), evidence (contract test
  name and official source URL with the date checked) and, for anything not confirmed or
  verified end to end, the gap statement and the fallback. A capability MUST NOT be stated as
  delivered without a cited source and a contract test (decision 6).
- **FR-003**: The parity table MUST come from one source in plumb (the host definitions), from
  which the documentation table, the gap lines of the generated files and the `plumb plugin`
  result are derived, so they cannot disagree; a test checks the documentation against it.

**One hook core, many adapters (decision 7)**

- **FR-004**: The post-edit and stop logic MUST produce one host-neutral hook result; every
  decision (what changed, what is affected, what is open, the outcome, whether to write the lock)
  stays in the existing core. Adapters only parse input and render output; no host-specific
  decision logic.
- **FR-005**: plumb MUST provide `plumb hook <host> post-edit` and `plumb hook <host> stop` for
  `codex`, `gemini`, `copilot` and `cursor`; `plumb hook claude …` stays as it is.
- **FR-006**: The text that reaches the agent (post-edit context, block reason) and the user
  (waiting-on-user, caveats) MUST be byte-identical across hosts for the same corpus state and
  edit, except for the host's documented length cap (FR-008); only the envelope around it
  differs.
- **FR-007**: Each adapter MUST render exactly the host's documented output format: the field that
  carries context to the agent, the blocking form for finishing, the user-message field where one
  exists, JSON-only stdout where required, and an exit code the host treats as success (plumb's
  adapters exit 0 and report errors inside the output, so no host fails open on a plumb error).
- **FR-008**: Each adapter MUST cap its text at the host's documented limit (characters or bytes)
  minus room for the truncation line, or at plumb's 9,000 characters when the host's limit is
  higher or undocumented, cutting at whole entries with 002's truncation line; the options of a
  block are never cut.
- **FR-009**: The version-mismatch notice MUST be the first line of the text each adapter
  delivers; when the outcome is otherwise silent, it goes to the host's user-message route, or to
  the agent where the host has none, or is a stated gap where neither exists.
- **FR-010**: Input errors (stdin not JSON, missing fields, an unknown event, a payload of another
  host) MUST be reported inside the output in the host's format: as context to the agent for
  post-edit, as a block for stop (never failing open).
- **FR-011**: Each adapter MUST resolve the project directory and a relative `--root` as 002/FR-029
  does, using the host's documented project-directory source in this order: `--project-dir`, the
  host's documented environment variable (`GEMINI_PROJECT_DIR`, `CURSOR_PROJECT_DIR`, or
  `CLAUDE_PROJECT_DIR` where the host sets it for compatibility), a documented payload field
  (Cursor `workspace_roots`), else the working directory, with 002/FR-030's error text naming
  what was used. Generated commands always pass `--root`.
- **FR-012**: The edited file paths MUST be taken from the host's documented payload fields only
  (Gemini `tool_input.file_path`, Codex patch headers in `tool_input.command`, Cursor
  `tool_input` per contracts/hosts/cursor.md). When no edited path can be read from documented
  fields (Copilot `edit`/`create` arguments, Cursor's edit tool), the adapter MUST report the
  post-edit text of every corpus file changed since the last lock (in path order, under one cap),
  starting with the head line `plumb: the edited file is not named in the hook input — showing
  every file changed since the last lock.`; this route is unverified until an end-to-end run.
- **FR-013**: For a multi-file edit (Codex patch) the post-edit text MUST hold each changed corpus
  file's entry in order of first appearance in the patch, under one cap.
- **FR-014**: The stop adapters MUST block whenever the completion check blocks, also when the host
  reports a continued stop (`stop_hook_active`, `loop_count`), as the Claude Code adapter does;
  the host's own loop caps are stated, not overridden (Copilot 8, Cursor `loop_limit` written as
  5 explicitly); the parity table states that Codex and Gemini document no cap.
- **FR-015**: When a host also runs the hooks in `.claude/settings.json` (Cursor, Copilot) and its
  own plumb hooks are generated, plumb's hooks MUST NOT act twice per event (duplicate feedback,
  two lock writes): `plumb hook claude …` MUST print nothing and write nothing exactly when the
  payload carries that host's documented marker (contracts/hosts/*.md) **and** that host's own
  plumb hook configuration is present in the project. Otherwise it behaves as today. Contract
  tests cover: Claude payload (acts), foreign payload with the host's plumb hooks (silent), foreign
  payload without them (acts).

**Generation (decision 8)**

- **FR-016**: `plumb plugin` MUST accept `--host <host>[,<host>…]` with `claude-code`, `codex`,
  `gemini`, `copilot`, `cursor` and `all`. Without `--host` the output MUST be byte-identical to
  today's. `--layout`, `--project` and `--out` apply to `claude-code` only (exit 2 otherwise).
- **FR-017**: For each selected host, `plumb plugin` MUST write that host's project-level files:
  hook configuration, MCP server entry, skill, instructions pointer (contracts/hosts/*.md). It
  MUST NOT write user-level or global configuration (decision 11).
- **FR-018**: Files MUST be written with the shared atomic writer, refusing symbolic links,
  reading and checking everything before writing anything (002/FR-045c). Shared JSON files are
  edited in plumb's keys only, keeping every other byte (002). Shared TOML and text files are
  edited only inside plumb's managed block; a damaged block (missing or duplicate markers) is
  refused. Files plumb owns entirely carry a "generated; do not edit" note where the format
  allows comments.
- **FR-019**: A file needed by several selected hosts (the shared skill, `AGENTS.md`) MUST be
  written once with content valid for all of them; the result names the hosts per path. No two
  hosts share an MCP entry: Copilot's goes to `.github/mcp.json`, and the root `.mcp.json` stays
  Claude Code's and byte-identical.
- **FR-020**: `plumb plugin --check` MUST cover every selected host's files, with the per-path
  states of 002 (`match`, `missing`, `differs`) and exit 1 on any mismatch.
- **FR-021**: The guide text MUST be shared; only host-specific wording (how the project directory
  is named, where the skill lives) may differ. The Claude Code guide stays byte-identical. All
  non-Claude hosts get one host-neutral guide at the shared skill path.
- **FR-022**: Every generated pointer block MUST name the skill path, the corpus root, and per
  generated host the capabilities with a gap and their fallback, in one line each.
- **FR-023**: The generated hook commands MUST carry `--expect-version` and `--root` as Claude
  Code's do, and the timeouts in each host's unit (seconds or milliseconds) equal to Claude Code's
  (30 s post-edit, 60 s stop).
- **FR-024**: The `plumb plugin` result (text and JSON) MUST list, per host, the files with their
  states and the host's gaps; JSON changes are additive (`plumb_format` 1).

**Claude Code must not regress (decision 9)**

- **FR-025**: Every existing Claude Code golden, hook test and plugin output MUST stay
  byte-identical; a test runs the Claude Code adapter and `plumb plugin` (no `--host`) against
  the committed goldens before and after the refactor.
- **FR-026**: The existing agent-eval scenarios on the Claude Code setup MUST still pass (run by
  the lead on branch `002-agent-eval` before merge).

**Gaps and fallback (decision 3)**

- **FR-027**: A gap MUST be stated in the documentation, in the generated pointer block, and in
  the `plumb plugin` result, naming the capability, the host (and version where relevant) and the
  fallback. It MUST NOT be described as equivalent.
- **FR-028**: Unverified capabilities MUST be stated as "unverified: <reason>" with the end-to-end
  script that would verify them.
- **FR-029**: The documentation MUST state plainly that how well non-Anthropic models act on
  plumb's feedback is not measured.
- **FR-030**: `plumb plugin --git-hook` MUST write plumb's pre-commit check as a managed block in
  `.git/hooks/pre-commit` of the repository that holds the project directory (local to the
  clone, effective at once, not committed; created executable with a POSIX shell line when
  absent; the user's content kept byte for byte). The docs say each clone runs it once; CI is the
  shared backstop.
- **FR-031**: The pre-commit check MUST apply the completion check: blocked → refuse with the
  block text; waiting on the user → allow and print the questions; complete → refuse when
  `plumb.lock` is out of date (`plumb lock --check`), naming `plumb lock` and the files to stage;
  an error → refuse with the error.
- **FR-032**: The CI documentation MUST state for each CI check which hook guarantee it stands in
  for; a GitHub Actions example is provided as documentation.
- **FR-033**: The fallback MUST work for any host, including hosts plumb does not know.

**Evidence (decision 4)**

- **FR-034**: Every adapter MUST have contract tests from recorded or documented host payloads
  covering: post-edit content, blocking, allowing, waiting-on-user, caveat, version mismatch, input
  errors; outputs compared byte for byte with hand-written expectations in the host's documented
  format. They are deterministic and run in CI.
- **FR-035**: `plumb plugin --host <h>` output MUST be golden-tested for every host and for `all`.
- **FR-036**: For each host there MUST be a documented, runnable end-to-end script (a scratch
  repository, the generated files, a scripted session that edits and tries to finish, the
  expected observations) marked "not yet run" with the host version it targets.
- **FR-037**: The vendor-neutral Claude eval (decision 10) MUST be run and reported on
  `002-agent-eval`; it is not a gate.

**General**

- **FR-038**: All new behavior MUST be deterministic (Principle I): adapter output depends only on
  the payload, the corpus, the arguments and the documented environment inputs; generation only on
  the schema, the corpus root, the hosts and the plumb version.
- **FR-039**: Adding a host MUST need only one host definition (events, payload mapping, output
  rendering, files, parity entries) and its tests; no change in the core.
- **FR-040**: No network access, no LLM, no new runtime service (Principle VIII).

**Nothing lost where a channel is missing (lead rule)**

- **FR-041**: Each host definition MUST state per capability whether its route is confirmed. For a
  host whose post-edit route is not confirmed (Codex, Copilot, Cursor at the time of writing),
  every stop output that reaches the agent MUST carry the **post-edit digest**: the post-edit text
  (impact, requirements, mentions, old and new text) of every corpus file changed since the last
  lock, in path order, after the block options and items, under the host's cap with 002's
  truncation line (`Full list: plumb impact --changed <file>`).
- **FR-042**: On such a host, when the completion check would let the agent finish (complete or
  waiting on the user) and the post-edit digest is not empty, the first stop attempt of a turn
  (the host's documented continued-stop flag is false: `stop_hook_active`, `loop_count` 0) MUST be
  continued once with the digest and the instruction to review it before finishing; the next
  attempt is decided by the completion check alone. This one delivery continuation is a
  documented deviation from 002/FR-032 for these hosts only; the lock is written only when the
  check is complete on the deciding attempt.
- **FR-043**: For a host without a confirmed user-message route on finishing (Codex unverified,
  Copilot and Cursor none), the waiting-on-user message, the new caveats and a silent-outcome
  version notice MUST be delivered to the agent in the same one delivery continuation (FR-042)
  with the instruction to relay them to the user in its final message; on Codex it also goes to
  `systemMessage`.
- **FR-044**: The parity table MUST show such deliveries as gaps named "delayed to stop" (post-edit)
  and "relayed by the agent" (user message), never as equivalent; when an end-to-end run later
  confirms the direct route, the host definition changes and FR-041–FR-043 stop applying to it.

### Changes to 001–004

| Item | Change |
|------|--------|
| 002 contracts/cli.md | New `plumb hook codex|gemini|copilot|cursor post-edit|stop` (FR-005). |
| 002 contracts/plugin.md | New `--host` and `--git-hook` options; per-host files; result gains per-path hosts and per-host gaps (additive). Default unchanged. |
| 002 docs/hooks.md, docs/claude-code.md | Unchanged for Claude Code; new per-host docs and the parity table. |
| 002/FR-048 (guide) | A host-neutral guide variant for the shared skill path; the Claude Code guide unchanged. |

### Key Entities

- **Host definition**: name, surfaces, hook events used, payload mapping, output rendering, text
  cap, project-directory sources, files to write, minimum versions, parity entries.
- **Hook request**: event (post-edit or stop), edited paths, project directory, the raw payload's
  host.
- **Hook result**: agent text, user text, block flag, outcome, truncated, omitted, errors, and the
  post-edit digest and relay text for hosts with gaps (FR-041–FR-043).
- **Parity entry**: host, capability, route, evidence level, contract test, source URL and date,
  gap text, fallback.
- **Managed block**: file, begin and end marker, content.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For each of the four hosts, every capability C1–C7 has a parity entry with evidence
  or a stated gap (100%; checked by a test).
- **SC-002**: Contract tests cover all seven situations of FR-034 for each of the four hosts
  (at least 28 contract tests), all pass, and each expected output is hand-written from the
  host's documented format.
- **SC-003**: The agent-facing and user-facing texts are byte-identical to Claude Code's in 100%
  of contract tests where no cap applies.
- **SC-004**: 100% of existing Claude Code goldens and hook tests pass unchanged; `plumb plugin`
  without `--host` is byte-identical.
- **SC-005**: `plumb plugin --host all` on a project with existing user content changes 0 bytes
  outside plumb's keys and managed blocks (golden-tested), and is byte-identical across runs.
- **SC-006**: Every gap appears in the docs, the pointer block and the plugin result (100%; checked
  by a test against the parity source).
- **SC-007**: One end-to-end script per host exists and is marked "not yet run".
- **SC-008**: The vendor-neutral Claude eval reports per-scenario outcomes for the reduced set in
  both setups.
- **SC-009**: The pre-commit check refuses a commit in 100% of blocked fixture states and allows it
  in 100% of complete (with current lock) and waiting-on-user states.
- **SC-010**: On every host whose post-edit or user-message route is not confirmed, contract tests
  show that 100% of the post-edit information and of the user messages of a fixture session reach
  the agent by the end of the turn (block reason or one delivery continuation).

## Assumptions

- **Binding decisions** (owner 1–5, lead 6–11) are fixed; this spec makes them precise.
- **Host facts** are as of 2026-11-28 (research.md); hosts change fast, so every fact carries its
  source and date, and the minimum versions are those sources' versions.
- **Copilot** is one host with two surfaces (Copilot CLI, VS Code agent mode on the Copilot
  harness, default since VS Code 1.143); the deprecated VS Code "Local" harness (removal
  announced for February 2027) is not targeted. The Copilot cloud agent reads the same hook file
  and is noted, not targeted.
- **Session-start hooks** are not needed for parity: Claude Code's setup has none; status and the
  next step reach the agent through the MCP `status` tool and every result.
- **Folder and hook trust** is a per-developer action in the hosts (user-level); plumb documents it
  and does not perform it (decision 11).

### Non-goals

- Editing hosts' global or user-level configuration; a plumb-hosted service; cross-vendor model
  quality evals; hosts beyond the four plus Claude Code; the deprecated VS Code Local harness.
