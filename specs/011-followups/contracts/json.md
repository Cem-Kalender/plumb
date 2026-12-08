# JSON contract: 011 changes (format 1, additive)

## `related` and `related --all` (US1, FR-001–FR-003)

`excluded` gains `mentioned` (always present): the entries with evidence that an `unlinked` or
`marked` mention kept out of the list, counted after `linked` and `notlinked` (an entry counts
once, in the first that applies). `--all` sums the single-subject counts, as for the other two.

```json
"excluded": {"linked": 3, "notlinked": 1, "mentioned": 2}
```

`families.mention` stays in `schemas/related.schema.json` as an optional member and is never
produced since 0.1.9: a pair with an `unlinked` or `marked` mention is excluded, a `dismissed`
mention is no evidence, and a `linked` mention's pair was already excluded as linked. The fused
score is Σ 1/(60 + rank) over `lexical`, `vocabulary`, `neighbourhood` and `schema`.

Text output: the footer reads
`excluded: <n> linked, <n> not related, <n> mentioned   omitted: <n>`.
