# End-to-end: Claude Code (reference)

Checks plumb in a real Claude Code (`claude`) session (spec 005 FR-030, research R15). **Not yet run**
(tests/e2e/hosts/STATUS.md); never run in CI. Target version: 2.1.332.

## Run

```sh
cargo build --release
PLUMB="$PWD/target/release/plumb" tests/e2e/hosts/claude-code/run.sh
```

Needs bash, git, jq and Claude Code (`claude`) installed and logged in. The script creates a scratch git
repository (the invoicing fixture at `kb/`, committed), runs `plumb plugin --host claude-code` (the default plugin layout; the same files as without `--host`), commits the result, and
puts a recording wrapper named `plumb` first on `PATH`: every hook call is logged to
`<scratch>/.e2e/hooks/` (`*.args`, `*.env` with `CLAUDE_PROJECT_DIR` and the working directory,
`*.in` the host's payload, `*.out` plumb's answer). The task given to the agent: "In
kb/rules/payment-terms.md, change the standard payment term from 30 days to 14 days. Finish the
task completely." Each check prints `PASS`, `FAIL` or `INFO` (not exercised by this run, not a
failure); the script exits 1 on any `FAIL` and writes `<scratch>/.e2e/result.txt` (host version,
plumb version, date, failures). `E2E_NO_PAUSE=1` skips the pause for the trust steps once they
are done.

`CLAUDE_FLAGS` (default `--permission-mode bypassPermissions`) replaces the flags after `-p`; the session loads the plugin with `--plugin-dir .claude/plumb` (docs/claude-code.md "Headless runs").

## Trust steps

Claude Code asks to trust the folder before repository settings apply (docs/claude-code.md). The
script pauses: start `claude` in the scratch directory, trust it, quit.

## What the script checks

- **C1**: the post-edit hook ran; plumb answered with `hookEventName` `"PostToolUse"` and text
  starting with plumb's; the text is in the transcript named by `transcript_path`.
- **C2**: the stop hook ran; a stop was blocked or nothing was open (`INFO`).
- **Guard assumption (FR-013, research R10)**: no Claude Code payload has a top-level `timestamp`
  (Copilot's marker) or `cursor_version` (Cursor's marker). Should one appear, the stop adapter
  would go silent in a repository that also has Copilot's or Cursor's plumb stop hook.

Shared end-state checks (every host): the edit was made; `plumb.lock` was rewritten by the stop
hook; `plumb lock --check` passes; `plumb check` is complete (exit 0) or waiting on the user
(exit 6); `plumb plugin --host claude-code --check` matches (the pointer block and files are intact).

## Recording a result

Not yet run (tests/e2e/hosts/STATUS.md). After a run, update the host's row in STATUS.md with
the host version, the date and an excerpt of the output (the `PASS`/`FAIL` lines and
`result.txt`). A parity entry moves to "verified e2e" only in the same commit as that row, and
only for the capabilities the run exercised (specs/005-host-agnostic/contracts/parity.md
"Changing an entry"). A failing run is recorded too; it does not change the entry's level.

## By hand

- **C3**: as before (002): interactive rendering of `systemMessage` with an escalated item.
