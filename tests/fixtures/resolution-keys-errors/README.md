# Key bindings: broken fixture (008 US3, T018)

The documents of `resolution-keys/` (without `policies/access.md` and `policies/escalation.md`)
under a schema whose `binds` entries name nothing, and with `ambiguous = "finding"` on
`billing-b`. `plumb validate` reports exactly the findings of `expected/findings.json`:

- K13: `doc:procedure-intak` (`exc`): no document has the ID, hint `procedure-intake`.
- `doc:procedure-intake#external-reference` (`exc`): no such anchor, hint `external-references`.
- K14: `archive/**` (`intake-steps`): no corpus file matches it, no hint.
- `type:archive` (`intake-steps`): a declared type without documents, no hint.
- `citation.ambiguous` at `policies/billing.md:7` (`B7`, defined by `billing-b-log` and
  `ops-b-log`).

Every name and sentence is invented.
