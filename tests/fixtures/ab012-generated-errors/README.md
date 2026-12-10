# ab012-generated-errors

012 US5 (spec FR-040, FR-043, FR-044; rows G9–G12): one directory per case, each a copy of
`../ab012-generated` with one change. Synthetic content only. This file is not in any corpus
(each directory has its own `plumb.toml`).

| Directory | Row | Change | Expected |
|-----------|-----|--------|----------|
| `markers/` | G9, G10 | `api/orders.md`'s `## Fields` anchored (`<!-- plumb:anchor fields -->`, line 12) with `<!-- plumb:see-also note-ferry -->` (line 13) | `generated.marker` at lines 12 and 13 (value the marker as written), exit 1; `api-orders#fields` → `note-ferry` is a graph edge |
| `unknown-glob/` | G11 | `generated = ["apix/**"]` (line 11) | `generated.unknown` at `plumb.toml:11`, value `apix/**`, exit 1 |
| `not-a-list/` | G12 | `generated = "api/**"` | schema error `invalid-value`, exit 3 (`expected/errors.json`) |
| `empty-entry/` | G12 | `generated = [""]` | schema error `invalid-value`, exit 3 |
| `bad-glob/` | G12 | `generated = ["api/["]` | schema error `invalid-value`, exit 3 |
| `duplicate/` | G12 | `generated = ["api/**", "api/**"]` | schema error `duplicate-generated`, exit 3 |
