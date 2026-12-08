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

`UnresolvedPath` gains `matches` (omitted when empty). The suffix rule compares the decoded written
path, normalised as a reading is (`normalize_segments`: `.` dropped, an inner `..` resolved, a `..`
with nothing before it dropped; spec FR-010), with the corpus paths by whole components, the
mentioning file excluded from the suffix matches only. `hint` is the single suffix match when
exactly one file matches; otherwise (none, 2 or 3, more than 3) it is 0.1.8's edit-distance hint or
`null` (research R2). With 2 or 3 matches `matches` lists them, sorted by path, in addition to
`hint`: both may be set (below, `Eis.md` has the edit-distance hint `a/Eis.md` and two matches). The
same objects appear in `plumb mentions` (every mode), MCP `mentions`, and wherever 008's
`UnresolvedPath` is embedded. Schema: `schemas/mentions.schema.json`, regenerated (additive).

```json
"unresolved_paths": [
  {"path": "notes/index.md", "line": 7, "column": 3, "source": "note-index",
   "text": "Eis.md", "status": "open", "hint": "a/Eis.md",
   "matches": ["a/Eis.md", "b/Eis.md"],
   "notlink_command": "plumb notlink note-index path: --text Eis.md --reason '<why>'"},
  {"path": "notes/index.md", "line": 9, "column": 3, "source": "note-index",
   "text": "concepts/Glas.md", "status": "open", "hint": "docs/concepts/Glas.md",
   "notlink_command": "plumb notlink note-index path: --text concepts/Glas.md --reason '<why>'"}
]
```

Under `unresolved_paths = "finding"` (strict mode, FR-011) the finding `path.unresolved` takes
the path's `hint` as its `suggestion`, always: the single suffix match, otherwise 0.1.8's
edit-distance hint or none (also when `matches` is set), so no 0.1.8 suggestion is dropped.
`matches` stay advisory and never enter the finding; which findings exist, statuses and exit
codes are unchanged.

## `mentions`: common terms and quiet terms (US3, FR-020–FR-024)

`result.common_terms` (omitted when empty), per data-model.md `CommonTerm`, sorted by `documents`
descending, then `term` (the declared spelling: the spelling of the term's first declaration in
(path, line) order, the order `term.duplicate` uses; spec FR-021, row T23);
`result.config.quiet_terms` (omitted when empty), the setting as written. D (`documents`), N
(`scanned`) and M (`mentions`) are corpus-wide in every mode; a narrowed or `--touched` run lists
only the common terms with an open (`unlinked`) mention in its scope. The text output's "in D of N
documents (M mentions)" is these members.

```json
"common_terms": [
  {"term": "Ledger", "defined_in": "def-ledger", "documents": 4, "scanned": 9, "mentions": 11}
],
"config": {"addresses": "see-also", "terms": "uses-term", "names": [], "quiet_terms": ["Batch"]}
```

A quiet term's occurrences are no mentions: they are in no list and no count of any command.
This holds for the terms the scanner indexes (every declaration of the normalized term in
exactly one file, whose document has a usable, unambiguous ID); an entry whose term the index
drops changes nothing, as in 0.1.8 (spec FR-024, row T22).

## `validate` and `check`: `quiet-term.unknown` (US3, FR-024, research R5)

A new rule code in the findings enum (`schemas/validate.schema.json`, `check.schema.json`
regenerated, additive): error at `plumb.toml` on the line of the `quiet_terms` key (009's
spanned parse, research R5), value the entry as written, suggestion the
closest declared term in its declared spelling (as `common_terms[].term`, row T23), fix naming
the schema's terms field (`[terms] field`) filled in. Exit code 1 as for every error finding.
