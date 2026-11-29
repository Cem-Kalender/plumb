# notlinks-basic (006 US3)

Not-a-link records (`plumb.notlinks`, FR-020–FR-026). Expectations are hand-written in
`crates/plumb/tests/cli_notlink.rs`.

- `policies-retention#scope` names `def-glossary` by its label `Glossary` (a false suggestion: the
  word, not the document). `plumb.notlinks` records it: dismissed.
- `policies-retention#scope` also names `def-ledger` (`Ledger`), and `policies-retention#terms`
  names `def-glossary` by address: both unlinked.
- `policies-access#scope` names `def-glossary` (`Glossary`, unlinked) and `def-ledger` by the
  path `../definitions/ledger.md`; the path mention is recorded as not a link: dismissed.
- `plumb.notlinks` also records `Ledger` in `policies-access#scope`, which no longer occurs
  there: unused.
- `policies-backup` declares `see-also: def-glossary`, so its `Glossary` is linked.
