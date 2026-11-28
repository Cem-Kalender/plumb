# End-to-end host runs: status

One row per script in this directory (spec 005 FR-030, SC-007). None has been run: every parity
entry rests on official documentation and contract tests only ("confirmed" is not a run in the
real host; specs/005-host-agnostic/contracts/parity.md "Levels"). The scripts and their checks
are described in each `<host>/README.md`.

| Host | Status | Target host version | Script | Last run (date, host version, result) | What a pass changes |
|------|--------|---------------------|--------|----------------------------------------|---------------------|
| claude-code | not yet run | Claude Code 2.1.332 | `claude-code/run.sh` | — | Re-confirms the reference and the guard's marker assumption (no `timestamp` or `cursor_version` in Claude Code's payloads); C1 and C2 may be recorded as verified e2e |
| codex | not yet run | Codex CLI 0.172.0 | `codex/run.sh` | — | C1 (`PostToolUse` for `apply_patch`, now unverified) and C2 may move to verified e2e; C3 only with the manual escalation step |
| gemini | not yet run | Gemini CLI v0.71.1 | `gemini/run.sh` | — | C1 and C2 may move to verified e2e; C3 when the run (or the manual step) shows the `systemMessage` |
| copilot | not yet run | Copilot CLI 1.0.117 (VS Code: manual checklist) | `copilot/run.sh` | — | C2 (CLI) may move to verified e2e; the guard and `CLAUDE_PROJECT_DIR` under Copilot are confirmed or refuted; the recorded `edit`/`create` payloads inform a later spec on C1 (a gap stays a gap) |
| cursor | not yet run | cursor-agent v2026.11.19 (IDE: manual checklist) | `cursor/run.sh` | — | C2 (CLI) may move to verified e2e; whether `cursor_version` is in Claude-format payloads (the guard's marker, unverified) is settled; the recorded edit payloads inform a later spec on C1 |

## Recording a run

Per specs/005-host-agnostic/contracts/parity.md "Changing an entry": a parity entry moves to
"verified e2e" only by a passing run recorded here (host version, date, an excerpt of the
script's `PASS`/`FAIL` lines and `result.txt`), in the same commit as the entry change, and only
for the capabilities the run exercised. A failing run is recorded as well and leaves the entry as
it is. A gap that a later host version closes is a new spec, not a silent change.
