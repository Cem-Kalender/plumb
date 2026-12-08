# followups-terms-errors

011 US3 (spec FR-024; contracts/cli.md "`[mentions] quiet_terms`"): one directory per broken
`[mentions] quiet_terms`, each with `expected/errors.json` written by hand: the `findings` of
`plumb --format json validate` for `undeclared` (exit 1), the `errors` for the others (exit 3).

| Directory | Row | Problem | Expected |
|-----------|-----|---------|----------|
| `undeclared/` | T11 | `Ledgr` is declared by no document | finding `quiet-term.unknown` at `plumb.toml:92` (the `quiet_terms` key), suggestion `Ledger` |
| `without-terms/` | T12 | the key without `[mentions] terms` | schema error `quiet-terms-without-terms` |
| `duplicate/` | T15 | `Ledger` and `  LEDGER ` | schema error `duplicate-quiet-term` |
| `empty-entry/` | T20 | the entry `"  "` | schema error `invalid-value` |
| `not-a-list/` | T21 | `quiet_terms = "Ledger"` | schema error `invalid-value` |

Every `plumb.toml` extends `examples/schema/plumb.toml`. Synthetic content only.
