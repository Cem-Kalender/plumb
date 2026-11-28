# Contract: Codex CLI adapter (`plumb hook codex …`, `--host codex`)

Facts: research R1 (sources checked 2026-11-28). Routes: C1 **unconfirmed** (`PostToolUse` is
documented for `apply_patch`, but issues 26751 and 26729 report it not firing) → digest rules on;
C3 **unconfirmed** (`systemMessage` display not described) → relay rules on.

## Events and registration

| plumb event | Codex event | Matcher | Handler |
|-------------|-------------|---------|---------|
| post-edit | `PostToolUse` | `apply_patch\|Edit\|Write` | `timeout: 30`, `additionalContextLimit: 9000`, `statusMessage: "plumb: checking what depends on the edit"` |
| stop | `Stop` | none (ignored) | `timeout: 60` |

## Input mapping

| HookRequest | Codex payload |
|-------------|---------------|
| `edited` | `tool_input.command` as a string: the patch headers `*** Add File: `, `*** Update File: `, `*** Delete File: `, `*** Move to: ` (lines trimmed; R8), paths in order of first appearance; a move gives the old and the new path. Relative paths resolve against the payload `cwd`. Not a string, or no header → `Unknown` (FR-012 fallback with its head line). |
| `cwd` | `cwd` |
| `continued` | `stop_hook_active == true` |
| project directory | `--git-project-dir` (generated commands); Codex documents no variable |

Per edited corpus file the Claude Code post-edit entry is produced (FR-013); a deleted file's entry
is 002's text for a removed target; files outside the corpus are skipped; nothing in the corpus →
nothing to say.

## Output (one JSON object; exit 0)

| HookResult | stdout |
|------------|--------|
| post-edit `agent_text` | `{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":<agent_text>}}` |
| post-edit nothing to say | `{}` |
| stop `block` | `{"decision":"block","reason":<block reason, then a blank line, then the digest>}` (FR-041) |
| stop `deliver` (first attempt, would finish) | `{"decision":"block","reason":<delivery text (R9)>,"systemMessage":<user_text if any>}` — the continuation prompt carries the digest and, when there are user messages, `plumb: tell the user in your final message:` with them |
| stop continued (`stop_hook_active: true`), waiting on the user / caveats | `{"systemMessage":<user_text>}` (no decision; the agent finishes) |
| stop complete, no caveats, nothing to deliver | `{}` (lock and snapshot written) |
| version notice on an otherwise silent outcome | carried in the delivery continuation on the first attempt; `systemMessage` on a continued one |

Caps: 9,000 characters for `additionalContext` and `reason`; the generated
`additionalContextLimit: 9000` (tokens) keeps Codex from replacing plumb's text with a file
preview. Codex documents no cap on consecutive Stop continuations: plumb keeps blocking while
something is open (FR-014); the user can interrupt; CI is the backstop.

## Examples

Input (documented fields; the patch shape follows the Codex `apply_patch` grammar):

```json
{"session_id":"thr_1","transcript_path":"/work/project/.codex/rollout.jsonl","cwd":"/work/project","hook_event_name":"PostToolUse","model":"gpt-5","turn_id":"t1","tool_name":"apply_patch","tool_use_id":"c1","tool_input":{"command":"*** Begin Patch\n*** Update File: kb/rules/payment-terms.md\n@@\n-Payment is due within 30 days.\n+Payment is due within 14 days.\n*** Add File: kb/rules/new.md\n+---\n*** End Patch\n"},"tool_response":"Success."}
```

Output: `additionalContext` holds the entry for `rules/payment-terms.md`, then the entry for
`rules/new.md`, each byte-identical to the Claude Code post-edit text for that file.

## Generated files (`plumb plugin --host codex`)

| Path | Kind | Content |
|------|------|---------|
| `.codex/hooks.json` | shared JSON | `hooks.PostToolUse`: plumb's group `{"matcher":"apply_patch\|Edit\|Write","hooks":[{"type":"command","command":"plumb --expect-version <v> --git-project-dir --root \"<kb>\" hook codex post-edit","timeout":30,"additionalContextLimit":9000,"statusMessage":"plumb: checking what depends on the edit"}]}`; `hooks.Stop`: `{"hooks":[{"type":"command","command":"plumb --expect-version <v> --git-project-dir --root \"<kb>\" hook codex stop","timeout":60}]}` |
| `.codex/config.toml` | managed block (`#` markers) | `[mcp_servers.plumb]` `command = "plumb"`, `args = ["--expect-version", "<v>", "--git-project-dir", "--root", "<kb>", "mcp"]` |
| `.agents/skills/plumb/SKILL.md` | owned (shared) | host-neutral guide |
| `AGENTS.md` | managed block | pointer with the Codex lines below |

Pointer lines (Codex): `Codex CLI: post-edit feedback is delayed to stop (PostToolUse for
apply_patch is documented but reported not to fire; unverified) — plumb's stop check gives you the
impact of every file changed since the lock.` / `Codex CLI: messages for the user come back to you
at stop; relay them in your final message.` / `Codex CLI: the project and each plumb hook must be
trusted (/hooks); after plumb plugin regenerates the hooks, trust them again.`

## Gaps (parity.md)

C1 delayed to stop (unverified route); C3 relayed by the agent (plus `systemMessage`, unverified);
C7 silent-outcome notice relayed; no documented stop-continuation cap; hook re-trust after every
regeneration (the command carries `--expect-version`).

## Contract tests (`host_codex.rs`)

`post_edit_patch_update`, `post_edit_patch_multi_file_order`, `post_edit_patch_move_and_delete`,
`post_edit_patch_outside_corpus`, `post_edit_command_not_string_falls_back`,
`post_edit_no_header_falls_back`, `post_edit_input_errors`, `stop_blocks_with_digest`,
`stop_deliver_first_attempt_complete`, `stop_deliver_waiting_on_user_relay`,
`stop_continued_complete_writes_lock`, `stop_continued_waiting_on_user_system_message`,
`stop_continued_still_blocks`, `stop_caveat`, `stop_input_error_blocks`,
`version_mismatch_post_edit`, `version_mismatch_stop_silent`, `text_identical_to_claude`,
`truncation_cap`, `json_envelope`; plugin: `codex_toml_block_new`, `codex_toml_block_replace`,
`codex_toml_plumb_outside_block_refused`, `codex_toml_unparseable_refused`.
