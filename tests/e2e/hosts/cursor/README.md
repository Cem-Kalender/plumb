# End-to-end: Cursor

Checks plumb in a real Cursor's CLI (`cursor-agent`) session (spec 005 FR-030, research R15). **Not yet run**
(tests/e2e/hosts/STATUS.md); never run in CI. Target version: v2026.11.19.

## Run

```sh
cargo build --release
PLUMB="$PWD/target/release/plumb" tests/e2e/hosts/cursor/run.sh
```

Needs bash, git, jq and Cursor's CLI (`cursor-agent`) installed and logged in. The script creates a scratch git
repository (the invoicing fixture at `kb/`, committed), runs `plumb plugin --host claude-code,cursor --layout project` (Claude Code's project files too, because Cursor also runs `.claude/settings.json`), commits the result, and
puts a recording wrapper named `plumb` first on `PATH`: every hook call is logged to
`<scratch>/.e2e/hooks/` (`*.args`, `*.env` with `CLAUDE_PROJECT_DIR` and the working directory,
`*.in` the host's payload, `*.out` plumb's answer). The task given to the agent: "In
kb/rules/payment-terms.md, change the standard payment term from 30 days to 14 days. Finish the
task completely." Each check prints `PASS`, `FAIL` or `INFO` (not exercised by this run, not a
failure); the script exits 1 on any `FAIL` and writes `<scratch>/.e2e/result.txt` (host version,
plumb version, date, failures). `E2E_NO_PAUSE=1` skips the pause for the trust steps once they
are done.

`CURSOR_FLAGS` (default `--force`) replaces the `cursor-agent -p` flags; not verified by a run.

## Trust steps

The CLI asks to approve project MCP servers (research R4). The script pauses: start
`cursor-agent` in the scratch directory, approve the plumb server, quit.

## What the script checks

- **C2**: plumb's `stop` hook ran (which events the `cursor-agent` CLI fires is unverified); a
  `followup_message` with plumb's reason was given or nothing was open (`INFO`); the reason is in
  the transcript named by `transcript_path`.
- **Guard (FR-013)**: the guard relies on `cursor_version` in the Claude-format payloads Cursor
  sends, which is **unverified**; every such stop payload must carry it, and plumb's Claude Code
  stop adapter must print nothing for it.
- **C1** (gap): whether the Claude Code post-edit text Cursor ran reaches the transcript.
- **Recorded for a later decision on C1** (research R8): the `postToolUse` and `afterFileEdit`
  payloads (recording entries added next to plumb's in `.cursor/hooks.json`, printed as `INFO`
  lines).

Shared end-state checks (every host): the edit was made; `plumb.lock` was rewritten by the stop
hook; `plumb lock --check` passes; `plumb check` is complete (exit 0) or waiting on the user
(exit 6); `plumb plugin --host claude-code,cursor --layout project --check` matches (the pointer block and files are intact).

## Recording a result

Not yet run (tests/e2e/hosts/STATUS.md). After a run, update the host's row in STATUS.md with
the host version, the date and an excerpt of the output (the `PASS`/`FAIL` lines and
`result.txt`). A parity entry moves to "verified e2e" only in the same commit as that row, and
only for the capabilities the run exercised (specs/005-host-agnostic/contracts/parity.md
"Changing an entry"). A failing run is recorded too; it does not change the entry's level.

## By hand

Cursor IDE (2.4 or later):

- [ ] Open the scratch repository; `.cursor/hooks.json` is loaded (Settings → Hooks).
- [ ] The plumb MCP server from `.cursor/mcp.json` is listed with `${workspaceFolder}` resolved,
  and its `status` tool answers (C4).
- [ ] The skill in `.agents/skills/plumb/SKILL.md` is offered; with Claude Code's
  `.claude/skills/plumb/SKILL.md` also present, note whether two `plumb` skills appear (C5).
- [ ] Give the task above; a stop gets plumb's follow-up; after 5 follow-ups Cursor lets the
  agent finish (C2, `loop_limit`).
- [ ] Note the payload of the edit tool's `postToolUse` (the hook log) for C1.
- [ ] Record the Cursor version with the result.
