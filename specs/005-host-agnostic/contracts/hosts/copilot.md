# Contract: GitHub Copilot adapter (`plumb hook copilot …`, `--host copilot`)

Facts: research R3 (sources checked 2026-11-28). One hook file serves Copilot CLI, VS Code agent
mode on the Copilot harness (default since 1.143) and the Copilot cloud agent (noted, not
targeted). Routes: C1 **unconfirmed** — the channel is confirmed, but the edited path is not
documented, so feedback always uses the FR-012 fallback (unverified) → digest rules on; C3
**none** (no user-message field for `agentStop`) → relay rules on.

## Events and registration (camelCase format)

| plumb event | Copilot event | Matcher | Timeout |
|-------------|---------------|---------|---------|
| post-edit | `postToolUse` | `edit\|create\|apply_patch\|str_replace_editor` (compiled `^(?:…)$` against `toolName`) | `timeoutSec: 30` |
| stop | `agentStop` | none | `timeoutSec: 60` |

## Input mapping

| HookRequest | Copilot payload (camelCase) |
|-------------|-----------------------------|
| `edited` | always `Unknown` (the `toolArgs` shape of `edit`/`create` is not documented): every corpus file changed since the lock, with the FR-012 head line |
| `cwd` | `cwd` |
| `continued` | `stop_hook_active == true` |
| project directory | `--git-project-dir` (generated commands) |

A PascalCase payload (`hook_event_name` present) is accepted with the same mapping (`tool_name`,
`stop_hook_active`).

## Output (one JSON object; exit 0)

| HookResult | stdout |
|------------|--------|
| post-edit `agent_text` | `{"additionalContext":<agent_text>}` — appended to the tool result for the model |
| post-edit nothing to say | `{}` |
| stop `block` | `{"decision":"block","reason":<block reason + digest>}` — forces another agent turn with `reason` as the prompt |
| stop `deliver` (first attempt) | `{"decision":"block","reason":<delivery text with the digest and, when present, the user messages to relay>}` |
| stop continued, would finish | `{}` (complete: lock and snapshot written; waiting on the user: nothing written) |

Caps: **9,000 bytes** of UTF-8 per text (Copilot caps `additionalContext` at 10 KB), cut at whole
entries. Copilot ends the turn after 8 consecutive blocks (CLI 1.0.72); plumb does not change that
(FR-014).

## Example

```json
{"sessionId":"s1","timestamp":1764324000000,"cwd":"/work/project","toolName":"edit","toolArgs":{},"toolResult":{"resultType":"success","textResultForLlm":"Edited."}}
```

Output: `{"additionalContext":"plumb: the edited file is not named in the hook input — showing every file changed since the last lock.\nplumb: the edit to rules/payment-terms.md changed …"}`.

## Generated files (`plumb plugin --host copilot`)

| Path | Kind | Content |
|------|------|---------|
| `.github/hooks/plumb.json` | owned | `{"version":1,"hooks":{"postToolUse":[{"type":"command","matcher":"edit\|create\|apply_patch\|str_replace_editor","command":"plumb --expect-version <v> --git-project-dir --root \"<kb>\" hook copilot post-edit","timeoutSec":30}],"agentStop":[{"type":"command","command":"plumb --expect-version <v> --git-project-dir --root \"<kb>\" hook copilot stop","timeoutSec":60}]}}` |
| `.github/mcp.json` | shared JSON | `mcpServers.plumb` = `{"type":"local","command":"plumb","args":["--expect-version","<v>","--git-project-dir","--root","<kb>","mcp"],"tools":["*"]}` |
| `.agents/skills/plumb/SKILL.md` | owned (shared) | host-neutral guide |
| `AGENTS.md` | managed block | pointer with the Copilot lines |

Root `.mcp.json` is never touched for Copilot (Claude Code's; lead Q5).

Pointer lines (Copilot): `GitHub Copilot: post-edit feedback lists every file changed since the
lock (the edited file is not named in Copilot's hook input; unverified) and is repeated at stop.` /
`GitHub Copilot: messages for the user come back to you at stop; relay them in your final
message.` / `GitHub Copilot in VS Code: the MCP server in .github/mcp.json and the skill in
.agents/skills are unverified there; the folder must be trusted.`

## Gaps (parity.md)

C1 delayed to stop (and unnamed-file feedback, unverified); C3 relayed by the agent; C4 and C5 in
VS Code unverified; C7 silent-outcome notice relayed; Claude-file double run handled by FR-015
(marker `timestamp`, risk stated).

## Contract tests (`host_copilot.rs`)

`post_edit_changed_since_lock`, `post_edit_nothing_changed`, `post_edit_outside_corpus_only`,
`post_edit_pascal_case_payload`, `post_edit_input_errors`, `stop_blocks_with_digest`,
`stop_deliver_first_attempt_complete`, `stop_deliver_waiting_on_user_relay`,
`stop_continued_complete_writes_lock`, `stop_continued_waiting_on_user_silent`,
`stop_continued_still_blocks`, `stop_caveat_relayed`, `stop_input_error_blocks`,
`version_mismatch_post_edit`, `version_mismatch_stop_silent_relayed`, `text_identical_to_claude`,
`byte_cap_non_ascii`, `json_envelope`.
