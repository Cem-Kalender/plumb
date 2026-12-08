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

## `mentions`: unresolved paths (US2, FR-010–FR-012)

`UnresolvedPath` gains `matches` (omitted when empty). `hint` is the single suffix match when
there is exactly one; with 2 or 3 matches `hint` is `null` and `matches` lists them, sorted by
path; with none or more than 3, `hint` is 0.1.8's edit-distance hint or `null` (research R2).
The same objects appear in `plumb mentions` (every mode), MCP `mentions`, and wherever 008's
`UnresolvedPath` is embedded. Schema: `schemas/mentions.schema.json`, regenerated (additive).

```json
"unresolved_paths": [
  {"path": "notes/index.md", "line": 7, "column": 3, "source": "note-index",
   "text": "Eis.md", "status": "open", "hint": null,
   "matches": ["a/Eis.md", "b/Eis.md"],
   "notlink_command": "plumb notlink note-index path: --text Eis.md --reason '<why>'"},
  {"path": "notes/index.md", "line": 9, "column": 3, "source": "note-index",
   "text": "concepts/Glas.md", "status": "open", "hint": "docs/concepts/Glas.md",
   "notlink_command": "plumb notlink note-index path: --text concepts/Glas.md --reason '<why>'"}
]
```

Under `unresolved_paths = "finding"` the finding `path.unresolved` takes its `suggestion` from
`hint` as in 0.1.8 (so none when `matches` is set); nothing else about the finding changes.

## `mentions`: common terms and quiet terms (US3, FR-020–FR-024)

`result.common_terms` (omitted when empty), per data-model.md `CommonTerm`, sorted by
`documents` descending, then `term`; `result.config.quiet_terms` (omitted when empty), the
setting as written. D (`documents`) and M (`mentions`) are corpus-wide in every mode; a narrowed
or `--touched` run lists only the common terms with an open mention in its scope.

```json
"common_terms": [
  {"term": "Ledger", "defined_in": "def-ledger", "documents": 4, "mentions": 11}
],
"config": {"addresses": "see-also", "terms": "uses-term", "names": [], "quiet_terms": ["Batch"]}
```

A quiet term's occurrences are no mentions: they are in no list and no count of any command.

## `validate` and `check`: `quiet-term.unknown` (US3, FR-024, research R5)

A new rule code in the findings enum (`schemas/validate.schema.json`, `check.schema.json`
regenerated, additive): error at `plumb.toml` line 1, value the entry as written, suggestion the
closest declared term. Exit code 1 as for every error finding.
