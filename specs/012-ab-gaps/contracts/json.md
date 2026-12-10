# JSON contract: 0.1.10 additions (format 1, additive)

Schemas regenerated: `anchor`, `mentions`, `validate`, `check`, `impact`, `requirements`,
`graph`, `notlink`, `adopt`, `link`/`new`/`rename-id` (refusal rule enum), `guide`, `related`,
`sections`, `review` lines (docs only; the review file is JSON lines).

## `anchor`

Row D19 (D15 with `--dry-run`), the run of contracts/cli.md's text example; elements shortened
with `"..."`, line numbers as pinned by T008's fixture. State after US2: `title_name` is FR-013's
(T021); at US1 the result has every other member shown and no `title_name`.

```json
{
  "address": "note-ferry#crossing",
  "path": "notes/ferry.md",
  "line": 11,
  "created": false,
  "already_anchored": false,
  "dry_run": true,
  "mention_changes": {
    "added": [
      { "list": "entries", "element": { "path": "notes/quay.md", "line": 7, "column": 12,
        "source": "note-quay", "target": "note-ferry#crossing", "kind": "name",
        "text": "Crossing", "status": "unlinked", "...": "as plumb mentions" } },
      { "list": "entries", "element": { "path": "notes/quay.md", "line": 8, "column": 5,
        "source": "note-quay", "target": "note-ferry#crossing", "kind": "name",
        "text": "Crossing", "status": "unlinked", "...": "as plumb mentions" } }
    ],
    "removed": [],
    "changed": [
      { "list": "entries",
        "before": { "path": "notes/ferry.md", "line": 13, "source": "note-ferry", "...": "" },
        "after":  { "path": "notes/ferry.md", "line": 13, "source": "note-ferry#crossing", "...": "" } },
      "... three more pairs: B2 (entries), B9 (undefined), old.md (unresolved_paths)"
    ],
    "counts": { "added": { "unlinked": 2, "linked": 0, "marked": 0, "dismissed": 0, "other": 0 },
                "removed": 0, "changed": 4, "moved": 4 }
  },
  "title_name": { "title": "Crossing", "carries_name": true, "headings": 1,
                  "documents": 1, "scanned": 4, "common": false }
}
```

`changed` holds the pairs of one list at one place (spec FR-004) that differ in any member;
`counts.moved` the changed pairs whose only differing members are `source` (the mentioning item)
and the commands built from it (`link_command`, `notlink_command`); a pair that also differs in
any other member (`target`, `status`, `hint`, …) is changed but not moved (row D22's two `B3`
pairs differ in `hint`: `changed` 2, `moved` 0); a member absent from both counts as equal. In
the example the four pairs under `## Crossing` differ only in `source` (`note-ferry` →
`note-ferry#crossing`) and its commands: `changed` 4, `moved` 4. `list` is never `common_terms`
or `common_names`: the report
leaves out those corpus-wide aggregates (spec FR-004). A malformed `plumb.notlinks` line:
`notlinks_problems` lists it and the envelope's `complete` is `false`, exit unchanged.
`already_anchored` always present: `true` when the heading already had its anchor (nothing
written, dry run or not), `false` for a new anchor and on refusal (spec FR-006, review
012-us1-1). `dry_run` omitted when false; `mention_changes` absent on refusal; `title_name` absent unless
`{ headings = true }` and a new anchor (created or dry run); `title_name.quiet_names` (when
`common`): the setting the text prints, the entries in force then the title (row H19:
`["Layout"]`, with `quiet_names = ["Harbour"]` set: `["Harbour", "Layout"]`);
`notlinks_problems` omitted when empty.

## `mentions`

- `common_names`: `[{ name, field, names, documents, scanned, mentions }]`, omitted when empty.
- `local_keys`: `[{ path, document, key, line, numberings, occurrences }]`, omitted when empty.
- `config.quiet_names`: `[string]`, omitted when empty.
- `unused_markers[].reason`: adds `not-a-candidate`; `unused_markers[].paths`:
  `[{ text, candidates: [path] }]`, omitted when empty. Without `--all`, `unused_markers` holds the
  `not-a-candidate` markers only.
- `entries[].generated`: `true`, omitted when false. With it, `entries[].link_command` and
  `entries[].marker` are omitted (spec FR-045, amended after the whole-PR review);
  `notlink_command` stays. Both members are optional in the schema now (`mentions`, `impact`,
  `requirements`, `anchor`'s `mention_changes` elements).
- `entries[].other_candidates`: `[{ path, address }]`, sorted by `path`, omitted when empty: on a
  path mention resolved by the ranking without a selecting marker, the other candidates its
  readings name (spec FR-030). Advisory only.

## Review line

`generated: true` (omitted when false), then `suggested_type: null`; `other_candidates: [{ path, address }]` (the union over
the line's locations, sorted by `path`, omitted when empty). `--apply` refusal:
`review.link-refused` with `rule` `generated.file`.

## `validate`, `check`

Rule codes `quiet-name.unknown`, `generated.marker`, `generated.unknown`, `ref.superseded`
(`RuleCode` enum also holds the refusal-only `generated.file`).

## `impact`, `requirements`

`superseded_by: [address]` on the result (the target) and on each entry; omitted when empty.
The same member is on every `RequirementEntry` wherever one appears: the `requirements` lists of
the stale entries of `stale`, `status`, `check` and `lock` (their schemas were regenerated).

## `graph`

`nodes[].superseded_by: [address]`, omitted when empty.

## `adopt`

`skipped[].reason`: adds `generated`.

## `guide`

`refused`: the `edit::Refusal` shape (`rule` `generated.file`, `path` and `value` the target,
`message`, `fix`), present only when the write is refused (exit 1, nothing written); `path` and
`check` as before.

## `related`, `sections`

Segment `generated: true` (`plumb_related::rank::Candidate.generated`, omitted when false); for
it there is no `anchor_command` member (`None`) and `anchor_name_required` is absent (false),
whatever the heading's derived name, and the text output of `plumb related` prints no `anchor:`
line for it (spec FR-045; `plumb sections` text prints no `anchor:` line for any segment).
