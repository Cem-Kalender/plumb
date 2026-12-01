# Contract: `plumb.toml` and findings additions (009)

This is a delta to [001 schema-toml.md](../../001-plumb-consistency-cli/contracts/schema-toml.md)
and [001 findings.md](../../001-plumb-consistency-cli/contracts/findings.md). The rules are in
spec FR-007.

## Key `draft`

- **Where**: `[corpus]`, `[doc_types.<t>]`, `[doc_types.<t>.fields.<f>]` and `[ref_types.<r>]`.
- **Type**: a string that is not empty after trimming. Otherwise it is a schema error with code
  `invalid-value` at key `<table>.draft`, exit 3.
- **Who reads it**: `validate` only. Every other derived component ignores it, including the
  guide, scaffolding and the graph.

## Finding `schema.draft`

| Field | Value |
|-------|-------|
| path | `plumb.toml` |
| line | the line of the `draft` key |
| rule | `schema.draft` |
| value | the dotted table key, for example `doc_types.decisions` |
| message | the question |
| fix | `decide, edit the table, then delete its draft line` |

The finding can be escalated like any other finding (spec FR-007).
