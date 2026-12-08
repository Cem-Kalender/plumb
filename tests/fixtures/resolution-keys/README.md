# Key bindings fixture (008 US3, T018)

Synthetic corpus for spec 008 User Story 3 (`binds` and `ambiguous` on numberings). Every name
and sentence is invented. `README.md`, `variants/`, `errors/` and `expected/` are not corpus files
(`README.md` is excluded; the other three hold no Markdown). The schemas are the example
schema extended by the types `exceptions`, `billing`, `ops`, `workflow` (prefix `procedure`) and
`policy` and the keys below. Tests copy the corpus to a temporary
directory and put the chosen schema in place as `plumb.toml`.

## Schemas

| File | `exc` (`E[1-9][0-9]*`, register `exceptions-register`, whole corpus) | `intake-steps` (same pattern, register `procedure-intake`, `forms = ["list-item"]`, `scope = ["procedures/intake.md"]`) | `billing-b`, `ops-b` (`B[1-9][0-9]*`, registers `billing-b-log`, `ops-b-log`, whole corpus) |
|------|------|------|------|
| `plumb.toml` | `binds = ["doc:procedure-intake#external-references"]` | `binds = ["doc:procedure-intake", "policies/escalation.md"]` | no new key |
| `variants/none.toml` | no `binds` (0.1.4 resolution, row K15) | no `binds` | no new key |
| `variants/strict.toml` | as `plumb.toml` | as `plumb.toml` | `ambiguous = "finding"` on `ops-b` (row K7) |

`errors/*.toml` are `plumb.toml` with one malformed `binds` or `ambiguous` value each; their
schema errors (key, code, suggestion) are in `expected/schema-errors.json`.

## Planted rows (`expected/outcomes.json`)

- `registers/exceptions.md` (`exceptions-register`): table rows `E1` … `E9` (file level).
- `registers/billing-b-log.md` (`billing-b-log`): rows `B1` … `B7`; `registers/ops-b-log.md`
  (`ops-b-log`): rows `B7`, `B8`.
- `procedures/intake.md` (`procedure-intake`): list items `E1` … `E5` (lines 9–13, file level)
  define `intake-steps` keys; line 15 cites `E4` (K2, own step) and `E9` (K3, which only the
  exceptions register defines); `## External references` (anchor `external-references`, lines
  17–18) cites `E4` on line 20 (K4: `exc`'s region is inner to `intake-steps`' document region)
  and defines `E6` in the list item on line 22 (K5: a definition, never a citation).
- `policies/access.md:7` cites `E4` (K1: only `exc` is in scope and nothing binds the file).
- `policies/billing.md:7` cites `B7` (K6, ambiguous; K7 with `strict.toml`); line 8 cites `B8`
  (K8, only `ops-b-log` defines it).
- `policies/escalation.md:7` cites `E2` (K12: outside `intake-steps`' scope, but bound by it).

| Row | Occurrence | `plumb.toml` | `none.toml` |
|-----|------------|--------------|-------------|
| K1 | `policies/access.md:7:52` `E4` | key mention of `exceptions-register` | same |
| K2 | `procedures/intake.md:15:7` `E4` | own definition, nothing | same |
| K3 | `procedures/intake.md:15:62` `E9` | undefined citation of `intake-steps`, hint `E5`, `E6` | key mention of `exceptions-register` |
| K4 | `procedures/intake.md:20:54` `E4` | key mention of `exceptions-register` from `procedure-intake#external-references` | own definition, nothing |
| K5 | `procedures/intake.md:22:3` `E6` | definition, nothing | same |
| K6 | `policies/billing.md:7:25` `B7` | ambiguous key (`billing-b-log`, `ops-b-log`) | same |
| K7 | K6 with `strict.toml` | `citation.ambiguous` (`expected/findings-strict.json`) | — |
| K8 | `policies/billing.md:8:30` `B8` | key mention of `ops-b-log` | same |
| K12 | `policies/escalation.md:7:25` `E2` | key mention of `procedure-intake` | key mention of `exceptions-register` |

Rows K9–K11 (overlapping and equal regions, a key of another pattern) and K15's byte identity
are tested on inline corpora and the pre-008 fixtures. The sibling fixture
`resolution-keys-errors/` holds K13, K14 and `citation.ambiguous` as validation findings.
