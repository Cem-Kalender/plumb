# Numbering fixture (006 US5, T051)

Synthetic registers and citing documents for numberings (spec FR-030–FR-036,
contracts/schema-toml.md, contracts/syntax.md "Citations and definitions"). Every name and
sentence is invented. `README.md` is excluded from the corpus by the schema.

## Numberings (`plumb.toml`)

| Name | Pattern | Registers | Scope | Case | Undefined |
|------|---------|-----------|-------|------|-----------|
| `adr` | `ADR-[0-9]+` | `register-decisions` (table rows) | whole corpus | ignore | advisory |
| `b-policies` | `B[1-9][0-9]*` | `register-policy-checks` (list items) | `policies/**` | exact | advisory |
| `b-procedures` | `B[1-9][0-9]*` | `register-procedure-checks` (level-2+ headings) | `procedures/**`, `type:procedure` | exact | advisory |
| `ctl` | `CTL-[0-9]+` | `register-controls` (list items) | whole corpus | exact | finding |
| `kpi` | `KPI-[0-9]+` | `register-kpis` (table rows) | whole corpus | ignore | advisory |
| `std` | `STD-[0-9]+` | register type `standard` (headings) | whole corpus | ignore | advisory |

`variants/adr-finding.toml` is the same schema with `undefined = "finding"` for `adr`.

## What the corpus exercises

- `docs/decisions.md`: rows `ADR-1` … `ADR-99` under a header row `Key`; `**ADR-12**`,
  `_ADR-13_` and `` `ADR-14` `` define their keys (rendered inline text); `ADR-25` is defined
  twice (`numbering.duplicate` at lines 39 and 40); row `ADR-40` cites `ADR-9` (its own register's
  definition: no output). The second table's header row starts with `ADR-1` and defines nothing
  (a citation of the register's own `ADR-1`: no output, and no duplicate).
- `docs/policy-checks.md`: top-level list items define `B1` … `B10` and `**B20**`; the nested item
  `B11` and the paragraph starting with `B12` define nothing. The file is outside both `B` scopes,
  so `B11` and `B12` are no citations either (a register cites only its own keys outside its
  numbering's scope; FR-033 step 1).
- `docs/procedure-checks.md`: headings of levels 2–3 define `B1` … `B5`; the level-1 title
  starting with `B1` defines nothing. `B3` and `B4` have no anchored section, so their owner is
  the file.
- `standards/encryption.md` (type `standard`, a register through `register_types`): `STD-1`
  (anchored section `at-rest`) and `STD-2`.
- `policies/retention.md`: defined citations (`ADR-12`, `adr-12` under `case = "ignore"`,
  `ADR-40`, `B3`, `KPI-2`, `kpi-3`, `STD-1`, `CTL-2`); undefined ones (`ADR-100`; `ADR-123`, a
  longer token than the defined `ADR-12`; `B30`; `KPI-9`; the strict `CTL-9`); no citations:
  `ADR-7a` (no token boundary), `` `ADR-12` `` (code span), `KPI-2` written with U+212A KELVIN SIGN
  and `STD-1` written with U+017F LONG S (ASCII-only case folding).
- `policies/archive.md` with `plumb.notlinks`: `ADR-101` is an intentional undefined citation of
  the advisory `adr` (record applies: dismissed); `CTL-8` has a record too, but `ctl` is strict
  (the record is never applied and is listed as unused; `citation.undefined` stays).
- `procedures/intake.md`: `B1` and `B3` resolve to the procedure register (scenario 3), `B12` is
  undefined in `b-procedures`, `ADR-40` resolves to the decision register.
- `rules/access.md`: `B3` is outside both `B` scopes (no citation); `ADR-12` is a `key` mention.

## Truth set (`expected/`)

Hand-written from the rules of contracts/schema-toml.md and contracts/syntax.md, not produced by
plumb.

| File | Content |
|------|---------|
| `definitions.tsv` | every definition: numbering, key as written, `path:line`, owner (innermost section containing the definition, else the file) |
| `key-mentions.json` | every defined citation outside its own register file: location, mentioning item, numbering, `key` (the defined key), `text` (as written), `target` |
| `undefined.json` | every undefined citation (contracts/cli.md `UndefinedCitation` without `notlink_command`), sorted by path, line, column; hints are the two defined keys before the cited key in (length, byte) order |
| `findings.json` | `validate` findings with this schema: `numbering.duplicate` (both lines) and `citation.undefined` for `ctl` |
| `findings-adr-finding.json` | the same with `variants/adr-finding.toml`: also `citation.undefined` for `adr` (validate never reads `plumb.notlinks`, so `ADR-101` is a finding) |
