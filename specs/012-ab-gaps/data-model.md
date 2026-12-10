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
- `used_records() -> BTreeSet<OwnedKey>`: keys of records by which at least one current
  occurrence is dismissed (the record applies and the occurrence's status is `dismissed`,
  FR-002); replaces `dismissed()`. Never-dismissed occurrences (strict citations, 006 FR-035;
  strict paths, 008 FR-014) make no record used, so a record applying only to them is unused.
  Every other record is in `unused_notlinks` and pruned by `plumb notlink --prune`.

### `AnchorRequest` (changed; spec FR-005, research R2 "Dry run")

| Field | Type | Rule |
|---|---|---|
| `dry_run` | bool | FR-005: plan and report, write nothing |

### `AnchorResult` (changed; contracts/json.md `anchor`)

| Member | Type | Rule |
|---|---|---|
| `already_anchored` | bool | FR-006: `true` when the heading already had its anchor (dry run or not), `false` for a new anchor and on refusal; always present |
| `dry_run` | bool | `true` with `--dry-run`; omitted when false |
| `mention_changes` | `MentionChanges` | present whenever not refused (FR-004) |
| `title_name` | `TitleName` | US2 FR-013: with `{ headings = true }`, a created or dry-run new anchor only |
| `notlinks_problems` | `[NotlinksProblem]` | FR-007: a malformed `plumb.notlinks` line is listed and sets the envelope's `complete: false`, exit unchanged (plan.md Complexity Tracking); omitted when empty |

`created` stays `false` for a dry run.

### `MentionChanges` (FR-004, research R2)

| Member | Type | Rule |
|---|---|---|
| `added` | `[ChangedElement]` | in the state after, not before |
| `removed` | `[ChangedElement]` | before, not after (positions mapped to after-write coordinates) |
| `changed` | `[ChangedPair]` | same list and place, any member different (source, target, text, status, `hint`, candidates, `other_candidates`, commands, …); a move when only `source` and the commands built from it differ (`MentionChangeCounts.moved`) |
| `counts` | `MentionChangeCounts` | |

`ChangedElement`: `list` (one of `entries`, `undefined`, `ambiguous_keys`, `unresolved_paths`,
`ambiguous_paths`, `ambiguous_names`, `unused_markers`, `unused_notlinks`, `local_keys`; never
the corpus-wide aggregates `common_terms` and `common_names`, whose counts need every document,
spec FR-004) and `element` (the element exactly as `plumb mentions --all --format json` prints
it in that list). Sorted by (`list`, the list's own order). The report is exact over the
affected documents A (research R2) for every listed list.

`ChangedPair`: `list`, `before`, `after` (elements as above; `before` with after-write
coordinates). Sorted by (`list`, `after`'s order).

`MentionChangeCounts`: `added` (object: `unlinked`, `linked`, `marked`, `dismissed`, `other`:
elements of the other lists), `removed`, `changed`, `moved` (changed pairs whose only differing
members are `source`, the mentioning item, and the commands built from it, `link_command` and
`notlink_command`; a pair that also differs in any other member, `target`, `kind`, `text`,
`status`, `hint`, candidates, `other_candidates` or any other, is changed but not moved; a
member absent from both counts as equal). Integers.

Place of an element: (`path`, `line`, `column`) for occurrences; (`path`, `line`, `target`) for
unused markers, plus, when two markers on one line name the same target, their order among those
markers on the line (`UnusedMarker` has no column: the order is the scan's source order, the
marker's source offset that `MentionIndex::unused` returns beside each element); (`path`, `key`)
for local keys; the whole element for ambiguous keys and names and unused records (so a change
there is a removed and an added element).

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
| `documents` | usize | with `carries_name`: D computed from the after state (documents with an open name mention of the title after the write), never from the `added` list; exact over A, since each such mention names the new section, a node of the anchored file (research R4); omitted otherwise |
| `scanned` | usize | with `carries_name`: N; omitted otherwise |
| `common` | bool | with `carries_name`: D·D > N; omitted otherwise |
| `quiet_names` | [String] | with `common`: the setting the text prints, the `quiet_names` entries in force (as written, in their order), then the title unless listed (review 012-us2-1); omitted otherwise |

### `CommonName` (`MentionsResult.common_names`, FR-011)

| Member | Type | Rule |
|---|---|---|
| `name` | String | the value as carried |
| `field` | String | field name, or `#heading` |
| `names` | Address | the mentioned item |
| `documents` | usize | D, corpus-wide |
| `scanned` | usize | N |
| `mentions` | usize | open name mentions, corpus-wide |

Sorted by (`documents` desc, `name`, `names`); omitted when empty. An item carrying the matched
value through two name sources counts its mentions under the first of them (`names` order, the
heading source last), so no mention is counted twice.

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

### `LocalLabel` (index; spec FR-020, research R5)

(document, numbering, folded key) → key as written at its first defining block, that block's
line. Only for documents that are a register of no numbering and numberings with the document
in their scope (a numbering that only binds a region of the document reads its keys there by the
binding rule, FR-022, so it has no labels there). A defining block inside a region a numbering
matching its key binds defines no label (it is a citation there, FR-022; spec FR-020, row K25):
the first defining block outside every such region is the label's block.

### `LocalKey` (`MentionsResult.local_keys`, FR-023)

| Member | Type | Rule |
|---|---|---|
| `path` | RelPath | the document's file |
| `document` | String | its ID |
| `key` | String | as written at the first defining block |
| `line` | u32 | that block's line |
| `numberings` | [String] | names of the applying numberings whose label it is, sorted |
| `occurrences` | usize | occurrences in the document that are no citation (FR-021), defining ones included; one inside a region a matching numbering binds is a citation (FR-022) and not counted |

Sorted by (`path`, `line`, `key`); narrowed by mentioning document; omitted when empty.

## US4

### `Mention.other_candidates` (FR-030)

Path outcome unchanged (`path_resolution::decide`, 008). On a path mention that `decide` resolved
without a selecting marker: `[{ path: RelPath, address: Address }]`, every candidate other than
the chosen one (the mentioning file included), sorted by `path`; omitted when empty (always empty
for other kinds, marker-selected and self mentions, and ambiguous paths). The review line of the
mention's key carries `other_candidates` too (union over its locations, sorted by `path`, each
once; omitted when empty). Never read by status, findings, `--apply`, `related` or `lock`.

### Marker selection (FR-031)

A marker selects a candidate (008) or a suffix match: a corpus file with a usable, unambiguous ID
whose path ends with the written path's normalised components (`hints::SuffixIndex`), when it
names that file's target or a node enclosing it.

### `UnusedReason::NotACandidate` (`not-a-candidate`), `UnusedMarker.paths` (FR-033)

`paths`: `[{ text, candidates: [RelPath] }]`, one per path occurrence of the marker's block (its
text as written and its candidates' paths, sorted), omitted when empty (every other reason).
Listed in every listing mode; other reasons only with `--all` (unchanged).

## US5

### `CorpusDef.generated` (schema, FR-040)

`Vec<String>` globs as written; `generated_line: u32`. Errors `invalid-value` (not a list of
strings, empty entry, malformed glob), `duplicate-generated` (byte-equal entries). `Corpus::
is_generated(&RelPath) -> bool` (compiled `GlobSet`, literal separator).

### Refusal `generated.file` (FR-042)

`RuleCode::GeneratedFile` in `Refusal.rule` (link, rename-id, new), in the review line refusal
`LineRefusal` (`review.link-refused`, its `rule` `generated.file`, from `review::apply`'s own
guard), in `AnchorRefusal.rule` (anchor), in the plugin batch's refusal and in `plumb guide`'s
refusal (exit 1, nothing written); `value` the file's path;
`related` (rename-id) every generated file of the plan. `AdoptResult.skipped[].reason`
`generated`. `GuideResult.refused` (new, `edit::Refusal`, absent unless refused).

### Findings `generated.marker`, `generated.unknown` (FR-043, FR-044)

`generated.marker`: at the marker's line in the generated file, `value` the marker as written.
`generated.unknown`: at `plumb.toml`, `line` = `generated_line`, `value` the glob.

### Flags

`Mention.generated: bool` (omitted when false); with it, `Mention.link_command` and
`Mention.marker` are `None` (`Option<String>`, omitted from JSON when absent; amended after the
whole-PR review, F2) and the review line's `suggested_type` is `null`. The `--review` line
member `generated` (same as `Mention.generated`),
`plumb_related::segments::Segment.generated` and `plumb_related::rank::Candidate.generated`
(same, set by `Candidate::of`; then `anchor_command: None`, no member,
`anchor_name_required: false` (omitted from JSON) and `anchor_hint: None`, so the text output of
`related` prints no `anchor:` line for it, whatever the heading's derived name (`sections` text
prints none for any segment); FR-045).
Replaces: 010 FR-035's "`anchor_command` (the US1 command, …; never a command `plumb anchor`
refuses: when the heading has no derived name (…), `anchor_command` is `null` and
`anchor_name_required` is `true`, and the text output prints `anchor: plumb anchor --anchor
<name> -- <scope> <heading>  (choose a name: the heading has no ASCII name)` …)" for a segment in
a generated file (spec FR-045).

## US6

### `RefType.replaces` (schema, FR-050)

bool, default false; non-boolean `invalid-value`.

### `Superseded` (research R9)

`BTreeMap<Address, Vec<Address>>` target → sorted sources of resolved `replaces` references,
built once per parse (`Parsed.superseded`); `of(&self, graph: &Graph, addr: &Address)` (and
`of_node` for a `NodeIndex`) = union over `addr` and its containers (the graph's containment),
sorted, deduplicated; `violation(&self, graph, schema, ref_type, source, target)` = the
replacements when a reference would be `ref.superseded` (FR-052's exemptions applied), shared
by validation and the suggestion slot check.

### `superseded_by` (FR-053)

`[Address]`, omitted when empty, on `ImpactEntry`, `ImpactResult` (the target), `RequirementEntry`,
`RequirementsResult` (the target), `ExportNode` (graph JSON).

### Finding `ref.superseded` (FR-052)

At the reference's declaration (`EdgeKind::Ref.loc`), `value` the target address, `message`
naming every replacement, `fix`, `suggestion` the first replacement that is not itself
superseded and does not lie in the source's own document (none when no replacement qualifies;
review 012-us6-2 N1), error.
