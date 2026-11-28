# Codex CLI payload fixtures

Placeholders: `{CWD}` is replaced by the test's working directory (the repository root unless the
test says otherwise). Every payload is **documented**, not recorded: no Codex run produced them
(spec 005 research R1, R8; the end-to-end script `tests/e2e/hosts/codex/run.sh` would record real
ones).

| File | Source | Checked | Kind |
|------|--------|---------|------|
| `post_tool_apply_patch_update.json` | https://learn.chatgpt.com/docs/hooks (common input fields; `PostToolUse` `tool_name`, `tool_use_id`, `tool_input`, `tool_response`; "`Bash` and `apply_patch` use `tool_input.command`"); patch grammar from https://github.com/openai/codex/blob/main/codex-rs/apply-patch/src/parser.rs | 2026-11-28 | documented |
| `post_tool_apply_patch_two_files.json` | as above: two `*** Update File:` hunks (retention first, then payment terms) | 2026-11-28 | documented |
| `post_tool_apply_patch_add_and_move.json` | as above: `*** Add File:` and `*** Update File:` with `*** Move to:` | 2026-11-28 | documented |
| `post_tool_apply_patch_delete_only.json` | as above: one `*** Delete File:` hunk | 2026-11-28 | documented |
| `post_tool_apply_patch_outside_corpus.json` | as above: `*** Add File:` of a file outside the corpus root | 2026-11-28 | documented |
| `post_tool_apply_patch_command_not_string.json` | hooks page fields; `tool_input.command` deliberately not a string (an array) | 2026-11-28 | documented shape, invalid value |
| `post_tool_apply_patch_no_header.json` | hooks page fields; `tool_input.command` a string without patch headers | 2026-11-28 | documented shape, no headers |
| `stop.json` | https://learn.chatgpt.com/docs/hooks (common input fields; `Stop` `stop_hook_active`, `last_assistant_message`) | 2026-11-28 | documented |
| `stop_continued.json` | as `stop.json` with `stop_hook_active: true` (the stop was already continued) | 2026-11-28 | documented |
| `not_json.txt` | not a payload: stdin that is not JSON (input-error path) | 2026-11-28 | — |
