# Fixture `view-edge` (spec 004, T010)

Edge cases of the view data (FR-007 to FR-014, research R7). The main `plumb.toml` is the example
schema (`examples/schema/plumb.toml`, every line in order) plus two document types, `guide` and
`note`. It has **no `[view]` table**, so the default view groups by folder. `variants/<name>.toml`
are complete `plumb.toml` files: the main schema plus a `[view]` table. Tests copy the fixture to a
temporary directory and replace `plumb.toml` with a variant. Expectations: `expected/view.json`
(default) and `expected/<name>.json`, written by hand from the tables below.

Schema additions: `guide` (prefix `guide`) declares `title` (string), `family` (string), `status`
(enum `draft`, `active`, `retired`, `archived`) and `tags` (string-list). `note` (prefix `note`)
declares `title` and `tags`. Nothing is required. Reference types are the example's three:
`requires` (hard), `uses-term` (soft) and `see-also` (soft).

**Validation.** `plumb validate` reports exactly **one finding**: `untyped.md:1: type.missing`.
This cannot be avoided: an untyped document always has that finding. The document is still a file
node of the graph (`doc_type: null`, `fields: {}`), and its reference is an edge. No document or
reference is kept out of the graph, so `not_shown` is `0`/`0` in every expectation. Whether the
view or the CLI treats the export as complete is decided by the implementation (see
contracts/output-json.md). The fixture does not test that.

## Expectation format (`expected/*.json`)

`{ title, grouping, hidden: { documents, by: [{ field, op, value, documents }], ref_types },
not_shown: { documents, references }, groups, docs, links, group_links }`.
`groups` are sorted by (name, key) in byte order, each `{ key, name, explicit, members (paths, path
order), top (ID or null) }`. `docs` are in path order (byte order), each `{ path, id, label, type,
group: [key, name], incoming }`. `links` are `[source id, target id, type, hard]`, sorted by
(source path, target path, type). `group_links` are `[[key, name], [key, name], weight]`, with the
first group earlier in group order, sorted by the positions of both groups. `op` is `"="` for `eq`
and `"!="` for `ne`. There are no coordinates, fields or bodies.

## Edge cases and where they are

| Edge case | File(s) |
|-----------|---------|
| Files at the root → group `(top level)` | `alone.md`, `index.md`, `untyped.md` |
| Folder literally named `(no family)` (key `dir`); differs from the explicit `(no family)` group (key `family`) of variant `family` | `(no family)/one.md`, `(no family)/two.md` |
| Untyped document (ID, no `type`): `type: null`, falls to `(no type)` under `group_by = "type"` | `untyped.md` |
| No `title`, has a heading → label = heading text | `Ärger/heading.md` ("Überschrift Eins") |
| Neither `title` nor heading → label = ID | `(no family)/two.md` (`note-two`) |
| Two reference types between one pair → two links | `zeta/source.md` → `Ärger/target.md` (`requires`, `uses-term`) |
| Reference between sections of one document → dropped | `zeta/source.md` `#overview` → `#details` (`see-also`) |
| Section → section of another file → document link, merged | `zeta/source.md#details` → `Ärger/target.md#scope` (`requires`, merged with the frontmatter `requires`); `zeta/source.md#details` → `日本/end.md#closing` (`requires`) |
| Document with no links | `alone.md` |
| Folder with no links to other folders | `isolated/` (only `a` → `b`) |
| Non-ASCII titles and folder names, byte order | folders `Ärger`, `日本`; titles "Ärger target", "Überschrift Eins", "日本の終わり"; family `Ökonomie` |
| `family` on some documents only | `index`, `zeta/source` = `Basis`; `Zoo/keeper` = `billing`; `isolated/a` = `isolated`; `Ärger/target` = `Ökonomie`; all others have none (notes cannot have one) |
| Same group name under two keys | variant `family-dir`: `(dir, isolated)` and `(family, isolated)` |
| `top` tie on incoming → smallest ID | `Ärger`: `heading` 2, `target` 2 → `guide-aerger-target` (the ID order differs from the path order) |
| `top` null (all incoming 0) | groups `(no family)` and `zeta` |
| Folder list taller than the panel | `long/`: **40 documents including the handbook** (`handbook.md` + `item-01` … `item-39`) |
| Long body (at least three laptop screens) | `long/handbook.md` (~300 lines: 15 chapters with paragraphs, `###` subheadings, bullet and numbered lists) |

**Byte order.** Paths and group names are compared as UTF-8 bytes: `(` (0x28) < `Z` (0x5A) <
lowercase ASCII < `Ä` (C3 84) < `Ö` (C3 96) < `日` (E6 97 A5). So the folders sort as
`(no family)`, `(top level)`, `Zoo`, `isolated`, `long`, `zeta`, `Ärger`, `日本`. A naive
case-insensitive alphabetical order would be different: `Ärger`, `isolated`, `long`, `zeta`,
`Zoo`, …. Family values sort as `(no family)`, `Basis`, `billing`, `isolated`, `Ökonomie`. The
non-ASCII names are NFC (git's `core.precomposeunicode` keeps them that way on macOS).

## Default view (`expected/view.json`): grouping `["dir"]`

### Documents (path order)

| # | Path | ID | Label (source) | Type | Group (dir) | Incoming (sources) |
|---|------|----|----------------|------|-------------|--------------------|
| 0 | `(no family)/one.md` | guide-one | Ohne Familie (title) | guide | (no family) | 0 |
| 1 | `(no family)/two.md` | note-two | note-two (ID) | note | (no family) | 0 |
| 2 | `Zoo/keeper.md` | guide-zoo-keeper | Zoo keeper (title) | guide | Zoo | 1 (index) |
| 3 | `alone.md` | note-alone | Alone (title) | note | (top level) | 0 |
| 4 | `index.md` | guide-index | Start here (title) | guide | (top level) | 4 (one, handbook, untyped, end) |
| 5 | `isolated/a.md` | guide-isolated-a | Island A (title) | guide | isolated | 0 |
| 6 | `isolated/b.md` | guide-isolated-b | Island B (title) | guide | isolated | 1 (a) |
| 7 | `long/handbook.md` | note-handbook | Handbook (title) | note | long | 0 |
| 8 | `long/item-01.md` | note-item-01 | Item 01 (title) | note | long | 2 (item-02, item-03) |
| 9–46 | `long/item-02.md` … `long/item-39.md` | note-item-NN | Item NN (title) | note | long | 0 |
| 47 | `untyped.md` | guide-untyped | Loose page (heading) | null | (top level) | 0 |
| 48 | `zeta/source.md` | guide-zeta-source | Zeta source (title) | guide | zeta | 0 |
| 49 | `Ärger/heading.md` | note-aerger-heading | Überschrift Eins (heading) | note | Ärger | 2 (keeper, index) |
| 50 | `Ärger/target.md` | guide-aerger-target | Ärger target (title) | guide | Ärger | 2 (source, heading; source counts once for two types) |
| 51 | `日本/end.md` | note-end | 日本の終わり (title) | note | 日本 | 3 (two, keeper, source) |

52 documents. The untyped document has no title, so its label comes from its heading whether or
not an implementation would read `title` from an untyped document.

### Links (sorted by source path, target path, type): 16

The graph has 18 edges. Two are dropped: the intra-document edge `guide-zeta-source#overview` →
`#details`, and `#details` → `guide-aerger-target#scope` (`requires`), which merges into the
frontmatter link `guide-zeta-source` → `guide-aerger-target` `requires`.

| Source | Target | Type | Hard | Groups |
|--------|--------|------|------|--------|
| guide-one | guide-index | requires | yes | (no family) – (top level) |
| note-two | note-end | uses-term | no | (no family) – 日本 |
| guide-zoo-keeper | note-aerger-heading | see-also | no | Zoo – Ärger |
| guide-zoo-keeper | note-end | uses-term | no | Zoo – 日本 |
| guide-index | guide-zoo-keeper | see-also | no | (top level) – Zoo |
| guide-index | note-aerger-heading | see-also | no | (top level) – Ärger |
| guide-isolated-a | guide-isolated-b | requires | yes | inside isolated |
| note-handbook | guide-index | requires | yes | long – (top level) |
| note-item-02 | note-item-01 | see-also | no | inside long |
| note-item-03 | note-item-01 | see-also | no | inside long |
| guide-untyped | guide-index | see-also | no | inside (top level) |
| guide-zeta-source | guide-aerger-target | requires | yes | zeta – Ärger |
| guide-zeta-source | guide-aerger-target | uses-term | no | zeta – Ärger |
| guide-zeta-source | note-end | requires | yes | zeta – 日本 (from a section to a section) |
| note-aerger-heading | guide-aerger-target | requires | yes | inside Ärger |
| note-end | guide-index | see-also | no | 日本 – (top level) |

By type: `requires` 6, `uses-term` 3, `see-also` 7.

### Groups and group links

| # | Group (dir) | Members | Top |
|---|-------------|---------|-----|
| 0 | (no family) | one, two | null (all 0) |
| 1 | (top level) | alone, index, untyped | guide-index |
| 2 | Zoo | keeper | guide-zoo-keeper |
| 3 | isolated | a, b | guide-isolated-b |
| 4 | long | 40 (handbook, item-01 … item-39) | note-item-01 |
| 5 | zeta | source | null (all 0) |
| 6 | Ärger | heading, target | guide-aerger-target (tie 2/2, smallest ID) |
| 7 | 日本 | end | note-end |

Group links: (0,1) 1, (0,7) 1, (1,2) 1, (1,4) 1, (1,6) 1, (1,7) 1, (2,6) 1, (2,7) 1, **(5,6) 2**,
(5,7) 1. Total 11, plus 5 links inside groups, makes 16. `isolated` has no group link.

## Variants

Incoming counts are the same as in the default view unless the variant says otherwise. With no
exclusion and no hidden types, the 16 links are the same too.

### `type`: `group_by = "type"`

| Group | Members | Top |
|-------|---------|-----|
| (type, `(no type)`, explicit) | untyped | null |
| (type, guide) | one, keeper, index, isolated/a, isolated/b, zeta/source, Ärger/target (7) | guide-index (4) |
| (type, note) | two, alone, long/* (40), Ärger/heading, 日本/end (44) | note-end (3) |

Group links: (`(no type)`, guide) 1 (untyped → index). (guide, note) 7: keeper → heading,
keeper → end, index → heading, handbook → index, source → end, heading → target, end → index.
That is 8 cross-group links; the other 8 are inside groups. The ungrouped count is `(no type)`: 1.

### `family`: `group_by = "family"`

| Group | Members | Top |
|-------|---------|-----|
| (family, `(no family)`, explicit) | 47: one, two, alone, isolated/b, long/* (40), untyped, Ärger/heading, 日本/end | note-end (3) |
| (family, Basis) | index, zeta/source | guide-index |
| (family, billing) | Zoo/keeper | guide-zoo-keeper |
| (family, isolated) | isolated/a | null |
| (family, Ökonomie) | Ärger/target | guide-aerger-target |

The explicit group is (key `family`, name `(no family)`). It holds both documents of the folder
`(no family)/`, and no `dir` group exists in this variant. Group links: (nofam, Basis) 6 (one →
index, index → heading, handbook → index, untyped → index, source → end, end → index);
(nofam, billing) 2; (nofam, isolated) 1 (a → b); (nofam, Ökonomie) 1 (heading → target);
(Basis, billing) 1; (Basis, Ökonomie) 2. Total 13, plus 3 inside groups (two → end, item-02,
item-03). The ungrouped count is `(no family)`: 47.

### `family-dir`: `group_by = ["family", "dir"]`

Documents with a family go to their family group; the others fall back to their folder.

| # | Group | Members | Top |
|---|-------|---------|-----|
| 0 | (dir, (no family)) | one, two | null |
| 1 | (dir, (top level)) | alone, untyped | null |
| 2 | (family, Basis) | index, zeta/source | guide-index |
| 3 | (family, billing) | Zoo/keeper | guide-zoo-keeper |
| 4 | (dir, isolated) | isolated/b | guide-isolated-b |
| 5 | (family, isolated) | isolated/a | null |
| 6 | (dir, long) | 40 | note-item-01 |
| 7 | (dir, Ärger) | Ärger/heading | note-aerger-heading |
| 8 | (family, Ökonomie) | Ärger/target | guide-aerger-target |
| 9 | (dir, 日本) | 日本/end | note-end |

Groups 4 and 5 have the same name, so they are ordered by key (`dir` < `family`). Group links:
(0,2) 1, (0,9) 1, (1,2) 1, (2,3) 1, (2,6) 1, (2,7) 1, (2,8) 2, (2,9) 2 (source → end,
end → index), (3,7) 1, (3,9) 1, (4,5) 1 (a → b now crosses groups), (7,8) 1. Total 14, plus 2
inside groups (item-02, item-03). There are no ungrouped documents, because the list ends with
`dir`.

### `exclude-ne`: `exclude = [{ field = "status", ne = "active" }]`

Shown: only `status: active`, which is index, Zoo/keeper and zeta/source. Hidden: **49**,
`by status != active: 49` (every note, the untyped document and the guides without `active`:
`ne` holds when the field is missing). Groups: (top level) [index] top null; Zoo [keeper] top
guide-zoo-keeper (1); zeta [source] top null. Links: 1 (index → keeper, see-also). Group links:
((top level), Zoo) 1.

### `list-field`: `exclude = [{ field = "tags", eq = "core" }, { field = "status", eq = "retired" }]`

`tags` contains `core`: zeta/source (`[ops, core]`, not the first item), Ärger/target (`[core]`)
and 日本/end (`[core]`), so 3. `status = retired`: Ärger/target, so 1. Hidden: **3**. Ärger/target
matches both selectors but counts once in `documents` and once in each `by` entry. Zoo/keeper
(`[ops]`) is not excluded. The groups `zeta` and `日本` vanish. 6 groups: (no family) [one, two]
null; (top level) [alone, index, untyped] guide-index (3: one, handbook, untyped); Zoo [keeper]
guide-zoo-keeper (1); isolated [a, b] guide-isolated-b; long [40] note-item-01; Ärger [heading]
note-aerger-heading (2). Links removed (7): two → end, keeper → end, source → target ×2,
source → end, heading → target, end → index. 9 links remain. Group links: ((no family),
(top level)) 1, ((top level), Zoo) 1, ((top level), long) 1, ((top level), Ärger) 1, (Zoo, Ärger)
1. Total 5, plus 4 inside groups.

### `hide-ref-types`: `hide_ref_types = ["see-also"]`

All 52 documents and 8 folder groups. `hidden.ref_types = ["see-also"]`. The 7 `see-also` links
are removed, leaving 9 links (6 `requires`, 3 `uses-term`). Incoming changes: index 2 (one,
handbook), keeper 0, heading 0, item-01 0, target 2, end 3, b 1. Tops: (top level) guide-index;
Zoo **null**; isolated guide-isolated-b; long **null**; Ärger guide-aerger-target (no tie any
more); 日本 note-end; (no family) and zeta null. Group links: (0,1) 1, (0,7) 1, (1,4) 1, (2,7) 1,
(5,6) 2, (5,7) 1. Total 7, plus 2 inside groups (a → b, heading → target). Removed: (1,2), (1,6),
(1,7), (2,6).

### `all-excluded`: `exclude = [{ field = "status", ne = "archived" }]`

No document has `status: archived`, which is a declared enum value, so the selector is valid. The
selector matches all 52 documents. Hidden: 52, `by status != archived: 52`. Groups, docs, links
and group links are empty (the empty view).

## Variant validity (contracts/config.md, checked by hand)

`family`, `status` and `tags` are declared (by `guide`; `tags` also by `note`). `family` is a
`string` everywhere it is declared, so it can be grouped by. `status` is enum-only, and `active`,
`retired` and `archived` are among its values. `tags` is a list, which is allowed in `exclude`.
`see-also` is a reference type. No list has duplicates. `type` and `dir` are keywords.

## Cross-check

The hand tables were compared with an independent script. The script reads
`plumb --format json graph` (52 file nodes, 18 edges) and applies the rules above. All 8
expectations matched.
