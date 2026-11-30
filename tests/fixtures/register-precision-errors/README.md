# Register precision errors fixture (007 Phase 1, T004)

Synthetic broken fixture for spec 007. Every name and sentence is invented. `README.md`,
`schemas/` and `expected/` are not corpus files.

## Schema errors (`schemas/*.toml`, `expected/schema-errors.json`)

Each file is a complete schema with exactly one error of contracts/schema-toml.md (`forms`,
`sections`, `[mentions] path_roots`); `valid.toml` uses every new key correctly and has none.
`expected/schema-errors.json` maps each file to its errors: the key the error names and its
code, and for `forms-unknown.toml` the suggestion (`emphasis-line`, written as
`(did you mean `emphasis-line`?)` like every schema suggestion). List-level errors (`forms`,
`sections`, an empty or malformed `path_roots`) name the list key; errors inside a path root
name `mentions.path_roots[<index>].<key>` (the `constraints[<index>]` convention), a repeated
`dir` at its second occurrence.

## Corpus (`plumb.toml`, `expected/findings.json`)

`plumb.toml` declares `adr` (registers `decisions-log` and `decisions-archive`,
`forms = ["table-row"]`, five `sections`), `rfc` (register `billing-decisions`,
`forms = ["table-row", "emphasis-line"]`) and the misspelled path root `services/biling`.
`validate` reports exactly the ten findings of `expected/findings.json`:

- `docs/decisions.md` (`decisions-log`): rows `ADR-7` at lines 19 and 20, both inside the
  definition section `adr-log`: `numbering.duplicate` at both lines (US1 scenario 4). The row
  `ADR-2 (scope of …)` in the section `open-questions` (line 28) is outside every declared
  section: a citation of the register's own `ADR-2`, no finding.
- `docs/archive.md` (`decisions-archive`): the anchor `log` declared twice (lines 9 and 16):
  `anchor.duplicate` at both lines only. `sections` names `decisions-archive#log`, which names no
  section, so the rows `ADR-50` (lines 13 and 20) define nothing (no `numbering.duplicate`) and
  no `numbering.unknown-section` is added for that address.
- `numbering.unknown-section` at `plumb.toml:1`, one per reason, in address order:
  `decision-log#adr-log` (no document has that ID; hint `decisions-log`),
  `decisions-blog#notes` (`docs/blog.md` exists but is not a register of `adr`; hint
  `decisions-log`, the closest register ID), `decisions-log#adr-logs` (no such anchor in
  `decisions-log`; hint `adr-log`).
- `path-root.unknown` at `plumb.toml:1` for `services/biling` (hint `services/billing`, which
  holds `CLAUDE.md` and `docs/decisions.md`).
- `services/billing/docs/decisions.md` (`billing-decisions`): `RFC-5` as the emphasized line
  at line 23 and as the table row at line 31: `numbering.duplicate` at both lines (US2 scenario
  7). Before the `emphasis-line` form is implemented only the table row defines `RFC-5`, so
  these two findings appear only from US2 on.

Which findings each story brings: the `ADR-7` pair, the three `numbering.unknown-section` and
the two `anchor.duplicate` with US1 (the six findings `crates/plumb/tests/cli_register_precision.rs`
checks from US1 on); the `RFC-5` pair with US2 (the `emphasis-line` form); `path-root.unknown`
with US3 (path roots). The full list is checked once all three stories are in (T035).

With plumb 0.1.2 the schema is rejected (`unknown-key` for `forms`, `sections`, `path_roots`).
