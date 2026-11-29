# Contract: `plumb.notlinks` and review files

Covers FR-020–FR-026, FR-035, FR-040–FR-045. Style and rules follow `plumb.acks`
([001 lock-format](../../001-plumb-consistency-cli/contracts/lock-format.md)); everything not stated
here is as for `plumb.acks`.

## `plumb.notlinks`

Location: the corpus root, next to `plumb.acks`. A record for an undefined citation only
dismisses it in advisory numberings. **Undefined** citations of a numbering with `undefined =
"finding"` cannot be dismissed (its `key` mentions are reviewed, linked and dismissed like any
mention): `notlink` refuses them (`notlink.strict-numbering`), `--review` writes no line for
them, `--apply` refuses them (`review.strict-numbering`), and an existing record for one (written
before the numbering became strict) is never applied and is listed as unused. Absent file = no
records. Written only by
`plumb notlink`, `plumb notlink --prune`, `plumb notlink --normalize`, `plumb mentions --apply`
and `plumb rename-id`; every write produces the canonical form.

```jsonl
{"plumb_notlinks":1}
{"from":"agent-claude#layout","to":"glossary","text":"Glossary","reason":"the heading word, not the document"}
{"from":"policies-retention#scope","to":"adr:ADR-100","text":"ADR-100","reason":"reserved number, decided next quarter"}
```

| Key (in this order) | Meaning |
|---------------------|---------|
| `from` | The mentioning item's address (file, section or entry address). |
| `to` | The mentioned item's address; for an undefined citation, `<numbering>:<key>` (`:` never occurs in an address, so the two forms cannot be confused). |
| `text` | The matched text as written (a JSON string). For a `path` mention, the path as written; for a `term` or case-`ignore` name, the text as written, not normalized. |
| `reason` | Non-empty JSON string; newlines escaped (one record per line). |

- **Key**: (`from`, `to`, `text`). Sort: by key, byte order of each component. Header first, once.
- **Applies** (FR-023): while at least one current unlinked mention, or open undefined citation
  of an advisory numbering, has the key (that mention or citation is then shown as dismissed).
  Matching compares `text` byte-exactly with the occurrence as written. No fingerprint is stored.
- **Unused**: nothing it could apply to (the text was removed, a reference or mention marker now
  covers it, the key became defined, an address no longer exists, or the citation belongs to a
  numbering with `undefined = "finding"`). Listed by `plumb mentions --all`
  (`unused_notlinks`), removed by `plumb notlink --prune`. Never a finding.
- Recommended `.gitattributes`: `plumb.notlinks merge=union` (setup docs add the line).

Readers and writers (spec FR-025): the mention-state readers `plumb mentions` (all modes),
`plumb notlink`, `plumb status` and the MCP `mentions`, `mentions_apply`, `notlink` and `status`
tools; the advisory mention lists of `impact`, `requirements` (CLI and MCP tools) and the
post-edit hook; and `plumb rename-id` (rewrites it, listing kept malformed lines in its result's
`notlinks_problems`). No other command reads it: `validate`, `lock`, `stale`, `check`
and the stop hook are independent of it.

| State | Reported by the readers in `notlinks_problems` as | Effect | Repair |
|-------|--------------------|--------|--------|
| Lines out of order or exact duplicates | `notlinks.not-canonical` (once, at the first differing line) | records read normally | `plumb notlink --normalize` |
| Two lines with one key and different `reason` | `notlinks.conflict` (one per key, both lines) | the key still dismisses; `notlink` and `mentions --apply` refuse to write (exit 1; refusal code `notlink.conflict` from `notlink`, `notlinks.conflict` in `mentions --apply`'s `refused`) | delete one line, then `--normalize` |
| Not valid JSON, missing or extra key, empty `reason`, `from` not an address (file, section or entry form), `to` neither an address nor `<numbering>:<key>` | `notlinks.malformed` | line ignored; mention-state readers: input error `notlinks` (exit 5, `complete: false`, result still printed), and `notlink`/`mentions --apply` write nothing; advisory lists of `impact`/`requirements` (CLI and MCP): `complete: false` and listed, exit code unchanged; post-edit hook: one notice line, exit 0; `rename-id`: line kept byte for byte | fix by hand |

`plumb rename-id <old> <new>` rewrites `from` and `to` of well-formed records in the same single
step as references, acks, escalations and the lock, keeps malformed lines byte for byte, and
never refuses because of this file; records whose `to` is `<numbering>:<key>` are untouched by
ID renames.

## Review file (`plumb mentions --review`, `plumb mentions --apply`)

JSON Lines, header first. `--review` writes it to stdout (never to a file); the agent edits a
copy and passes it to `--apply <path>` (`-` = stdin). MCP passes the same lines as structured
input (contracts/mcp.md).

```jsonl
{"plumb_review":1}
{"from":"agent-claude#layout","to":"decisions","text":"docs/decisions.md","kind":"path","suggested_type":"see-also","locations":[{"path":"CLAUDE.md","line":14,"column":5}],"decision":null}
{"from":"policies-retention#scope","to":"adr:ADR-100","text":"ADR-100","kind":"undefined","suggested_type":null,"locations":[{"path":"policies/retention.md","line":22,"column":31}],"decision":null}
```

Lines written by `--review`: one per key of an unlinked mention (all kinds) or open undefined
citation of an advisory numbering (none for `undefined = "finding"` numberings), sorted by key; `locations` sorted by (path, line, column); `kind` is `address`, `name`,
`term`, `path`, `key` or `undefined`; `suggested_type` as 003/FR-006 (or `null`); `decision`
always `null`. Narrowing (`<target>…`, `--touched`) as `plumb mentions`.

Lines read by `--apply`:

| Field | Required | Values |
|-------|----------|--------|
| `from`, `to`, `text` | yes | the key, exactly as `--review` wrote it |
| `decision` | yes | `"accept"` or `"reject"`; `null` is an error |
| `type` | for `accept` | a reference type of the schema (may equal `suggested_type`; never taken from it implicitly) |
| `reason` | for `reject` | non-empty string |
| any other field | no | ignored (so the `--review` line can be edited in place) |

Omitted keys are not decided and stay as they are. `undefined` lines accept only `reject`.

### Checks before any write (FR-043)

Every line is checked; on any failure nothing is written, exit 1, and `refused` lists every bad
line once, sorted by line number, with one code. When several codes apply to one line, the
first in this order wins: `review.header`, `review.malformed`, `review.strict-numbering`,
`review.unknown-key`, `review.undecided`, `review.conflict`, `review.accept-undefined`,
`review.missing-type` / `review.missing-reason`, `review.link-refused` (so an `accept` on a
strict numbering's undefined citation is `review.strict-numbering`, and an `accept` without
`type` on an `undefined` line is `review.accept-undefined`):

| Code | Condition |
|------|-----------|
| `review.header` | first line is not `{"plumb_review":1}` |
| `review.malformed` | not a JSON object, or a required field missing or of the wrong type |
| `review.undecided` | `decision` is `null` |
| `review.unknown-key` | no current mention (any status) or undefined citation has the key (the text changed since `--review`, or it never existed) |
| `review.conflict` | the key appears again with a different decision, type or reason (exact repeats are allowed) |
| `review.missing-type` / `review.missing-reason` | accept without `type` / reject without `reason` |
| `review.accept-undefined` | `accept` on an `undefined` line |
| `review.strict-numbering` | the key is an undefined citation of a numbering with `undefined = "finding"` (such citations cannot be dismissed; `--review` never writes them) |
| `review.link-refused` | `plumb link <from> <type> <to>` would refuse: the link refusal's rule and message are carried (unknown type, self reference, `constraint.forbid`, an entry or section source that cannot hold a marker, …) |

A key that is already linked (an earlier apply, or a reference added by hand) or already
dismissed (an earlier reject, a `plumb notlink`, or a mention marker) when `--apply` runs is not
an error, whatever the line's decision: it is counted as `already_linked` or `already_dismissed`
and nothing is written for it. Re-applying the same file therefore writes nothing (FR-043, FR-044).

The MCP tool `mentions_apply` rejects a missing or null decision already in its input schema;
the CLI reports the same case as `review.undecided`. Both refuse and write nothing.

### Writes (FR-044)

All accepted links and rejections are computed in memory on one parsed corpus, then written with
the shared atomic writer: each changed knowledge file once, then `plumb.notlinks` once. The
result's `edits` is `link`'s shape (sorted paths, `create`/`modify`). Each file's bytes equal what
the equivalent sequence of `plumb link` calls (in key order) and `plumb notlink` calls would
produce. Re-applying the same file writes nothing (`edits` empty, all counted `already_linked` or
`already_dismissed`).
