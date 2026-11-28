# GitHub Copilot payload fixtures (spec 005 T034, research R3, R10)

Placeholders: `{CWD}` (the working directory of the run) and `{ROOT}` (the repository) are
filled in by `tests/common/hosts.rs`; `{FILE_PATH}` (the edited file) by `tests/claude_guard.rs`. Field values (session IDs, timestamps, transcript paths)
are made up; field names and types are the documented ones.

| File | Source | Checked | Kind |
|------|--------|---------|------|
| `agent_stop.json` | https://docs.github.com/en/copilot/reference/hooks-reference (`agentStop` input, camelCase format: `sessionId`, `timestamp` (number), `cwd`, `transcriptPath`, `stopReason: "end_turn"`, `stop_hook_active`) | 2026-11-28 | documented |
| `agent_stop_continued.json` | as `agent_stop.json`, with `stop_hook_active: true` (the stop after a block; CLI 1.0.72) | 2026-11-28 | documented |
| `stop_pascal.json` | https://docs.github.com/en/copilot/reference/hooks-reference (the PascalCase event name `Stop` selects the Claude-compatible payload format; `timestamp` is present in both formats, research R10). The snake_case field names besides `timestamp` follow Claude Code's documented Stop input; the exact PascalCase field set is not listed in research R3 (**unverified** until the e2e run) | 2026-11-28 | documented (format), field set unverified |
| `not_json.txt` | none: a malformed input for the input-error path | 2026-11-28 | constructed |
| `claude_stop.json` | Claude Code's documented Stop input (the recorded `tests/fixtures/hooks/stdin/stop.json`, 002) | 2026-11-28 | recorded |
| `claude_stop_with_timestamp.json` | `claude_stop.json` with Copilot's top-level `timestamp` (number): what Copilot sends when it runs the repository's `.claude/settings.json` hooks (hooks-reference, "cross-tool"; research R3, R10) | 2026-11-28 | documented (marker), combination unverified |
| `claude_post_tool_use_with_timestamp.json` | Claude Code's documented PostToolUse input for `Edit` (the recorded `tests/fixtures/hooks/stdin/post-edit.json`, 002) with Copilot's top-level `timestamp`, as above | 2026-11-28 | documented (marker), combination unverified |
