# Contract: Claude Code adapter (reference; changes in 005)

The reference host (research R0). Everything in 002 contracts/cli.md "Claude Code hook adapters",
contracts/plugin.md and docs/hooks.md stays exactly as it is (FR-024). 005 changes two things,
neither of which is new behaviour.

## 1. Rendering from the host-neutral result (R5, R6)

`plumb hook claude post-edit|stop` renders `HookOutput` (data-model.md):

| HookOutput | stdout (unchanged from 002) |
|------------|-----------------------------|
| post-edit, `agent_text` | `{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":<agent_text>}}` |
| post-edit, nothing to say | nothing |
| stop, `block` | `{"decision":"block","reason":<agent_text>}` |
| stop, `user_text` | `{"systemMessage":<user_text>}` |
| stop, complete without caveats | nothing (lock and snapshot written) |

Guard: every existing test in `hooks.rs`, `hooks_cwd.rs`, `hook_cap.rs`, `cli_plugin.rs` and the
`examples/claude-code/` goldens pass unchanged before and after the refactor.

## 2. Correctness guard: no double run under Cursor or Copilot (FR-013, research R10)

Cursor and Copilot also run the hooks in `.claude/settings.json`. Without a guard, plumb's
existing stop check would run twice per stop there (two outputs, two lock writes).
`plumb hook claude stop` prints nothing, writes nothing and exits 0 exactly when both hold:

1. the payload has a foreign marker: a top-level `cursor_version` (Cursor) or a top-level
   `timestamp` (Copilot); and
2. that host's own plumb stop hook is present below the project directory: `.cursor/hooks.json`
   parses and has a `stop` entry whose `command` contains `hook cursor stop` (Cursor), or
   `.github/hooks/plumb.json` parses and has an `agentStop` command containing `hook copilot stop`
   (Copilot).

Otherwise it behaves exactly as in 002. `plumb hook claude post-edit` is never silenced: neither
host gets a plumb post-edit hook of its own (research R8), so under those hosts the Claude
post-edit hook runs as today (whether its text reaches the agent there is unverified). An
unreadable or unparseable probe file counts as "not present" (the adapter then acts). With
`--format json`, `result.silent: true`.

Contract tests (`claude_guard.rs`):
- `claude_payload_acts` — Claude Code's documented PostToolUse and Stop payloads with Cursor's and
  Copilot's plumb hook files present: normal output, byte-identical to 002's goldens.
- `cursor_marker_with_cursor_stop_hook_is_silent`, `copilot_marker_with_copilot_stop_hook_is_silent`
  — empty stdout, no lock written.
- `cursor_marker_without_cursor_hook_acts`, `copilot_marker_without_copilot_hook_acts`.
- `marker_post_edit_always_acts`, `marker_with_unparseable_probe_acts`.

Risk (stated in parity.md): should Claude Code add a top-level `timestamp` to its hook input, its
stop adapter would go silent in a repository that also has Copilot's plumb hook; `claude_payload_acts`
and the Claude Code e2e script detect that.

## 3. Defect fix: the project-layout MCP entry (found by the agent eval after 005)

`plumb plugin --layout project` wrote the project `.mcp.json` entry with
`--root ${CLAUDE_PROJECT_DIR}/<kb>`. Claude Code (2.1.332) expands `${CLAUDE_PROJECT_DIR}` in a
plugin's `.mcp.json` only, not in a project `.mcp.json` (also not via `--mcp-config`), so the
server got the literal text and every tool call failed with `no-corpus`. The project-layout entry
now has the relative root, `{"command":"plumb","args":["--expect-version","<v>","--root","<kb>","mcp"]}`
(as the other hosts' MCP entries); `plumb mcp` resolves it against `CLAUDE_PROJECT_DIR` when set,
else its working directory (002/FR-029). The plugin layout's `<plugin>/.mcp.json` is unchanged
(002 contracts/plugin.md). This amends the `.mcp.json` row of 002 contracts/plugin.md for
`--layout project` only.
