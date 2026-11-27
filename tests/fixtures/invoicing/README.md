# invoicing fixture (002 T006)

The invoicing policy knowledge base of the 002 agent eval (`evals/agent/kb` on branch
`002-agent-eval`), copied byte for byte: `regulations/`, `rules/`, `procedures/`,
`definitions/`, `plumb.toml` (the example schema, identical to `examples/schema/plumb.toml`)
and `plumb.acks` (header only). The eval's day 44/45 off-by-one against
`rule-late-interest#rate` is fixed there (`proc-dunning#step-2` says day 45), and this copy has
the fix.

Added here: `plumb.lock`, written by `plumb lock` on this tree, so the corpus is in the
"locked, nothing stale" state. `plumb validate` reports no findings, and `plumb lock --check`
matches (tested in `crates/plumb/tests/fixture_invoicing.rs`).

This README is excluded by the schema (`README.md`). It is the base fixture for 002 US1–US5 and
US8: story fixtures copy it and change it. Keep it identical to the eval's knowledge base; if the
eval's knowledge base changes, copy it again and re-run `plumb lock`.
