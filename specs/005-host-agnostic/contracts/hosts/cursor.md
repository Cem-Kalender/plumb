# Contract: Cursor adapter (`plumb hook cursor stop`, `--host cursor`)

Facts: research R4 (sources checked 2026-11-28). C1 is a **gap**: `afterFileEdit` is observe-only
(no output reaches the agent) and `postToolUse` documents no edited path, so no post-edit hook is
generated (owner option B). C3 is a **gap**: `stop` has no user-message field.

## Events and registration

| plumb event | Cursor event | Options |
|-------------|--------------|---------|
| stop | `stop` | `timeout: 60`, `loop_limit: 5` (written explicitly; lead Q4) |

## Input mapping

Stdin must be a JSON object (else input error). `loop_count` and `status` are not read: the existing
check decides (FR-012). Project directory: `CLAUDE_PROJECT_DIR`, which Cursor sets as an alias
(existing rule; R9); project hooks run in the project root.

## Output (one JSON object; exit 0)

| Existing result | stdout |
|-----------------|--------|
| blocked (or error) | `{"followup_message":<the Claude Code block reason>}` — Cursor submits it as the next user message |
| waiting on the user / caveats | `{}` — the agent finishes; no route to the user (gap) |
| complete | `{}` (lock and snapshot written) |
| version notice | first line of a follow-up; on a silent outcome not shown (gap) |

Cursor stops after `loop_limit` (5) follow-ups. With `status` `aborted` or `error` the same output
is produced; whether Cursor submits a follow-up then is not documented (unverified).

## Example

```json
{"conversation_id":"c1","generation_id":"g1","model":"m","hook_event_name":"stop","cursor_version":"3.31","workspace_roots":["/work/project"],"user_email":null,"transcript_path":null,"status":"completed","loop_count":0}
```

With an unresolved dependent: `{"followup_message":"<the Claude Code block reason>"}`.

## Generated files (`plumb plugin --host cursor`)

| Path | Kind | Content |
|------|------|---------|
| `.cursor/hooks.json` | shared JSON | `version` set to 1 when absent (another value → exit 5); `hooks.stop`: plumb's entry `{"command":"plumb --expect-version <v> --root \"<kb>\" hook cursor stop","timeout":60,"loop_limit":5}` (an entry is plumb's when its `command` starts with `plumb ` and contains `hook cursor `; replaced in place, others kept) |
| `.cursor/mcp.json` | shared JSON | `mcpServers.plumb` = `{"type":"stdio","command":"plumb","args":["--expect-version","<v>","--project-dir","${workspaceFolder}","--root","<kb>","mcp"]}` |
| `.agents/skills/plumb/SKILL.md` | owned (shared) | the existing guide, host-neutral wording |
| `AGENTS.md` | managed block | pointer with the Cursor lines |

Pointer lines (Cursor): `Cursor: no plumb feedback after edits (Cursor's edit hook cannot reach
you); run plumb impact --changed <file> and plumb requirements <id> yourself after each edit.` /
`Cursor: plumb's message for the user when you finish is not shown; when plumb check reports
waiting on the user, tell the user the questions.` / `Cursor: after 5 follow-ups in one turn Cursor
lets you finish; run plumb check before finishing.`

## Gaps (parity.md)

C1 gap; C3 gap; C7 notice on a silent stop not shown; `loop_limit` 5; `aborted`/`error` behaviour
unverified; `cursor-agent` CLI per-event hook support unverified. Fallback: CI. Claude-file double
run handled by FR-013 (marker `cursor_version`).

## Contract tests (`host_cursor.rs`)

`stop_blocks_unresolved`, `stop_blocks_unescalated_finding`, `stop_allows_complete_writes_lock`,
`stop_waiting_on_user_silent`, `stop_caveat_silent`, `stop_loop_count_positive_still_blocks`,
`stop_aborted_same_output`, `stop_input_error_blocks`,
`root_from_claude_project_dir_in_subdirectory`, `version_mismatch_block`,
`version_mismatch_silent_not_shown`, `text_identical_to_claude`, `json_envelope`; generation:
`cursor_files`, `cursor_hooks_user_entries_kept`, `cursor_hooks_version_conflict_refused`.
