# Research: plumb works with any agent host

All host facts were checked on **2026-11-28** against official documentation or the host's own
source code. Anything an official source does not state, states unclearly, or states while open
bug reports contradict it is marked **unverified**; the spec treats it as a gap until an
end-to-end run proves it (decision 6). Hosts change quickly: every fact names its source.

R0 is the reference (Claude Code, from 002 research and docs/hooks.md). R1–R4 are the four hosts.
R5 onwards are the design decisions taken from these facts.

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
| User message | Common output `systemMessage` (meaning not described further); `continue`, `stopReason`; `suppressOutput` not implemented. | display to the user **unverified** |
| Exit codes | 0 success (JSON parsed); 2 block with reason on stderr; timeout or other error = hook failure. | confirmed |
| MCP | `.codex/config.toml` `[mcp_servers.<name>]` (trusted projects only): `command`, `args`, `env`, `env_vars`, `cwd`, `startup_timeout_sec` (10), `tool_timeout_sec` (60), `enabled`, `enabled_tools`, `disabled_tools`, `required`. | confirmed |
| Skills | `.agents/skills/<name>/SKILL.md`, scanned from the cwd up to the repository root; frontmatter `name`, `description` required; only name, description, path enter context until used. A symlinked `.agents/skills` is not discovered (issue 11314). Trust gating not stated. | confirmed |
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
| C1 post-edit feedback | `additionalContext` | `additionalContext` — **unverified** (apply_patch reports) | `additionalContext` appended to tool result | top-level `additionalContext` appended to tool result; edit-tool path field **unverified** | `postToolUse` `additional_context` — **unverified** (edit tool) |
| C2 block finishing | `decision: block` | `decision: block` → continuation prompt | `decision: deny` → new prompt | `decision: block` → new turn (cap 8) | `followup_message` (loop limit 5) |
| C3 message to the user | `systemMessage` | `systemMessage` — **unverified** | `systemMessage` (user only) | **gap** | **gap** |
| C4 MCP tools | `.mcp.json` / plugin | `.codex/config.toml` (trusted) | `.gemini/settings.json` (trusted) | `.mcp.json` (trusted) | `.cursor/mcp.json` |
| C5 skill | `.claude/skills` / plugin | `.agents/skills` | `.agents/skills` (trusted) | `.agents/skills` (CLI); VS Code **unverified** | `.agents/skills` |
| C6 guide | skill | skill + `AGENTS.md` pointer | skill + `GEMINI.md` pointer | skill + `AGENTS.md` pointer | skill + `AGENTS.md` pointer |
| C7 status / next step / version notice | MCP + hooks | MCP + hooks; silent-outcome notice via `systemMessage` **unverified** | MCP + hooks | MCP + hooks; silent-outcome notice: **gap** (no route) | MCP + hooks; silent-outcome notice: **gap** |
| Minimum version | 2.1.143 | 0.124.0 | not stated (v0.26.0 floor for skills) | CLI 1.0.72; VS Code 1.143 (**unverified**) | 2.4 |

Design decisions (R5 onwards) are added by `/speckit-plan`.
