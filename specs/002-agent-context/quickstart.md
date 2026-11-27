# Quickstart: validating 002 end to end

Runnable scenarios that prove the feature works. Contracts: [contracts/](contracts/); types:
[data-model.md](data-model.md). Prerequisites: a release build of plumb on `PATH`, the policy
fixture `tests/fixtures/policy-small` (extended for 002 with the eval's invoicing documents:
`rule-payment-terms`, `rule-reminders`, `rule-late-interest`, `rule-retention`,
`reg-record-retention`, `proc-dunning`, `proc-archiving`), copied to a scratch directory and
locked with the new `plumb lock` (which also writes `plumb.snapshot`).

## 1. Old → new text (US2)

1. Change `rule-late-interest#rate` from 8% to 10%.
2. `plumb stale` → `proc-dunning#step-2` unresolved, with a diff `- … 8% …` / `+ … 10% …` and the
   rate's requirements (`reg-late-payment-act#article-4`) with their text. Exit 1.
3. `plumb stale --format json` → `change.old.text` and `change.new.text` in full.
4. Delete `plumb.snapshot`; `plumb stale` → same entries, old text "unavailable: no snapshot" with
   the fix; exit unchanged.

## 2. Passed-on review (US3)

1. Change `rule-payment-terms#standard-term` from 30 to 45 days.
2. `plumb ack rule-reminders#first-reminder --on rule-payment-terms#standard-term --reason "…"`.
3. `plumb stale` → `proc-dunning#step-1` stale on `rule-reminders#first-reminder`, "reviewed
   because rule-payment-terms#standard-term changed", with the 30 → 45 diff.
4. Edit step 1 to day 52 → status `updated`. Change the standard term again → the
   acknowledgement from step 2 no longer applies.

## 3. Escalation and completion (US1, US8)

1. Change `rule-retention#period` from 7 to 5 years.
2. `plumb requirements rule-retention#period` → `reg-record-retention#article-2` with "7 years".
3. `plumb check` → exit 1 (blocked), lists `proc-archiving#step-1`.
4. `plumb escalate proc-archiving#step-1 --on rule-retention#period --question "Keep 5 years
   despite the 7-year regulation, or revert?"`.
5. `plumb check` → exit 6, the question; `plumb lock` → exit 1, lists the question;
   `plumb stale` → exit 6; `plumb status` → next step "waiting on the user".
6. Feed `tests/hooks/stop-waiting.json` to `plumb hook claude stop` → `{"systemMessage": …}` with
   the question, no `decision`; no lock written.
7. Acknowledge the pair (the user decided) → the escalation line is removed; `plumb check` exit 0;
   `plumb lock` writes lock and snapshot.

Finding escalation: create a procedure with `plumb new procedure --title "Disputes"`, run
`plumb check` (blocked by `constraint.min`), `plumb escalate --finding procedures/disputes.md
--rule constraint.min --value 0 --question "…"`, `plumb check` → exit 6, `plumb validate` → still
exit 1 with the question shown.

## 4. Working directory robustness (US5)

From the project directory, `kb/` and `kb/rules/`, with `CLAUDE_PROJECT_DIR` set to the project
directory, run the post-edit and stop adapters with `--root kb` and the same hook input: identical
output. Run `plumb validate` from `/tmp` without `--root`: the error names the working directory,
the searched directories and the fix.

## 5. MCP (US6)

1. `plumb --root kb mcp < tests/mcp/session-status.jsonl` → responses equal the golden file.
2. Call `status` and compare `structuredContent` (minus `exit_code`, `guidance` and `truncation`)
   with `plumb status --format json`. A result whose serialized `structuredContent` would exceed
   40,000 characters is cut at whole entries and carries `truncation` (contracts/mcp.md).
3. Change a description in `plumb.toml` mid-session → `notifications/tools/list_changed`, and the
   next `tools/list` shows the new description.

## 6. Plugin (US6)

1. In a scratch repository with the corpus in `kb/`: `plumb --root kb plugin` → plugin under
   `.claude/plumb`, `.claude-plugin/marketplace.json`, settings keys.
2. `plumb --root kb plugin --check` → exit 0; edit `plumb.toml` → exit 1.
3. `claude plugin validate .claude/plumb` → valid (local check with Claude Code 2.1.332).
4. Headless: `claude --plugin-dir .claude/plumb -p "…"` → hooks and MCP active (eval harness).

## 7. Determinism and performance

- Determinism test (shuffled listing, 1 and 8 threads) on every new command, the snapshot, the
  escalations file, the guide, the plugin and the MCP session.
- `cargo bench` (local): post-edit with snapshot < 200 ms; status/check/stale < 2 s on the
  2,000-file corpus; record the snapshot size in `docs/benchmarks.md`.

## 8. Agent eval re-run (acceptance, SC-001–SC-009)

On branch `002-agent-eval` (eval harness, `evals/agent`): add a setup variant that generates the
plugin with the plumb version under test and runs `claude --plugin-dir <plugin> -p …` (MCP tools
added to `--allowedTools`), with the committed starting state locked by the new plumb (snapshot
included). Fix the `rule-late-interest#rate` off-by-one. Scenarios, prompts and rubric stay
unchanged. Run 7 × 2 and grade against SC-001–SC-009.
