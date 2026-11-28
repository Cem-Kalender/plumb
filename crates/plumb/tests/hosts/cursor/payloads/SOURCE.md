# Cursor payload fixtures

All payloads are **documented**, not recorded: built from the fields that Cursor's hook
documentation lists (spec 005 research R4, sources checked 2026-11-28). No payload here was
captured from a real Cursor run; `tests/e2e/hosts/cursor/` is where a recorded payload will come
from. Placeholders: `{ROOT}` (the repository root), `{CWD}` (the hook's working directory).

| File | Source | Kind | What it is |
|------|--------|------|------------|
| `stop_completed.json` | https://cursor.com/docs/hooks (common fields; `stop` input `status`, `loop_count`), 2026-11-28 | documented | `stop` after a completed turn, `loop_count` 0 (the example in contracts/hosts/cursor.md) |
| `stop_continued.json` | https://cursor.com/docs/hooks, 2026-11-28 | documented | `stop` after two follow-ups in the same turn (`loop_count` 2) |
| `stop_aborted.json` | https://cursor.com/docs/hooks, 2026-11-28 | documented | `stop` with `status` `aborted` (what Cursor does with a follow-up then is not documented: unverified) |
| `not_json.txt` | none | constructed | stdin that is not JSON (the input-error path) |
| `claude_stop_from_cursor.json` | https://cursor.com/docs/reference/third-party-hooks and https://cursor.com/docs/hooks (common fields), 2026-11-28 | documented fields, assumed shape | Claude Code's `Stop` input as Cursor sends it when it runs the hooks of `.claude/settings.json`: Claude Code's fields plus Cursor's common fields, among them `cursor_version` (the guard's marker, research R10). Which fields Cursor actually sends to Claude-format hooks is not documented field by field (unverified) |
| `claude_post_edit_from_cursor.json` | as above | documented fields, assumed shape | Claude Code's `PostToolUse` input for an `Edit` of `kb/rules/payment-terms.md` with Cursor's common fields (`cursor_version`) |
