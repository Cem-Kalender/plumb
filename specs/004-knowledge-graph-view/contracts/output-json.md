# Contract: JSON output of `plumb view`

Delta to [001's output-json contract](../../001-plumb-consistency-cli/contracts/output-json.md):
one new command result, `plumb_format: 1`, additive. The JSON Schema is generated from the Rust
types (schemars) into `schemas/view.schema.json` and checked by the existing schema test; its
expected shape is [view.schema.json](view.schema.json) (the generated file must accept and reject
the same documents; descriptions may differ). Types: [data-model.md](../data-model.md)
`ViewReport`.

The view file's embedded data block is **not** part of this contract (FR-037).

## Result

| Command | Schema file | `result` |
|---------|-------------|----------|
| `view` | `schemas/view.schema.json` | `ViewReport`: `{ "written", "path", "bytes", "title", "documents", "links", "groups", "grouping", "text", "excluded": { "documents", "by": [{ "field", "op", "value", "documents" }] }, "hidden_ref_types", "ungrouped": [{ "key", "group", "documents" }], "not_shown": { "documents", "references" }, "findings": [Finding] }` |

- `complete` is `false` exactly when `not_shown.documents + not_shown.references > 0` or `errors`
  holds input errors (a file that cannot be read, or a refused or failed write). Findings that
  hide nothing leave it `true`; the exit code is still 1 (contracts/cli.md).
- `not_shown.documents`: corpus files that are not documents of the graph (no usable,
  unambiguous ID: `frontmatter.missing`, `frontmatter.malformed`, `frontmatter.unsupported`,
  `id.missing`, `id.format`, `id.duplicate`); files that could not be read are input errors, not
  counted here. `not_shown.references`: the declared references of the **shown** documents
  that a finding keeps out of the graph — every reference that is not an edge (the `ref.*`
  findings: unknown, ambiguous, deleted or malformed target, unknown anchor or type, self
  reference), the references under a heading without a usable anchor (`anchor.required`,
  `anchor.format`) and the reference declarations the parser ignores (`marker.misplaced`,
  `marker.level1`, a reference marker malformed only in layout, frontmatter `refs` entries of
  the wrong shape or under a duplicate key). A document that is not shown counts once in
  `documents`; its references are not counted.
- `findings`: the findings that keep items out of the graph (as `graph`'s `findings`), sorted by
  (`path`, `line`, `rule`, `value`).
- `excluded.by` follows the order of `[view] exclude`; `op` is `=` or `!=`.
- `ungrouped` sorted by `key`.
- Write refused or failed: `written: false`, `bytes: 0`, counts still filled, and one `errors`
  entry (`kind: "input"`, `code` from [cli.md](cli.md)).
- Schema errors (exit 3): the envelope with `result: null` as every command, `errors` with
  `kind: "schema"`, `key` (`view.group_by[1]`), `code`, `message` ([config.md](config.md)).

## Example (invoicing fixture, no configuration)

Numbers are the independent cross-check of quickstart.md; the golden is written by hand in task
T019.

```json
{
  "plumb_format": 1,
  "command": "view",
  "complete": true,
  "result": {
    "written": true,
    "path": "plumb-view.html",
    "bytes": 0,
    "title": "Knowledge graph",
    "documents": 20,
    "links": 38,
    "groups": 4,
    "grouping": ["dir"],
    "text": true,
    "excluded": { "documents": 0, "by": [] },
    "hidden_ref_types": [],
    "ungrouped": [],
    "not_shown": { "documents": 0, "references": 0 },
    "findings": []
  },
  "errors": []
}
```

(`bytes` is the real size of the file; the golden test reads it from the written file and checks
equality rather than hard-coding it.)
