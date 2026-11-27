# Claude Code hooks

plumb ships two hook adapters for Claude Code (spec FR-031–FR-033, contracts/cli.md):

- `plumb hook claude post-edit` (PostToolUse): after the agent edits a knowledge file, it gets
  the impact of that edit as context — the findings in the edited file first, then the dependents
  to review.
- `plumb hook claude stop` (Stop): the agent cannot finish while a dependent is unresolved or a
  file it changed has validation findings. When the check passes, the hook writes `plumb.lock`,
  so the lock is committed together with the change.

The adapters only translate between Claude Code's hook JSON and plumb's core; every decision
comes from the same code as `plumb impact --changed` and `plumb lock`. They always exit 0 and
report errors inside their output, because Claude Code treats any other exit code (except 2) as
"let the agent continue".

**Minimum Claude Code version: 2.1.143**, the first version with the Stop-hook block cap that
the stop adapter relies on.

## Setup

Put the hooks in the **project-level** `.claude/settings.json` of the repository that holds the
corpus — never in user-level settings. Outside a plumb corpus the adapters report an error by
design (no `plumb.toml` found), so a user-level hook would block every unrelated project.

Example (also in `examples/claude-code/settings.json`):

```json
{
  "hooks": {
    "PostToolUse": [
      { "matcher": "Edit|Write|MultiEdit",
        "hooks": [ { "type": "command", "command": "plumb --root kb hook claude post-edit", "timeout": 30 } ] }
    ],
    "Stop": [
      { "hooks": [ { "type": "command", "command": "plumb --root kb hook claude stop", "timeout": 60 } ] }
    ]
  }
}
```

- **`--root`**: If the corpus (the directory with `plumb.toml`) is not the project root, pass
  `--root` relative to the project directory (`kb` is an example). In the hook adapters a
  relative `--root` resolves against the project directory: `--project-dir` if given, else
  `CLAUDE_PROJECT_DIR`, which Claude Code sets to the project root and which does not follow the
  agent's `cd`. Only when neither is set does it resolve against the working directory, and an
  error then says so. If the corpus is the project root, drop `--root kb`. Without `--root`,
  plumb searches upward from the working directory; finding no `plumb.toml` is reported as an
  error naming the working directory, the searched directories and the fix, never ignored.
- **Matcher**: the tools that write files. `MultiEdit` is kept for older Claude Code versions; a
  tool name that does not exist simply never matches.
- **`plumb` on the PATH**: the command must find the plumb binary; use an absolute path to it
  if it is not on the PATH of the shell Claude Code runs hooks in.
- **`.gitattributes`**: add `plumb.acks merge=union`, so acknowledgements added on different
  branches merge without conflicts. After a union merge, run `plumb ack --normalize`
  (`plumb validate` reports `acks.not-canonical` until then).

## What the agent sees

After an edit to `rules/payment-terms.md` that changes `#limits`:

```text
plumb: the edit to rules/payment-terms.md changed rule-payment-terms, rule-payment-terms#limits. 2 direct dependents and 0 transitive dependents to review; update each one that depends on what changed:
direct 1 proc-approval#step-1 (hard) via procedures/approval.md:10
direct 1 proc-archive (hard) via procedures/archive.md:7
```

- Only content changes count: a formatting-only edit, or one that only changes plumb markers or
  frontmatter references, reports that no dependents are affected
  ([canonicalization](canonicalization.md)).
- Without a committed `plumb.lock`, every section of the file counts as changed and the text
  starts with `plumb: no lock yet — showing all dependents of this file.`
- Files outside the corpus (source code, excluded directories) produce no output.
- Errors (no `plumb.toml`, an invalid schema, an unreadable file) produce a context starting with
  `plumb: ERROR — impact could not be computed:`.

When the agent tries to finish with unresolved dependents, the stop hook blocks with a reason
that names each one and the three options: (1) update the dependent, (2) acknowledge it with a
reason (`plumb ack <dependent> --on <dependency> --reason "…"`), or (3) report the unresolved
dependents to the user. Findings in files the agent changed are listed with the instruction to
fix them. Findings in files nobody touched since the last lock never block (CI's
`plumb validate` reports them). If plumb cannot run the check, it blocks with
`plumb could not check completion: <error>. Fix the error or report it to the user.` — it never
lets the agent finish unchecked.

## Truncation

Claude Code caps hook text at 10,000 characters. plumb caps its text at 9,000, cutting at whole
entries, and then always ends with a line such as:

```text
plumb: list truncated, 37 more entries omitted. Full list: plumb impact --changed rules/payment-terms.md
```

(for the stop hook: `Full list: plumb stale`, `plumb validate`, or both). The three options of a
block are never cut.

Every list is capped the same way — the findings of the edited file, the dependents, and the
errors when several files cannot be read — and the truncation line names the command for each
list that was cut (`plumb validate`, `plumb impact --changed <file>`, `plumb stale`).

**Corpus errors come first.** The post-edit hook loads the corpus before it looks at the edited
path, so while the corpus cannot be loaded (an invalid `plumb.toml`, an unreadable file), even an
edit to a file outside the corpus reports the error instead of staying silent.

## When blocks run out, and CI

The stop hook blocks even when Claude Code reports `stop_hook_active`. Claude Code itself lets
the agent stop after several consecutive blocks without a tool call; the hooks cannot prevent
that. CI is the backstop: run `plumb validate`, `plumb lock --check` and
`plumb stale --baseline <the target branch's plumb.lock>` on every pull request, so unresolved
dependents fail the build even if the agent stopped early or someone edited without plumb.

## JSON output

With `--format json` the adapters print plumb's envelope instead of Claude Code's payload:
`{"plumb_format":1,"command":"hook claude post-edit","complete":…,"result":{"claude":<the
payload or null>,"truncated":…,"omitted":…},"errors":[…]}` (contracts/output-json.md).
