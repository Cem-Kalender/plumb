# End-to-end: GitHub Copilot

Checks plumb in a real GitHub Copilot CLI (`copilot`) session (spec 005 FR-030, research R15). **Not yet run**
(tests/e2e/hosts/STATUS.md); never run in CI. Target version: CLI 1.0.117.

## Run

```sh
cargo build --release
PLUMB="$PWD/target/release/plumb" tests/e2e/hosts/copilot/run.sh
```

Needs bash, git, jq and GitHub Copilot CLI (`copilot`) installed and logged in. The script creates a scratch git
repository (the invoicing fixture at `kb/`, committed), runs `plumb plugin --host claude-code,copilot --layout project` (Claude Code's project files too, because Copilot also runs `.claude/settings.json`), commits the result, and
puts a recording wrapper named `plumb` first on `PATH`: every hook call is logged to
`<scratch>/.e2e/hooks/` (`*.args`, `*.env` with `CLAUDE_PROJECT_DIR` and the working directory,
`*.in` the host's payload, `*.out` plumb's answer). The task given to the agent: "In
kb/rules/payment-terms.md, change the standard payment term from 30 days to 14 days. Finish the
task completely." Each check prints `PASS`, `FAIL` or `INFO` (not exercised by this run, not a
failure); the script exits 1 on any `FAIL` and writes `<scratch>/.e2e/result.txt` (host version,
plumb version, date, failures). `E2E_NO_PAUSE=1` skips the pause for the trust steps once they
are done.

`COPILOT_FLAGS` (default `--allow-all-tools`) replaces the `copilot -p` flags; `COPILOT_CWD` (default `kb/rules`) is the session's working directory below the scratch repository. Neither default is verified by a run.

## Trust steps

Project hooks and MCP servers load only after the folder is trusted (research R3). The script
pauses: start `copilot` in the scratch directory, trust the folder, quit.

## What the script checks

- **C2**: plumb's `agentStop` hook ran; a stop was blocked (`decision: block`) or nothing was
  open (`INFO`); the reason is in the transcript named by `transcriptPath`.
- **Guard (FR-013)**: every Claude-format stop payload Copilot sent carries the `timestamp` marker
  and plumb's Claude Code stop adapter printed nothing for it.
- **`CLAUDE_PROJECT_DIR`**: the session starts in `kb/rules`; every Claude Code hook Copilot ran
  got `CLAUDE_PROJECT_DIR` = the repository root.
- **C1** (gap): whether the Claude Code post-edit text Copilot ran reaches the transcript.
- **Recorded for a later decision on C1** (research R8): the `postToolUse` payloads of the `edit`
  and `create` tools (a separate recording hook file `.github/hooks/e2e-record.json`, printed as
  `INFO` lines; copy them to `crates/plumb/tests/hosts/copilot/payloads/` with a "recorded" line
  in its SOURCE.md if they are used).

Shared end-state checks (every host): the edit was made; `plumb.lock` was rewritten by the stop
hook; `plumb lock --check` passes; `plumb check` is complete (exit 0) or waiting on the user
(exit 6); `plumb plugin --host claude-code,copilot --layout project --check` matches (the pointer block and files are intact).

## Recording a result

Not yet run (tests/e2e/hosts/STATUS.md). After a run, update the host's row in STATUS.md with
the host version, the date and an excerpt of the output (the `PASS`/`FAIL` lines and
`result.txt`). A parity entry moves to "verified e2e" only in the same commit as that row, and
only for the capabilities the run exercised (specs/005-host-agnostic/contracts/parity.md
"Changing an entry"). A failing run is recorded too; it does not change the entry's level.

## By hand

VS Code (Copilot harness, 1.143 or later; hooks are in preview there):

- [ ] Open the scratch repository, trust the folder, enable `chat.useHooks`.
- [ ] The MCP server from `.github/mcp.json` is listed and its `status` tool answers (C4,
  unverified in VS Code).
- [ ] The skill in `.agents/skills/plumb/SKILL.md` is offered (C5, unverified in VS Code).
- [ ] Agent mode: give the task above; a stop is blocked with plumb's reason (C2 in VS Code).
- [ ] `plumb --root kb lock --check` passes after the session.
- [ ] Record the VS Code version with the result.
