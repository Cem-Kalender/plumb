# plumb in CI

`examples/github-actions/plumb.yml` is a complete GitHub Actions workflow for a repository that
holds a plumb corpus. Copy it to `.github/workflows/plumb.yml`, set `PLUMB_ROOT` if the corpus
is not the repository root, and point the install step at a plumb release.

It runs, in order:

1. **`plumb validate`** — every finding in the corpus fails the build, including findings in
   files nobody touched (the agent hooks only block on touched files; CI catches the rest).
2. **`plumb stale --baseline <the target branch's lock>`** on pull requests — the target
   branch's `plumb.lock` is read with `git show origin/<base>:plumb.lock` into
   `$RUNNER_TEMP/base/plumb.lock`, and its `plumb.snapshot` with
   `git show origin/<base>:plumb.snapshot` into `$RUNNER_TEMP/base/plumb.snapshot`, next to it.
   Comparing against the target branch, not the pull request's own lock, means a pull request
   cannot hide unresolved dependents by committing an updated lock (FR-025b). The snapshot next
   to the baseline lock supplies the old texts each stale pair shows (002 FR-017); an explicit
   path can be given with `--baseline-snapshot <file>`. Without it, plumb falls back to the
   committed snapshot and shows only entries whose fingerprints match the target branch's lock;
   the others are reported as unavailable, and the result and exit code are the same. plumb
   never calls git itself. When the target branch has no lock yet, the step is skipped with a
   notice. Escalated pairs (questions waiting on the user, `plumb.escalations`) fail it too, with
   exit 6 instead of 1, until the user decides and the pair is updated or acknowledged.
3. **`plumb lock --check`** — the committed `plumb.lock` and `plumb.snapshot` must be exactly
   what `plumb lock` writes for the corpus (after line-ending normalization). This also guards
   merge conflicts in either file: take either side and run `plumb lock` (FR-025c, 002 FR-015).
4. **`plumb guide --check`** — the committed agent guide (`.claude/skills/plumb/SKILL.md` below
   the corpus root, or the path given with `--out`) must be exactly what `plumb guide` writes
   for the current `plumb.toml`, including the workflow and decision rules (002 FR-051).
5. **`plumb plugin --check`** — the committed Claude Code integration (plugin directory and
   marketplace, or with `--layout project` the hooks in `.claude/settings.json`, the server in
   `.mcp.json` and the guide) must be exactly what `plumb plugin` writes for the current
   `plumb.toml`, corpus root and plumb version (002 FR-045, FR-047): generated files byte for
   byte, plumb's keys in shared JSON files by value. Pass the options the integration was
   generated with (`PLUMB_PLUGIN_ARGS` in the example, e.g. `--project` or `--layout project`),
   or set it to `skip` when the repository does not commit one. CI must install the plumb
   version the integration was generated with: the version is part of every generated command.
   When the guide comes only from `plumb plugin` (the plugin layout keeps it inside the plugin
   directory), this step covers it and step 4 can be dropped.
6. **`plumb ack --prune`** on pushes to `main` only — removes acknowledgements whose dependency
   fingerprint differs from the lock, and commits the result. Pull requests keep their
   acknowledgements, because CI compares them against the target branch's lock (FR-030).
   Pruning never changes a staleness result; it refuses if the lock is out of date.

Exit codes are listed in [exit-codes.md](exit-codes.md); exit 4 from `stale` means no baseline.

## What each check stands in for on a host with a gap

On Claude Code (and on Gemini CLI, by its documentation; not yet run end to end) the hooks
deliver plumb's feedback during the session. On a host where a hook capability is a gap or
unverified ([hosts.md](hosts.md): Codex CLI post-edit feedback and messages for the user; GitHub
Copilot and Cursor post-edit feedback, messages for the user and the version notice on a silent
stop), the same checks run in CI instead. They catch at review time what the missing hook would
have caught during the session; they are **not** equivalent: the agent has already finished, and
the fix is a new commit. The workflow is the same for every host
(`examples/github-actions/plumb.yml` is unchanged).

| Check | Stands in for | Not equivalent because |
|-------|---------------|------------------------|
| `plumb validate` | the findings in the edited file that the post-edit hook (C1) reports, and the stop hook's block on findings in changed files (C2) | it reports after the push, for the whole corpus, not after each edit |
| `plumb stale --baseline <target branch lock>` | the dependents to review that the post-edit hook (C1) lists, the stop hook's block on unresolved dependents (C2), and the waiting-on-user message (C3: exit 6 while questions are escalated) | the agent is not told during the session; on a host without C3 the user learns of escalated questions only from CI or from the agent |
| `plumb lock --check` | the stop hook writing `plumb.lock` and `plumb.snapshot` when nothing is open (C2) | a missing or outdated lock fails the build instead of being written with the change |
| `plumb plugin --check` | the version notice (C7) on GitHub Copilot and Cursor, where a stop that says nothing cannot carry it; pass the hosts the integration was generated for in `PLUMB_PLUGIN_ARGS`, for example `--host all` | it fails when the committed files were generated for another plumb version than the one CI installs, not when a developer's local plumb differs |

No CI check stands in for the caveats of the MCP server, the skill and the guide (C4–C6: folder
trust, the server's working directory, VS Code support, size caps): CI checks the committed
files, not whether the host loaded them.

## Recommended `.gitattributes`

```text
plumb.acks merge=union
plumb.escalations merge=union
plumb.notlinks merge=union
```

All three files hold one entry per line, so entries added on different branches merge without
conflicts. After a union merge, run `plumb ack --normalize`, `plumb escalate --normalize` and
`plumb notlink --normalize` (`plumb validate` reports `acks.not-canonical` /
`escalations.not-canonical` until then; `plumb mentions` reports `notlinks.not-canonical`).
`plumb.lock` is not union-merged: after a conflict take either side and run `plumb lock`.

## plumb's own CI

The plumb repository's `.github/workflows/ci.yml` runs on every pull request and push to `main`,
all jobs in parallel: fmt (Linux) and clippy (all features; Linux and Windows); the tests with
nextest and all features plus the doc tests (Linux; on pull requests without the three heavy
consistency checks `mentions_invariance`, `review_apply_equivalence` and `coverage_bruteforce`,
which run with the Windows tests on push to `main` only, so a failure only they or Windows catch
is found after merge); the instruction-count merge gate (the essential gungraun cases on ~200-file corpora,
compared with the baseline stored by the last push to `main`, failing on a regression above 3%
of instructions per benchmark; [benchmarks.md](benchmarks.md)); and a smoke job that builds
`plumb` without LTO and runs the main commands and one MCP round trip on generated 2,000-file
corpora, reporting their wall clock with a warning above four times the budget, never failing
on time. The CLI test suite needs neither the plugin nor an MCP client (002 FR-047).
`.github/workflows/nightly.yml` runs the full suite on macOS, every browser suite and
the remaining benchmarks at full size. `.github/workflows/release.yml` builds the release
binaries.

The `browser` job runs the browser tests of the page `plumb view` writes
([tests/browser/README.md](../tests/browser/README.md)) only when the view, its tests or the
workflow changed: the smoke job's build of `plumb` and `plumb-fixtures` is passed on as an
artifact; three shards install the pinned `puppeteer-core` with `npm ci` in `tests/browser`, give
the runner's installed Google Chrome as `PLUMB_CHROME` and run their suites (`perf` and the
generated 2,000-file view nightly only). The frame-time bounds are the relaxed ones
(`PLUMB_REFERENCE_HW` is not set on shared runners). Screenshots of a failing run are kept as an
artifact. These tests are not part of `cargo test`.
