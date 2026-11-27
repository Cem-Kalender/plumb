# nist-slice (003 T016)

A hand-written slice in the shape of the agent eval's NIST SP 800-53 conversion (disguised
scheme, research R15): the eval's `nist/plumb.toml` plus a required `code` field on controls and
enhancements (`QX-17`, `QX-17(3)`) and `[mentions] names = ["code"]`. Two families (`fam-qx`,
`fam-wk`), 8 controls and 14 enhancements in the reference conversion's layout
(`controls/<family>/<family>-<number>[-<enhancement>].md`, `## Statement` / `## Discussion`).
`plumb validate` reports no findings; `plumb.lock` and `plumb.snapshot` are written by `plumb lock`.

| Control | Status | Baselines | Privacy | Enhancements (status, baselines) | `related` |
|---|---|---|---|---|---|
| ctl-qx-17 | active | low, moderate, high | false | qx-17-1 (active; moderate, high), qx-17-2 (active; high), qx-17-3 (active; none; privacy) | wk-40 (frontmatter) |
| ctl-qx-18 | active | moderate, high | false | qx-18-1 (active; none), qx-18-2 (active; moderate) | qx-19 (statement section) |
| ctl-qx-19 | active | high | false | qx-19-1 (active; high), qx-19-2 (withdrawn → qx-19) | qx-18 (frontmatter) |
| ctl-qx-21 | withdrawn → qx-17 | none | false | qx-21-1 (withdrawn → qx-17) | wk-68 (frontmatter) |
| ctl-wk-40 | active | low, moderate, high | false | wk-40-2 (active; moderate, high), wk-40-8 (active; high), wk-40-9 (withdrawn → wk-40) | qx-17 (frontmatter) |
| ctl-wk-54 | active | moderate | false | wk-54-3 (active; low), wk-54-11 (active; moderate, high) | — |
| ctl-wk-68 | active | none | true | — | — |
| ctl-wk-70 | active | high | false | wk-70-1 (withdrawn → wk-70) | wk-54 (statement section) |

`enh-qx-17-3#statement` is `related` to `ctl-wk-54`. `qx-17 ↔ wk-40` and `qx-18 ↔ qx-19` are
allowed `related` cycles. "→ X" is `incorporated-into`. Statement texts name other items by code
(e.g. `WK-40`, `QX-19`, `WK-70(1)`, `WK-40(2)`); the withdrawn ones say "Withdrawn:
Incorporated into <code>."

`expected/` (hand-derived from the table above):
- `coverage.json`: the four `cov-*` question shapes of the eval (`nist/questions/cov-*`), each
  with its answer, the `plumb coverage` calls that give it, each call's X and Y node counts and
  covered/uncovered X sets, and how the calls combine;
- `profile.json`: the reference profile (data-model.md `RefTypeProfile`, `ProfilePair`);
- `suggestions.json`: the constraint suggestions by FR-023 (data-model.md
  `ConstraintSuggestion`), sorted by (ref_type, from, to, rule); `toml` ends with a newline. The
  existing `min`/`max` constraints of `enhances` and `part-of` suppress those suggestions.

`../nist-slice-wrong-enhances/` is this corpus with two wrong `enhances` references from
`ctl-qx-17` to `ctl-qx-18` and `ctl-qx-19` (added with `plumb link`, frontmatter lines 14 and
15 of `controls/qx/qx-17.md`), the shape of the two wrong links of the eval's 3a run.
