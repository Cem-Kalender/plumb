# hooks fixture (T083)

`base/` is a locked corpus (`plumb.lock` is committed; a test checks it equals what plumb
writes for `base/`, and regenerates it when `PLUMB_REGENERATE_FIXTURE_LOCKS=1`). It has one
pre-existing finding in an untouched file (`rules/legacy.md`, `field.unknown`), the graph of
`stale-basic`, and 150 procedures in `procedures/bulk/` that require `rule-fees#rate`.

`stdin/` holds recorded Claude Code hook inputs (PostToolUse for an Edit; Stop with
`stop_hook_active` false and true); `{FILE_PATH}`, `{CWD}` and `{TRANSCRIPT}` are filled in by
the tests, since the corpus is copied to a temporary directory.

Overlays in `changes/<name>/files/` replace files of a copy of `base/`:

- `small-impact`: `rule-payment-terms#limits` changes (two dependents);
- `large-impact`: `rule-fees#rate` changes (150 dependents, more than the 9,000-character cap);
- `invalid-schema`: a `plumb.toml` that does not parse.

Cases built by the tests themselves: a file outside the corpus (`src/main.rs` and a markdown file
in an excluded `drafts/` directory), the same edit given as a Windows path with backslashes, the
corpus without `plumb.lock`, an unreadable corpus file (non-UTF-8 bytes written in the test, so
git cannot normalize them), and a working directory with no `plumb.toml` above it.

002 US1 (T021): `stop-waiting.json`, `stop-blocked-mixed.json` and `stop-complete-caveat.json`
are recorded Stop inputs (with `last_assistant_message`, which plumb ignores) for the three
completion outcomes. The tests run them on `tests/fixtures/escalate-s5/` (variants
`finding-escalated`, `blocked-mixed` and `complete-caveat`).
