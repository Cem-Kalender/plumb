# plumb with other agent hosts: Codex CLI, Gemini CLI, GitHub Copilot, Cursor

`plumb plugin --host <list>` generates the files an agent host needs to work with a plumb corpus:
the hooks the host supports, the `plumb` MCP server, the schema guide as a skill, and a short
pointer block in the host's instruction file. Claude Code is the reference
([claude-code.md](claude-code.md), [hooks.md](hooks.md)); the other hosts get the same plumb
behaviour translated into their formats, and nothing else. Where a host cannot deliver a
capability, this page says so and names the CI check that stands in for it
([ci.md](ci.md)); a stand-in is never equivalent.

How well non-Anthropic models act on plumb's feedback is not measured.

**Evidence.** Every fact about a host comes from its official documentation or source code,
checked on 2026-11-28 (specs/005-host-agnostic/research.md, R0–R4). "Confirmed" means an official
source plus a contract test of plumb's output against the host's documented format; it is **not**
a run in the real host. No host has been run end to end yet: every script in `tests/e2e/hosts/`
is "not yet run" ([STATUS.md](../tests/e2e/hosts/STATUS.md)). "Unverified" counts as a gap until
such a run passes.

## Post-edit text

Every post-edit hook plumb generates (Claude Code, Codex CLI, Gemini CLI; GitHub Copilot and
Cursor run Claude Code's, if present) gives the agent the text of [hooks.md](hooks.md), in the
host's own output field; for a Codex patch that edits several files, the texts of the files follow
each other in patch order under one cap. The text ends, per edited document with a usable ID in
input order, with one static pointer line:

```text
Semantic candidates: `plumb related policy-retention` (skill `discover`).
```

([hooks.md](hooks.md#semantic-candidates-pointer)). A file without a usable ID gets no line; the
hook's exit code and decision are unchanged.

## Setup

Install the plumb binary first ([claude-code.md](claude-code.md#install-the-plumb-binary-first)),
then, from the repository root:

```sh
plumb --root <corpus> plugin --host codex          # one host
plumb --root <corpus> plugin --host gemini,cursor  # several
plumb --root <corpus> plugin --host all            # Claude Code and the four hosts
```

Commit the generated files. `--check` compares instead of writing (exit 1 when out of date), for
CI ([ci.md](ci.md)): `plumb --root <corpus> plugin --host all --check`. Without `--host`,
`plumb plugin` behaves exactly as before (Claude Code only). `--layout`, `--project` and `--out`
are Claude Code options: they need `claude-code` in the list and apply to Claude Code only.

What plumb changes in shared files: only its own keys in shared JSON files (as for Claude Code),
only its managed block in `AGENTS.md`, `GEMINI.md` and `.codex/config.toml` (between
`>>> plumb` and `<<< plumb` markers; a new block is appended after one blank line), and its owned
files byte for byte. Everything outside is kept byte for byte. A file with damaged markers, an
unparseable `.codex/config.toml`, `mcp_servers.plumb` defined outside plumb's block, a
`.cursor/hooks.json` whose `version` is not 1, a symbolic link on a planned path, or a file that
cannot be parsed is refused with exit 5, and nothing is written ([exit-codes.md](exit-codes.md)).
`AGENTS.md` and `GEMINI.md` may be corpus documents (spec 006): plumb changes them only inside
its block, and the corpus never reads the block (no fingerprint, source hash, snapshot text,
mention or marker comes from it; a `plumb:` marker inside it is the finding
`marker.in-managed-block`). Give them frontmatter (type `instructions` in the example schema)
before your text; plumb appends its block at the end and never touches the frontmatter. A first
block write into a locked, untouched corpus file also refreshes that file's `src` in
`plumb.lock` and its `plumb.snapshot` records in the same write (result kinds `lock` and
`snapshot`), so `plumb lock --check` keeps matching. Any other generated path that would be a
corpus file (for example `.agents/skills/plumb/SKILL.md` when the schema does not exclude
`**/.*/**`) is refused with `plugin-in-corpus` (exit 1): exclude it in `plumb.toml`.

Upgrading from 0.1.1: a schema that still excludes `AGENTS.md`, `CLAUDE.md` and `GEMINI.md`
behaves exactly as before. To include them, remove them from `[corpus] exclude`, add the
`instructions` document type (see [examples/schema/plumb.toml](../examples/schema/plumb.toml)),
run `plumb validate` and follow its fixes (each instruction file needs frontmatter), run
`plumb plugin` again (no longer refused), then `plumb lock`. Nothing is migrated automatically.

The guide (`.agents/skills/plumb/SKILL.md`) is the Claude Code guide with one wording change: the
project directory is "the repository root, the directory that contains `.agents/`". With several
hosts, the skill is written once and `AGENTS.md` gets one block with the lines of every selected
host that reads it (Codex, Copilot, Cursor, in that order).

### Codex CLI (`--host codex`)

Files: `.codex/hooks.json` (plumb's `PostToolUse` group for `apply_patch|Edit|Write` and its
`Stop` group), `.codex/config.toml` (managed block with `[mcp_servers.plumb]`), the skill, the
`AGENTS.md` block. The hook commands find the project with `--project-dir "$(git rev-parse
--show-toplevel)"`, so they need git and a POSIX shell.

Trust: Codex loads a project's `.codex/` files only in a trusted project, and runs each project
hook only after it is trusted in `/hooks`. Trust is tied to the hook's hash: after
`plumb plugin` regenerates the hooks (a new plumb version, a changed corpus root), trust them
again. Codex loads hooks from both `.codex/hooks.json` and a `[hooks]` table in
`.codex/config.toml` (its documentation advises against defining hooks in both files of one
layer); plumb writes its hooks only to `hooks.json`. If your own `[hooks]` table also contains
plumb's hook commands (copied there, for example), Codex runs plumb's hooks twice: keep them in
`hooks.json` only.

Minimum version: 0.124.0 (hooks stable). Gaps: post-edit feedback is **unverified** (open
reports say `PostToolUse` does not fire for `apply_patch`); whether `systemMessage` is shown to
the user is **unverified**; no documented cap on stop continuations; the MCP server's working
directory is not documented.

### Gemini CLI (`--host gemini`)

Files: `.gemini/settings.json` (plumb's `AfterTool` group for `write_file|replace`, its
`AfterAgent` group, `mcpServers.plumb`), the skill, the `GEMINI.md` block.

Trust: project hooks, MCP servers and workspace skills load only in a trusted folder (Gemini's
default for a new folder is untrusted). Headless runs in an untrusted folder exit unless
`--skip-trust` is given. New or changed project hooks produce a warning and are then trusted.
Activating the skill asks the user.

Minimum version: not stated by the sources (skills are on by default from v0.26.0, folder trust
defaults to untrusted from v0.24.0). Gaps: the MCP server's working directory is not documented;
no documented cap on denied finishes.

### GitHub Copilot (`--host copilot`)

Files: `.github/hooks/plumb.json` (owned; plumb's `agentStop` hook, `bash` only),
`.github/mcp.json` (`mcpServers.plumb`), the skill, the `AGENTS.md` block. The root `.mcp.json`
stays Claude Code's.

Trust: project hooks and MCP servers load only in a trusted folder. In VS Code (Copilot harness)
hooks are in preview and need `chat.useHooks`.

Minimum version: Copilot CLI 1.0.72 (the `agentStop` block cap of 8); VS Code 1.143 (Copilot
harness; unverified for hooks). Gaps: **no feedback after edits** (Copilot's hook input does not
document the edited file, so no post-edit hook is generated); **no message for the user** when
the agent finishes; the version notice on a silent stop is not shown; `.github/mcp.json` and
`.agents/skills` are unverified in VS Code; no `powershell` command (Windows not covered). The
pointer block tells the agent to run `plumb impact --changed <file>` and `plumb requirements
<id>` after each edit and to tell the user the questions when `plumb check` reports waiting on
the user, as the guide already describes.

### Cursor (`--host cursor`)

Files: `.cursor/hooks.json` (`version` 1 set when absent; plumb's `stop` entry with
`loop_limit` 5), `.cursor/mcp.json` (`mcpServers.plumb` with `--project-dir
${workspaceFolder}`), the skill, the `AGENTS.md` block.

Trust: the CLI asks to approve project MCP servers.

Minimum version: 2.4. Gaps: **no feedback after edits** (`afterFileEdit` cannot send text to the
agent; `postToolUse` documents no edited path); **no message for the user**; the version notice
on a silent stop is not shown; after 5 follow-ups in one turn Cursor lets the agent finish;
`aborted`/`error` stops and the `cursor-agent` CLI's per-event support are unverified. With
Claude Code's project layout also present, Cursor sees two `plumb` skills (behaviour
unverified).

## User-level skills

`plumb skill --install` writes plumb's five workflow skills (`plumb-onboard`, `plumb-relate`,
`plumb-discover`, `plumb-edit`, `plumb-maintain`) as `<home>/<folder>/plumb-<name>/SKILL.md`
into every distinct user-level skill folder of the host registry: `~/.claude/skills` (Claude
Code) and `~/.agents/skills` (the four hosts below). The home is `--home <dir>`, else `HOME`
(`USERPROFILE` on Windows). Unlike `plumb plugin`, it writes below the home directory, never in
the repository, and needs no `plumb.toml`. Whether each host loads skills from its user-level
folder:

| Host | Folder | Loading user-level skills |
|------|--------|---------------------------|
| Claude Code | `~/.claude/skills` | documented (personal skills); not run end to end by plumb's tests |
| Codex CLI | `~/.agents/skills` | unverified |
| Gemini CLI | `~/.agents/skills` | unverified |
| GitHub Copilot | `~/.agents/skills` | unverified |
| Cursor | `~/.agents/skills` | unverified |

A host that does not read the folder ignores the files. The same text is always available from
the binary (`plumb skill <name>`) and over MCP (the `skill` tool), so an agent on any host can
read it; for a host `plumb plugin --host` does not know, the onboard skill says to copy the
output of `plumb skill edit` into that host's instruction file.

## Gaps and what stands in for them

Every gap and caveat below is also written into the host's pointer block, so the agent reads it.
The fallback for every gap is the existing CI workflow ([ci.md](ci.md),
`examples/github-actions/plumb.yml`): `plumb validate` (findings), `plumb stale --baseline
<target branch lock>` (unresolved and escalated dependents), `plumb lock --check` (the lock
matches the reviewed state). They catch at review time what a missing hook would have caught
during the session; they are not equivalent. The table in [ci.md](ci.md) lists which hook
guarantee each check stands in for.

| Host | Capability | What does not work | Stand-in |
|------|------------|--------------------|----------|
| Codex CLI | C1 post-edit feedback | **unverified**: `PostToolUse` is documented for `apply_patch` but reported not to fire (issues 26751, 26729); then the agent gets no plumb text after edits | CI (`plumb validate`, `plumb stale --baseline`, `plumb lock --check`); during the session the guide's steps (`plumb impact --changed`, `plumb requirements`) and the stop check |
| Codex CLI | C3 message to the user | **unverified** whether `systemMessage` is shown | CI (`plumb stale` exit 6 while questions are escalated) |
| Codex CLI, Gemini CLI | C2 completion check | no documented cap on repeated blocks (the user can interrupt) | CI (`plumb validate`, `plumb stale --baseline`, `plumb lock --check`) |
| Codex CLI, Gemini CLI, GitHub Copilot | C4 MCP tools | the server's working directory is not documented (relative `--root` unverified) | none in CI; the CLI commands do the same |
| GitHub Copilot, Cursor | C1 post-edit feedback | **gap**: no plumb feedback after edits | CI (`plumb validate`, `plumb stale --baseline`, `plumb lock --check`); during the session the guide's steps and the stop check |
| GitHub Copilot, Cursor | C3 message to the user | **gap**: the waiting-on-user message and caveats are not shown | the guide tells the agent to tell the user the questions; CI (`plumb stale` exit 6) |
| GitHub Copilot, Cursor | C7 version notice | **gap**: the version notice on a stop that says nothing else is not shown | `plumb plugin --check` (fails when the files were generated for another plumb version than CI installs) |
| GitHub Copilot | C2 completion check | the turn ends after 8 consecutive blocks; VS Code block semantics unverified; Windows not covered | CI (as C1) |
| GitHub Copilot | C4, C5 in VS Code | `.github/mcp.json` and `.agents/skills` unverified | none in CI |
| Cursor | C2 completion check | after 5 follow-ups in one turn the agent may finish; `aborted`/`error` stops and the CLI's per-event support unverified | CI (as C1) |

## Several hosts in one repository: the double-run guard

GitHub Copilot and Cursor also run the hooks in the repository's `.claude/settings.json`. When
Claude Code's project layout and one of these hosts are both generated, plumb's stop check would
otherwise run twice per stop (two outputs, two lock writes). This is a correctness guard, not a
feature: `plumb hook claude stop` prints nothing, writes nothing and exits 0 exactly when the
payload carries the other host's marker (a top-level `cursor_version` for Cursor, a top-level
`timestamp` for Copilot) **and** that host's own plumb stop hook is present (`.cursor/hooks.json`
with `hook cursor stop`, `.github/hooks/plumb.json` with `hook copilot stop`). Otherwise it acts
exactly as before. The Claude Code post-edit hook is never silenced; whether its text reaches the
agent under Copilot or Cursor is unverified.

Assumptions, all to be settled by the e2e scripts:

- Claude Code's own payloads have no top-level `timestamp` or `cursor_version`. Should Claude
  Code add one, its stop adapter would go silent in a repository that also has the other host's
  plumb stop hook (`tests/e2e/hosts/claude-code/run.sh` checks this).
- Cursor documents `cursor_version` as a common input field, but that it is present in the
  **Claude-format** payloads Cursor sends when it runs `.claude/settings.json` is **unverified**.
  Without it the guard does not fire under Cursor and both stop hooks act
  (`tests/e2e/hosts/cursor/run.sh` checks this).
- Copilot's `timestamp` is documented in both of its payload formats
  (`tests/e2e/hosts/copilot/run.sh` checks the Claude-format payloads).

Codex has a double-run risk of its own: see its setup above (`hooks.json` and a `[hooks]` table
in `config.toml`).

## End-to-end scripts

`tests/e2e/hosts/<host>/run.sh` runs a real session of the host in a scratch repository (the
invoicing fixture), records every hook call, and checks plumb's text, the block and the lock; for
Copilot and Cursor it also records the edit tool's payload for a later decision on post-edit
feedback. The README next to each script lists the trust steps and the manual checks (VS Code,
the Cursor IDE). None has been run; [STATUS.md](../tests/e2e/hosts/STATUS.md) records each
result. A parity entry moves to "verified e2e" only with a passing run recorded there.

## Parity table

Generated from the host modules (`crates/plumb/src/hook/hosts/`); `crates/plumb/tests/parity_doc.rs`
fails when this section and the code differ. Each cell: the level, then the gap or caveat.
Levels: **confirmed** = official source and contract test (not a run in the host);
**unverified** = not stated, unclear, or contradicted by open reports (a gap until an e2e run);
**gap** = no route; **verified e2e** = a recorded end-to-end run passed (none yet).

<!-- plumb:parity:begin -->

| Capability | Claude Code | Codex CLI | Gemini CLI | GitHub Copilot | Cursor |
|------------|---|---|---|---|---|
| C1 | confirmed | unverified — issues 26751 (open) and 26729 report PostToolUse not firing for apply_patch; when it does not fire the agent gets no feedback after edits (e2e: tests/e2e/hosts/codex/run.sh) | confirmed | gap — no feedback after edits: the hook input does not document the edited file (the `edit`/`create` arguments), so no post-edit hook is generated; the Claude Code post-edit hook in `.claude/settings.json`, if present, is also run by Copilot, and whether its text reaches the agent is unverified | gap — no feedback after edits: `afterFileEdit` has no output and `postToolUse` documents no edited path; the Claude Code post-edit hook in `.claude/settings.json`, if present, is also run by Cursor, and whether its text reaches the agent is unverified |
| C2 | confirmed — host cap (docs/hooks.md) | confirmed — no documented cap on consecutive continuations; the user can interrupt | confirmed — no documented cap on consecutive denied finishes; the user can interrupt | confirmed — Copilot ends the turn after 8 consecutive blocks (CLI 1.0.72); hooks are in preview in VS Code and the block semantics there are unverified; only the `bash` command is generated (no `powershell`: Windows not covered) | confirmed — Cursor lets the agent finish after 5 follow-ups in one turn (`loop_limit` 5); the behaviour on `aborted`/`error` stops and the `cursor-agent` CLI's per-event support are unverified |
| C3 | confirmed — interactive rendering unverified (002) | unverified — whether systemMessage is shown to the user (e2e: tests/e2e/hosts/codex/run.sh) | confirmed | gap — `agentStop` has no field for the user: the waiting-on-user message and the caveats are not shown | gap — `stop` has no field for the user: the waiting-on-user message and the caveats are not shown |
| C4 | confirmed — project layout: `${CLAUDE_PROJECT_DIR}` is not expanded in a project `.mcp.json` (Claude Code 2.1.332), so the entry has the relative `--root`, resolved against `CLAUDE_PROJECT_DIR` or the server's working directory (unverified which) | confirmed — the MCP server's working directory is not documented (the relative `--root` is unverified); project servers load only in a trusted project | confirmed — the MCP server's working directory is not documented (the relative `--root` is unverified); project servers load only in a trusted folder | confirmed — Copilot CLI ≥ 1.0.61; `.github/mcp.json` in VS Code unverified; the MCP server's working directory is not documented (the relative `--root` is unverified); project servers load only in a trusted folder | confirmed — the CLI asks to approve project servers |
| C5 | confirmed | confirmed | confirmed — workspace skills load only in a trusted folder; activating the skill asks the user | confirmed — `.agents/skills` in VS Code unverified | confirmed — with Claude Code's project layout also present, Cursor sees two `plumb` skills (behaviour unverified) |
| C6 | confirmed | confirmed — 32 KiB combined AGENTS.md cap (project_doc_max_bytes) | confirmed | confirmed | confirmed |
| C7 | confirmed | confirmed | confirmed | gap — the version notice on a silent stop is not shown | gap — the version notice on a silent stop is not shown |

### Claude Code

- Minimum version, Claude Code: 2.1.143. Source: spec 005 research R0.

| Cap. | Route | Level | Tests | Sources (checked) | Gap or caveat | Fallback |
|------|-------|-------|-------|-------------------|---------------|----------|
| C1 | `PostToolUse` `hookSpecificOutput.additionalContext` | confirmed | `hooks.rs`, `hook_cap.rs` | spec 005 research R0 (002 research R7, R10, R11; docs/hooks.md) (2026-11-28) | — | — |
| C2 | `Stop` `decision: block` + `reason`; host cap on consecutive blocks | confirmed | `hooks.rs` | spec 005 research R0 (002 research R7, R10, R11; docs/hooks.md) (2026-11-28) | host cap (docs/hooks.md) | plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check |
| C3 | `Stop` `systemMessage` | confirmed | `hooks.rs` | spec 005 research R0 (002 research R7, R10, R11; docs/hooks.md) (2026-11-28) | interactive rendering unverified (002) | plumb stale (exit 6 while items wait on the user) |
| C4 | `.mcp.json` / plugin `.mcp.json` | confirmed | `mcp.rs`, `cli_plugin::project_layout` | spec 005 research R0 (002 research R7, R10, R11; docs/hooks.md) (2026-11-28) | project layout: `${CLAUDE_PROJECT_DIR}` is not expanded in a project `.mcp.json` (Claude Code 2.1.332), so the entry has the relative `--root`, resolved against `CLAUDE_PROJECT_DIR` or the server's working directory (unverified which) | — |
| C5 | `.claude/skills/plumb/SKILL.md` / plugin skill | confirmed | `cli_plugin.rs` | spec 005 research R0 (002 research R7, R10, R11; docs/hooks.md) (2026-11-28) | — | — |
| C6 | the skill | confirmed | `cli_guide.rs` | spec 005 research R0 (002 research R7, R10, R11; docs/hooks.md) (2026-11-28) | — | — |
| C7 | MCP `status`, `guidance`; notice in every hook text | confirmed | `mcp.rs`, `hooks.rs` | spec 005 research R0 (002 research R7, R10, R11; docs/hooks.md) (2026-11-28) | — | — |

### Codex CLI

- Minimum version, Codex CLI: 0.124.0. Source: spec 005 research R1, R17.

| Cap. | Route | Level | Tests | Sources (checked) | Gap or caveat | Fallback |
|------|-------|-------|-------|-------------------|---------------|----------|
| C1 | `PostToolUse` (`apply_patch\|Edit\|Write`) `hookSpecificOutput.additionalContext`, `additionalContextLimit: 9000` | unverified | `host_codex::post_edit_patch_update`, `host_codex::post_edit_patch_two_files_order`, `host_codex::post_edit_patch_add_and_move` | https://learn.chatgpt.com/docs/hooks (2026-11-28); https://github.com/openai/codex/blob/main/codex-rs/apply-patch/src/parser.rs (2026-11-28); https://github.com/openai/codex/issues/26751, https://github.com/openai/codex/issues/26729 (2026-11-28) | unverified: issues 26751 (open) and 26729 report PostToolUse not firing for apply_patch; when it does not fire the agent gets no feedback after edits (e2e: tests/e2e/hosts/codex/run.sh) | plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check |
| C2 | `Stop` `decision: block` + `reason` → continuation prompt | confirmed | `host_codex::stop_blocks_unresolved`, `host_codex::stop_continued_still_blocks` | https://learn.chatgpt.com/docs/hooks (2026-11-28) | no documented cap on consecutive continuations; the user can interrupt | plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check |
| C3 | `Stop` `systemMessage` | unverified | `host_codex::stop_waiting_on_user`, `host_codex::stop_caveat` | https://learn.chatgpt.com/docs/hooks (2026-11-28) | unverified: whether systemMessage is shown to the user (e2e: tests/e2e/hosts/codex/run.sh) | plumb stale (exit 6 while items wait on the user) |
| C4 | `.codex/config.toml` `[mcp_servers.plumb]` (plumb's managed block) | confirmed | `cli_plugin_hosts::codex_golden` | https://learn.chatgpt.com/docs/extend/mcp?surface=cli (2026-11-28) | the MCP server's working directory is not documented (the relative `--root` is unverified); project servers load only in a trusted project | — |
| C5 | `.agents/skills/plumb/SKILL.md` | confirmed | `cli_plugin_hosts::codex_golden` | https://learn.chatgpt.com/docs/build-skills (2026-11-28) | — | — |
| C6 | the skill + the `AGENTS.md` block | confirmed | `cli_plugin_hosts::codex_golden` | https://learn.chatgpt.com/docs/build-skills (2026-11-28); https://learn.chatgpt.com/docs/agent-configuration/agents-md (2026-11-28) | 32 KiB combined AGENTS.md cap (project_doc_max_bytes) | — |
| C7 | MCP `status`, `guidance`; the version notice in hook texts and `systemMessage` | confirmed | `host_codex::version_mismatch_post_edit`, `host_codex::version_mismatch_stop_silent` | https://learn.chatgpt.com/docs/hooks (2026-11-28) | — | — |

### Gemini CLI

- Minimum version, Gemini CLI hooks (`AfterTool` `additionalContext`, `AfterAgent` retry): not stated. Source: spec 005 research R2, R17.
- Minimum version, Gemini CLI skills (on by default): 0.26.0. Source: spec 005 research R2 (docs/changelogs/index.md).

| Cap. | Route | Level | Tests | Sources (checked) | Gap or caveat | Fallback |
|------|-------|-------|-------|-------------------|---------------|----------|
| C1 | `AfterTool` (`write_file\|replace`) `hookSpecificOutput.additionalContext`, appended to the tool result | confirmed | `host_gemini::post_edit_changed_section`, `host_gemini::post_edit_outside_corpus`, `host_gemini::post_edit_no_lock_yet`, `host_gemini::post_edit_input_errors` | spec 005 research R2: gemini-cli docs/hooks/reference.md, docs/hooks/index.md (2026-11-28) | — | — |
| C2 | `AfterAgent` `decision: deny` + `reason` → new prompt | confirmed | `host_gemini::stop_blocks_unresolved`, `host_gemini::stop_blocks_unescalated_finding`, `host_gemini::stop_continued_still_blocks`, `host_gemini::stop_input_error_blocks` | spec 005 research R2: gemini-cli docs/hooks/reference.md, docs/hooks/index.md (2026-11-28) | no documented cap on consecutive denied finishes; the user can interrupt | plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check |
| C3 | `systemMessage` (user only) | confirmed | `host_gemini::stop_waiting_on_user`, `host_gemini::stop_caveat` | spec 005 research R2: gemini-cli docs/hooks/reference.md, docs/hooks/index.md (2026-11-28) | — | — |
| C4 | `.gemini/settings.json` `mcpServers.plumb` | confirmed | `cli_plugin_hosts::gemini_generates_the_hand_written_files` | spec 005 research R2: gemini-cli docs/reference/configuration.md, docs/cli/trusted-folders.md (2026-11-28) | the MCP server's working directory is not documented (the relative `--root` is unverified); project servers load only in a trusted folder | — |
| C5 | `.agents/skills/plumb/SKILL.md` | confirmed | `cli_plugin_hosts::gemini_generates_the_hand_written_files` | spec 005 research R2: gemini-cli docs/cli/skills.md, docs/cli/creating-skills.md (2026-11-28) | workspace skills load only in a trusted folder; activating the skill asks the user | — |
| C6 | skill + `GEMINI.md` block | confirmed | `cli_plugin_hosts::gemini_generates_the_hand_written_files` | spec 005 research R2: gemini-cli docs/cli/gemini-md.md (2026-11-28) | — | — |
| C7 | MCP; notice in hook texts / `systemMessage` | confirmed | `host_gemini::version_mismatch_post_edit`, `host_gemini::version_mismatch_stop_silent` | spec 005 research R2: gemini-cli docs/hooks/reference.md, docs/hooks/index.md (2026-11-28) | — | — |

### GitHub Copilot

- Minimum version, Copilot CLI: 1.0.72. Source: spec 005 research R3, R17 (github/copilot-cli changelog).
- Minimum version, VS Code (Copilot harness): 1.143 (unverified for hooks). Source: spec 005 research R3, R17 (VS Code release notes).

| Cap. | Route | Level | Tests | Sources (checked) | Gap or caveat | Fallback |
|------|-------|-------|-------|-------------------|---------------|----------|
| C1 | none | gap | — | https://docs.github.com/en/copilot/reference/hooks-reference (2026-11-28) | no feedback after edits: the hook input does not document the edited file (the `edit`/`create` arguments), so no post-edit hook is generated; the Claude Code post-edit hook in `.claude/settings.json`, if present, is also run by Copilot, and whether its text reaches the agent is unverified | plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check |
| C2 | `agentStop` `decision: block` + `reason` → another agent turn | confirmed | `host_copilot::stop_blocks_unresolved`, `host_copilot::stop_blocks_unescalated_finding`, `host_copilot::stop_continued_still_blocks` | https://docs.github.com/en/copilot/reference/hooks-reference (2026-11-28); https://code.visualstudio.com/docs/copilot/customization/hooks (2026-11-28); https://github.com/github/copilot-cli (changelog.md) (2026-11-28) | Copilot ends the turn after 8 consecutive blocks (CLI 1.0.72); hooks are in preview in VS Code and the block semantics there are unverified; only the `bash` command is generated (no `powershell`: Windows not covered) | plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check |
| C3 | none | gap | — | https://docs.github.com/en/copilot/reference/hooks-reference (2026-11-28) | `agentStop` has no field for the user: the waiting-on-user message and the caveats are not shown | plumb stale (exit 6 while items wait on the user) |
| C4 | `.github/mcp.json` `mcpServers.plumb` | confirmed | `cli_plugin_hosts::copilot_files` | https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers (2026-11-28); https://github.com/github/copilot-cli (changelog.md) (2026-11-28) | Copilot CLI ≥ 1.0.61; `.github/mcp.json` in VS Code unverified; the MCP server's working directory is not documented (the relative `--root` is unverified); project servers load only in a trusted folder | — |
| C5 | `.agents/skills/plumb/SKILL.md` | confirmed | `cli_plugin_hosts::copilot_files` | https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/create-skills (2026-11-28) | `.agents/skills` in VS Code unverified | — |
| C6 | the skill + the `AGENTS.md` block | confirmed | `cli_plugin_hosts::copilot_files` | https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-custom-instructions (2026-11-28) | — | — |
| C7 | MCP `status`, `guidance`; the notice in block reasons | gap | `host_copilot::version_mismatch_block`, `host_copilot::version_mismatch_silent_not_shown` | https://docs.github.com/en/copilot/reference/hooks-reference (2026-11-28) | the version notice on a silent stop is not shown | plumb plugin --check (fails when the files were generated for another plumb version than CI installs) |

### Cursor

- Minimum version, Cursor: 2.4. Source: spec 005 research R4 (cursor.com/changelog/2-4).

| Cap. | Route | Level | Tests | Sources (checked) | Gap or caveat | Fallback |
|------|-------|-------|-------|-------------------|---------------|----------|
| C1 | none | gap | — | https://cursor.com/docs/hooks (2026-11-28) | no feedback after edits: `afterFileEdit` has no output and `postToolUse` documents no edited path; the Claude Code post-edit hook in `.claude/settings.json`, if present, is also run by Cursor, and whether its text reaches the agent is unverified | plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check |
| C2 | `stop` `followup_message` | confirmed | `host_cursor::stop_blocks_unresolved`, `host_cursor::stop_blocks_unescalated_finding`, `host_cursor::stop_loop_count_positive_still_blocks` | https://cursor.com/docs/hooks (2026-11-28) | Cursor lets the agent finish after 5 follow-ups in one turn (`loop_limit` 5); the behaviour on `aborted`/`error` stops and the `cursor-agent` CLI's per-event support are unverified | plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check |
| C3 | none | gap | `host_cursor::stop_waiting_on_user_silent`, `host_cursor::stop_caveat_silent` | https://cursor.com/docs/hooks (2026-11-28) | `stop` has no field for the user: the waiting-on-user message and the caveats are not shown | plumb stale (exit 6 while items wait on the user) |
| C4 | `.cursor/mcp.json` with `${workspaceFolder}` | confirmed | `cli_plugin_hosts::cursor_files` | https://cursor.com/docs/context/mcp (2026-11-28) | the CLI asks to approve project servers | — |
| C5 | `.agents/skills/plumb/SKILL.md` | confirmed | `cli_plugin_hosts::cursor_files` | https://cursor.com/docs/context/skills (2026-11-28) | with Claude Code's project layout also present, Cursor sees two `plumb` skills (behaviour unverified) | — |
| C6 | skill + `AGENTS.md` block | confirmed | `cli_plugin_hosts::cursor_files` | https://cursor.com/docs/context/skills (2026-11-28); https://cursor.com/docs/context/rules (2026-11-28) | — | — |
| C7 | MCP; notice in follow-up texts | gap | `host_cursor::version_mismatch_block`, `host_cursor::version_mismatch_silent_not_shown` | https://cursor.com/docs/hooks (2026-11-28) | the version notice on a silent stop is not shown | plumb plugin --check (fails when the files were generated for another plumb version than CI installs) |

<!-- plumb:parity:end -->
