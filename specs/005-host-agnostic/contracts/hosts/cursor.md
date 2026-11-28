# Contract: Cursor adapter (`plumb hook cursor …`, `--host cursor`)

Facts: research R4 (sources checked 2026-11-28). Routes: C1 **unconfirmed** (`afterFileEdit` is
observe-only; `postToolUse` `additional_context` is documented, but only `Write` is a listed tool
and its `tool_input` shape is not documented) → digest rules on; C3 **none** (no user-message field
for `stop`) → relay rules on.

## Events and registration

| plumb event | Cursor event | Matcher | Options |
|-------------|--------------|---------|---------|
| post-edit | `postToolUse` | `Write` | `timeout: 30` |
| stop | `stop` | none | `timeout: 60`, `loop_limit: 5` (written explicitly; lead Q4) |

## Input mapping

| HookRequest | Cursor payload |
|-------------|----------------|
| `edited` | always `Unknown` (FR-012 fallback with its head line) |
| `cwd` | `cwd` where present, else the process working directory (project hooks run in the project root) |
| `continued` | `loop_count > 0` |
| `status` | `status` (`completed`, `aborted`, `error`) |
| project directory | `CURSOR_PROJECT_DIR`, else the first of `workspace_roots` |

## Output (one JSON object; exit 0)

| HookResult | stdout |
|------------|--------|
| post-edit `agent_text` | `{"additional_context":<agent_text>}` |
| post-edit nothing to say | `{}` |
| stop, `status` not `completed` | `{}`; nothing written (the user stopped the agent or it failed; follow-up behaviour for these is not documented) |
| stop `block` | `{"followup_message":<block reason + digest>}` — Cursor submits it as the next user message |
| stop `deliver` (`loop_count` 0) | `{"followup_message":<delivery text with the digest and the user messages to relay>}` |
| stop continued, would finish | `{}` (complete: lock and snapshot written) |

Caps: 9,000 characters. Cursor stops after `loop_limit` (5) follow-ups; stated in parity.md.

## Example

```json
{"conversation_id":"c1","generation_id":"g1","model":"m","hook_event_name":"stop","cursor_version":"3.31","workspace_roots":["/work/project"],"user_email":null,"transcript_path":null,"status":"completed","loop_count":0}
```

With an unresolved dependent: `{"followup_message":"<the Claude Code block reason>\n\n<digest>"}`.

## Generated files (`plumb plugin --host cursor`)

| Path | Kind | Content |
|------|------|---------|
| `.cursor/hooks.json` | shared JSON | `version` set to 1 when absent (refused when another value); `hooks.postToolUse`: plumb's entry `{"command":"plumb --expect-version <v> --root \"<kb>\" hook cursor post-edit","matcher":"Write","timeout":30}`; `hooks.stop`: `{"command":"plumb --expect-version <v> --root \"<kb>\" hook cursor stop","timeout":60,"loop_limit":5}` (an entry is plumb's when its `command` starts with `plumb ` and contains `hook cursor `; replaced in place, others kept) |
| `.cursor/mcp.json` | shared JSON | `mcpServers.plumb` = `{"type":"stdio","command":"plumb","args":["--expect-version","<v>","--project-dir","${workspaceFolder}","--root","<kb>","mcp"]}` |
| `.agents/skills/plumb/SKILL.md` | owned (shared) | host-neutral guide |
| `AGENTS.md` | managed block | pointer with the Cursor lines |

Pointer lines (Cursor): `Cursor: post-edit feedback is delayed to stop (the edit hook cannot
reach you; postToolUse is unverified for edits) — plumb's stop check gives you the impact of every
file changed since the lock.` / `Cursor: messages for the user come back to you at stop; relay them
in your final message.` / `Cursor: after 5 follow-ups in one turn Cursor lets you finish; run
plumb check before finishing.`

## Gaps (parity.md)

C1 delayed to stop; C3 relayed by the agent; C7 silent-outcome notice relayed; loop limit 5;
`aborted`/`error` stops unchecked (pre-commit and CI cover them); the `cursor-agent` CLI's hook
support per event is unverified; Claude-file double run handled by FR-015 (marker
`cursor_version`).

## Contract tests (`host_cursor.rs`)

`post_edit_changed_since_lock`, `post_edit_nothing_changed`, `post_edit_input_errors`,
`stop_blocks_with_digest`, `stop_deliver_loop_count_zero`, `stop_deliver_waiting_on_user_relay`,
`stop_loop_count_positive_complete_writes_lock`, `stop_loop_count_positive_still_blocks`,
`stop_aborted_silent_no_lock`, `stop_caveat_relayed`, `stop_input_error_blocks`,
`project_dir_from_workspace_roots`, `version_mismatch_post_edit`,
`version_mismatch_stop_silent_relayed`, `text_identical_to_claude`, `truncation_cap`,
`json_envelope`; plugin: `cursor_hooks_version_conflict_refused`.
