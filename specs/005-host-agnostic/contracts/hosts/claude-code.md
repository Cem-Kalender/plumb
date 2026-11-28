# Contract: Claude Code adapter (reference; changes in 005)

The reference host (research R0). Everything in 002 contracts/cli.md "Claude Code hook adapters",
contracts/plugin.md and docs/hooks.md stays exactly as it is (FR-025). 005 changes two things.

## 1. Rendering from the host-neutral result (R5, R6)

`plumb hook claude post-edit|stop` renders `HookResult` (data-model.md):

| HookResult | stdout (unchanged from 002) |
|------------|-----------------------------|
| post-edit, `agent_text` | `{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":<agent_text>}}` |
| post-edit, nothing to say | nothing |
| stop, `block` | `{"decision":"block","reason":<agent_text>}` |
| stop, `user_text` | `{"systemMessage":<user_text>}` |
| stop, complete without caveats | nothing (lock and snapshot written) |

Claude Code's routes are all confirmed, so no digest and no delivery continuation ever apply.
Guard: every existing test in `hooks.rs`, `hooks_cwd.rs`, `hook_cap.rs`, `cli_plugin.rs` and the
`examples/claude-code/` goldens pass unchanged before and after the refactor.

## 2. No double run under Cursor or Copilot (FR-015, research R10)

Cursor and Copilot also run the hooks in `.claude/settings.json`. `plumb hook claude …` prints
nothing, writes nothing and exits 0 exactly when both hold:

1. the payload has a foreign marker: a top-level `cursor_version` (Cursor) or a top-level
   `timestamp` (Copilot); and
2. that host's own plumb hooks are present below the project directory: `.cursor/hooks.json`
   parses and has a hook whose `command` contains `hook cursor ` (Cursor), or
   `.github/hooks/plumb.json` parses and has a command containing `hook copilot ` (Copilot).

Otherwise it behaves exactly as in 002 (a foreign host running only the Claude hooks still gets
them). An unreadable or unparseable probe file counts as "not present" (the Claude adapter then
acts, so nothing is lost). With `--format json`, `result.silent: true`.

Contract tests (`claude_guard.rs`):
- `claude_payload_acts` — Claude Code's documented PostToolUse and Stop payloads, with Cursor's and
  Copilot's plumb hook files present: normal output (byte-identical to 002's goldens).
- `cursor_marker_with_cursor_hooks_is_silent`, `copilot_marker_with_copilot_hooks_is_silent` —
  post-edit and stop: empty stdout, no lock written.
- `cursor_marker_without_cursor_hooks_acts`, `copilot_marker_without_copilot_hooks_acts`.
- `marker_with_unparseable_probe_acts`.

Risk (stated in parity.md): should Claude Code add a top-level `timestamp` to its hook input, the
Claude adapter would go silent in a repository that also has Copilot's plumb hooks;
`claude_payload_acts` and the Claude e2e check detect that.
