# Contract: Gemini CLI adapter (`plumb hook gemini …`, `--host gemini`)

Facts: research R2 (sources checked 2026-11-28). All of C1–C3 have confirmed routes, so the digest
and the delivery continuation never apply (FR-041–FR-043 off).

## Events and registration

| plumb event | Gemini event | Matcher | Timeout |
|-------------|--------------|---------|---------|
| post-edit | `AfterTool` | `write_file\|replace` (regex on the tool name) | 30000 ms |
| stop | `AfterAgent` | none | 60000 ms |

Shell edits (`run_shell_command`) are not observed, as Claude Code's `Bash` is not (the stop hook
still sees every change).

## Input mapping

| HookRequest | Gemini payload |
|-------------|----------------|
| `edited` | `tool_input.file_path` (string); missing or not a string → input error `the hook input has no tool_input.file_path` (as 002) |
| `cwd` | `cwd` (the hook process also runs there) |
| `continued` | `stop_hook_active` (only recorded; Gemini needs no delivery continuation) |
| project directory | `GEMINI_PROJECT_DIR` (FR-011 order) |

Stdin that is not a JSON object → input error.

## Output (stdout is always one JSON object; exit 0)

| HookResult | stdout |
|------------|--------|
| post-edit `agent_text` | `{"hookSpecificOutput":{"hookEventName":"AfterTool","additionalContext":<agent_text>}}` |
| post-edit nothing to say | `{}` |
| stop `block` | `{"decision":"deny","reason":<agent_text>}` — Gemini rejects the answer and sends `reason` to the agent as a new prompt |
| stop `user_text` (waiting on the user, caveats) | `{"systemMessage":<user_text>}` (shown to the user only; the agent finishes) |
| stop complete, no caveats | `{}` (lock and snapshot written) |
| version notice on a silent outcome | post-edit: `additionalContext` = the notice; stop: `systemMessage` = the notice |

Caps: 9,000 characters (no documented limit). `stop_hook_active: true` does not change the
decision (FR-014); Gemini documents no cap on retries.

## Examples (invoicing fixture, edit to `rules/payment-terms.md#limits`)

Input (documented fields, research R2):

```json
{"session_id":"s1","transcript_path":"/tmp/t.json","cwd":"/work/project","hook_event_name":"AfterTool","timestamp":"2026-11-28T10:00:00Z","tool_name":"replace","tool_input":{"file_path":"/work/project/kb/rules/payment-terms.md","old_string":"30 days","new_string":"14 days"},"tool_response":{"llmContent":"ok","returnDisplay":"ok"}}
```

Output: `{"hookSpecificOutput":{"hookEventName":"AfterTool","additionalContext":"plumb: the edit to rules/payment-terms.md changed …"}}` where the text equals `plumb hook claude post-edit`'s `additionalContext` for the same change.

Stop with an unresolved dependent: `{"decision":"deny","reason":"<the Claude Code block reason>"}`.

## Generated files (`plumb plugin --host gemini`)

| Path | Kind | Content |
|------|------|---------|
| `.gemini/settings.json` | shared JSON | `hooks.AfterTool`: plumb's group `{"matcher":"write_file\|replace","hooks":[{"name":"plumb-post-edit","type":"command","command":"plumb --expect-version <v> --root \"<kb>\" hook gemini post-edit","timeout":30000}]}`; `hooks.AfterAgent`: `{"hooks":[{"name":"plumb-stop","type":"command","command":"plumb --expect-version <v> --root \"<kb>\" hook gemini stop","timeout":60000}]}` (plumb's groups replaced, others kept, as 002's UpsertHook); `mcpServers.plumb`: `{"command":"plumb","args":["--expect-version","<v>","--git-project-dir","--root","<kb>","mcp"]}` |
| `.agents/skills/plumb/SKILL.md` | owned (shared) | the host-neutral guide (R14) |
| `GEMINI.md` | managed block | pointer (below) |

Pointer block (Markdown markers): the corpus root, "Read `.agents/skills/plumb/SKILL.md` before
creating, editing, moving or deleting knowledge base files; use the `plumb` MCP tools", and the
line `Gemini CLI: all plumb hooks deliver directly; the folder must be trusted (project hooks, MCP
servers and skills are skipped in untrusted folders).`

## Gaps (parity.md)

None for C1–C7. Stated conditions: folder trust; minimum version not stated by the sources.

## Contract tests (`host_gemini.rs`)

`post_edit_changed_section`, `post_edit_outside_corpus`, `post_edit_no_lock_yet`,
`post_edit_input_errors` (not JSON, no `tool_input.file_path`), `stop_blocks_unresolved`,
`stop_blocks_unescalated_finding`, `stop_allows_complete_writes_lock`, `stop_waiting_on_user`,
`stop_caveat`, `stop_continued_still_blocks`, `stop_input_error_blocks`,
`version_mismatch_post_edit`, `version_mismatch_stop_silent`, `text_identical_to_claude`,
`truncation_cap`, `json_envelope`.
