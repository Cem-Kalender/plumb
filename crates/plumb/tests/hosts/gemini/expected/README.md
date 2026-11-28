# Expected Gemini CLI stdout

One file per outcome, each one line of JSON as `plumb hook gemini …` prints it
(contracts/hosts/gemini.md "Output"). The shape (`hookSpecificOutput` with `hookEventName:
"AfterTool"`, `decision: "deny"` with `reason`, `systemMessage`, `{}`) is written from the
contract; the texts inside are the Claude Code texts for the same change (FR-005), checked
against the hand-written texts of `tests/hooks.rs` where those exist (waiting on the user, the
caveat, the blocked mix) and against the invoicing fixture otherwise.

| File | Test |
|------|------|
| `post_edit_changed_section.out` | `post_edit_changed_section`, `root_from_claude_project_dir_in_subdirectory` |
| `post_edit_no_lock_yet.out` | `post_edit_no_lock_yet` |
| `post_edit_not_json.out`, `post_edit_no_file_path.out` | `post_edit_input_errors` |
| `silent.out` | `post_edit_outside_corpus`, `stop_allows_complete_writes_lock` |
| `stop_blocks_unresolved.out` | `stop_blocks_unresolved`, `stop_continued_still_blocks` |
| `stop_blocks_unescalated_finding.out` | `stop_blocks_unescalated_finding` (escalate-s5 `blocked-mixed`) |
| `stop_waiting_on_user.out` | `stop_waiting_on_user` (escalate-s5 `finding-escalated`) |
| `stop_caveat.out` | `stop_caveat` (escalate-s5 `complete-caveat`) |
| `stop_input_error_blocks.out` | `stop_input_error_blocks` |
| `version_mismatch_post_edit.out`, `version_mismatch_stop_silent.out` | `version_mismatch_*` (`--expect-version 0.0.1`) |
