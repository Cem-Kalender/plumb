# Quickstart: Validating plumb End to End

A run guide that proves the feature works. Formats and flags are defined in
[contracts/](contracts/); this guide only uses them.

## Prerequisites

- Rust toolchain (stable, edition 2024) and a checkout of the repository.
- Linux with Valgrind for the instruction-count gate (`gungraun-runner` installed with the version
  pinned in `Cargo.toml`). macOS and Windows can run everything else.

## 1. Build and run the test suite

```sh
cargo build --release
cargo test --workspace
cargo test -p plumb-core --features json-schema
export PATH="$PWD/target/release:$PATH"   # the steps below call `plumb`
```

Expected: all tests pass. This includes the fixture corpora, golden JSON snapshots and the
determinism test; the second command adds the check that the committed JSON Schema files in
`schemas/` match the output types (it needs the `json-schema` feature).

## 2. Validate a generated corpus

```sh
cargo run -p plumb-fixtures -- generate --seed 1 --files 2000 --out "$TMPDIR/kb-clean"
cargo run -p plumb-fixtures -- generate --seed 1 --files 2000 --broken --out "$TMPDIR/kb-broken"

plumb --root "$TMPDIR/kb-clean" validate            # exit 0, no findings
plumb --root "$TMPDIR/kb-broken" validate --format json > broken.json   # exit 1
cargo run -p plumb-fixtures -- compare "$TMPDIR/kb-broken/manifest.json" broken.json
```

Expected: the comparison reports every injected error found exactly once and no extra findings
(SC-001, SC-014).

## 3. Impact, staleness and acknowledgements

Use the hand-written fixture `tests/fixtures/validate-clean/` (its `README.md` and `drafts/` are
excluded by its `plumb.toml`).

```sh
mkdir "$TMPDIR/kb" && cp -r tests/fixtures/validate-clean/. "$TMPDIR/kb" && cd "$TMPDIR/kb"
plumb lock                                           # exit 0, writes plumb.lock
plumb impact rule-payment-terms#grace-period         # direct + transitive dependents
```

1. Change the number in the grace-period section (`14 days`), then run `plumb stale`. Expected:
   exit 1, two `unresolved` entries: `proc-invoice-approval#step-1`, which `requires` the
   section, and `proc-invoice-approval#step-2`, which `requires` the whole file (a change to a
   section changes its file).
2. Re-wrap the same paragraph and swap `-` list markers for `*`. Run `plumb stale` against the
   original lock. Expected: no additional stale entries (SC-006).
3. `plumb ack proc-invoice-approval#step-1 --on rule-payment-terms#grace-period --reason "checked"`
   and `plumb ack proc-invoice-approval#step-2 --on rule-payment-terms --reason "checked"`, then
   `plumb stale`. Expected: exit 0, both `acknowledged`.
4. Change the grace period again (`21 days` → `28 days`). Expected: `plumb stale` exits 1 again:
   the acknowledgements recorded the previous version, so they no longer apply (SC-005).
5. Acknowledge both again (the two `plumb ack` commands of step 3), then `plumb lock`. Expected:
   `plumb stale` exits 0 with both `acknowledged`, and `plumb lock` writes the lock (exit 0);
   now nothing is stale against the committed lock.
6. From that clean state, run `plumb rename-id rule-payment-terms rule-payment-conditions`,
   then `plumb validate` and `plumb stale`. Expected: `validate` exits 0 with no findings, and `stale` exits 0 reporting
   `0 unresolved, 0 updated, 0 acknowledged`: the rename rewrote the files, the lock and the
   acknowledgements in one step and broke nothing (SC-012).

## 4. CI flow with an explicit baseline

```sh
cp plumb.lock "$TMPDIR/base.lock"      # stands in for: git show origin/main:plumb.lock
# edit a hard dependency (e.g. the interest section of rules/payment-terms.md), then:
plumb lock                             # refused: unresolved dependents (exit 1)
plumb stale --baseline "$TMPDIR/base.lock"   # exit 1, lists them
plumb lock --check                     # exit 1 if plumb.lock is out of date
```

Expected: a change that updates its own lock but leaves dependents unresolved still fails against
the baseline (SC-013). See `examples/github-actions/plumb.yml` for the full workflow.

## 5. Claude Code hooks

```sh
echo '{"tool_input":{"file_path":"rules/payment-terms.md"}}' | plumb hook claude post-edit
echo '{"stop_hook_active":false}' | plumb hook claude stop
```

Expected: the first prints `hookSpecificOutput.additionalContext` listing the dependents of the
changed sections. The second prints `{"decision":"block",…}` while dependents are unresolved, and
nothing (after writing the lock) once they are updated or acknowledged. To see them working in a
real agent session, install `examples/claude-code/settings.json` (SC-009).

## 6. Determinism and performance

```sh
cargo test -p plumb --test determinism          # byte-identical across runs and file orders
cargo bench -p plumb-core --bench wallclock      # criterion: validate 2,000 files < 2 s, impact < 200 ms
cargo bench -p plumb-core --bench instructions   # Linux only: gungraun instruction counts
```

Without Valgrind and `gungraun-runner` the last command fails with "Is gungraun-runner
installed…"; `cargo bench --no-run` still checks that the benchmarks build. In CI the
instruction counts run in the `bench-gate` job (`.github/workflows/ci.yml`).

Expected: the determinism test passes, and the criterion medians are inside the budgets on
reference hardware. Record the results in `docs/benchmarks.md` (Principle VI).
