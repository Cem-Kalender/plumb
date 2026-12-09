# ab012-superseded-errors

012 US6 (spec FR-050, FR-051; rows S12, S15): one directory per case, each a copy of
`../ab012-superseded` with one change. Synthetic content only. This file is not in any corpus
(each directory has its own `plumb.toml`).

| Directory | Row | Change | Expected |
|-----------|-----|--------|----------|
| `not-a-bool/` | S12 | `replaces = "yes"` (plumb.toml only) | schema error `invalid-value` at `ref_types.supersedes.replaces`, exit 3 (`expected/errors.json`) |
| `unknown-target/` | S15 | B3's marker names `reg-dec@B9` (line 12) | `ref.unknown-target` at `regs/decisions.md:12`; no node superseded, so `note-ferry`'s `requires reg-dec@B1` is no finding; exit 1 |
