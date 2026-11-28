# Gemini CLI hook payloads

Written from the documented schema (spec 005 research R2), not recorded from a run. Checked
2026-11-28. Level: **documented**.

Sources (the documentation is served from the repository, branch `main`):

- https://github.com/google-gemini/gemini-cli/blob/main/docs/hooks/reference.md — the common
  input fields (`session_id`, `transcript_path`, `cwd`, `hook_event_name`, `timestamp`), the
  `AfterTool` fields (`tool_name`, `tool_input`, `tool_response` with `llmContent`,
  `returnDisplay`) and the `AfterAgent` fields (`prompt`, `prompt_response`, `stop_hook_active`).
  The reference has no verbatim full payload example.
- https://github.com/google-gemini/gemini-cli/tree/main/packages/core/src/tools/definitions —
  the edit tools `write_file` (`file_path`, `content`) and `replace` (`file_path`,
  `old_string`, `new_string`).

Placeholders filled in by the tests (`tests/common/hosts.rs`): `{ROOT}` the repository,
`{CWD}` the hook's working directory.

| File | Event | What it is |
|------|-------|------------|
| `after_tool_replace.json` | `AfterTool` | `replace` of `kb/rules/payment-terms.md` (absolute path) |
| `after_tool_write_file.json` | `AfterTool` | `write_file` of the same file |
| `after_tool_outside_corpus.json` | `AfterTool` | `write_file` of `src/main.rs`, outside the corpus |
| `after_tool_no_file_path.json` | `AfterTool` | `replace` without `tool_input.file_path` (input error) |
| `after_agent.json` | `AfterAgent` | the agent tries to finish, `stop_hook_active: false` |
| `after_agent_continued.json` | `AfterAgent` | the same after a denied finish, `stop_hook_active: true` |
| `not_json.txt` | either | stdin that is not JSON (input error) |
