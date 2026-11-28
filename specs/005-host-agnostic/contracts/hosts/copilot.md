# Contract: GitHub Copilot adapter (`plumb hook copilot stop`, `--host copilot`)

Facts: research R3 (sources checked 2026-11-28). One hook file serves Copilot CLI, VS Code agent
mode on the Copilot harness (default since 1.143) and the Copilot cloud agent (noted, not
targeted). C1 is a **gap**: Copilot's hook input does not document which file an edit changed, so
no post-edit hook is generated (owner option B). C3 is a **gap**: `agentStop` has no user-message
field.

## Events and registration (camelCase format)

| plumb event | Copilot event | Matcher | Timeout |
|-------------|---------------|---------|---------|
| stop | `agentStop` | none | `timeoutSec: 60` |

## Input mapping

The existing stop check needs nothing from the payload; stdin must be a JSON object (else input
error). `stop_hook_active` is not read (FR-012). A PascalCase payload is accepted the same way.
Project directory: `--project-dir "$(git rev-parse --show-toplevel)"` in the generated `bash`
command (R9).

## Output (one JSON object; exit 0)

| Existing result | stdout |
|-----------------|--------|
| blocked (or error) | `{"decision":"block","reason":<the Claude Code block reason>}` — Copilot starts another agent turn with `reason` as the prompt |
| waiting on the user / caveats | `{}` — the agent finishes; the message has no route to the user (gap) |
| complete | `{}` (lock and snapshot written) |
| version notice | first line of a block reason; on a silent outcome not shown (gap) |

Copilot ends the turn after 8 consecutive blocks (CLI 1.0.72).

## Example

```json
{"sessionId":"s1","timestamp":1764324000000,"cwd":"/work/project","transcriptPath":"/tmp/t.jsonl","stopReason":"end_turn","stop_hook_active":false}
```

With an unresolved dependent: `{"decision":"block","reason":"<the Claude Code block reason>"}`.

## Generated files (`plumb plugin --host copilot`)

| Path | Kind | Content |
|------|------|---------|
| `.github/hooks/plumb.json` | owned | `{"version":1,"hooks":{"agentStop":[{"type":"command","bash":"plumb --expect-version <v> --project-dir \"$(git rev-parse --show-toplevel)\" --root \"<kb>\" hook copilot stop","timeoutSec":60}]}}` |
| `.github/mcp.json` | shared JSON | `mcpServers.plumb` = `{"type":"local","command":"plumb","args":["--expect-version","<v>","--root","<kb>","mcp"],"tools":["*"]}` |
| `.agents/skills/plumb/SKILL.md` | owned (shared) | the existing guide, host-neutral wording |
| `AGENTS.md` | managed block | pointer with the Copilot lines |

Root `.mcp.json` is never touched for Copilot (Claude Code's; lead Q5).

Pointer lines (Copilot): `GitHub Copilot: no plumb feedback after edits (Copilot's hook input does
not name the edited file); run plumb impact --changed <file> and plumb requirements <id> yourself
after each edit.` / `GitHub Copilot: plumb's message for the user when you finish is not shown;
when plumb check reports waiting on the user, tell the user the questions.` / `GitHub Copilot in
VS Code: the MCP server in .github/mcp.json and the skill in .agents/skills are unverified there;
the folder must be trusted.`

(These lines restate the existing guide's workflow steps for this host; no new behaviour.)

## Gaps (parity.md)

C1 gap; C3 gap; C4 and C5 in VS Code unverified; C4 server working directory unverified; C7 notice
on a silent stop not shown; Windows (`powershell`) not generated. Fallback: CI. Claude-file double
run handled by FR-013 (marker `timestamp`, risk stated).

## Contract tests (`host_copilot.rs`)

`stop_blocks_unresolved`, `stop_blocks_unescalated_finding`, `stop_allows_complete_writes_lock`,
`stop_waiting_on_user_silent`, `stop_caveat_silent`, `stop_continued_still_blocks`,
`stop_pascal_case_payload`, `stop_input_error_blocks`, `root_from_project_dir_option`, `version_mismatch_block`,
`version_mismatch_silent_not_shown`, `text_identical_to_claude`, `json_envelope`; generation:
`copilot_files`, `copilot_root_mcp_untouched`.
