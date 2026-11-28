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

## Recommended `.gitattributes`

```text
plumb.acks merge=union
plumb.escalations merge=union
```

Both files hold one entry per line, so entries added on different branches merge without
conflicts. After a union merge, run `plumb ack --normalize` and `plumb escalate --normalize`
(`plumb validate` reports `acks.not-canonical` / `escalations.not-canonical` until then).
`plumb.lock` is not union-merged: after a conflict take either side and run `plumb lock`.

## plumb's own CI

The plumb repository's `.github/workflows/ci.yml` runs formatting, clippy and the tests on
Linux, macOS and Windows, the JSON Schema drift check (`--features json-schema`), a build of
every benchmark (`cargo bench --workspace --no-run`), and, on pull requests, the
instruction-count benchmark gate: gungraun benchmarks of the merge base and of the pull request
in one Linux job, failing on a regression above 3% of instructions per benchmark, plus the MCP
round-trip budget (`tools/call status` under 2 s on the 2,000-file corpus;
[benchmarks.md](benchmarks.md)). The CLI test suite needs neither the plugin nor an MCP client
(002 FR-047). `.github/workflows/release.yml` builds the release
binaries.

The `browser` job runs the browser tests of the page `plumb view` writes
([tests/browser/README.md](../tests/browser/README.md)): the `build` job builds `plumb` and
`plumb-fixtures` in release mode and passes them on as an artifact; the `browser` job installs
the pinned `puppeteer-core` with `npm ci` in `tests/browser`, gives the runner's installed Google
Chrome as `PLUMB_CHROME` and runs `node run.mjs` (every suite, laptop and phone viewports). The
frame-time bounds are the relaxed ones (`PLUMB_REFERENCE_HW` is not set on shared runners).
Screenshots of a failing run are kept as the `browser-screenshots` artifact. These tests are
not part of `cargo test`.
