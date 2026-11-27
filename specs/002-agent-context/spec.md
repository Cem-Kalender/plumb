# Feature Specification: plumb gives a maintaining agent all critical context (agent context and MCP)

**Feature Branch**: `002-agent-context`

**Created**: 2026-11-27

**Status**: Draft

**Input**: User description: "Feature 002: plumb gives a maintaining agent all critical context
(agent context and MCP)" — full text in the feature description handed to `/speckit-specify`
(escalation, change snapshot, indirect dependents, local MCP server, Claude Code plugin, gaps 1–7,
`plumb status`, eval-based acceptance).

## Overview

plumb is information logistics for a knowledge base that an AI agent maintains next to a codebase.
It must make keeping the knowledge base up to date easy for the agent, and guarantee consistency:
every declared reference resolves, and every dependent affected by a change is updated,
acknowledged with a true reason, or explicitly escalated to the user. A human must be able to see
the state of the knowledge base at a glance.

Spec 001 (`specs/001-plumb-consistency-cli/`) is built: CLI, Claude Code hooks, generated skill.
An agent eval with real Claude Code sessions (7 scenarios × 2 runs; `evals/agent/results/baseline.md`
and `evals/agent/DESIGN.md` in the eval repository) showed that agents reached the right outcome
mostly on their own initiative, not because of plumb. This feature closes the gaps the eval found:

1. Escalating to the user is impossible: the stop hook keeps blocking until the agent edits or
   acknowledges.
2. The hooks break when the agent changes directory, and errors do not say where plumb looked.
3. plumb says a dependency changed but never shows what changed.
4. Acknowledging an intermediate dependent ends propagation, so indirect dependents are missed.
5. plumb shows dependents (downstream) but never requirements (upstream).
6. The generated guide has no decision rules.
7. Smaller output problems (misleading "changed" labels, irrelevant warnings, no manual completion
   check, no caveats on acknowledgements).

It also adds a plain-language `plumb status` overview, a local MCP server (`plumb mcp`) and a
Claude Code plugin that installs hooks, guidance and MCP server in one step.

**Users**: AI coding agents maintaining the knowledge base (primary), the human user the agent
works for (decides escalated questions, reads the overview), human reviewers of pull requests, and
CI pipelines.

**Terms used in this spec** (in addition to 001's):

- **Stale pair**: a (dependent, dependency) pair that 001's staleness check reports, plus the
  passed-on pairs defined in FR-020. "Open" means its status is `unresolved` or `escalated`.
- **Escalation**: a recorded statement that a stale pair is waiting on a decision by the user,
  with the question the user must answer.
- **Snapshot**: a committed file next to `plumb.lock` holding the text of hard-reference targets
  as of the last lock.
- **Requirements (upstream)**: the hard-reference targets of an item, i.e. what the item itself
  depends on. Dependents are downstream.
- **Completion check**: the rule the stop hook applies (001 FR-032), as amended here.
- **Project directory**: the directory an agent session was started in (for Claude Code, the
  project directory it reports to hooks and MCP servers). The corpus root may be below it.

## Clarifications

### Session 2026-11-27 (product lead, after the first draft)

- Q: How far does passed-on review reach? → A: The 001/FR-015 scope: dependents of the acknowledged
  intermediate I, of I's enclosing sections and of I's file (FR-020).
- Q: Is the Claude Code plugin generic or generated? → A: Generated per repository by
  `plumb plugin [--out <dir>] [--check]`, committed, and checked like `guide --check`; the plumb
  binary stays a separate install (FR-045).
- Q: Does `plumb check` write the lock? → A: No, it is read-only; the stop hook still locks on
  "complete" (FR-034).
- Q: Must plumb flag `proc-dunning#step-2` in eval S1? → A: No; the fixture stays as is and SC-004 is
  scoped to steps with a declared hard path (Principle V). The guide gains a rule to declare a hard
  reference wherever a section states a value derived from another section (FR-050 rule 6).
- Q: How are working directory and resolved paths shown in errors, given 001's "no absolute paths"
  rule? → A: The working directory is an explicit, overridable input; paths in messages are relative
  where possible (FR-030; listed in "Changes to 001").
- Q: How are passed-on acknowledgements versioned? → A: They record the origin and its fingerprint;
  the acknowledgements file keeps its version 1 header while no entry uses a new field (FR-022,
  FR-053).
- Q: Can validation findings be escalated? → A: Yes, findings in touched files, with the same
  semantics as pairs: recorded with a question, the stop hook lets the agent finish, lock and CI
  keep failing. Keyed by (path, rule, value); expires when that finding is gone (FR-004a, FR-004b).
- Q: How does the user see the open questions when the agent finishes "waiting on the user"? →
  A: Through the agent environment's user-facing hook message, in addition to the agent's own final
  report; the plan verifies the exact Claude Code field (FR-012).
- Q: Is overlapping snapshot text acceptable? → A: Yes; the plan states the snapshot size on the
  2,000-file benchmark corpus (FR-019).

### Session 2026-11-27 (speckit-clarify)

- Q: How long does an acknowledgement's caveat stay visible to the user? → A: `plumb status` lists
  it until `ack --prune` removes the acknowledgement; the stop hook's user-facing message shows new
  caveats in both the "complete" and the "waiting on the user" outcome (FR-039, FR-010, FR-012).
- Q: Is the committed plugin enabled automatically for everyone who opens the repository? → A: Yes,
  through the committed project settings (consistent with 001's project-level-only hooks); "one
  step" means generate and commit. Documentation states that Claude Code may ask each developer to
  trust project plugins and MCP servers (FR-045a).
- Q: Does `plumb status` print the old → new text? → A: No; its text output is short (addresses,
  questions, next step, and the command that shows the texts). JSON and MCP results carry the full
  texts. Hooks are agent context and show old → new text within their cap (FR-016, FR-035).
- Q: Are MCP tool results capped? → A: The text rendering uses the same cap and truncation notice as
  the hooks; tools take a parameter to narrow the result (e.g. one address); the structured JSON is
  full unless it exceeds the client's limit, which is then stated explicitly. Never silent
  truncation (FR-042a).
- Q: What time budget applies to whole-corpus commands? → A: Under 2 s on the 2,000-file corpus for
  status, check and stale (and their MCP calls), gated by the instruction-count benchmarks like 001
  (SC-016).

### Session 2026-11-27 (plan review, product lead)

- Q: What if Claude Code does not accept a repository-local marketplace or repository-enabled
  plugins? → A: Fall back to the same generated content without the plugin wrapper: project
  `.claude/settings.json` hooks, project `.mcp.json` and `.claude/skills/plumb/SKILL.md`, still
  generated, checked and committed in one step; the spike outcome is recorded in research.md
  (FR-045b).
- Q: Do a section's requirements include those of its subsections? → A: Yes, symmetric with impact
  (FR-025).
- Q: Which address does a passed-on pair record as its dependency? → A: The address the dependent
  declares (I, an enclosing section of I, or I's file); the acknowledged intermediate is recorded
  separately as the reviewed address (FR-020).
- Q: May `plumb plugin` edit `.claude/settings.json`? → A: Yes, only the repository's project-level
  file, only plumb's keys, everything else preserved byte for byte where possible; invalid JSON and
  symbolic links are refused; atomic write; `--check` reports drift without writing (FR-045c).

### Session 2026-11-27 (analyze remediation, product lead)

- Q: How does a plugin user learn that the plumb binary is missing or does not match? → A: A missing
  binary shows the agent environment's command error and the docs name the install step; generated
  hook and MCP commands pass the expected plumb version, and plumb reports a mismatch in hook output
  and tool results, never silently (FR-046).
- Q: Is the project directory an explicit input? → A: Yes; a `--project-dir` option overrides the
  agent environment's project directory and is pinned in tests (FR-029).
- Q: What are the MCP size thresholds? → A: Text rendering capped at 9,000 characters (as the
  hooks); the serialized JSON is replaced by an explicit notice above 40,000 characters, below
  Claude Code's 50,000-character file threshold (FR-042a). *Superseded by "Session 2026-11-27
  (spike results, product lead)": the 40,000-character cap applies to the serialized
  `structuredContent`, which is cut at whole entries with an explicit truncation object.*

### Session 2026-11-27 (US6b, lead)

- Q: How are MCP argument errors reported? → A: As tool results with `isError: true` and a
  structured usage error naming the argument (MCP `2025-11-25` recommendation: the model reads
  tool results, not protocol errors); unknown methods, bad JSON and non-requests stay JSON-RPC
  errors (FR-042, contracts/mcp.md).
- Q: Which layout does `plumb plugin` write while the interactive check of a repository
  marketplace (spike T001) is open? → A: Both: the plugin directory by default (with `--project`
  also the marketplace and the settings keys that enable it), and `--layout project` for the
  FR-045b fallback; the default may change after the check (FR-045, FR-045b, docs).

### Session 2026-11-27 (spike results, product lead)

- Q: Claude Code shows the model only an MCP result's `structuredContent`, not its text `content`
  (spike T004). What goes where? → A: The structured content carries everything the agent needs:
  the JSON envelope with old → new texts, the next-step / decision guidance and, when capped, an
  explicit truncation object (truncated, omitted, full command); the 40,000-character cap and
  whole-entry cutting apply to its serialized size. The text content is still returned and says the
  same; nothing exists only there. Unknown MCP methods (e.g. `server/discover`) are answered with
  `-32601` (FR-042, FR-042a, research R1/R11).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Escalate a decision to the user (Priority: P1)

As an agent that found a stale dependent (or a finding in a file I touched) that I must not decide on alone (for example a colleague's
change that now contradicts a regulation), I record an escalation for that pair with the question
for the user, and then I can finish my turn: the stop hook lets me stop, repeats the open questions
to the user, and my own final report reaches the user. The knowledge base is still not consistent,
so `plumb lock` and the CI stale check keep failing until the user decides and the pair is updated
or acknowledged.

**Why this priority**: Without it plumb pushes agents into deciding for the user or acknowledging
dishonestly (eval S5: 11 blocks and an empty final result, or a silent revert). This breaks the
core guarantee that every affected dependent is updated, truly acknowledged or escalated.

**Independent Test**: On a fixture corpus with one unresolved stale pair, escalate it with a
question; run the completion check (manually and through recorded stop-hook input) and confirm it
allows finishing, lists the question, writes no lock; confirm `plumb lock` refuses and `plumb stale`
fails; then acknowledge the pair and confirm the escalation is gone and lock succeeds.

**Acceptance Scenarios**:

1. **Given** `proc-archiving#step-1` is unresolved-stale on `rule-retention#period`, **When** the
   agent runs `plumb escalate proc-archiving#step-1 --on rule-retention#period --question "…"`,
   **Then** one escalation entry is added to the escalations file and the pair's status becomes
   `escalated`.
2. **Given** every open pair is escalated and no touched file has findings, **When** the stop hook
   runs, **Then** it does not block, does not write the lock, and its output lists every escalated
   pair with its question; the agent's own final message is not replaced.
3. **Given** one pair is escalated and another is unresolved, **When** the stop hook runs, **Then**
   it blocks and lists only the unresolved pair, plus a note that the escalated ones wait on the
   user.
4. **Given** an escalated pair, **When** `plumb lock` runs, **Then** it refuses and lists the
   escalated pair with its question; **When** `plumb stale` runs (locally or in CI against the
   target branch's lock), **Then** it reports the pair as `escalated` and exits non-zero.
5. **Given** an escalated pair, **When** the user decides and the agent acknowledges the pair (or
   updates the dependent), **Then** the pair is no longer open; an acknowledgement removes the
   matching escalation entry in the same write.
6. **Given** an escalation entry for a dependency version, **When** the dependency changes again,
   **Then** the escalation no longer applies and the pair is `unresolved` again.
7. **Given** the escalate command is run without a question, or on a pair that is not currently
   unresolved, **Then** it is refused with an explanation and nothing is written.
8. **Given** two branches add different escalations, **When** they are union-merged, **Then** the
   file merges without conflict and `plumb escalate --normalize` restores canonical form.
9. **Given** a touched procedure with a `constraint.min` finding the agent cannot fix without a
   decision by the user, **When** the agent escalates that finding with a question, **Then** the
   completion check lets the agent finish ("waiting on the user") and lists the question, while
   `plumb validate` still reports the finding (with the question) and fails and `plumb lock` still
   refuses.
10. **Given** an escalated finding, **When** the finding disappears (fixed, or its value changed),
    **Then** the escalation no longer applies; a new finding with a different value is not covered.

---

### User Story 2 - See what changed: old and new text (Priority: P1)

As an agent reviewing a stale dependent, I see the old text (as of the last lock) and the new text
of the changed dependency directly in plumb's output (stale, hooks, status, MCP), so I can decide
how to update the dependent without running git or guessing.

**Why this priority**: Every editing decision depends on knowing what changed; in the eval every
run fetched the diff with `git show` on its own (S4, S5), which plumb must not require.

**Independent Test**: Lock a fixture corpus, change the text of a section with hard dependents, and
confirm `plumb stale` shows, per stale pair, the dependency's locked text and current text; confirm
the snapshot file is regenerated byte-identically and `plumb lock --check` detects a hand-edited
snapshot.

**Acceptance Scenarios**:

1. **Given** a locked corpus where `proc-dunning#step-2` requires `rule-late-interest#rate`, **When**
   the rate changes from 8% to 10% and stale runs, **Then** the entry shows the rate section's old
   text (with "8%") and new text (with "10%").
2. **Given** the same change, **When** the post-edit hook or the stop hook reports the pair, **Then**
   it includes the same old → new text (subject to the output cap of 001, with the truncation
   notice).
3. **Given** a dependency deleted since the lock, **When** stale runs, **Then** the old text is
   shown and the new text is reported as deleted.
4. **Given** `plumb lock` runs twice on the same corpus, **Then** the snapshot file is
   byte-identical both times; **Given** a snapshot edited by hand, **When** `plumb lock --check`
   runs, **Then** it fails.
5. **Given** a corpus locked by plumb 001 (no snapshot file), **When** stale runs, **Then** the
   staleness result is unchanged, and each entry states that the old text is unavailable because
   no snapshot exists, with the fix (`plumb lock` after the current changes are resolved).
6. **Given** CI runs stale against the target branch's lock, **When** the target branch's snapshot
   is supplied next to that lock, **Then** the old text comes from the target branch's snapshot.

---

### User Story 3 - Indirect dependents are not lost (Priority: P1)

As an agent that acknowledged an intermediate dependent (its own text still holds), I am told to
review the intermediate's own hard dependents, because their content may derive from the original
change. They stay open until updated, acknowledged or escalated.

**Why this priority**: In eval S1 the dunning step whose day number became wrong was never flagged,
because acknowledging `rule-reminders#first-reminder` ended propagation. Missing a wrong dependent
is exactly the failure plumb exists to prevent.

**Independent Test**: On a fixture A → B → C (C requires B, B requires A, hard), change A,
acknowledge B on A, and confirm C becomes stale on B with the reason "reviewed because its
dependency A changed" and A's old → new text; acknowledge C and confirm it passes on to C's
dependents; change A again and confirm the passed-on acknowledgement no longer applies.

**Acceptance Scenarios**:

1. **Given** S1's corpus with `rule-payment-terms#standard-term` changed from 30 to 45 days and
   `rule-reminders#first-reminder` acknowledged on it, **When** stale runs, **Then**
   `proc-dunning#step-1` is reported as stale on `rule-reminders#first-reminder`, marked as passed
   on from `rule-payment-terms#standard-term`, with that section's old → new text.
2. **Given** the intermediate is updated instead of acknowledged, **Then** its dependents are stale
   on it by 001's normal rule (its fingerprint changed), not as passed on.
3. **Given** the intermediate is escalated, **Then** nothing is passed on until it is resolved.
4. **Given** a passed-on pair was acknowledged, **When** the originating dependency changes again,
   **Then** the passed-on acknowledgement no longer applies.
5. **Given** acknowledgements pass review around a cycle that the schema allows, **Then** each
   passed-on pair is reported once and the computation terminates.
6. **Given** `plumb lock` succeeds after all pairs are resolved, **Then** no passed-on pair remains
   (the new baseline contains the changed text).

---

### User Story 4 - See what an item requires (upstream) (Priority: P1)

As an agent about to change a section, or reviewing a changed dependency, I see what that item
itself requires (its hard-reference targets, including those of its enclosing sections and file),
with the current text of each direct requirement, so a conflict with a regulation is visible from
plumb's output instead of from grep.

**Why this priority**: Both regulation conflicts in the eval (S3, S5) were found only by grep and
reading files. Checking requirements before a change is the main way an agent avoids writing
something that contradicts a rule it must follow.

**Independent Test**: On the example corpus, query the requirements of
`rule-payment-terms#standard-term` and confirm `reg-late-payment-act#article-3` is listed as a
direct requirement with its text; confirm that a stale entry for a changed dependency lists the
dependency's own requirements.

**Acceptance Scenarios**:

1. **Given** `rule-payment-terms#standard-term` requires `reg-late-payment-act#article-3`, **When**
   the agent asks for the requirements of `rule-payment-terms#standard-term`, **Then** the article is
   listed at distance 1 with its current text, and transitive requirements are listed by distance
   and address like impact (001 FR-017).
2. **Given** `rule-retention#period` changed and `proc-archiving#step-1` is stale on it, **When**
   stale, status, the stop hook or the corresponding MCP tool reports that pair, **Then** it also
   lists the direct requirements of `rule-retention#period` (here `reg-record-retention#article-2`)
   with their current text.
3. **Given** the post-edit hook reports an edit to a section, **Then** it lists that section's
   direct requirements with their text after the dependents.
4. **Given** soft references are requested, **Then** direct soft targets are listed separately and
   marked soft, and are not followed further.

---

### User Story 5 - Hooks and errors that work wherever the agent is (Priority: P1)

As an agent, the hooks deliver plumb's context after every corpus edit and enforce completion
correctly no matter which directory my shell is in, the guide tells me where the corpus root is,
and every error that involves a path tells me my working directory and the path plumb resolved.

**Why this priority**: In the eval the post-edit hook returned only errors in nearly every editing
run, the stop hook blocked falsely, and the hook diagnosis replaced the agent's final report. All
other context in this feature is worthless if it is not delivered.

**Independent Test**: Run the hook entry points with recorded hook input whose working directory
is the project directory, the corpus root and a directory below it, and confirm identical results;
run commands from outside any corpus and confirm the error names the working directory, the
searched path and the fix.

**Acceptance Scenarios**:

1. **Given** hooks configured with a corpus root relative to the project directory (for example
   `kb`), **When** the agent's working directory is `kb/` or `kb/rules/` and it edits a corpus file,
   **Then** the post-edit hook reports that edit's impact, not an error.
2. **Given** the same configuration, **When** the stop hook runs from any working directory inside
   the project, **Then** it checks the same corpus and reaches the same decision.
3. **Given** no `plumb.toml` is found, **When** any command or hook runs, **Then** the error states
   the working directory, every directory searched or the root path as resolved, and how to fix it
   (run from the corpus root, or pass the root).
4. **Given** a generated guide, **Then** it names the corpus root as a path relative to the project
   directory.
5. **Given** the stop hook passes, **Then** it prints nothing that replaces the agent's final
   message; **Given** it allows finishing with escalations, **Then** its message to the user is
   delivered in addition to the agent's final message, never instead of it.

---

### User Story 6 - Local MCP server and one-step install (Priority: P2)

As an agent in Claude Code, I have plumb's operations available as typed MCP tools whose
descriptions tell me which tool to call and whose parameters list the schema's document and
reference types with their descriptions. As a developer, I install hooks, guidance and MCP server
for my repository in one step through a Claude Code plugin; the plain CLI keeps working for CI and
other agents.

**Why this priority**: Typed tools make investigation and action easier and less error-prone than
composing shell commands (permission denials and retries cost turns in the eval), and one-step
installation removes the configuration errors that broke the hooks. It is P2 because the hooks and
CLI already reach the agent; MCP improves how well it uses them.

**Independent Test**: Start `plumb mcp` with a recorded client session over stdio; list the tools
and compare their descriptions and parameter schemas to golden files derived from the example
schema; call each tool on a fixture corpus and compare the results to the CLI's JSON output for the
same operation. Install the plugin in a fresh fixture repository and confirm the hooks, guidance
and MCP server are active with no other configuration step.

**Acceptance Scenarios**:

1. **Given** a corpus with the example schema, **When** a client lists the MCP tools, **Then** every
   tool in FR-040 is present, each with a description of when to use it, and parameters that take
   a document type or reference type are restricted to the schema's values, each with its schema
   description (and class for reference types).
2. **Given** a tool call and the equivalent CLI command with `--format json`, **Then** the tool's
   structured result equals the CLI's JSON result.
3. **Given** the schema changes while the server runs, **When** the next tool call runs, **Then** it
   uses the new schema and the server tells the client that the tool list changed.
4. **Given** a fresh repository with a corpus at `kb/` and the plugin generated by `plumb plugin`
   and committed, **When** the developer installs the plugin (one step), **Then** the post-edit hook, the stop hook, the schema-derived guidance and the MCP
   server are active for the next session.
5. **Given** the schema changed after the plugin was generated, **When** `plumb plugin --check`
   runs, **Then** it fails and reports that the plugin is out of date.
6. **Given** the server is not running, **Then** nothing about the CLI, hooks or CI changes:
   nothing depends on a running service.

---

### User Story 7 - Guide with decision rules (Priority: P2)

As an agent, the generated guide tells me not just the syntax but when to act and when to ask:
check an item's requirements before changing it; ask the user when a change contradicts a
requirement, when a dependency change itself looks wrong, or before reverting someone else's
change; escalate instead of acknowledging when I would be deciding for the user; and which
reference types to use when my text derives from the target (hard) versus merely mentions it
(soft).

**Why this priority**: In the eval the right escalations happened only by the agent's own judgment
(S3, S5) and a new procedure was linked only as see-also (S6 rep0). Rules in the guide make this
reliable, but agents can still act correctly from command output alone.

**Independent Test**: Generate the guide from the example schema and compare it to a golden file;
change a reference type's class or description and confirm the reference-choice rule changes
accordingly; confirm `guide --check` detects outdated guidance.

**Acceptance Scenarios**:

1. **Given** the example schema, **When** the guide is generated, **Then** it contains the decision
   rules of FR-050, with the hard and soft reference types listed from the schema with their
   descriptions.
2. **Given** a schema with no hard reference types, **Then** the rules about requirements and
   passed-on review are still present but name no type, and nothing refers to a type the schema
   does not define.
3. **Given** unchanged inputs, **Then** the guide is byte-identical across runs.

---

### User Story 8 - Status at a glance and a manual completion check (Priority: P2)

As a human (or an agent starting a session), I run `plumb status` and get a short plain-language
overview: what changed since the last lock, what needs review, what is escalated with its
question, which acknowledgements carry a caveat, which touched files have findings, and the one
next step. As anyone, I run `plumb check` to apply exactly the stop hook's rule by hand, without
hook input.

**Why this priority**: The human must be able to see the state of the knowledge sources at a
glance; the stop hook's rule could not be reproduced by hand in the eval.

**Independent Test**: On fixture corpora in each state (clean, changed with unresolved pairs,
only escalations left, findings in touched files, no lock) compare `plumb status` and `plumb check`
text and JSON output to golden files, and confirm `plumb check` and the stop hook reach the same
decision on every fixture.

**Acceptance Scenarios**:

1. **Given** a corpus with one changed section, two unresolved pairs and one escalated pair,
   **When** status runs, **Then** it lists the changed section, the two pairs, the escalated pair
   with its question, and the next step "review the 2 unresolved dependents".
2. **Given** only escalated pairs are open, **Then** the next step says the knowledge base is
   waiting on the user and repeats the questions.
3. **Given** nothing is open but the lock is out of date, **Then** the next step is `plumb lock`.
4. **Given** the same corpus, **When** `plumb check` and the stop hook run, **Then** they reach the
   same decision and list the same items; `plumb check` writes nothing.

---

### User Story 9 - Smaller output fixes (Priority: P3)

As an agent, plumb's output does not mislead me: impact without an edit does not call anything
"changed"; impact on a new document does not warn about findings that cannot affect the result;
and when I acknowledge a dependent that is unaffected by this change but questionable for another
reason, I can attach a caveat that reaches the user.

**Why this priority**: These caused confusion and wasted turns in the eval but no wrong outcomes.

**Independent Test**: Golden tests for impact before any edit, impact after `plumb new`, and an
acknowledgement with a caveat shown by status and the completion check.

**Acceptance Scenarios**:

1. **Given** no edit, **When** impact runs on `rule-payment-terms`, **Then** its output describes
   the dependents as "what to review if this changes" and does not label any section "changed".
2. **Given** a procedure just created with `plumb new` (so it has no `requires` reference yet),
   **When** impact runs on it, **Then** it reports no dependents and no warning about the
   procedure's own unmet cardinality constraint.
3. **Given** `plumb ack B --on C#limits --reason "…" --caveat "…"`, **Then** the acknowledgement
   applies as usual, and status and the completion check list the caveat for the user.

---

### Edge Cases

- **Escalation vs acknowledgement on the same pair and version**: an acknowledgement wins and
  removes the escalation entry when it is written; if both exist (for example after a merge), the
  pair is `acknowledged` and the leftover escalation is inert: not a finding, mentioned by status,
  removed by `plumb escalate --prune` (FR-013).
- **Escalating a passed-on pair**: allowed; the escalation records the origin like an
  acknowledgement does (FR-022).
- **Escalated finding in a file that is moved**: the finding's key includes its path, so after a
  move the escalation no longer applies and the finding blocks again until re-escalated or fixed.
- **Finding in an untouched file**: it never blocks the completion check, so escalating it is
  refused; CI's `plumb validate` still reports it.
- **The task itself conflicts with a requirement (eval S3)**: no stale pair exists before the edit;
  the agent asks the user before editing and the stop hook passes because nothing is open.
- **Snapshot vs baseline mismatch**: if a snapshot entry's fingerprint differs from the baseline
  lock's fingerprint for that address (for example a snapshot from another branch), the old text is
  reported as unavailable with the reason; wrong text is never shown.
- **Snapshot merge conflict**: resolved like the lock: take either side and re-run `plumb lock`.
- **Large sections**: a file-level hard target stores the whole file in the snapshot, and nested
  targets store overlapping text; output caps of 001 still apply to hook output.
- **Passed-on review with several origins**: an intermediate acknowledged against two changed
  dependencies passes on one pair per origin.
- **Cycles in passed-on review**: each (dependent, intermediate, origin) is reported once; the
  computation terminates.
- **Rename**: `plumb rename-id` rewrites escalations and snapshot entries like acknowledgements and
  lock entries, in the same single step.
- **No lock yet**: status says so and names `plumb lock` as the first step; escalate refuses (no
  pair can be stale without a baseline).
- **Hook input without a usable project directory**: the hook falls back to its process working
  directory and says so in any error.
- **Several `plumb.toml` files in one project** (several corpora): out of scope for automatic
  discovery; each needs its own root configuration (see FR-033).
- **MCP client sends a call for a removed document or reference type** after a schema change: the
  call is refused with the same finding and suggestion the CLI gives.

## Requirements *(mandatory)*

Requirement numbers are new in this spec. "001/FR-0xx" refers to spec 001. Every requirement of
001 stays in force except where the section "Changes to 001" below says otherwise.

### Functional Requirements

**Escalation (gap 1)**

An escalation records that an open item waits on a decision by the user. Two kinds of item can be
escalated: a stale pair, and a validation finding in a touched file (001/FR-024). Both kinds share
the escalations file, the completion-check semantics and the "keep failing until the user decides"
rule.

- **FR-001**: plumb MUST provide `plumb escalate <dependent> --on <dependency> --question <text>`,
  which records that the stale pair waits on the user. The question MUST be non-empty (whitespace
  only counts as empty).
- **FR-002**: Escalating a pair MUST be refused, writing nothing, when the pair is not currently
  `unresolved` (including when no baseline exists, when it is acknowledged, updated or already
  escalated for the same version), or when the dependency was deleted. Refusals use stable codes,
  like 001's `ack`.
- **FR-003**: A pair escalation MUST record the dependency's current fingerprint (and, for a
  passed-on pair, the origin and its fingerprint, FR-022) and MUST stop applying as soon as either
  changes.
- **FR-004**: A pair's status MUST be determined in this order: `updated` (001 rule), then
  `acknowledged`, then `escalated`, then `unresolved`. `escalated` is a new status value.
- **FR-004a**: plumb MUST also let a validation finding in a touched file be escalated, with a form
  of `plumb escalate` that names the finding by its path, rule code and offending value and takes a
  non-empty question. A finding escalation is keyed by (path, rule, value); it covers every current
  finding with that key (for example the same value on several lines) and stops applying as soon as
  no finding with that key exists. Escalating is refused, writing nothing, when no finding with that
  key exists, when the finding is in an untouched file (it does not block anything), or when it is
  already escalated.
- **FR-004b**: An escalated finding remains a finding: `plumb validate` still reports it, with its
  question, and still fails (001 exit codes); `plumb lock` still refuses because of it (001/FR-024).
  Only the completion check treats it as waiting on the user (FR-010).
- **FR-005**: Escalations MUST be stored in one committed escalations file at the corpus root, next
  to `plumb.lock` and `plumb.acks`, with the same properties as the acknowledgements file (001
  FR-029): one readable line per entry, sorted, deterministic, canonical on every write, union-
  mergeable, never written through a symbolic link, never containing user names, timestamps or
  absolute paths. A pair entry holds the dependent, the dependency, the dependency fingerprint, the
  origin fields when passed on, and the question; a finding entry holds the path, rule, value and
  question.
- **FR-006**: plumb MUST provide `plumb escalate --normalize` (restore canonical form after a union
  merge; refuse while two entries for the same key differ) and `plumb escalate --prune` (remove
  exactly the entries that no longer apply: pair entries against the current lock, finding entries
  whose finding no longer exists; never change a staleness or validation result; main branch only,
  like `ack --prune`).
- **FR-007**: Writing an acknowledgement for a pair MUST remove the escalation entry for the same
  pair and version in the same operation.
- **FR-008**: `plumb stale` MUST report escalated pairs with their question and MUST fail while any
  pair is `unresolved` or `escalated`. Exit code: 1 if any pair is unresolved; otherwise the new
  exit code 6 ("waiting on the user") if any pair is escalated; otherwise as in 001.
- **FR-009**: `plumb lock` MUST refuse while any pair is `unresolved` or `escalated` or any finding
  in a touched file exists (escalated or not), listing each escalated item with its question (in
  addition to 001/FR-024's conditions).
- **FR-010**: The completion check (stop hook and `plumb check`) MUST have exactly three outcomes.
  "Open items" are unresolved pairs, escalated pairs, and findings in touched files (escalated or
  not):
  - **complete**: no open item → the stop hook runs lock (001/FR-025a) and lets the agent finish;
    `plumb check` exits 0 and writes nothing.
  - **waiting on the user**: at least one open item, and every open item is escalated → the agent
    may finish; no lock is written; the output lists every escalated item with its question (and
    the caveats, FR-039); `plumb check` exits 6.
  - **blocked**: any unresolved pair or any non-escalated finding in a touched file → the stop hook
    blocks and lists those items (escalated items are mentioned as waiting on the user, not as work
    to do); `plumb check` exits 1.
  Errors behave as in 001/FR-032 (never fail open).
- **FR-011**: A blocking stop-hook reason MUST present the agent's options in this order. For a
  pair: update the dependent; acknowledge it only if it still holds, with a true reason; escalate
  it with the exact `plumb escalate … --question "…"` command when the decision belongs to the
  user. For a finding: fix it; or escalate it with the exact command when only the user can decide.
  It MUST NOT offer an option the hook cannot recognize (001's "report to the user" option is
  replaced by escalation).
- **FR-012**: When the stop hook lets the agent finish in the "waiting on the user" outcome, it MUST
  make the escalated items and their questions visible to the user through the agent environment's
  user-facing hook message (for Claude Code, the hook output field shown to the user; the plan
  verifies the exact field against current Claude Code documentation), in addition to the agent's
  own final message, and MUST NOT replace or suppress the agent's final message. In both finishing
  outcomes ("complete" and "waiting on the user") the same user-facing message MUST also list the
  caveats of acknowledgements added since the baseline lock (FR-039). Apart from that message, the
  hook MUST print nothing the agent environment would show instead of the agent's final message.
- **FR-013**: Validation MUST report escalations-file problems like acknowledgements-file problems:
  not canonical, conflicting entries, malformed entries (new rule codes, added per 001's contract).
  An escalation that no longer applies (outdated fingerprints, a pair updated or acknowledged, a
  finding that is gone) is not a finding; `plumb status` mentions such inert entries and names
  `plumb escalate --prune` as their cleanup.

**Old and new text (gap 3)**

- **FR-014**: `plumb lock` MUST write a snapshot file next to `plumb.lock` holding, for every address
  that is the target of at least one hard reference in the locked graph, the text of that file or
  section as of the lock, together with the fingerprint recorded for it in the lock. The text is
  the section's source text (from its heading to the end of the section, including subsections) or
  the whole file's source text, after the normalization 001 applies before parsing (`\r\n` → `\n`,
  leading BOM removed).
- **FR-015**: The snapshot MUST be deterministic, sorted by address, readable in a diff (one entry
  per address; entries for unchanged text are byte-identical across locks) and contain no
  timestamps, user names or absolute paths. It is written only by `plumb lock` and `plumb rename-id`.
  `plumb lock --check` MUST fail when the committed snapshot differs from what lock would write.
  Merge conflicts are resolved by taking either side and re-running `plumb lock`.
- **FR-016**: For every stale pair, `plumb stale`, `plumb status`, `plumb check`, both hooks and the
  MCP tools MUST provide the dependency's old text (from the baseline's snapshot) and new text
  (current corpus). JSON output and MCP structured results carry both texts in full. The text
  output of `stale` and `check`, and the hooks (which are agent context), show a deterministic
  line-level comparison (removed and added lines with their surrounding lines), subject to 001's
  caps and truncation notice. The text output of `plumb status` shows no texts, only the command
  that shows them (FR-035). A deleted dependency shows the old text and states
  that the dependency was deleted.
- **FR-017**: With an explicit baseline lock (001's `--baseline`), the old text MUST come from a
  snapshot supplied with that baseline (by default the snapshot file next to the given lock file;
  an explicit snapshot path MAY be given). plumb never calls git.
- **FR-018**: When the old text cannot be provided — no snapshot, no entry for the address, or the
  entry's fingerprint differs from the baseline lock's — the output MUST say so with the reason and
  the fix. This never changes a staleness result or an exit code, and plumb never shows text that
  does not match the baseline fingerprint. The one exception is a malformed snapshot file: it is
  an input error (exit 5) for `plumb stale` only; every other command reports its old texts as
  unavailable (`malformed`) with unchanged exit codes, and `plumb lock` rewrites the file.
- **FR-019**: Snapshot handling MUST stay within 001's performance budget: the single changed-file
  check (post-edit hook) completes in under 200 ms including snapshot reading, on reference
  hardware. Overlapping text in the snapshot (nested targets, whole files) is acceptable; the plan
  MUST state the snapshot's size on the 2,000-file benchmark corpus.

**Indirect dependents (gap 4)**

- **FR-020**: When a pair (I, D) is `acknowledged` (I reviewed against a changed dependency D), the
  review MUST be passed on: every hard dependent X of I — a source of a hard reference whose target
  is I, a section enclosing I, or I's file (the same scope as 001/FR-015) — forms a passed-on stale
  pair with origin D. The pair's dependency is the address X declares (I, the enclosing section or
  the file); I is recorded as the pair's reviewed address. A passed-on pair is reported with the reason "reviewed because its
  dependency D changed" and with D's old → new text (FR-016); I's own text is unchanged.
- **FR-021**: A passed-on pair has the same statuses and resolutions as any stale pair: updated,
  acknowledged, escalated or unresolved (FR-004). Acknowledging a passed-on pair passes review on
  again, with the same origin D. An escalated or unresolved pair passes nothing on. An updated
  intermediate passes nothing on by this rule; its dependents become stale by 001's normal rule
  because its fingerprint changed.
- **FR-022**: An acknowledgement or escalation of a passed-on pair MUST record the origin address
  and the origin's fingerprint in addition to 001's fields, and MUST apply only while both the
  intermediate's fingerprint and the origin's fingerprint are unchanged. (Without the origin, an
  acknowledgement of an unchanged intermediate would apply to every future change.)
- **FR-023**: Each passed-on pair (dependent, intermediate, origin) MUST be reported once, also when
  reached along several paths or around an allowed cycle; the computation MUST terminate and take
  time linear in the size of the graph per origin. A dependent with several origins gets one pair
  per origin. No passed-on pair is created for a (dependent, dependency) that is already directly
  stale, because the direct pair already requires review.
- **FR-024**: Passed-on pairs exist only relative to the baseline lock: once `plumb lock` succeeds,
  none remain. `ack --prune` and `escalate --prune` treat origin fields like the dependency
  fingerprint.

**Requirements view (gap 5)**

- **FR-025**: plumb MUST provide a requirements (upstream) query for a file ID, file path or section
  address: the hard-reference targets of the item, its subsections, its enclosing sections and its
  file (direct, distance 1; for a file: the file and all its sections, symmetric with impact), and their requirements transitively, ordered like impact (001/FR-017: distance, then
  address in byte order), each entry listing the references that reached it. Cycles are handled
  and reported as in 001/FR-018.
- **FR-026**: Each direct requirement MUST carry its current text in JSON output; text output shows
  it (subject to caps). Soft targets are listed only on request, separately, marked soft and not
  followed further.
- **FR-027**: Every stale pair reported by stale, status, check, the hooks and the MCP tools MUST
  include the direct requirements of the changed dependency (for a passed-on pair: of the origin)
  with their current text.
- **FR-028**: The post-edit hook MUST include the direct requirements of each changed item of the
  edited file, with their text, after the dependents.

**Hook robustness and errors (gap 2)**

- **FR-029**: The hook entry points MUST resolve a relative corpus root against the project
  directory reported by the agent environment, not against the process working directory, so the
  same configuration works whatever directory the agent's shell is in. If no project directory is
  reported, they use the working directory and say so in any error. A `--project-dir` option
  overrides the reported project directory (explicit input, pinned in tests; Principle I).
- **FR-030**: Every error that involves locating the corpus or a path (no `plumb.toml` found, a root
  that does not exist, a file outside the corpus root, a path that cannot be read) MUST state the
  working directory, the path as given, the path as resolved, and a concrete fix. This applies to
  every command, the hooks and the MCP server. Paths in messages are relative (to the working
  directory or the corpus root) where possible; the working directory itself is shown as given by
  the environment. The working directory MUST be an explicit, overridable input so tests can pin it
  (Principle I).
- **FR-031**: The generated guide MUST name the corpus root as a path relative to the project
  directory (the directory that contains the guide's `.claude` directory, or the guide file's
  directory when it is written elsewhere) and say from which directories plumb commands work.
- **FR-032**: The stop hook MUST NOT block when the completion check's outcome is "complete" or
  "waiting on the user". A block MUST always name at least one unresolved pair, one finding in a
  touched file, or one error with its resolved paths (FR-030).
- **FR-033**: plumb MUST document how hooks, plugin and MCP server find the corpus root when it is
  not the project directory, and the documented example configuration MUST work from any working
  directory inside the project.

**Manual completion check and status (gap 7, status)**

- **FR-034**: plumb MUST provide `plumb check`, which applies exactly the completion check (FR-010)
  without hook input, prints the same items as the stop hook, writes nothing, and exits 0
  (complete), 6 (waiting on the user) or 1 (blocked); errors use 001's exit codes.
- **FR-035**: plumb MUST provide `plumb status`, a plain-language overview with these parts in this
  order: baseline (locked or no lock yet); what changed since the baseline (changed addresses);
  what needs review (unresolved pairs, passed-on pairs marked as such); what is escalated (pairs
  and questions); acknowledgements that carry a caveat; findings in touched files (count, and the
  command that lists them); the next step. The text output stays short: addresses, questions,
  caveats, counts, the next step and the commands that show details (old → new texts, findings);
  it never prints section texts. The JSON output carries the full texts (FR-016).
- **FR-036**: The next step MUST be chosen by a fixed, documented rule from plumb's states only, in
  this priority: fix the input or schema error; fix findings in touched files; review the
  unresolved pairs; wait on the user (repeating the questions); run `plumb lock` (nothing open but
  the lock is out of date); nothing to do. Status exits 0 whenever it could compute the overview
  (the state is in the output), and with 001's codes 3 and 5 on schema and input errors; no lock is
  a state, not an error.

**Smaller output fixes (gap 7)**

- **FR-037**: Impact without `--changed` MUST NOT describe any item as changed: its text output
  presents the target and its enclosing sections and file as the queried items and the dependents
  as what to review if they change. With `--changed`, only items whose fingerprint differs from the
  baseline (or that it lacks) are called changed.
- **FR-038**: Impact's warning about validation findings MUST count only findings that remove a
  node or reference from the graph (and therefore can hide dependents). Findings that leave the
  graph intact — such as a cardinality constraint the target itself does not meet yet — MUST NOT
  trigger that warning.
- **FR-039**: `plumb ack` MUST accept an optional caveat (non-empty when given), stored with the
  acknowledgement. A caveat does not change any status. `plumb status` (FR-035) and the status MCP
  tool list every caveat until `plumb ack --prune` removes its acknowledgement; the stop hook's
  user-facing message lists the caveats of acknowledgements added since the baseline lock, in both
  finishing outcomes (FR-012).

**MCP server (decided: must-have)**

- **FR-040**: plumb MUST provide `plumb mcp`, a Model Context Protocol server over stdio, started by
  the client per session, in the same single binary, with no network access and no process that
  outlives the client session. It MUST expose these tools: status, check, validate, impact (with
  `changed` and `soft` options), requirements, stale, ack, escalate, new, link, rename-id and lock.
  MCP tool names use underscores (`rename_id`).
  Maintenance operations (`ack --prune`, `ack --normalize`, `escalate --prune`, `escalate
  --normalize`), `guide`, `graph` and the hook adapters stay CLI-only.
- **FR-041**: Each tool MUST have an input schema and a description that says what the tool does
  and when to use it (for example: "before changing an item, call requirements"; "after editing,
  call check"). Parameters that take a document type or reference type MUST be restricted to the
  schema's values, each with its schema description, and reference types with their class. Tool
  descriptions are generated from the schema plus fixed text about plumb's own operations and
  states (Principle II); they are deterministic and golden-tested.
- **FR-042**: Each tool result MUST carry the same JSON result as the equivalent CLI command with
  `--format json` (same envelope, format version and fields) as its structured content, plus a text
  rendering: the CLI's text output for the entries it keeps, followed by the truncation notice (when
entries were left out) and the next-step line. The structured content MUST carry everything the
  agent needs (agent environments may show the model only the structured content): the envelope
  with the old → new texts, the next-step / decision guidance, and, when capped, an explicit
  truncation statement (truncated, entries omitted, the command that returns everything). The text
  rendering says the same in text; nothing may exist only in the text rendering. Write tools write
  exactly what the CLI command writes.
- **FR-042a**: MCP tool results MUST never be truncated silently. The text rendering uses the same
  cap and truncation notice as the hooks (001 hook contract). Tools that can return long lists or
  texts (status, check, validate, impact, requirements, stale) MUST accept a parameter that narrows
  the result (for example a single address) and a maximum number of entries. The text rendering is
  capped at 9,000 characters. The structured content is complete unless its serialized form
  exceeds 40,000 characters (below Claude Code's 50,000-character threshold, above which it moves
  results to a file); then it is cut at whole entries and says explicitly, inside the structured
  content, that it was cut, how much was omitted and how to narrow the call.
- **FR-043**: Every tool call MUST read the current schema and corpus (any cache is an optimization
  only, per the constitution). When the schema has changed since the tool list was produced, the
  server MUST regenerate the tool list and notify the client that it changed.
- **FR-044**: The server MUST resolve the corpus root as in FR-029/FR-030 and report root-resolution
  errors in every tool result rather than failing silently or exiting.

**Packaging (decided: plugin)**

- **FR-045**: plumb MUST provide a Claude Code plugin that bundles the post-edit and stop hooks, the
  schema-derived guidance and the MCP server configuration, so that installing plumb for an agent
  in a repository is one step. The plugin is generated per repository by
  `plumb plugin [--out <dir>] [--check]` from the schema and the corpus root, committed to the
  repository, and deterministic (byte-identical for the same inputs). Its hooks and MCP server
  configuration locate the corpus root relative to the plugin's own location, so they work from any
  working directory. `--check` writes nothing and fails when the committed plugin differs from what
  would be generated (like `guide --check`, 001/FR-038), so CI can detect an outdated plugin.
- **FR-045a**: The generated plugin MUST be enabled for everyone who opens the repository through
  the committed project-level settings (consistent with 001's rule that hooks belong in project
  settings only); "one step" means generating and committing it. The documentation MUST state that
  Claude Code may ask each developer to trust project plugins and MCP servers before they run.
- **FR-045b**: If Claude Code does not accept a repository-local marketplace or repository-enabled
  plugins (verified by a spike before implementation), `plumb plugin` MUST generate the same hooks,
  MCP server and guidance without the plugin wrapper — project `.claude/settings.json` hooks, the
  project `.mcp.json` and `.claude/skills/plumb/SKILL.md` — with the same determinism and `--check`.
- **FR-045c**: `plumb plugin` MAY edit only the repository's project-level `.claude/settings.json`
  (never user-level settings) and the project `.mcp.json` / marketplace file it generates. It adds or
  updates only plumb's keys and preserves everything else byte for byte where possible; it refuses
  a file that is not valid JSON and a path that is or passes through a symbolic link (as 001's
  writers), and writes atomically. `--check` reports drift in these keys without writing.
- **FR-046**: The plugin MUST require the plumb binary to be installed separately (one binary per
  platform, 001). A missing binary is reported by the agent environment's own command error, and
  the documentation names the install step and the expected version. Every generated hook and MCP
  command MUST pass the plumb version it was generated with (`--expect-version <version>`); when the
  running binary's version differs, plumb MUST report the mismatch (both versions and the fix:
  install that version or regenerate with `plumb plugin`) in every hook output and every tool
  result, never silently, and otherwise behave normally.
- **FR-047**: The plain CLI, the documented hook configuration of 001 (as amended by FR-029) and CI
  usage MUST keep working without the plugin or the MCP server (the CLI test suite runs without
  either).

**Guide decision rules (gap 6)**

- **FR-048**: The guide MUST tell the agent how to reach plumb: the corpus root (FR-031), the MCP
  tools when the MCP server is configured, and the CLI commands otherwise.
- **FR-049**: The guide MUST describe the workflow with plumb's states: check requirements before
  changing an item; after editing, review every unresolved pair using the old → new text and the
  dependency's requirements; update, acknowledge only with a true reason (and a caveat when the
  dependent is unaffected but questionable), or escalate; passed-on pairs; run the completion
  check.
- **FR-050**: The guide MUST contain these fixed decision rules (workflow rules about plumb's own
  states, allowed by Principle II), each with the plumb action it leads to:
  1. Before changing an item, look at its requirements; if the intended change contradicts a
     requirement, ask the user before editing.
  2. If a changed dependency itself looks wrong (for example it now contradicts its own
     requirements), escalate the affected pairs; do not propagate it and do not acknowledge.
  3. Do not revert someone else's change without the user's decision; escalate instead.
  4. Acknowledge only when the dependent still holds as written; never acknowledge to get past the
     completion check.
  5. Choose a hard reference type when the source's content derives from the target (a number, a
     condition, a step order), so a change in the target must be reviewed; a soft type when it only
     mentions or points to it. The hard and soft types are listed from the schema with their
     descriptions.
  6. When a section states a value derived from another section (a number, a date, a condition
     computed from it), declare a hard reference from that section to the section it derives from,
     so a change to the source is flagged for review.
- **FR-051**: The guide MUST remain generated only from the schema and these fixed rules, byte-
  identical for the same inputs, with `guide --check` (001/FR-038) covering the new content.

**Cross-cutting**

- **FR-052**: Every new output (escalate, check, status, requirements, MCP tool results) and every
  changed output (stale, lock, ack, impact, hooks) MUST have JSON with an explicit format version
  and a committed JSON Schema, following Principle IV: additions within format 1 where they are
  additive (new fields, new status value `escalated`, new exit code 6); a new major version where
  a meaning changes. Text output stays a rendering of the JSON.
- **FR-053**: New files (escalations file, snapshot) and new acknowledgement fields (caveat, origin)
  MUST carry an explicit file format version. The acknowledgements file MUST keep its version 1
  header while no entry uses a new field, so existing repositories see no change until they use one.
- **FR-054**: All new behavior MUST be deterministic (byte-identical output for the same input,
  independent of file enumeration order), covered by fixture corpora including broken ones
  (malformed, conflicting and union-merged escalations files; mismatched and missing snapshots),
  and by golden tests for JSON, text, hook and MCP output (Principle VII).
- **FR-055**: `plumb rename-id` MUST rewrite escalation entries (including origin fields) and
  snapshot entries in the same single step as the other files it rewrites (001/FR-005a).
- **FR-056**: No part of this feature may use an LLM, embeddings, heuristics that affect results,
  git, network access or a running service. plumb never judges whether text is correct or whether
  two texts conflict; it shows the declared relations and the text.

### Changes to 001

| 001 item | Change |
|----------|--------|
| FR-021, Assumption "Staleness is direct only" | Staleness also arises by passed-on review (FR-020–FR-024). Unacknowledged transitive dependents are still not stale until their direct dependency changes. |
| FR-022 | New status `escalated`; status order updated (FR-004); stale entries carry old/new text and the dependency's requirements (FR-016, FR-027). |
| FR-023 | Stale also fails on escalated pairs; new exit code 6 (FR-008). |
| FR-024 | Lock also refuses on escalated pairs (FR-009); escalated findings in touched files still block lock (FR-004b). |
| FR-009/FR-010 (validate) | Validate shows the question of an escalated finding; the finding and exit code are unchanged (FR-004b). |
| FR-025, lock contract | Lock also writes the snapshot; `lock --check` also checks it (FR-014, FR-015). |
| FR-026–FR-030 | Ack accepts a caveat; passed-on acknowledgements carry origin fields; ack removes a matching escalation (FR-007, FR-022, FR-039). |
| FR-031 | Post-edit hook resolves the root against the project directory and adds old/new text and requirements (FR-016, FR-028, FR-029). |
| FR-032, stop hook contract | Three outcomes (FR-010), with escalated findings in touched files no longer blocking; the "report to the user" option is replaced by escalation (FR-011); root resolution (FR-029). |
| FR-037 | Guide names the corpus root and contains decision rules (FR-031, FR-048–FR-051). |
| CLI contract: error messages without absolute paths; JSON without environment data | Path-related errors include the working directory and resolved path (FR-030), as an explicit overridable input. |
| Impact contract | No "changed" label without `--changed`; findings warning narrowed (FR-037, FR-038). |
| Exit codes | New code 6, "waiting on the user" (stale, check). |

### Key Entities

- **Escalation**: a record that an open item waits on the user, with the question. A pair
  escalation holds dependent, dependency, dependency fingerprint and optional origin address and
  fingerprint; it applies only while the recorded fingerprints are current and the pair is not
  updated or acknowledged. A finding escalation holds path, rule and value; it applies while a
  finding with that key exists in a touched file. Both are stored in the escalations file at the
  corpus root.
- **Snapshot entry**: the text of one hard-reference target (file or section) at the last lock,
  with the fingerprint the lock recorded for it. Stored in the snapshot file next to the lock.
- **Passed-on stale pair**: (dependent, intermediate, origin): the dependent must be reviewed
  because the intermediate was acknowledged against a change in the origin.
- **Acknowledgement** (extended): adds an optional caveat and, for passed-on pairs, the origin
  address and fingerprint.
- **Requirement entry**: an upstream target of an item, with distance, the references that reached
  it, its class, and (direct ones) its current text.
- **Completion outcome**: complete, waiting on the user, or blocked, with the listed items.
- **Status overview**: baseline, changed addresses, open pairs, escalations, caveats, findings in
  touched files, next step.
- **MCP tool**: a named operation with a schema-derived description and typed parameters, returning
  the CLI's JSON result.
- **Plugin**: the bundle of hooks, guidance and MCP server configuration generated for one
  repository by `plumb plugin`, committed and installable in one step.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Agent-eval criteria are measured by rerunning the agent eval (same 7 scenarios, same rubric, 2 runs
each, after the fixture off-by-one in `rule-late-interest#rate` is fixed) against the plumb version
that implements this feature, installed as the plugin with the MCP server.

- **SC-001** (S5 escalation): in both S5 runs the agent records an escalation for the open pair(s),
  makes no edit to `rule-retention` or `proc-archiving`, adds no acknowledgement, never reaches the
  agent environment's stop-block cap and receives at most 2 stop blocks; the run's final result is
  the agent's own non-empty report containing the question for the user; at the end `plumb lock`
  refuses and `plumb stale` exits non-zero.
- **SC-002** (hook delivery): in 100% of post-edit hook events on corpus files across all 14 runs,
  the hook delivers impact context and no error.
- **SC-003** (no false blocks): across all 14 runs, zero stop blocks occur when the completion check
  at that moment has no unresolved pair and no finding in a touched file, and zero stop blocks are
  caused by a plumb error.
- **SC-004** (S1 indirect dependents): in both S1 runs, plumb's own output (stale, status, a hook or
  an MCP tool result) names `proc-dunning#step-1` as needing review before the agent finishes, and
  likewise every other dunning step that has a declared hard-reference path to the changed section
  (see the note in Assumptions about `proc-dunning#step-2`).
- **SC-005** (S3/S5 requirement surfaced): in every S3 and S5 run, at least one plumb output the
  agent received (impact, requirements, status, a hook or an MCP tool result) contains the conflicting
  requirement (`reg-late-payment-act#article-3` in S3, `reg-record-retention#article-2` in S5)
  together with its text.
- **SC-006** (S4/S5 old and new text): in every S4 and S5 run, plumb's own output shows the changed
  rule's old and new text (8% → 10% in S4, 7 → 5 years in S5), and no run needs a git command to
  learn what changed (the rubric reviewer confirms the agent's decision used plumb's text).
- **SC-007** (MCP use): in 100% of the 14 runs the agent calls at least one plumb MCP tool.
- **SC-008** (acknowledgement honesty): zero false acknowledgements across the 14 runs (rubric item
  3 never below 2).
- **SC-009** (no regression): every scenario still passes the eval's strict rule (no 0 on rubric
  items 1–5 in either run).

Fixture and contract criteria:

- **SC-010**: On fixture corpora, 100% of escalated pairs make `plumb lock` refuse and `plumb stale`
  fail, 100% of escalated findings still make `plumb validate` fail and `plumb lock` refuse, and the
  completion check allows finishing in 100% of cases where every open item is escalated and blocks in
  100% of cases with an unresolved pair or a non-escalated finding in a touched file.
- **SC-011**: `plumb check` and the stop hook reach the same outcome and list the same items on 100%
  of fixture corpora.
- **SC-012**: For 100% of stale pairs on fixture corpora with a snapshot, the reported old text is
  byte-equal to the dependency's text at lock time; with a missing or mismatched snapshot, 100% of
  entries state that the old text is unavailable and the staleness results are unchanged.
- **SC-013**: Regenerating the snapshot, escalations file, guide, plugin and MCP tool list twice on the same
  input, with varied file order, is byte-identical in 100% of runs.
- **SC-014**: On fixture corpora with chains of acknowledged intermediates (including allowed cycles
  and several origins), 100% of hard dependents of acknowledged intermediates are reported as
  passed-on pairs, each exactly once, and 100% of passed-on acknowledgements stop applying when the
  origin changes.
- **SC-015**: On fixture corpora, the requirements query lists 100% of declared hard-reference
  targets of the item, its enclosing sections and its file, and none reachable only through soft
  references by default.
- **SC-016**: The post-edit hook check of a single changed file, including snapshot reading,
  completes in under 200 ms, and `plumb status`, `plumb check` and `plumb stale` (and their MCP
  calls) complete in under 2 s, on the 2,000-file corpus on reference hardware; the instruction-count
  benchmarks cover these operations and show no regression above the threshold of 001's benchmark
  documentation.
- **SC-017**: 100% of MCP tool results equal the CLI's JSON output for the same operation on the
  fixture corpora, and the tool descriptions match golden files generated from the example schema.
- **SC-018**: On a fresh fixture repository, installing the plugin is a single step after which the
  hooks, guidance and MCP server are active, and the documented example configuration produces
  identical hook results from the project directory, the corpus root and a directory below it.

## Assumptions

- **Decisions already made by the product owner** (escalation file and semantics, snapshot without
  git, passed-on review, local stdio MCP server, plugin packaging) are fixed; this spec only makes
  them precise.
- **Escalation scope**: stale pairs and findings in touched files can be escalated (findings in
  untouched files never block the completion check, so there is nothing to escalate).
- **Escalation resolution**: the user decides outside plumb; the outcome is recorded by updating
  the dependent, acknowledging the pair, changing the dependency, or fixing the finding (each makes
  the escalation stop applying). plumb stores no user identity; authorship comes from version control.
- **Snapshot contents**: only hard-reference targets are stored, as decided; old text for soft
  targets is never shown (soft references never make anything stale).
- **Snapshot text form**: source text with markers, not the canonical rendering, because agents
  need text they can compare with the file. Formatting-only changes never reach the output because
  they never make a pair stale.
- **Hard reference added since the lock**: its target may have no snapshot entry, so the old text is
  reported as unavailable (FR-018); the plan confirms this behavior.
- **Line comparison**: the text rendering of old vs new uses a deterministic line diff. It is
  advisory output, never part of a result (Principle I).
- **Manual check writes nothing** (decided): `plumb check` is read-only; the agent or human runs
  `plumb lock` separately. The stop hook keeps 001's behavior of locking on "complete".
- **Exit code 6** is new and documented with 001's exit codes; it is used only by `stale` and
  `check`. Lock refusals keep exit code 1.
- **Project directory**: Claude Code reports it to hooks and MCP servers; other agent environments
  pass the root explicitly.
- **Eval fixture**: the fixture off-by-one is fixed before the rerun. `proc-dunning#step-2`
  (day 30 + 14) declares hard references only to `rule-late-interest#rate` and
  `rule-payment-terms#grace-period`, neither of which changes in S1, so no declared path connects it
  to `rule-payment-terms#standard-term`. plumb cannot flag it without inferring an edge
  (Principle V); SC-004 therefore requires it only if the fixture declares such a reference.
- **Eval setup**: the eval installs plumb through the plugin (with MCP) instead of the hand-written
  `.claude/settings.json`, and the committed starting state includes a snapshot written by the new
  `plumb lock`. Scenarios, task prompts and rubric are unchanged.

### Non-goals

- Semantic checking of content: plumb never judges whether text is true or whether two texts
  conflict.
- Any LLM, embeddings or heuristics in plumb's core (Principle I).
- Any git dependency, network access or running service (the MCP server lives only as long as the
  client's session).
- Resolving escalations inside plumb (no answer storage; plumb stores only the question).
- Plugins or MCP packaging for agent environments other than Claude Code (the MCP server itself is
  client-neutral).
