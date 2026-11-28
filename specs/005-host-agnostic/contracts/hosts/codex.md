# Contract: Codex CLI adapter (`plumb hook codex …`, `--host codex`)

Facts: research R1 (sources checked 2026-11-28). C1's route is documented but **unverified**:
`PostToolUse` is documented for `apply_patch`, while issues 26751 (open) and 26729 report it not
firing. C3: `systemMessage` exists, its display to the user is **unverified**.

## Events and registration

| plumb event | Codex event | Matcher | Handler |
|-------------|-------------|---------|---------|
| post-edit | `PostToolUse` | `apply_patch\|Edit\|Write` | `timeout: 30`, `additionalContextLimit: 9000` (R7) |
| stop | `Stop` | none (ignored by Codex) | `timeout: 60` |

## Input mapping

| plumb input | Codex payload |
|-------------|---------------|
| edited paths | `tool_input.command` as a string: header lines `*** Add File: `, `*** Update File: `, `*** Move to: ` (trimmed; R8), in order of first appearance; `*** Delete File: ` paths and moved-from paths get no entry. Relative paths resolve against the payload `cwd`. Not a string, or no such header → nothing to say (`{}`). |
| `cwd` | `cwd` |
| project directory | `--project-dir "$(git rev-parse --show-toplevel)"` in the generated command (R9) |

Each edited corpus file gets the existing Claude Code post-edit text; several are joined in order
under the one cap (FR-011); files outside the corpus are skipped, as in Claude Code.

## Output (one JSON object; exit 0)

| Existing result | stdout |
|-----------------|--------|
| post-edit context | `{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":<text>}}` |
| post-edit nothing to say | `{}` |
| stop blocked (or error) | `{"decision":"block","reason":<the Claude Code block reason>}` — Codex continues the agent with `reason` as a new prompt |
| stop waiting on the user / caveats | `{"systemMessage":<the Claude Code text>}` |
| stop complete, no caveats | `{}` (lock and snapshot written) |
| version notice on a silent outcome | post-edit: `additionalContext` = the notice; stop: `systemMessage` = the notice |

`stop_hook_active` is not read (FR-012). Codex documents no cap on consecutive continuations.

## Example

```json
{"session_id":"thr_1","transcript_path":"/work/project/.codex/rollout.jsonl","cwd":"/work/project","hook_event_name":"PostToolUse","model":"gpt-5","turn_id":"t1","tool_name":"apply_patch","tool_use_id":"c1","tool_input":{"command":"*** Begin Patch\n*** Update File: kb/rules/payment-terms.md\n@@\n-Payment is due within 30 days.\n+Payment is due within 14 days.\n*** End Patch\n"},"tool_response":"Success."}
```

Output: `{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"plumb: the edit to rules/payment-terms.md changed …"}}`, the text byte-identical to `plumb hook claude post-edit`'s.

## Generated files (`plumb plugin --host codex`)

| Path | Kind | Content |
|------|------|---------|
| `.codex/hooks.json` | shared JSON | `hooks.PostToolUse`: plumb's group `{"matcher":"apply_patch\|Edit\|Write","hooks":[{"type":"command","command":"plumb --expect-version <v> --project-dir \"$(git rev-parse --show-toplevel)\" --root \"<kb>\" hook codex post-edit","timeout":30,"additionalContextLimit":9000}]}`; `hooks.Stop`: `{"hooks":[{"type":"command","command":"plumb --expect-version <v> --project-dir \"$(git rev-parse --show-toplevel)\" --root \"<kb>\" hook codex stop","timeout":60}]}` (plumb's groups replaced, others kept) |
| `.codex/config.toml` | managed block (`#` markers) | `[mcp_servers.plumb]` with `command = "plumb"` and `args = ["--expect-version", "<v>", "--root", "<kb>", "mcp"]` |
| `.agents/skills/plumb/SKILL.md` | owned (shared) | the existing guide, host-neutral wording |
| `AGENTS.md` | managed block | pointer with the Codex lines below |

Pointer lines (Codex): `Codex CLI: post-edit feedback is unverified — PostToolUse for apply_patch
is documented but reported not to fire; run plumb impact --changed <file> after an edit if you see
no plumb text.` / `Codex CLI: whether plumb's messages for the user are shown is unverified.` /
`Codex CLI: the project and each plumb hook must be trusted (/hooks), and trusted again after plumb
plugin regenerates them.`

(The first line names an existing command the guide already describes; no new behaviour.)

## Gaps (parity.md)

C1 unverified; C3 unverified; C4 server working directory unverified; no documented
stop-continuation cap; hooks need git and a POSIX shell; re-trust after every regeneration.
Fallback: CI (`plumb validate`, `plumb stale --baseline`, `plumb lock --check`).

## Contract tests (`host_codex.rs`)

`post_edit_patch_update`, `post_edit_patch_two_files_order`, `post_edit_patch_add_and_move`,
`post_edit_patch_delete_only_silent`, `post_edit_patch_outside_corpus_silent`,
`post_edit_command_not_string_silent`, `post_edit_no_header_silent`, `post_edit_input_errors`,
`stop_blocks_unresolved`, `stop_blocks_unescalated_finding`, `stop_allows_complete_writes_lock`,
`stop_waiting_on_user`, `stop_caveat`, `stop_continued_still_blocks`, `stop_input_error_blocks`,
`version_mismatch_post_edit`, `version_mismatch_stop_silent`, `root_from_project_dir_option`
(working directory `kb/rules`, `--project-dir <repo root>`), `text_identical_to_claude`,
`truncation_cap`, `json_envelope`; generation: `codex_toml_block_new`, `codex_toml_block_replace`,
`codex_toml_plumb_outside_block_refused`, `codex_toml_unparseable_refused`.
