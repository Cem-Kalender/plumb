# ab012-titles-errors

012 US2 (spec FR-012, rows H15, H16, H18): one directory per broken `[mentions] quiet_names`,
each extending `../ab012-titles/plumb.toml`, with `expected/errors.json` written by hand: the
`errors` of `plumb --format json validate` (exit 3).

| Directory | Row | Problem | Expected |
|-----------|-----|---------|----------|
| `without-names/` | H15 | the key without `names` | `quiet-names-without-names` |
| `empty-names/` | H15 | `names = []` | `quiet-names-without-names` |
| `duplicate/` | H16 | `["Layout", "Layout"]` | `duplicate-quiet-name` |
| `not-a-list/` | H18 | `"Layout"` | `invalid-value` |
| `number-entry/` | H18 | `[1]` | `invalid-value` |
| `empty-entry/` | H18 | `[""]` | `invalid-value` |
| `blank-entry/` | H18 | `["  "]` | `invalid-value` |

Synthetic content only.
