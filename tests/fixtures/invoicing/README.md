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

003 T015 changed two texts (declared references unchanged), then re-ran `plumb lock`:
`proc-dunning#step-2` names `rule-payment-terms#standard-term` in its text and has one code span
naming `rule-payment-terms` (the eval's knowledge base gets the same step-2 text, research R15),
and `proc-credit-note#step-2` uses "grace period" without a reference to its definition. Both
are mentions without a declared reference (003 US1).

006 T022a: `plumb.toml` follows the 006 example schema (the agent instruction files are no
longer excluded, the `instructions` document type is declared), so it is still identical to
`examples/schema/plumb.toml` but no longer a byte copy of the eval's `plumb.toml`, which keeps
the 0.1.1 lines; the documents are unchanged and `plumb.lock` still matches.

This README is excluded by the schema (`README.md`). It is the base fixture for 002 US1–US5 and
US8: story fixtures copy it and change it. Keep it identical to the eval's knowledge base; if the
eval's knowledge base changes, copy it again and re-run `plumb lock`.
