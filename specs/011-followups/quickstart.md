# Quickstart: validate the 0.1.9 follow-ups

Prerequisites: a build of the branch (`cargo build`), copies of the fixtures (never edit fixtures
in place). Outputs per contracts/cli.md and contracts/json.md.

US1, `related` leaves textual traces to `mentions`:

```sh
cp -r tests/fixtures/semantic-related /tmp/sr && cd /tmp/sr
plumb related note-ferry                  # footer: excluded: … linked, … not related, 1 mentioned
plumb related note-ferry --format json    # excluded.mentioned = 1; no "mention" family anywhere
plumb mentions note-ferry                 # the D3 citation is listed here instead
```

US2, suffix hint:

```sh
cp -r tests/fixtures/followups-paths /tmp/fp && cd /tmp/fp
plumb mentions                            # P1: "; closest: <the one file>"; P3: a "matches:" line
plumb mentions --format json              # P3: "matches": [two paths], 0.1.8's "hint" kept
                                          # P3b: no matches
plumb validate; echo $?                   # exit code as before the hint (advisory only)
```

US3, common and quiet terms:

```sh
cp -r tests/fixtures/followups-terms /tmp/ft && cd /tmp/ft
plumb mentions                            # "Common term …" lines, "… under [mentions]:" and
                                          # the setting line `quiet_terms = [...]`
plumb mentions --format json              # common_terms: D descending, then term; scanned = 9
# paste the printed `quiet_terms = [...]` line into plumb.toml's [mentions] table, then:
plumb mentions                            # those terms' mentions gone; other terms unchanged
plumb validate; echo $?                   # 0: quiet terms stay declared (no new finding)
cp -r tests/fixtures/followups-terms-errors /tmp/fte
cd /tmp/fte/undeclared && plumb validate  # quiet-term.unknown at plumb.toml:<quiet_terms line>,
                                          # with the closest term, exit 1
cd /tmp/fte/without-terms && plumb validate   # quiet-terms-without-terms, exit 3
cd /tmp/fte/duplicate && plumb validate   # duplicate-quiet-term, exit 3
```

Expected: each comment holds; `plumb --format json graph` and `plumb lock --check` give the same
bytes before and after any `mentions` or `related` run.

Full gate: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, `cargo test -p plumb-core --features json-schema`,
`cargo bench --workspace --no-run`.
