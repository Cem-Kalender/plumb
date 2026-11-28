# view-nist (004 T009)

A **copy** of the corpus of `../nist-slice/` (003 T016): `controls/**`, `families/**` and
`plumb.toml` copied byte for byte, then `plumb.toml` gets a `[view]` table appended:

```toml
[view]
title = "Control catalogue"
group_by = ["family", "dir"]
exclude = [{ field = "status", eq = "withdrawn" }]
```

The 003 fixtures stay untouched; `nist-slice`'s `README.md`, `expected-errors.json`,
`expected/`, `plumb.lock` and `plumb.snapshot` are not copied. Without the `[view]` table the
corpus validates clean (24 files, no findings).

`family` is declared with kind `string` by all three document types (`family`, `control`,
`enhancement`), so it is a valid grouping key (contracts/config.md). `status` is declared by
`control` and `enhancement` as enum `active`/`withdrawn`; `family` documents have no `status`
(a missing field never satisfies `eq`).

## Hand derivation

### Documents (24 files, 5 excluded, 19 shown)

Every file has a non-empty `title`, so label = `title`. Every file has a non-empty string
`family`, so the first key `family` applies to all of them and `dir` is never used. Incoming =
distinct other shown documents with at least one shown link to it.

| Path | ID | Type | Label | Group | Incoming | Excluded |
|---|---|---|---|---|---|---|
| controls/qx/qx-17-1.md | enh-qx-17-1 | enhancement | Automated Review | family QX | 0 | no |
| controls/qx/qx-17-2.md | enh-qx-17-2 | enhancement | Privileged Accounts | family QX | 0 | no |
| controls/qx/qx-17-3.md | enh-qx-17-3 | enhancement | Privacy Review | family QX | 0 | no |
| controls/qx/qx-17.md | ctl-qx-17 | control | Account Review | family QX | 4 (qx-17-1, qx-17-2, qx-17-3, wk-40) | no |
| controls/qx/qx-18-1.md | enh-qx-18-1 | enhancement | Pattern-hiding Displays | family QX | 0 | no |
| controls/qx/qx-18-2.md | enh-qx-18-2 | enhancement | Lock on Disconnect | family QX | 0 | no |
| controls/qx/qx-18.md | ctl-qx-18 | control | Session Lock | family QX | 3 (qx-18-1, qx-18-2, qx-19) | no |
| controls/qx/qx-19-1.md | enh-qx-19-1 | enhancement | User-initiated Logouts | family QX | 0 | no |
| controls/qx/qx-19-2.md | enh-qx-19-2 | enhancement | Termination Message | — | — | **yes** (withdrawn) |
| controls/qx/qx-19.md | ctl-qx-19 | control | Session Termination | family QX | 2 (qx-19-1, qx-18) | no |
| controls/qx/qx-21-1.md | enh-qx-21-1 | enhancement | Encrypted Logging | — | — | **yes** (withdrawn) |
| controls/qx/qx-21.md | ctl-qx-21 | control | Remote Session Logging | — | — | **yes** (withdrawn) |
| controls/wk/wk-40-2.md | enh-wk-40-2 | enhancement | Central Review | family WK | 0 | no |
| controls/wk/wk-40-8.md | enh-wk-40-8 | enhancement | Event Correlation | family WK | 0 | no |
| controls/wk/wk-40-9.md | enh-wk-40-9 | enhancement | Privileged Functions | — | — | **yes** (withdrawn) |
| controls/wk/wk-40.md | ctl-wk-40 | control | Event Logging | family WK | 3 (wk-40-2, wk-40-8, qx-17) | no |
| controls/wk/wk-54-11.md | enh-wk-54-11 | enhancement | Off-site Storage | family WK | 0 | no |
| controls/wk/wk-54-3.md | enh-wk-54-3 | enhancement | Storage Capacity Warning | family WK | 0 | no |
| controls/wk/wk-54.md | ctl-wk-54 | control | Audit Log Storage | family WK | 4 (wk-54-11, wk-54-3, qx-17-3, wk-70) | no |
| controls/wk/wk-68.md | ctl-wk-68 | control | Time Stamps | family WK | 0 (only qx-21, excluded) | no |
| controls/wk/wk-70-1.md | enh-wk-70-1 | enhancement | Automatic Processing | — | — | **yes** (withdrawn) |
| controls/wk/wk-70.md | ctl-wk-70 | control | Audit Record Reduction | family WK | 0 (only wk-70-1, excluded) | no |
| families/qx.md | fam-qx | family | Session Control | family QX | 3 (qx-17, qx-18, qx-19) | no |
| families/wk.md | fam-wk | family | Audit and Accountability | family WK | 4 (wk-40, wk-54, wk-68, wk-70) | no |

Paths in byte order: `-` (0x2D) sorts before `.` (0x2E), so `qx-17-1.md` comes before
`qx-17.md`, and `wk-54-11.md` before `wk-54-3.md`.

Hidden: `status = withdrawn` matches 5 documents (qx-19-2, qx-21-1, qx-21, wk-40-9, wk-70-1);
`hidden.documents` = 5. No hidden reference types. Complete corpus: `not_shown` 0 / 0.

### Groups (sorted by name, then key)

| Group | Members | Top |
|---|---|---|
| family `QX` | 10 = fam-qx + 9 shown of the 12 files in `controls/qx/` | ctl-qx-17 (4; next fam-qx and ctl-qx-18 with 3) |
| family `WK` | 9 = fam-wk + 8 shown of the 10 files in `controls/wk/` | ctl-wk-54 (4, tie with fam-wk 4; `ctl-wk-54` < `fam-wk` in byte order) |

### References dropped

All 5 `incorporated-into` references start at a withdrawn document (qx-19-2 → qx-19,
qx-21-1 → qx-17, qx-21 → qx-17, wk-40-9 → wk-40, wk-70-1 → wk-70), so none is shown. Also dropped for an excluded end: `enhances` qx-19-2 →
qx-19, qx-21-1 → qx-21, wk-40-9 → wk-40, wk-70-1 → wk-70; `part-of` qx-21 → fam-qx;
`related` qx-21 → wk-68. No reference stays inside one document.

### Shown links (23), sorted by (source path, target path, type)

| # | Source | Target | Type | Hard |
|---|---|---|---|---|
| 1 | enh-qx-17-1 | ctl-qx-17 | enhances | true |
| 2 | enh-qx-17-2 | ctl-qx-17 | enhances | true |
| 3 | enh-qx-17-3 | ctl-qx-17 | enhances | true |
| 4 | enh-qx-17-3 (`#statement` marker) | ctl-wk-54 | related | false |
| 5 | ctl-qx-17 | ctl-wk-40 | related | false |
| 6 | ctl-qx-17 | fam-qx | part-of | false |
| 7 | enh-qx-18-1 | ctl-qx-18 | enhances | true |
| 8 | enh-qx-18-2 | ctl-qx-18 | enhances | true |
| 9 | ctl-qx-18 (`#statement` marker) | ctl-qx-19 | related | false |
| 10 | ctl-qx-18 | fam-qx | part-of | false |
| 11 | enh-qx-19-1 | ctl-qx-19 | enhances | true |
| 12 | ctl-qx-19 | ctl-qx-18 | related | false |
| 13 | ctl-qx-19 | fam-qx | part-of | false |
| 14 | enh-wk-40-2 | ctl-wk-40 | enhances | true |
| 15 | enh-wk-40-8 | ctl-wk-40 | enhances | true |
| 16 | ctl-wk-40 | ctl-qx-17 | related | false |
| 17 | ctl-wk-40 | fam-wk | part-of | false |
| 18 | enh-wk-54-11 | ctl-wk-54 | enhances | true |
| 19 | enh-wk-54-3 | ctl-wk-54 | enhances | true |
| 20 | ctl-wk-54 | fam-wk | part-of | false |
| 21 | ctl-wk-68 | fam-wk | part-of | false |
| 22 | ctl-wk-70 (`#statement` marker) | ctl-wk-54 | related | false |
| 23 | ctl-wk-70 | fam-wk | part-of | false |

By type: `enhances` 10 (1-3, 7, 8, 11, 14, 15, 18, 19), `part-of` 7 (6, 10, 13, 17, 20, 21,
23), `related` 6 (4, 5, 9, 12, 16, 22).

### Group links

Links with one end in QX and the other in WK: #4 (qx-17-3 → wk-54), #5 (qx-17 → wk-40),
#16 (wk-40 → qx-17). Weight QX–WK = **3**.

## `expected/view.json`

Written by hand from the tables above, in this format:

- `title`, `grouping` (keys as configured), `hidden` (`documents`, `by` with one entry per
  `exclude` selector in configuration order: `field`, `op` (`"="` for `eq`, `"!="` for `ne`),
  `value`, `documents`; `ref_types`), `not_shown` (`documents`, `references`);
- `groups` in group order (by name, then key, byte order): `key`, `name`, `explicit`,
  `members` (paths, sorted), `top` (ID or null);
- `docs` in path order: `path`, `id`, `label`, `type`, `group` (`[key, name]`), `incoming`;
- `links` as `[source id, target id, type, hard]` sorted by (source path, target path, type);
- `group_links` as `[[key, name], [key, name], weight]`, first group earlier in group order,
  sorted by (first group's position, second group's position).

No coordinates, fields or bodies (tested elsewhere).
