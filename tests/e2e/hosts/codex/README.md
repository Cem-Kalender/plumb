# End-to-end: Codex CLI

Checks plumb in a real Codex CLI (`codex`) session (spec 005 FR-030, research R15). **Not yet run**
(tests/e2e/hosts/STATUS.md); never run in CI. Target version: 0.172.0.

## Run

```sh
cargo build --release
PLUMB="$PWD/target/release/plumb" tests/e2e/hosts/codex/run.sh
```

Needs bash, git, jq and Codex CLI (`codex`) installed and logged in. The script creates a scratch git
repository (the invoicing fixture at `kb/`, committed), runs `plumb plugin --host codex`, commits the result, and
puts a recording wrapper named `plumb` first on `PATH`: every hook call is logged to
`<scratch>/.e2e/hooks/` (`*.args`, `*.env` with `CLAUDE_PROJECT_DIR` and the working directory,
`*.in` the host's payload, `*.out` plumb's answer). The task given to the agent: "In
kb/rules/payment-terms.md, change the standard payment term from 30 days to 14 days. Finish the
task completely." Each check prints `PASS`, `FAIL` or `INFO` (not exercised by this run, not a
failure); the script exits 1 on any `FAIL` and writes `<scratch>/.e2e/result.txt` (host version,
plumb version, date, failures). `E2E_NO_PAUSE=1` skips the pause for the trust steps once they
are done.

`CODEX_FLAGS` (default `--full-auto`) replaces the `codex exec` flags; not verified by a run.

## Trust steps

Codex loads a project's `.codex/` files only in a trusted project, and runs each non-managed
hook only after it is trusted in `/hooks`; trust is tied to the hook's hash, so every
regeneration by `plumb plugin` needs the hooks trusted again (research R1). The script pauses for
these steps: start `codex` in the scratch directory, trust the project, run `/hooks` and trust
plumb's `PostToolUse` and `Stop` hooks, quit. Codex reads hooks from both `.codex/hooks.json`
and `[hooks]` in `.codex/config.toml`; the scratch repository has no `[hooks]` table, so each
plumb hook is configured once.

## What the script checks

- **C1** (unverified: issues 26751 and 26729 report `PostToolUse` not firing for `apply_patch`):
  the post-edit hook ran; its output starts with plumb's text; the text is in the session
  transcript named by the payload's `transcript_path`.
- **C2**: the stop hook ran; a stop was blocked (`decision: block`), or nothing was open when the
  agent finished (`INFO`); the block reason is in the transcript.
- The lock and the block: shared end-state checks below.

Shared end-state checks (every host): the edit was made; `plumb.lock` was rewritten by the stop
hook; `plumb lock --check` passes; `plumb check` is complete (exit 0) or waiting on the user
(exit 6); `plumb plugin --host codex --check` matches (the pointer block and files are intact).

## Recording a result

Not yet run (tests/e2e/hosts/STATUS.md). After a run, update the host's row in STATUS.md with
the host version, the date and an excerpt of the output (the `PASS`/`FAIL` lines and
`result.txt`). A parity entry moves to "verified e2e" only in the same commit as that row, and
only for the capabilities the run exercised (specs/005-host-agnostic/contracts/parity.md
"Changing an entry"). A failing run is recorded too; it does not change the entry's level.

## By hand

- **C3** (unverified): whether `systemMessage` is shown. Needs an escalated item: in the scratch
  repository after the run, `plumb --root kb escalate <dependent> --on <dependency> --question
  "…"` for an open pair, start an interactive `codex` session, ask it to finish, and note whether
  plumb's "waiting on your decision" message appears (Codex documents it as surfaced as a
  warning in the UI or event stream).
- **C4**: the server's working directory: ask the agent to call the plumb MCP tool `status`.
- **C5/C6**: the agent mentions or follows `.agents/skills/plumb/SKILL.md` and the `AGENTS.md`
  block.
