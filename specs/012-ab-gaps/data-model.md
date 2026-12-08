# Data model: 0.1.10 gaps

Only what 012 adds or changes. Every JSON member is additive (format 1); every list is sorted by
the stated key; omitted-when-empty members say so.

## US1

### Record coverage (FR-001–FR-003, research R1)

A mention record `(from, to, text)` of `plumb.notlinks` **applies** to an occurrence
`(source, target, text')` when `text == text'`, `from` contains `source` (`from == source` or
`from ∈ Document::containers(source)`), and either `to` contains `target` (addresses) or
`to == target` (`<numbering>:<key>`, `path:`). The file format is unchanged.

- `RecordIndex` (in `MentionIndex`): text → records (index into the file's valid records, parsed
  `from`, `to` as written). Replaces `MentionIndex.dismissals`.
- `used_records() -> BTreeSet<OwnedKey>`: keys of records that applied to an occurrence they
  dismissed (FR-002); replaces `dismissed()`.

### `AnchorRequest` (changed)

| Field | Type | Rule |
|---|---|---|
| `dry_run` | bool | FR-005: plan and report, write nothing |

### `AnchorResult` (changed; contracts/json.md `anchor`)

| Member | Type | Rule |
|---|---|---|
| `dry_run` | bool | `true` with `--dry-run`; omitted when false |
| `mention_changes` | `MentionChanges` | present whenever not refused (FR-004) |
| `title_name` | `TitleName` | US2 FR-013: with `{ headings = true }`, a created or dry-run new anchor only |
| `notlinks_problems` | `[NotlinksProblem]` | FR-007; omitted when empty |

`created` stays `false` for a dry run.

### `MentionChanges` (FR-004, research R2)

| Member | Type | Rule |
|---|---|---|
| `added` | `[ChangedElement]` | in the state after, not before |
| `removed` | `[ChangedElement]` | before, not after (positions mapped to after-write coordinates) |
| `changed` | `[ChangedPair]` | same place, different source, target, text or status |
| `counts` | `MentionChangeCounts` | |

`ChangedElement`: `list` (one of `entries`, `undefined`, `unresolved_paths`, `ambiguous_paths`,
`ambiguous_names`, `unused_markers`, `unused_notlinks`, `local_keys`, `common_names`) and
`element` (the element exactly as `plumb mentions --all --format json` prints it in that list).
Sorted by (`list`, the list's own order).

`ChangedPair`: `list`, `before`, `after` (elements as above; `before` with after-write
coordinates). Sorted by (`list`, `after`'s order).

`MentionChangeCounts`: `added` (object: `unlinked`, `linked`, `marked`, `dismissed`, `other`:
elements of the other lists), `removed`, `changed`, `moved` (changed pairs whose only difference
is the mentioning item). Integers.

Place of an element: (`path`, `line`, `column`) for occurrences, (`path`, `line`) for markers,
(`path`, `key`) for local keys, the whole element for ambiguous names, unused records and common
names.

## US2

### `HeadingTitle` (parse; `Document.headings`, research R3)

| Field | Type | Rule |
|---|---|---|
| `level` | u8 | 2–6 |
| `line` | u32 | heading line |
| `start` | usize | source offset of the heading (`markdown::Heading.start`) |
| `text` | String | rendered heading text (as `Section.heading_text`) |

Every top-level heading of level 2–6, anchored or not, in source order.

### Title count (FR-010)

`title_counts: BTreeMap<String, usize>` per case rule of the heading entry: key the title
(`heading_names::title`, exact) or `fold_name(title)` (ignore), over `Document.headings` of the
documents with a usable, unambiguous ID. A section is a title carrier iff its count is 1.

### `TitleName` (anchor, FR-013)

| Member | Type | Rule |
|---|---|---|
| `title` | String | the title |
| `carries_name` | bool | count 1 |
| `headings` | usize | the count |
| `documents` | usize | with `carries_name`: D after the write; omitted otherwise |
| `scanned` | usize | with `carries_name`: N; omitted otherwise |
| `common` | bool | with `carries_name`: D·D > N; omitted otherwise |

### `CommonName` (`MentionsResult.common_names`, FR-011)

| Member | Type | Rule |
|---|---|---|
| `name` | String | the value as carried |
| `field` | String | field name, or `#heading` |
| `names` | Address | the mentioned item |
| `documents` | usize | D, corpus-wide |
| `scanned` | usize | N |
| `mentions` | usize | open name mentions, corpus-wide |

Sorted by (`documents` desc, `name`, `names`); omitted when empty.

### `MentionsConfig.quiet_names` (schema, FR-012)

`Vec<String>` as written, file order; `quiet_names_line: u32` (spanned parse, set when
non-empty). Errors: `invalid-value` (not a list of strings; entry empty after whitespace
collapsing), `quiet-names-without-names` (no `names` entry, field or headings),
`duplicate-quiet-name` (byte-equal entries). `MentionsConfigView.quiet_names` (omitted when
empty).

### Finding `quiet-name.unknown`

At `plumb.toml`, `line` = `quiet_names_line`, `value` the entry, `message`, `fix` ("name a value
a `[mentions] names` source carries, or remove the entry"), `suggestion` the closest carried value
(`hints::closest`), error.

## US3

### `LocalLabel` (index, research R5)

(document, numbering, folded key) → key as written at its first defining block, that block's
line. Only for documents that are a register of no numbering and numberings that apply there.

### `LocalKey` (`MentionsResult.local_keys`, FR-023)

| Member | Type | Rule |
|---|---|---|
| `path` | RelPath | the document's file |
| `document` | String | its ID |
| `key` | String | as written at the first defining block |
| `line` | u32 | that block's line |
| `numberings` | [String] | names of the applying numberings that match it, sorted |
| `occurrences` | usize | occurrences in the document, defining ones included |

Sorted by (`path`, `line`, `key`); narrowed by mentioning document; omitted when empty.

## US4

### Path outcome (FR-030)

`RankedCandidate { doc, reading }`; `decide(cands, own, selected, link)`: selected → it;
`link` and a candidate of reading 0 that is the file's directory (path not `/`-absolute) → it;
one candidate → mention or self; ≥2 → ambiguous.

### `UnusedReason::NotACandidate` (`not-a-candidate`), `UnusedMarker.paths` (FR-033)

`paths`: `[{ text, candidates: [RelPath] }]`, one per path occurrence of the marker's block (its
text as written and its candidates' paths, sorted), omitted when empty (every other reason).
Listed in every listing mode; other reasons only with `--all` (unchanged).

## US5

### `CorpusDef.generated` (schema, FR-040)

`Vec<String>` globs as written; `generated_line: u32`. Errors `invalid-value`. `Corpus::
is_generated(&RelPath) -> bool` (compiled `GlobSet`, literal separator).

### Refusal `generated.file` (FR-042)

`RuleCode::GeneratedFile` in `Refusal.rule` (link, rename-id, new, review lines), in
`AnchorRefusal.rule` (anchor) and in the plugin batch's refusal; `value` the file's path;
`related` (rename-id) every generated file of the plan. `AdoptResult.skipped[].reason`
`generated`.

### Findings `generated.marker`, `generated.unknown` (FR-043, FR-044)

`generated.marker`: at the marker's line in the generated file, `value` the marker as written.
`generated.unknown`: at `plumb.toml`, `line` = `generated_line`, `value` the glob.

### Flags

`Mention.generated: bool` (omitted when false), the `--review` line member `generated` (same),
`plumb_related::segments::Segment.generated` (same; `anchor_command` then `null`).

## US6

### `RefType.replaces` (schema, FR-050)

bool, default false; non-boolean `invalid-value`.

### `Superseded` (research R9)

`BTreeMap<Address, Vec<Address>>` target → sorted sources of resolved `replaces` references;
`of(addr)` = union over `addr` and its containers, sorted, deduplicated.

### `superseded_by` (FR-053)

`[Address]`, omitted when empty, on `ImpactEntry`, `ImpactResult` (the target), `RequirementEntry`,
`RequirementsResult` (the target), `ExportNode` (graph JSON).

### Finding `ref.superseded` (FR-052)

At the reference's declaration (`EdgeKind::Ref.loc`), `value` the target address, `message`
naming every replacement, `fix`, `suggestion` the first replacement, error.
