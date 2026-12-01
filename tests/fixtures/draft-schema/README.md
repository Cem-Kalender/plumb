# Synthetic draft-entry fixture (009)

`base/` is a decided schema (the example schema) with a clean two-file corpus. `drafts/plumb.toml`
is the same schema with four `draft` entries (in `[corpus]`, `[doc_types.rule]`,
`[doc_types.rule.fields.title]` and `[ref_types.see-also]`); the tests copy `base/` and put it in
place, for the `schema.draft` finding and the `decide-schema` next step. Every name is invented.
