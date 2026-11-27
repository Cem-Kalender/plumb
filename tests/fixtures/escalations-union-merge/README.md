# escalations-union-merge fixtures (002 T008)

`plumb.escalations` files as a union merge (`merge=union`) can leave them (contracts/files.md
"`plumb.escalations`", research R3). `canonical.escalations` is the canonical form of the same
five entries: header, three pair entries sorted by (dependent, dependency, fp, origin, origin_fp)
with the absent origin first, then two finding entries sorted by (path, rule, value). Questions
are stored as written (a trailing space, `"` and `€` included).

| File | `escalations.not-canonical` at | Canonical write |
|------|-------------------------------|-----------------|
| `canonical.escalations` | — (no findings) | itself |
| `unsorted.escalations` (two pairs swapped) | line 2 | `canonical.escalations` |
| `findings-first.escalations` (a finding before the pairs) | line 2 | `canonical.escalations` |
| `duplicate.escalations` (an exact duplicate line) | line 4 | `canonical.escalations` |
| `header-misplaced.escalations` (header on line 2) | line 1 | `canonical.escalations` |
| `header-missing.escalations` | line 1 | `canonical.escalations` |

Expected results are written by hand in `crates/plumb-core/tests/escalations_file.rs`.
