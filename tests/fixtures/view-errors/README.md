# `[view]` schema errors (004 T007)

One `plumb.toml` per case: the schema of `tests/fixtures/invoicing/` plus three fields used by the
cases (`regulation.family`, a string; `rule.status`, an enum of `draft`, `active`, `withdrawn`;
`rule.tags`, a `string-list`) and a small `[view]` table (contracts/config.md). Each error case
has `expected.json`, the hand-written errors in the order `plumb` reports them (sorted by key,
then code, then message). The suggestion is part of the message (`did you mean …`), as for
every other schema error.

| Case | Key | Code | Message | Suggestion |
|------|-----|------|---------|------------|
| `valid` | — | — | valid (see below) | — |
| `valid-string-group-by` | — | — | valid (see below) | — |
| `not-a-table` | `view` | `invalid-value` | must be a table | — |
| `unknown-key` | `view.exclude[0].eqq` | `unknown-key` | unknown key `eqq` (did you mean `eq`?) | `eq` |
| `unknown-key` | `view.group-by` | `unknown-key` | unknown key `group-by` (did you mean `group_by`?) | `group_by` |
| `invalid-title-type` | `view.title` | `invalid-value` | must be a string | — |
| `invalid-title-empty` | `view.title` | `invalid-value` | must not be empty | — |
| `invalid-group-by-empty` | `view.group_by` | `invalid-value` | must not be empty | — |
| `invalid-group-by-type` | `view.group_by` | `invalid-value` | must be a string or a list of strings | — |
| `invalid-exclude-type` | `view.exclude` | `invalid-value` | must be a list of tables such as { field = "status", eq = "withdrawn" } | — |
| `invalid-exclude-entry` | `view.exclude[0]` | `invalid-value` | needs exactly one of `eq` and `ne` | — |
| `invalid-exclude-entry` | `view.exclude[1]` | `invalid-value` | needs exactly one of `eq` and `ne` | — |
| `invalid-exclude-entry` | `view.exclude[2]` | `invalid-value` | needs a `field` | — |
| `invalid-exclude-entry` | `view.exclude[3]` | `invalid-value` | must be a table with `field` and one of `eq` or `ne` | — |
| `invalid-exclude-entry` | `view.exclude[4].eq` | `invalid-value` | must be a string | — |
| `invalid-hide-ref-types-type` | `view.hide_ref_types` | `invalid-value` | must be a list of strings | — |
| `unknown-field` | `view.exclude[0].field` | `unknown-field` | field `stauts` is not declared for any doc type (did you mean `status`?) | `status` |
| `unknown-field` | `view.group_by[0]` | `unknown-field` | field `famly` is not declared for any doc type (did you mean `family`?) | `family` |
| `list-field` | `view.group_by[0]` | `list-field` | field `tags` is declared with kind `string-list` and cannot group documents | — |
| `list-field` | `view.group_by[1]` | `list-field` | `defines` is the terms field, a list, and cannot group documents | — |
| `unknown-value` | `view.exclude[0].eq` | `unknown-value` | `withdrawnn` is not a value of field `status` (did you mean `withdrawn`?) | `withdrawn` |
| `unknown-value` | `view.exclude[1].ne` | `unknown-value` | `actve` is not a value of field `status` (did you mean `active`?) | `active` |
| `unknown-ref-type` | `view.hide_ref_types[0]` | `unknown-ref-type` | unknown reference type `see-als` (did you mean `see-also`?) | `see-also` |
| `duplicate` | `view.group_by[2]` | `duplicate` | `dir` is listed more than once | — |
| `duplicate` | `view.hide_ref_types[2]` | `duplicate` | `see-also` is listed more than once | — |
| `several` | `view.group_by[0]` | `unknown-field` | field `famly` is not declared for any doc type (did you mean `family`?) | `family` |
| `several` | `view.hide_ref_types[0]` | `unknown-ref-type` | unknown reference type `nope` | — |
| `several` | `view.title` | `invalid-value` | must not be empty | — |
| `several` | `view.zzz` | `unknown-key` | unknown key `zzz` | — |

Valid cases (no `expected.json`; the test states the parsed configuration):

- `valid`: all four keys. Title `Invoicing`; `group_by` = family, type, dir; `exclude` =
  `status = withdrawn`, `tags != core` (in this order); `hide_ref_types` = `requires`,
  `see-also` (sorted).
- `valid-string-group-by`: `group_by = "type"` is the one-element list `[type]`; the title is the
  default `Knowledge graph`; nothing excluded or hidden.

Notes on the choices: the terms field (`defines`) is a list, so it cannot group documents
(`list-field`) but may be used in `exclude` (003's field conditions accept it). In `exclude`,
`eq = 1` is reported on the value key; a missing `field` or a missing or double `eq`/`ne` on the
entry itself.
