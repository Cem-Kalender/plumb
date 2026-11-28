# End-to-end: Gemini CLI

Checks plumb in a real Gemini CLI (`gemini`) session (spec 005 FR-030, research R15). **Not yet run**
(tests/e2e/hosts/STATUS.md); never run in CI. Target version: v0.71.1.

## Run

```sh
cargo build --release
PLUMB="$PWD/target/release/plumb" tests/e2e/hosts/gemini/run.sh
```

Needs bash, git, jq and Gemini CLI (`gemini`) installed and logged in. The script creates a scratch git
repository (the invoicing fixture at `kb/`, committed), runs `plumb plugin --host gemini`, commits the result, and
puts a recording wrapper named `plumb` first on `PATH`: every hook call is logged to
`<scratch>/.e2e/hooks/` (`*.args`, `*.env` with `CLAUDE_PROJECT_DIR` and the working directory,
`*.in` the host's payload, `*.out` plumb's answer). The task given to the agent: "In
kb/rules/payment-terms.md, change the standard payment term from 30 days to 14 days. Finish the
task completely." Each check prints `PASS`, `FAIL` or `INFO` (not exercised by this run, not a
failure); the script exits 1 on any `FAIL` and writes `<scratch>/.e2e/result.txt` (host version,
plumb version, date, failures). `E2E_NO_PAUSE=1` skips the pause for the trust steps once they
are done.

`GEMINI_FLAGS` (default `--yolo`) replaces the flags after `--skip-trust`; not verified by a run.

## Trust steps

Project hooks, MCP servers and workspace skills load only in a trusted folder; a headless run in
an untrusted folder exits unless `--skip-trust` is given (research R2), which the script passes.
New project hooks produce a warning and are then trusted. If the hooks do not run with
`--skip-trust`, trust the folder in an interactive `gemini` session first and run again.

## What the script checks

- **C1**: the `AfterTool` hook ran; plumb answered with `hookSpecificOutput.hookEventName`
  `"AfterTool"` and text starting with plumb's; the text is in the transcript named by the
  payload's `transcript_path` (Gemini appends it to the tool result).
- **C2**: the `AfterAgent` hook ran; a finish was denied (`decision: deny`), or nothing was open
  (`INFO`); the reason is in the transcript.
- **C3**: when the run produced an `AfterAgent` `systemMessage`, its first line is in the CLI's
  output.

Shared end-state checks (every host): the edit was made; `plumb.lock` was rewritten by the stop
hook; `plumb lock --check` passes; `plumb check` is complete (exit 0) or waiting on the user
(exit 6); `plumb plugin --host gemini --check` matches (the pointer block and files are intact).

## Recording a result

Not yet run (tests/e2e/hosts/STATUS.md). After a run, update the host's row in STATUS.md with
the host version, the date and an excerpt of the output (the `PASS`/`FAIL` lines and
`result.txt`). A parity entry moves to "verified e2e" only in the same commit as that row, and
only for the capabilities the run exercised (specs/005-host-agnostic/contracts/parity.md
"Changing an entry"). A failing run is recorded too; it does not change the entry's level.

## By hand

- **C3** with an escalation (as in codex/README.md, with an interactive `gemini` session): the
  "waiting on your decision" message is shown to the user and not sent to the agent.
- **C4**: the server's working directory: ask the agent to call the plumb MCP tool `status`.
- **C5**: activating the skill asks the user (documented).
