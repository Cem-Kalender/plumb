# Data Model: `plumb view` (004)

Additions to the data models of 001–003. All types below live in `plumb-core` (IO-free) unless
marked CLI. Output types derive `Serialize` and, with the `json-schema` feature, `JsonSchema`;
field order below is the serialized order.

## Schema addition

### ViewConfig (`[view]`, contracts/config.md)

| Field | Type | Rule |
|-------|------|------|
| `title` | `String` | Non-empty after trimming; default `Knowledge graph`. |
| `group_by` | `Vec<GroupKey>` | Non-empty, no duplicates; default `[Dir]`. A string in TOML is a one-element list. |
| `exclude` | `Vec<ExcludeSelector>` | Default empty. |
| `hide_ref_types` | `Vec<String>` | Reference types of the schema, sorted, no duplicates; default empty. |
| `configured` | `bool` | Whether a `[view]` table was present (reported, not serialized into the page). |

`GroupKey` = `Dir` | `Type` | `Field(String)`. In TOML: `"dir"`, `"type"` or a field name. A field
named `dir` cannot be grouped by (the keyword wins; documented in contracts/config.md).

`ExcludeSelector` = `{ field: String, op: Op, value: String }` (003 `coverage::Op`: `Eq` | `Ne`).

Schema errors (exit 3, `key` = `view.<key>[<index>]`, `code`): `unknown-key`, `invalid-value`
(wrong TOML type, empty title, empty list, entry without exactly one of `eq`/`ne`),
`unknown-field` (with suggestion), `list-field` (a `group_by` field declared with a list kind by
some document type), `unknown-value` (an `eq`/`ne` value outside an enum field's values, with
suggestion), `unknown-ref-type` (with suggestion), `duplicate` (repeated `group_by` key or
`hide_ref_types` entry).

## View data (core)

### ViewInput

| Field | Type | Notes |
|-------|------|-------|
| `text` | `bool` | `false` with `--no-text`. |

### View (the result of `view::build(corpus, &ViewInput) -> View`)

| Field | Type | Notes |
|-------|------|-------|
| `data` | `ViewData` | Embedded in the page (internal, not a contract; FR-037). |
| `report` | `ViewReport` | Without `path`/`bytes`, which the CLI fills in. |
| `errors` | `Vec<InputError>` | Input errors carried from loading (exit 5). |
| `complete` | `bool` | `false` when findings or input errors kept items out. |

### ViewData (serialized into the data block; field order fixed)

| Field | Type | Notes |
|-------|------|-------|
| `v` | `u32` | Internal layout version of the block (1). |
| `title` | `String` | `ViewConfig.title`. |
| `grouping` | `Vec<String>` | Keys as configured (`dir`, `type`, field names). |
| `text` | `bool` | Whether bodies are included. |
| `hidden` | `Hidden` | `{ documents: n, by: [{ field, op, value, documents }], ref_types: [String] }`. |
| `not_shown` | `NotShown` | `{ documents: n, references: n }` (FR-031; zeros when complete). |
| `unread` | `u32` | Corpus inputs that could not be read (input errors); the page's "some files could not be read" line (added in US1). |
| `groups` | `Vec<ViewGroup>` | Sorted (R7). |
| `docs` | `Vec<ViewDoc>` | Sorted by path. |
| `links` | `Vec<ViewLink>` | Sorted by (source index, target index, type). |
| `group_links` | `Vec<[u32; 3]>` | `[group a, group b, weight]`, a < b, sorted. |

### ViewGroup

| Field | Type | Notes |
|-------|------|-------|
| `key` | `String` | The grouping key that formed it (`dir`, `type` or the field). |
| `name` | `String` | Display name: folder path, type, field value, `(top level)` or `(no <key>)`. Identity is (key, value): the root folder is (`dir`, empty), shown as `(top level)`, so a real folder named `(top level)` is another group (sorted after it: groups with equal name and key are ordered by value). |
| `explicit` | `bool` | `true` for a `(no <key>)` group. |
| `x`, `y`, `r` | `f64` | `x`, `y` rounded to 0.1, `r` rounded up to 0.1, after adding 0.5 of slack, so containment holds with the rounded member values (R4). |
| `members` | `Vec<u32>` | Document indices, sorted by path. |
| `top` | `Option<u32>` | Member with the highest incoming count, ties by ID; `None` when all are 0. |

### ViewDoc

| Field | Type | Notes |
|-------|------|-------|
| `id` | `String` | Document ID. |
| `label` | `String` | FR-009. |
| `type` | `Option<String>` | Declared type or `null`. |
| `path` | `String` | Corpus-relative. |
| `group` | `u32` | Group index. |
| `incoming` | `u32` | Distinct other documents linking to it (FR-008). |
| `x`, `y`, `r` | `f64` | Rounded to 0.1; `r = 2 + 1.4 · sqrt(incoming)` (prototype). |
| `fields` | `Vec<(String, FieldValue)>` | Declared fields in field-name order (export `fields`), `title` included. |
| `body` | `Option<Vec<Block>>` | `None` with `--no-text`. |

### ViewLink

| Field | Type | Notes |
|-------|------|-------|
| `s`, `t` | `u32` | Source and target document indices. |
| `type` | `String` | Reference type. |
| `hard` | `bool` | Class of the type. |

### Block / Inline (R6)

`Block` = `Heading { level: 2..=4, inlines }` | `Para { inlines }` |
`List { ordered: bool, start: Option<u64>, items: Vec<Vec<Block>> }` | `Pre { text }`
(`start`: the number of an ordered list's first item as written, `None` for an unordered list;
serialized as a third element `["ol", items, start]` only when it is not 1; the page sets the
`ol`'s `start`).
`Inline` = `Text(String)` | `Em(Vec<Inline>)` | `Strong(Vec<Inline>)` | `Code(String)` |
`Break`. Serialized compactly as arrays, e.g. `["p", [["t","Pay within "],["strong",[["t","30 days"]]]]]`.

## Report (CLI output, contracts/output-json.md)

### ViewReport

| Field | Type | Notes |
|-------|------|-------|
| `written` | `bool` | `false` when the write failed or was refused. |
| `path` | `String` | Relative to the corpus root (`..` segments allowed), as `guide`. |
| `bytes` | `u64` | Size of the written file; 0 when not written. |
| `title` | `String` | |
| `documents` | `u32` | Shown documents. |
| `links` | `u32` | Shown links. |
| `groups` | `u32` | |
| `grouping` | `Vec<String>` | Keys as resolved (default `["dir"]`). |
| `text` | `bool` | |
| `excluded` | `Excluded` | `{ documents: n, by: [{ field, op: "=" \| "!=", value, documents }] }`; `by` in configuration order; a document matching several selectors counts once in `documents` and in each matching `by` entry. |
| `hidden_ref_types` | `Vec<String>` | |
| `ungrouped` | `Vec<UngroupedEntry>` | `{ key, group, documents }` for every `(no <key>)` group. |
| `not_shown` | `NotShown` | Documents and references kept out by findings or input errors. |
| `findings` | `Vec<Finding>` | The export's findings (001 `Finding`), sorted as 001. |

### Validation rules and state

- A document is in exactly one group; groups are never empty.
- Every link's ends are shown documents; no link has `s == t`.
- `incoming[i] == |{ s : (s, i, _) ∈ links }|`.
- `group_links` weights sum to the number of links whose ends lie in different groups.
- Layout invariants (FR-017): finite coordinates; for groups `a ≠ b`,
  `dist(a, b) ≥ r_a + r_b` (after rounding, checked with the rounded values); for every member
  `m` of `g`, `dist(m, g) + r_m ≤ r_g`.
- No state transitions: the view is regenerated from scratch each run (no stored layout, lead
  decision 20).
