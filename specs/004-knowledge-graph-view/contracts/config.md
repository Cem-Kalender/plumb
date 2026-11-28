# Contract: the `[view]` table in `plumb.toml`

Delta to [001's schema-toml contract](../../001-plumb-consistency-cli/contracts/schema-toml.md):
one new optional top-level table. It is parsed and validated with the rest of the schema
(Principle II): every error is a schema error (exit 3) for **every** command, reported with
`kind: "schema"`, `key`, `code` and a message (and a suggestion where one exists, as other schema
errors). Requirement IDs refer to [spec.md](../spec.md) (FR-010–FR-014, FR-026).

## Keys

```toml
[view]
title = "Control catalogue"                          # optional; default "Knowledge graph"
group_by = ["family", "dir"]                         # optional; string or list; default "dir"
exclude = [{ field = "status", eq = "withdrawn" }]   # optional; default []
hide_ref_types = ["related"]                         # optional; default []
```

| Key | TOML type | Meaning and rules |
|-----|-----------|-------------------|
| `title` | string | Shown in the page's `<title>` and header and in the report. Must be non-empty after trimming whitespace. |
| `group_by` | string or array of strings | Grouping keys tried in order; the first that applies to a document groups it (FR-010). Each entry is `dir` (the file's folder), `type` (the declared document type) or the name of a frontmatter field declared by at least one document type. The list must be non-empty and free of duplicates. A field that any document type declares with the `string-list` kind is an error (clarification Q2). `dir` and `type` are keywords: a field called `dir` cannot be a grouping key (`type` is reserved in frontmatter anyway). |
| `exclude` | array of inline tables | Each entry has exactly the keys `field` and one of `eq` / `ne`, all strings. `field` must be declared by at least one document type. Matching is 003's field condition (003/FR-015): `eq` holds when the document's value equals the value (a list field: contains it); a missing field never satisfies `eq` and always satisfies `ne`. When every document type that declares the field declares it as an enum, the value must be one of the union of their values. A document is excluded when **any** entry holds (FR-013). |
| `hide_ref_types` | array of strings | Reference type names of the schema; no duplicates. Their references are removed from the view entirely (clarification Q3). |

Applying a key:

- **Applies** (FR-010): `dir` always; `type` when the document has a declared document type; a
  field when the document's frontmatter value for it is a string that is not empty after trimming
  whitespace (an empty or whitespace-only value does not apply; lead ruling, US5); the group is
  named by the value as written.
- **`(no <key>)` group** (FR-011): when no key applies (possible only when the list does not end
  with `dir`), the document goes to the group named `(no <last key>)`, e.g. `(no family)`,
  `(no type)`.
- **Group identity**: `(key, value)`. A folder literally named `(no family)` and the explicit group
  are different groups; so are the folder `rules` and a field value `rules`.

## Errors

| Code | Key (example) | When | Suggestion |
|------|---------------|------|------------|
| `unknown-key` | `view.colour` | A key other than the four above, or an `exclude` entry key other than `field`/`eq`/`ne`. | closest allowed key |
| `invalid-value` | `view.group_by` | Wrong TOML type; empty `title`; empty `group_by` list; an `exclude` entry with neither or both of `eq` and `ne`, or without `field`. | — |
| `unknown-field` | `view.group_by[0]`, `view.exclude[1].field` | A field no document type declares. | closest declared field |
| `list-field` | `view.group_by[0]` | A `group_by` field declared with a list kind by some document type. | — |
| `unknown-value` | `view.exclude[0].eq` | A value outside the declared values of an enum-only field. | closest declared value |
| `unknown-ref-type` | `view.hide_ref_types[0]` | Not a reference type of the schema. | closest reference type |
| `duplicate` | `view.group_by[2]` | A repeated `group_by` key or `hide_ref_types` entry. | — |

Messages follow the existing style, e.g.
`` `view.group_by[0]`: field `famly` is not declared for any doc type (did you mean `family`?) ``.
Errors are sorted with the other schema errors (by key, then code).

## Guidance (FR-038)

`plumb guide` (and therefore the plugin's skill) gains one fixed paragraph, independent of the
schema's values:

> **Seeing the whole knowledge base.** `plumb view` writes one self-contained HTML file
> (`plumb-view.html`, or `--out <path>`) that shows the knowledge base as a graph for the human
> owner: groups (folders by default) zoomed out, documents and their declared references zoomed in.
> It is for people, not for you: use `plumb graph --format json`, `requirements`, `impact` and
> `coverage` for questions. Grouping, hidden documents and hidden reference types are set in the
> optional `[view]` table of `plumb.toml` (`title`, `group_by`, `exclude`, `hide_ref_types`);
> never infer categories yourself — if the owner wants a grouping the schema does not have, propose
> a field.

The paragraph is golden-tested; `guide --check` and `plugin --check` cover it.
