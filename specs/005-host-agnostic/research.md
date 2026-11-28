# Research: plumb works with any agent host

All host facts were checked on **2026-11-28** against official documentation or the host's own
source code. Anything an official source does not state, states unclearly, or states while open
bug reports contradict it is marked **unverified**; the spec treats it as a gap until an
end-to-end run proves it (decision 6). Hosts change quickly: every fact names its source.

R0 is the reference (Claude Code, from 002 research and docs/hooks.md). R1–R4 are the four hosts.
R5 onwards are the design decisions taken from these facts, within the owner's instruction of
2026-11-28: port existing functionality only, add no new behaviour (R18 lists what was removed).

## R0 Claude Code (reference)

Unchanged from 002 (research R7, R10, R11; docs/hooks.md): `PostToolUse` (matcher
`Edit|Write|MultiEdit`) → `hookSpecificOutput.additionalContext` to the agent (cap 10,000
characters; plumb caps at 9,000); `Stop` → `{"decision":"block","reason":…}` (agent continues
with the reason), `{"systemMessage":…}` shown to the user without blocking; host-side cap on
consecutive blocks; exit 0 always; `CLAUDE_PROJECT_DIR`; project `.claude/settings.json`,
`.mcp.json`, `.claude/skills/plumb/SKILL.md` or a plugin. Minimum Claude Code 2.1.143.

## R1 OpenAI Codex CLI

Sources (all `developers.openai.com/codex/*` URLs redirect (308) to `learn.chatgpt.com/docs/*`):
- Hooks: https://developers.openai.com/codex/hooks → https://learn.chatgpt.com/docs/hooks
- Config: https://learn.chatgpt.com/docs/config-file/config-basic
- MCP: https://learn.chatgpt.com/docs/extend/mcp?surface=cli
- Skills: https://learn.chatgpt.com/docs/build-skills
- AGENTS.md: https://learn.chatgpt.com/docs/agent-configuration/agents-md
- Releases: https://github.com/openai/codex/releases/tag/rust-v0.114.0,
  https://github.com/openai/codex/releases/tag/rust-v0.124.0,
  https://github.com/openai/codex/releases/latest (rust-v0.172.0)
- Bug reports: https://github.com/openai/codex/issues/26729, https://github.com/openai/codex/issues/26751

| Topic | Fact | Level |
|-------|------|-------|
| Events | `PreToolUse`, `PermissionRequest`, `PostToolUse`, `PreCompact`, `PostCompact`, `UserPromptSubmit`, `SubagentStop`, `Stop`, `PreModelRequest`, `PostModelRequest`, `Interrupt`, `SessionStart`, `SubagentStart`, `SessionEnd`. | confirmed |
| Edit tool | `PostToolUse` fires for `apply_patch` (`tool_name: "apply_patch"`; matcher aliases `Edit`, `Write`); regex matchers. | documented, **unverified**: issue 26751 (open; reproduced on 0.144.6) and 26729 report it not firing for `apply_patch` |
| Config | Project `.codex/hooks.json` or `[hooks]` in `.codex/config.toml`; `.codex` directories from the project root down to the cwd; user `~/.codex/hooks.json`. Hooks enabled by default (`[features] hooks = false` disables). Don't define hooks in both files of one layer. | confirmed |
| Trust | Project `.codex/` layers load only in a trusted project. Each non-managed hook must be trusted via `/hooks`; trust is tied to the hook's hash, so a changed hook is skipped until trusted again. How a project becomes trusted is not described (believed user-level `[projects."<path>"] trust_level`). | confirmed / mechanism **unverified** |
| Working dir | Commands run with the session cwd. | confirmed |
| Handler | `type: "command"`, `command`, `timeout` (seconds; default 600), `statusMessage`, `additionalContextLimit`, `async`. | confirmed |
| Input | Common `session_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`, `permission_mode`, `turn_id`. `PostToolUse`: `tool_name`, `tool_use_id`, `tool_input`, `tool_response`; "`Bash` and `apply_patch` use `tool_input.command`" (the patch text). `Stop`: `stop_hook_active`, `last_assistant_message`. | confirmed; patch format in `command` **not documented** on the hooks page |
| Output to agent | `hookSpecificOutput.additionalContext` for `PostToolUse` "is added as extra developer context"; default cap about 2,500 tokens, per handler `additionalContextLimit`; larger output saved to disk and replaced by a preview. Plain stdout ignored for `PostToolUse`. | confirmed |
| Block finishing | `Stop` `{"decision":"block","reason":…}` → a continuation prompt that "acts as a new user prompt, using your `reason`"; `stop_hook_active` true when already continued; no host-side cap documented. Plain stdout invalid for `Stop`. | confirmed; cap: none documented |
| User message | Common output `systemMessage` (meaning not described further at first check); `continue`, `stopReason`; `suppressOutput` not implemented. Re-check 2026-11-28 (US5/US6 review): the hooks page now says `systemMessage` is "surfaced as a warning in the UI or event stream". | display to the user **unverified** (documented now; not run end to end) |
| Exit codes | 0 success (JSON parsed); 2 block with reason on stderr; timeout or other error = hook failure. | confirmed |
| MCP | `.codex/config.toml` `[mcp_servers.<name>]` (trusted projects only): `command`, `args`, `env`, `env_vars`, `cwd`, `startup_timeout_sec` (10), `tool_timeout_sec` (60), `enabled`, `enabled_tools`, `disabled_tools`, `required`. | confirmed |
| Skills | `.agents/skills/<name>/SKILL.md`, scanned from the cwd up to the repository root; frontmatter `name`, `description` required; only name, description, path enter context until used. A symlinked `.agents/skills` is not discovered (issue 11314). Re-check 2026-11-28 (US5/US6 review): the skills page now states that symlinked skill folders are supported, which supersedes issue 11314. Trust gating not stated. | confirmed (plumb writes regular files, so neither affects it) |
| Instructions | `AGENTS.md` from the project root down to the cwd (`AGENTS.override.md` first); combined cap `project_doc_max_bytes` 32 KiB. | confirmed |
| Versions | 0.114.0 experimental `SessionStart`/`Stop`; 0.117.0 shell-only tool hooks; **0.124.0** hooks stable, inline config, `apply_patch` and MCP observed. Latest rust-v0.172.0 (2026-11-24). Minimum for `additionalContext`, the `Stop` JSON form, `.agents/skills`, project MCP: not stated. | confirmed / partly **unverified** |

## R2 Gemini CLI

Sources (docs are served from the repository at https://github.com/google-gemini/gemini-cli,
`main`, which is the source of geminicli.com/docs):
- docs/hooks/reference.md, docs/hooks/index.md, docs/reference/configuration.md,
  docs/cli/trusted-folders.md, docs/cli/skills.md, docs/cli/creating-skills.md,
  docs/cli/gemini-md.md, docs/extensions/reference.md, docs/changelogs/index.md
- Source: packages/core/src/hooks/hookRunner.ts, hookRegistry.ts, trustedHooks.ts;
  packages/core/src/tools/definitions/base-declarations.ts; packages/core/src/skills/skillManager.ts
- Release: https://github.com/google-gemini/gemini-cli/releases (latest v0.71.1, 2026-11-24)

| Topic | Fact | Level |
|-------|------|-------|
| Events | `BeforeTool`, `AfterTool`, `BeforeAgent`, `AfterAgent`, `BeforeModel`, `AfterModel`, `BeforeToolSelection`, `SessionStart`, `SessionEnd`, `Notification`, `PreCompress` (`SubagentStop` only in the v0.68.0 changelog). | confirmed |
| Edit tools | `write_file`, `replace` (source constants); shell `run_shell_command` can also change files. Matcher: regex on the tool name. | confirmed |
| Config | `"hooks"` in project `.gemini/settings.json` (precedence project > user > system > extensions); `hooksConfig.enabled` default true. Hook fields `type: "command"`, `command`, `name`, `timeout` (**milliseconds**, default 60000), `description`; group `sequential`. | confirmed |
| Env / cwd | `GEMINI_PROJECT_DIR`, `GEMINI_CWD`, `GEMINI_SESSION_ID`, `CLAUDE_PROJECT_DIR` ("for compatibility"); the hook process runs with `cwd: input.cwd`. | confirmed (source) |
| Trust | Project settings (hooks, MCP) and workspace skills load only in a trusted folder; folder trust defaults to untrusted since v0.24.0; headless untrusted runs exit unless `--skip-trust`. New or changed project hooks (key `name:command`) produce a warning and are then trusted (warn-only). | confirmed (docs + source) |
| Input | Common `session_id`, `transcript_path`, `cwd`, `hook_event_name`, `timestamp`. `AfterTool`: `tool_name`, `tool_input`, `tool_response` (`llmContent`, `returnDisplay`, `error`), `mcp_context`, `original_request_name`. `AfterAgent`: `prompt`, `prompt_response`, `stop_hook_active`. No verbatim full payload example. | confirmed (schema description); edit-tool argument names: `file_path` per the tool declarations in source |
| Output to agent | `AfterTool` `hookSpecificOutput.additionalContext` is "appended to the tool result for the agent". | confirmed |
| Block finishing | `AfterAgent` `decision: "deny"` (alias `"block"`) "reject[s] the response and force[s] a retry"; the `reason` "is sent to the agent as a new prompt". `continue: false` stops without retry. No host-side cap documented. | confirmed |
| User message | `systemMessage`: shown to the user only. | confirmed |
| Exit codes / stdout | Docs: 0 = parse stdout as JSON; 2 = block with stderr; others = warning. Source: only 1 is non-blocking, all other non-zero codes block. Stdout must be pure JSON, otherwise the CLI falls back to allow. | confirmed; docs and source differ for codes other than 0/1/2 (plumb uses 0 only) |
| MCP | Project `.gemini/settings.json` `"mcpServers": {"<name>": {command, args, env, cwd, timeout, trust, includeTools}}`; not connected in untrusted folders. | confirmed |
| Skills | Workspace `.agents/skills/` or `.gemini/skills/` (`.agents` wins in the tier); trusted folders only; `skills.enabled` default true; `name` should match the directory; activation via the `activate_skill` tool with a confirmation. | confirmed |
| Instructions | `GEMINI.md` hierarchical; `context.fileName` (string or list) can add `AGENTS.md`, not the default. | confirmed |
| Extensions | `gemini-extension.json` installed under `~/.gemini/extensions` — user-level, out of scope. | confirmed |
| Versions | Skills default on v0.26.0 (2026-01-27); folder trust default untrusted v0.24.0; hooks default-on around v0.26/v0.27 (blog and nightly notes, not the changelog). Minimum for `AfterTool` `additionalContext` and the `AfterAgent` retry: not stated. | partly **unverified** |

## R3 GitHub Copilot (Copilot CLI and VS Code agent mode)

Sources:
- https://docs.github.com/en/copilot/reference/hooks-reference
- https://code.visualstudio.com/docs/copilot/customization/hooks (vscode-docs
  `docs/agent-customization/hooks.md`, approved 2026-11-25) and the VS Code release notes
  https://code.visualstudio.com/updates/v1_143 … v1_148
- https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers
- https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/create-skills
- https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-custom-instructions
- https://github.com/github/copilot-cli (changelog.md, releases; latest v1.0.117, 2026-11-27)

| Topic | Fact | Level |
|-------|------|-------|
| Surfaces | VS Code agent mode runs on the "Copilot harness" by default since 1.143 (2026-10-21), the same runtime as Copilot CLI; the "Local" harness is deprecated (1.146) and to be removed in February 2027. Hooks are "in preview" in VS Code. | confirmed |
| Events | camelCase / PascalCase: `sessionStart`, `sessionEnd`, `userPromptSubmitted`, `preToolUse`, `postToolUse`, `postToolUseFailure`, `agentStop`/`Stop`, `subagentStart`, `subagentStop`, `errorOccurred`, `preCompact`, plus CLI-only `permissionRequest`, `notification`. The spelling selects the payload format. | confirmed |
| Edit tools | Runtime names `create`, `edit` (Claude mapping also `str_replace_editor`, `apply_patch`). Matcher regex compiled as `^(?:P)$` against `toolName`. | confirmed; argument shape of `edit`/`create` (file path field) **not documented** |
| Config | `.github/hooks/*.json` `{"version":1,"hooks":{event:[{type, bash|powershell|command, cwd, env, timeoutSec (default 30), matcher}]}}`; also `.github/copilot/settings(.local).json`, user `~/.copilot/hooks`, and **the repository's `.claude/settings.json` / `.claude/settings.local.json`** ("cross-tool"). VS Code: repository hooks need a trusted folder; `chat.useHooks` (user setting). The cloud agent reads only `.github/hooks/*.json`. | confirmed |
| Input (camelCase) | `postToolUse`: `sessionId`, `timestamp` (number), `cwd`, `toolName`, `toolArgs`, `toolResult {resultType, textResultForLlm}`. `agentStop`: `transcriptPath`, `stopReason: "end_turn"`, `stop_hook_active`. | confirmed |
| Output to agent | `postToolUse` `{"additionalContext": …}` "appended to `textResultForLlm` so the model sees it after the tool output on the same turn"; several hooks joined with a blank line and **capped at 10 KB**. | confirmed |
| Block finishing | `agentStop` `{"decision":"block","reason":…}` "forces another agent turn using `reason` as the prompt"; after **8** consecutive blocks the CLI ends the turn (1.0.72). | confirmed |
| User message | No user-facing message field for `agentStop` (`systemMessage` belongs to the deprecated Local harness). | **gap** |
| Exit codes | 0 = parse JSON; 2 = warning (stderr to the user) except `preToolUse`; other non-zero and timeouts fail open. Stdout must be one JSON object. | confirmed |
| MCP | CLI: `.mcp.json` (cwd up to the repository root) or `.github/mcp.json` (1.0.61); `{"mcpServers":{name:{type:"local"|"stdio", command, args, env, tools, cwd}}}`, `${VAR}` expansion; project servers only after folder trust. VS Code (Copilot harness): workspace-root `.mcp.json` (no `cwd`), `${NAME:-default}`. `.vscode/mcp.json` is the deprecated Local format and not read by the CLI. | confirmed; `.github/mcp.json` in VS Code **unverified** |
| Skills | CLI: `.github/skills`, `.claude/skills`, `.agents/skills`. VS Code (Copilot harness): `.github/skills/` documented ("not every directory it recognizes"). | confirmed (CLI); `.agents/skills` in VS Code **unverified** |
| Instructions | CLI: `.github/copilot-instructions.md`, `.github/instructions/*.instructions.md`, `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`. VS Code: `.github/copilot-instructions.md` or `AGENTS.md`. | confirmed |
| Versions | CLI: `agentStop` 0.0.401; `postToolUse` `additionalContext` into the tool result 1.0.51; `.github/mcp.json` 1.0.61; matchers honored 1.0.63; `stop_hook_active` and the 8-block cap **1.0.72**. VS Code: 1.143 (Copilot harness default); minimum for hooks there not stated. | confirmed (CLI) / **unverified** (VS Code minimum) |

## R4 Cursor

Sources:
- https://cursor.com/docs/hooks
- https://cursor.com/docs/reference/third-party-hooks
- https://cursor.com/docs/context/mcp
- https://cursor.com/docs/context/skills
- https://cursor.com/docs/context/rules
- https://cursor.com/docs/cli/using, https://cursor.com/docs/cli/changelog
- https://cursor.com/changelog/1-7, https://cursor.com/changelog/2-4, https://cursor.com/docs/release-notes

| Topic | Fact | Level |
|-------|------|-------|
| Events | `sessionStart`, `sessionEnd`, `preToolUse`, `postToolUse`, `postToolUseFailure`, `subagentStart`, `subagentStop`, `beforeShellExecution`, `afterShellExecution`, `beforeMCPExecution`, `afterMCPExecution`, `beforeReadFile`, `afterFileEdit`, `beforeSubmitPrompt`, `preCompact`, `stop`, `afterAgentResponse`, `afterAgentThought`; tab hooks; `workspaceOpen`. Which fire in the `cursor-agent` CLI, event by event: not listed. | confirmed (IDE) / **unverified** (CLI) |
| Edit hook | `afterFileEdit` (`file_path` absolute, `edits[{old_string,new_string}]`) has no output fields: observe-only. `postToolUse` returns `additional_context` ("injected into the conversation after the tool result"); its listed tool names are `Shell`, `Read`, `Write`, `Grep`, `Delete`, `Task`, `MCP:<name>`. | confirmed; `postToolUse` for Cursor's edit (search-and-replace) tool and its argument names **unverified** |
| Config | `.cursor/hooks.json` `{"version":1,"hooks":{event:[{command, type, timeout (seconds; default not stated), matcher, failClosed, loop_limit}]}}`; project hooks run with the project root as cwd; reloaded automatically. | confirmed |
| Env | `CURSOR_PROJECT_DIR`, `CURSOR_VERSION`, `CLAUDE_PROJECT_DIR` (alias, Claude compatibility). | confirmed |
| Claude files | Cursor also runs hooks from `.claude/settings.json` / `.claude/settings.local.json` (setting on by default); a Claude `Stop` block with `reason` acts like `followup_message`; `additionalContext` for Claude-format `PostToolUse` not mentioned. | confirmed / **unverified** |
| Input | Common `conversation_id`, `generation_id`, `model`, `hook_event_name`, `cursor_version`, `workspace_roots`, `user_email`, `transcript_path`. `postToolUse`: `tool_name`, `tool_input`, `tool_output` (JSON string), `tool_use_id`, `cwd`, `duration`. `stop`: `status` (`completed`/`aborted`/`error`), `loop_count`. | confirmed |
| Block finishing | `stop` `{"followup_message": …}`: "Cursor will automatically submit it as the next user message"; `loop_limit` default 5 per hook (`null` = none). Behaviour for `aborted`/`error`: not stated. | confirmed |
| User message | No user-message field for `stop`. | **gap** |
| Exit codes | 0 = JSON used; 2 = deny; other codes, crashes, timeouts fail open unless `failClosed`. | confirmed |
| MCP | `.cursor/mcp.json` `{"mcpServers":{name:{type:"stdio", command, args, env, envFile}}}`; `${workspaceFolder}`, `${env:NAME}` interpolation; project servers need approval in the CLI. | confirmed |
| Skills | `.agents/skills/`, `.cursor/skills/` (also `.claude/skills/`, `.codex/skills/`); `name` must match the folder; `description` required. | confirmed |
| Instructions | `.cursor/rules/*.mdc` (`description`, `globs`, `alwaysApply`); `AGENTS.md` at the root and nested. | confirmed |
| Versions | Hooks beta 1.7 (2025-09-29); **2.4** (2026-01-22): `stop`, `preToolUse`/`postToolUse`, skills, Claude hooks in the CLI. Latest editor 3.31, CLI v2026.11.19. | confirmed |

## Host capability matrix (summary; details and evidence in contracts/parity.md)

| Capability | Claude Code | Codex | Gemini | Copilot | Cursor |
|------------|-------------|-------|--------|---------|--------|
| C1 post-edit feedback | `additionalContext` | `additionalContext` — **unverified** (open reports: not fired for `apply_patch`) | `additionalContext` appended to tool result | **gap**: edited path not documented, no post-edit hook | **gap**: `afterFileEdit` cannot reach the agent; `postToolUse` documents no edited path |
| C2 block finishing | `decision: block` | `decision: block` → continuation prompt; no cap documented | `decision: deny` → new prompt; no cap documented | `decision: block` → new turn; cap 8 | `followup_message`; `loop_limit` 5 |
| C3 message to the user | `systemMessage` | `systemMessage` — display **unverified** | `systemMessage` (user only) | **gap**: no route | **gap**: no route |
| C4 MCP tools | `.mcp.json` / plugin | `.codex/config.toml` (trusted); server cwd **unverified** | `.gemini/settings.json` (trusted); server cwd **unverified** | `.github/mcp.json` (CLI ≥ 1.0.61); VS Code **unverified**; server cwd **unverified** | `.cursor/mcp.json` with `${workspaceFolder}` |
| C5 skill | `.claude/skills` / plugin | `.agents/skills` | `.agents/skills` (trusted) | `.agents/skills` (CLI); VS Code **unverified** | `.agents/skills` |
| C6 guide | skill | skill + `AGENTS.md` pointer | skill + `GEMINI.md` pointer | skill + `AGENTS.md` pointer | skill + `AGENTS.md` pointer |
| C7 status / next step / version notice | MCP + hooks | MCP + hooks | MCP + hooks | MCP + stop texts; notice on a silent stop: **gap** | MCP + stop texts; notice on a silent stop: **gap** |
| Minimum version | 2.1.143 | 0.124.0 | not stated (v0.26.0 floor for skills) | CLI 1.0.72; VS Code 1.143 (**unverified**) | 2.4 |

Fallback for every gap: the existing CI checks (docs/ci.md, `examples/github-actions/plumb.yml`).

## R5 Design: one hook logic, per-host adapters (FR-003, FR-033)

- **Decision**: move today's Claude JSON construction out of `crates/plumb/src/hook.rs` into a
  renderer, so the existing post-edit and stop functions return their texts and outcome
  (`HookOutput`: agent text, user text, block flag, outcome, truncation, errors) and each host
  module renders that: `hook/hosts/{claude,codex,gemini,copilot,cursor}.rs` with `parse(stdin)`
  and `render(output)` only. No decision moves into an adapter. One registry (`HOSTS` in
  `hook/hosts/mod.rs`) lists the modules; the CLI value parsers, the dispatch, the file planning and
  the parity table iterate it (FR-033).
- **Rationale**: decision 7; the Claude Code adapter becomes one renderer of the same output, so
  its byte identity is testable (R6).
- **Alternatives**: a JSON template per host (rejected: blocking differs in structure, e.g.
  Cursor's `followup_message`); a separate binary per host (rejected: Principle VIII).

## R6 Claude Code byte identity (FR-024)

- **Decision**: before the refactor, pin the stdout of `plumb hook claude post-edit|stop` for every
  existing hook test input and every `plumb plugin` output (`hooks.rs`, `hooks_cwd.rs`,
  `hook_cap.rs`, `cli_plugin.rs`, `examples/claude-code/`); the refactor must leave them unchanged.
  The FR-013 guard is the only addition to the Claude adapter, and it triggers only on a foreign
  marker that Claude Code payloads do not carry.

## R7 Text caps (FR-007)

The existing cap (9,000 characters, 002's truncation line) is used for every host. Hosts'
documented limits: Codex `additionalContextLimit` (default ≈ 2,500 tokens; larger output is saved
to disk and replaced by a preview) — the generated Codex post-edit handler sets
`additionalContextLimit: 9000` so plumb's 9,000 characters always fit (a token is at least one
character); Copilot caps `additionalContext` at 10 KB, but plumb sends Copilot no post-edit text,
and no limit is documented for stop reasons; Gemini and Cursor document none.

## R8 Edited paths (FR-010, FR-011)

- **Gemini**: `tool_input.file_path` for `write_file` and `replace` (tool declarations in
  `packages/core/src/tools/definitions/`); relative paths against the payload `cwd`, which is also
  the hook's working directory. Missing → input error, as 002 for Claude's `tool_input.file_path`.
- **Codex**: `tool_input.command` holds the patch text. Grammar from the Codex source
  (https://github.com/openai/codex/blob/main/codex-rs/apply-patch/src/parser.rs, checked
  2026-11-28; re-check 2026-11-28 in the US5/US6 review: the parser has since moved to
  `codex-rs/apply-patch/src/streaming_parser.rs`; the grammar below was read from the old file
  and has not been re-read in the new one): `*** Begin Patch`, hunks `*** Add File: <path>`, `*** Delete File: <path>`,
  `*** Update File: <path>` optionally followed by `*** Move to: <path>`, `*** End Patch`;
  lenient about surrounding whitespace. plumb reads only these header lines (trimmed), in order,
  de-duplicated by first appearance: added and updated files, and the target of a move; deleted
  files and moved-from paths no longer exist and get no entry (as a missing file gets none in
  Claude Code). Not a string or no header → no feedback (`{}`).
- **Copilot**: the `edit`/`create` argument shape is not documented → no post-edit hook is
  generated (owner instruction, option B); C1 is a gap. The e2e script records the real payload
  for a later decision.
- **Cursor**: `afterFileEdit` (with `file_path`) cannot send text to the agent; `postToolUse`
  documents no edited path → no post-edit hook; C1 is a gap.

## R9 Project directory and corpus root (FR-014)

No new option and no new environment variable in plumb; generated commands use what exists:

| Host | Hooks | MCP server |
|------|-------|------------|
| Claude Code | unchanged (`${CLAUDE_PROJECT_DIR}` in the command) | unchanged |
| Gemini | relative `--root` resolves against `CLAUDE_PROJECT_DIR`, which Gemini sets for hooks "for compatibility" (source `hookRunner.ts`) | relative `--root` against the server's working directory (not documented: **unverified**) |
| Cursor | relative `--root` against `CLAUDE_PROJECT_DIR` (documented alias) | `--project-dir ${workspaceFolder}` (documented interpolation) |
| Codex | `--project-dir "$(git rev-parse --show-toplevel)"`: Codex runs hook commands through a shell, and its own documentation uses exactly this form; needs git and a POSIX shell | relative `--root` against the server's working directory (**unverified**) |
| Copilot | the same `--project-dir "$(git rev-parse --show-toplevel)"` in the entry's documented `bash` field; Windows (`powershell`) not generated: stated gap | relative `--root` (**unverified**) |

Every error about locating the corpus names the directories used (002/FR-030), so a wrong
working directory is visible to the agent.

## R10 Double runs through `.claude/settings.json` (FR-013; correctness guard)

- **Markers** (documented payload fields that Claude Code's documented hook input does not have):
  Cursor `cursor_version` (common field, R4); Copilot `timestamp` (present in both of its payload
  formats, R3).
- **Own hook present, per event**: Cursor — `.cursor/hooks.json` has a `stop` hook whose command
  contains `hook cursor stop`; Copilot — `.github/hooks/plumb.json` has an `agentStop` command
  containing `hook copilot stop`. Neither host gets a plumb post-edit hook (R8), so the Claude
  post-edit hook never goes silent: it runs under those hosts exactly as today.
- **Risk**: should Claude Code add a top-level `timestamp`, its stop adapter would go silent in a
  repository with Copilot's plumb hook; the contract test with Claude Code's documented payload and
  the Claude Code e2e script guard this.

## R11 Parity source (FR-002, FR-025)

- **Decision**: each host module carries its parity entries; `docs/hosts.md` contains the table
  between `<!-- plumb:parity:begin -->` / `<!-- plumb:parity:end -->`, and the pointer block lines
  come from the same entries; `parity_doc.rs` regenerates the table and fails on a difference, and
  checks that every named contract test exists. The `plumb plugin` result is unchanged (FR-023).

## R12 Host-neutral guide wording (FR-020)

- **Decision**: the guide generator gets a second wording for the copy at
  `.agents/skills/plumb/SKILL.md`: "the project directory (the repository root, the directory that
  contains `.agents/`)" instead of "the directory that contains `.claude/`". Everything else is the
  same text. The Claude Code guide is unchanged.

## R13 Generated files and editing (FR-015–FR-022)

| Host | Hooks | MCP | Skill | Pointer |
|------|-------|-----|-------|---------|
| codex | `.codex/hooks.json` (shared JSON; plumb's matcher groups in `PostToolUse` `apply_patch\|Edit\|Write` and `Stop`) | `.codex/config.toml` managed block `[mcp_servers.plumb]` | `.agents/skills/plumb/SKILL.md` | `AGENTS.md` block |
| gemini | `.gemini/settings.json` (shared JSON; `hooks.AfterTool` `write_file\|replace`, `hooks.AfterAgent`) | same file, `mcpServers.plumb` | same | `GEMINI.md` block |
| copilot | `.github/hooks/plumb.json` (owned; `agentStop` only) | `.github/mcp.json` (shared JSON) | same | `AGENTS.md` block |
| cursor | `.cursor/hooks.json` (shared JSON; `version` 1 set when absent; plumb's `stop` entry with `loop_limit` 5) | `.cursor/mcp.json` (shared JSON) | same | `AGENTS.md` block |
| claude-code | unchanged (002) | unchanged | unchanged | none |

- **Managed blocks**: Markdown `<!-- >>> plumb (generated by plumb plugin; edit plumb.toml, not
  this block) >>> -->` … `<!-- <<< plumb <<< -->`; TOML `# >>> plumb (generated by plumb plugin;
  edit plumb.toml, not this block) >>>` … `# <<< plumb <<<`. A new block is appended after one
  blank line. Exactly one begin and one end marker, in order, or the file is refused (exit 5).
- **TOML**: `.codex/config.toml` is parsed with the existing `toml` dependency before and after the
  edit; refused when it does not parse or when `mcp_servers.plumb` is defined outside the block.
- **Gemini settings with comments**: plumb's JSON editor refuses a file it cannot parse, naming it
  (exit 5), as 002.
- **Timeouts**: Codex and Cursor seconds (30/60), Gemini milliseconds (30000/60000), Copilot
  `timeoutSec` (60).

## R14 Contract test layout (FR-028, decision 4)

`crates/plumb/tests/hosts/<host>/payloads/*.json` — documented payloads, each listed in a sibling
`SOURCE.md` (URL, date, "documented" or "recorded"); `expected/*.out` — hand-written expected
stdout; one test file `crates/plumb/tests/host_<host>.rs` per host; `claude_guard.rs` for R6 and
R10. The invoicing fixture is the corpus. "Text identical to Claude Code" is a separate assertion
that extracts the text from both outputs.

## R15 End-to-end scripts (FR-030)

`tests/e2e/hosts/<host>/run.sh` + `README.md`: a scratch repository from the invoicing fixture,
`plumb plugin --host <host>`, the trust steps, the host headless where it has a headless mode
(`codex exec`, `gemini -p` with `--skip-trust`, `copilot -p`, `cursor-agent -p`) with a task that
edits `rules/payment-terms.md` and tries to finish, and checks for the plumb text, the block and
the lock; for Copilot and Cursor the script also records the edit tool's payload (for a later
decision on C1). `tests/e2e/hosts/STATUS.md`: every script "not yet run" with its target version.
Never run in CI.

## R16 Vendor-neutral Claude eval (FR-031, decision 10)

- **Decision**: on `002-agent-eval`, a new `EVAL_SETUP=neutral`: no hooks; the host-neutral guide
  as the skill (`.claude/skills/plumb/SKILL.md`, because Claude Code does not read `.agents/skills`),
  the MCP server in `.mcp.json`, the pointer block's text in `CLAUDE.md`; after the session the CI
  checks (`plumb validate`, `plumb check`, `plumb lock --check`) are recorded as the result (the
  "CI check instead of hooks" option of decision 10; no generated pre-commit hook exists any more).
  Reduced set: S1 (cascade), S4 (inherited stale state), S5 (conflict with a regulation), S7
  (rename), two repetitions each (8 runs, ≤ $6 each), plus the same 8 on the `plugin` setup with
  the same build (16 runs, ≤ $96). Reported in `evals/agent/results/neutral.md`; not a gate.

## R17 Minimum versions

Stated per host in docs/hosts.md from R1–R4: Codex 0.124.0; Gemini: not stated by the sources
(skills v0.26.0, folder trust v0.24.0); Copilot CLI 1.0.72, VS Code 1.143 (unverified for hooks);
Cursor 2.4. plumb does not check host versions.

## R18 Removed by the owner's instruction (2026-11-28)

New behaviour drafted earlier and removed: `plumb plugin --git-hook` (generated pre-commit hook);
the post-edit digest of every file changed since the lock (in stop reasons and as feedback when the
edited file is unknown); the one delivery continuation at stop; relaying user messages through the
agent; a `--git-project-dir` global option; reading `GEMINI_PROJECT_DIR`, `CURSOR_PROJECT_DIR` or
Cursor's `workspace_roots`; per-host gap and host fields in the `plumb plugin` result; a byte-based
cap for Copilot; post-edit hooks for Copilot and Cursor.
