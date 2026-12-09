# Claude Code hooks

plumb ships two hook adapters for Claude Code (spec FR-031–FR-033, contracts/cli.md):

- `plumb hook claude post-edit` (PostToolUse): after the agent edits a knowledge file, it gets
  the impact of that edit as context — the findings in the edited file first, then the dependents
  to review — ending with one pointer line per edited document with a usable ID (below).
- `plumb hook claude stop` (Stop): the completion check, with three outcomes (below). The agent
  cannot finish while a dependent is unresolved or a file it changed has a validation finding it
  has not escalated; it can finish when everything open is escalated to the user; when nothing
  is open, the hook writes `plumb.lock`, so the lock is committed together with the change.

The adapters only translate between Claude Code's hook JSON and plumb's core; every decision
comes from the same code as `plumb impact --changed` and `plumb lock`. They always exit 0 and
report errors inside their output, because Claude Code treats any other exit code (except 2) as
"let the agent continue".

Other agent hosts (Codex CLI, Gemini CLI, GitHub Copilot, Cursor): [hosts.md](hosts.md).

**Minimum versions**: Claude Code 2.1.143, the first version with the Stop-hook block cap that
the stop adapter relies on (`CLAUDE_PROJECT_DIR` and its behavior after `cd` were verified with
Claude Code 2.1.332). The example configuration below, with an absolute `--root`, also works with
older plumb versions; a relative `--root` that resolves against the project directory needs a
plumb version that has the `--project-dir` option (`plumb --help` lists it).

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
        "hooks": [ { "type": "command", "command": "plumb --root \"${CLAUDE_PROJECT_DIR}/kb\" hook claude post-edit", "timeout": 30 } ] }
    ],
    "Stop": [
      { "hooks": [ { "type": "command", "command": "plumb --root \"${CLAUDE_PROJECT_DIR}/kb\" hook claude stop", "timeout": 60 } ] }
    ]
  }
}
```

- **`--root`**: the corpus root, the directory with `plumb.toml` (`kb` is an example). Claude
  Code sets `CLAUDE_PROJECT_DIR` to the project directory (where the session started) in the
  hook's environment, and the shell that runs the hook command expands it, so
  `--root "${CLAUDE_PROJECT_DIR}/kb"` is an absolute path that does not depend on where the
  agent's shell is. If the corpus is the project directory,
  use `--root "${CLAUDE_PROJECT_DIR}"`.

- **Matcher**: the tools that write files. `MultiEdit` is kept for older Claude Code versions; a
  tool name that does not exist simply never matches.
- **`plumb` on the PATH**: the command must find the plumb binary; use an absolute path to it
  if it is not on the PATH of the shell Claude Code runs hooks in.
- **`.gitattributes`**: add `plumb.acks merge=union`, `plumb.escalations merge=union` and
  `plumb.notlinks merge=union`, so acknowledgements, escalations and not-a-link records added on
  different branches merge without conflicts. After a union merge, run `plumb ack --normalize`,
  `plumb escalate --normalize` and `plumb notlink --normalize` (`plumb validate` reports
  `acks.not-canonical` / `escalations.not-canonical` until then).

## Root resolution and the working directory

The agent's shell can be anywhere: after `cd kb` or `cd kb/rules`, Claude Code runs the hooks
with that directory as their working directory (and as `cwd` in the hook input), while
`CLAUDE_PROJECT_DIR` stays the project directory. The hooks therefore never depend on the
working directory for finding the corpus:

- An absolute `--root` (the example above) is used as is.
- A relative `--root` resolves against the project directory: `--project-dir <dir>` if given,
  else `CLAUDE_PROJECT_DIR`. `plumb --root kb hook claude stop` works from the project
  directory, `kb/` and `kb/rules/` alike.
- Only when neither is set does a relative `--root` resolve against the working directory; the
  error then says so and suggests an absolute root, because that resolution changes with every
  `cd`.
- Without `--root`, plumb searches the working directory and its parents for `plumb.toml`, so it
  works from the corpus root or below it only. Generated and example configurations always pass
  `--root`.
- An edited file given as a relative `file_path` is relative to the working directory.

Every error about locating the corpus or reading a path names the working directory, the path
as given, the path as resolved and the fix, for example:

```text
plumb could not check completion: error (no-corpus): no plumb.toml in --root `kb`, resolved against the project directory `/work/project/kb/rules` (CLAUDE_PROJECT_DIR) to `/work/project/kb/rules/kb` (working directory `/work/project/kb`); pass --root the directory that contains plumb.toml (relative to the project directory, or absolute); to set plumb up here, run `plumb skill onboard` for the steps and `plumb init` for a draft schema (MCP: the `skill` tool). Fix the error; the stop stays blocked until plumb can check completion.
```

With `--format json`, such errors also carry the working directory and the resolved path in
`cwd` and `resolved`. The stop hook blocks only for an unresolved dependent, a finding in a file
the agent changed that is not escalated, or such an error; otherwise it lets the agent finish and
prints at most a `systemMessage` for the user (escalated questions, new caveats), so the agent's
final message stays as it is.

The commands themselves (`plumb validate`, `plumb stale`, …) resolve a relative `--root`
against the working directory; the generated guide names the corpus root relative to the
project directory and says to run plumb from the corpus root or below it, or to pass `--root`.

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
- An edited generated file (`[corpus] generated`, 0.1.10) starts its block with
  `api/orders.md is generated ([corpus] generated in plumb.toml): a regeneration overwrites this edit; change the source it is generated from.`
  The edit is reported as any other; the line redirects the agent to the file's source.
- A dependent or requirement line of a superseded item (the target of a reference whose type has
  `replaces = true`, or inside one; 0.1.10) ends with ` (superseded by <addresses>)`, for
  example `direct 1 reg-dec@B1 (hard) via notes/ferry.md:7 (note-ferry requires) — text: … (superseded by reg-dec@B3)`.
- Errors (no `plumb.toml`, an invalid schema, an unreadable file) produce a context starting with
  `plumb: ERROR — impact could not be computed:`.

### The stop hook's three outcomes

Open items are unresolved stale pairs, escalated pairs, and validation findings in files changed
since the last lock (escalated or not). Findings in files nobody touched since the last lock never
count (CI's `plumb validate` reports them).

| Outcome | When | What the hook does |
|---------|------|--------------------|
| complete | nothing open | Writes `plumb.lock` and prints nothing — or, when acknowledgements added since the last lock carry a caveat, `{"systemMessage":"plumb: caveats of acknowledgements added since the last lock: …"}` for the user. |
| waiting on the user | something open, and every open item is escalated | Writes no lock. Prints `{"systemMessage":"plumb: waiting on your decision — …"}` listing every escalated item with its question (and the new caveats). There is no `decision`, so the agent stops and its own final message stays; the message is shown to the user next to it. |
| blocked | an unresolved pair or a finding that is not escalated | Blocks with a reason (below). |

When the agent tries to finish while something is blocked, the reason starts with the options in
this order. For a stale pair: (1) update the dependent; (2) acknowledge it only if it still holds,
with a true reason (`plumb ack <dependent> --on <dependency> --reason "…"`); (3) if the decision
belongs to the user, escalate it with the question for the user
(`plumb escalate <dependent> --on <dependency> --question "…"`). For a finding in a changed file:
fix it, or escalate it (`plumb escalate --finding <path> --rule <rule> --value <value>
--question "…"`). Each item is listed with its exact commands; escalated items are named on one
last line as waiting on the user, not as work. Escalation replaces 001's "report to the user",
which the hook could not recognize.

An escalation lets the agent finish, but the knowledge base is still not consistent: `plumb lock`
refuses, `plumb stale` exits 6 (1 if anything is unresolved) and `plumb validate` still reports
an escalated finding, with its question, until the user decides and the item is updated,
acknowledged or fixed.

If plumb cannot run the check, it blocks with
`plumb could not check completion: <error>. Fix the error; the stop stays blocked until plumb can
check completion.` — it never lets the agent finish unchecked. (001's "or report it to the user"
is gone: the hook cannot recognize a report, so it was an option that never unblocks, FR-011.)

**Unverified**: the stop proceeding and the `systemMessage` appearing next to the agent's final
result were verified headless with Claude Code 2.1.332 (`--output-format stream-json`: an
informational `Stop says: …` notice; research R7, spike T003). How an interactive session renders
it still needs a manual check.

## Truncation

Claude Code caps hook text at 10,000 characters. plumb caps its text at 9,000, cutting at whole
entries, and then always ends with a line such as (in the post-edit text, followed only by the
[pointer lines](#semantic-candidates-pointer)):

```text
plumb: list truncated, 37 more entries omitted. Full list: plumb impact --changed rules/payment-terms.md
```

(for the stop hook: `Full list: plumb stale`, `plumb validate`, or both). The options of a
block are never cut. The waiting-on-the-user message is capped the same way.

Every list is capped the same way — the findings of the edited file, the dependents, and the
errors when several files cannot be read — and the truncation line names the command for each
list that was cut (`plumb validate`, `plumb impact --changed <file>`, `plumb stale`).

## Semantic candidates pointer

The post-edit text ends, for each edited document with a usable ID (declared once), in the order
the files were edited, with one advisory line naming the command that ranks the sections the
document may depend on without naming them, and the skill that says how to judge them:

```text
Semantic candidates: `plumb related policy-retention` (skill `discover`).
```

The line is static text: the hook computes no candidate (no index, no ranking). It comes after
the capped text, after any truncation line, and the cap keeps room for it, so the whole text stays
within 9,000 characters (a text near the cap may keep fewer entries than without the line). When
the lines would take more than a quarter of the cap (an edit of many documents at once), one line
replaces them:

```text
Semantic candidates: `plumb related <id>` for each of the 40 edited documents (skill `discover`).
```

(A single document whose line alone is that long gets `for the one edited document`.)

A file without a usable ID gets no line, and an edit that touches no corpus file stays silent.
The exit code and the decision are unchanged. Every host's post-edit hook ends with the same lines
([hosts.md](hosts.md#post-edit-text)).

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
payload or null>,"truncated":…,"omitted":…},"errors":[…]}` (contracts/output-json.md). The stop
adapter's result also has `"outcome"`: `complete`, `waiting-on-user` or `blocked` (absent when
the check could not run).
