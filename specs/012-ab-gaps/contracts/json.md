# JSON contract: 0.1.10 additions (format 1, additive)

Schemas regenerated: `anchor`, `mentions`, `validate`, `check`, `impact`, `requirements`,
`graph`, `notlink`, `adopt`, `link`/`new`/`rename-id` (refusal rule enum), `guide`, `related`,
`sections`, `review` lines (docs only; the review file is JSON lines).

## `anchor`

```json
{
  "address": "note-ferry#crossing",
  "path": "notes/ferry.md",
  "line": 9,
  "created": false,
  "dry_run": true,
  "mention_changes": {
    "added": [
      { "list": "entries", "element": { "path": "notes/quay.md", "line": 7, "column": 12,
        "source": "note-quay", "target": "note-ferry#crossing", "kind": "name",
        "text": "Crossing", "status": "unlinked", "...": "as plumb mentions" } }
    ],
    "removed": [],
    "changed": [
      { "list": "entries",
        "before": { "path": "notes/ferry.md", "line": 12, "source": "note-ferry", "...": "" },
        "after":  { "path": "notes/ferry.md", "line": 12, "source": "note-ferry#crossing", "...": "" } }
    ],
    "counts": { "added": { "unlinked": 1, "linked": 0, "marked": 0, "dismissed": 0, "other": 0 },
                "removed": 0, "changed": 1, "moved": 1 }
  },
  "title_name": { "title": "Crossing", "carries_name": true, "headings": 1,
                  "documents": 1, "scanned": 9, "common": false }
}
```

`changed` holds the pairs of one list at one place (spec FR-004) that differ in any member;
`counts.moved` the changed pairs whose `target`, `kind`, `text` and `status` are equal.
`dry_run` omitted when false; `mention_changes` absent on refusal; `title_name` absent unless
`{ headings = true }` and a new anchor (created or dry run); `notlinks_problems` omitted when
empty.

## `mentions`

- `common_names`: `[{ name, field, names, documents, scanned, mentions }]`, omitted when empty.
- `local_keys`: `[{ path, document, key, line, numberings, occurrences }]`, omitted when empty.
- `config.quiet_names`: `[string]`, omitted when empty.
- `unused_markers[].reason`: adds `not-a-candidate`; `unused_markers[].paths`:
  `[{ text, candidates: [path] }]`, omitted when empty. Without `--all`, `unused_markers` holds the
  `not-a-candidate` markers only.
- `entries[].generated`: `true`, omitted when false.
- `entries[].other_candidates`: `[{ path, address }]`, sorted by `path`, omitted when empty: on a
  path mention resolved by the ranking without a selecting marker, the other candidates its
  readings name (spec FR-030). Advisory only.

## Review line

`generated: true` (omitted when false); `other_candidates: [{ path, address }]` (the union over
the line's locations, sorted by `path`, omitted when empty). `--apply` refusal:
`review.link-refused` with `rule` `generated.file`.

## `validate`, `check`

Rule codes `quiet-name.unknown`, `generated.marker`, `generated.unknown`, `ref.superseded`
(`RuleCode` enum also holds the refusal-only `generated.file`).

## `impact`, `requirements`

`superseded_by: [address]` on the result (the target) and on each entry; omitted when empty.

## `graph`

`nodes[].superseded_by: [address]`, omitted when empty.

## `adopt`

`skipped[].reason`: adds `generated`.

## `guide`

`refused`: the `edit::Refusal` shape (`rule` `generated.file`, `path` and `value` the target,
`message`, `fix`), present only when the write is refused (exit 1, nothing written); `path` and
`check` as before.

## `related`, `sections`

Segment `generated: true` (omitted when false); `anchor_command` `null` for it.
