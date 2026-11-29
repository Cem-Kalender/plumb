# Data model: onboarding an existing knowledge base (006)

In-memory types in `plumb-core` (IO-free) unless noted. Existing types are named as in `main`.

## Parsing

| Type | Change | Fields / rules |
|------|--------|----------------|
| `Document` (`parse/mod.rs`) | extended | `managed: Option<Range<usize>>` (well-formed block, R1); `src` computed without the block; `code_spans: Vec<CodeSpan>`, `link_dests: Vec<LinkDest>` (R4); plumb-owned files never become `Document`s; they are counted in `Parsed.plumb_owned_files` (`Corpus` is the immutable input) |
| `CodeSpan` (new) | | `owner` (innermost section or file, by source offset), `block: usize` (the enclosing `TextBlock`, kept even when the code span is its only content), `text: String` (trimmed content), `at: usize` (source byte offset of the content), `line`, `column` |
| `LinkDest` (new) | | `owner`, `block: usize`, `dest: String` (as written, not percent-decoded), `fragment: Option<String>`, `at`, `line`, `column` |
| `TextBlock` (`parse/markdown.rs`) | extended | `form: BlockForm` = `Paragraph \| Heading{level} \| TableRow{header: bool} \| ListItem{top_level: bool}`; `range: Range<usize>` of the row or item (list item: to next sibling, R7) |

Validation rules: a `plumb:` comment inside `managed` → `marker.in-managed-block`; `Damage` →
`managed-block.damaged` (no `managed` range then).

## Schema (`schema/mod.rs`)

| Type | Fields |
|------|--------|
| `MentionsConfig` | `names: Vec<NameSource>` (was `Vec<String>`) |
| `NameSource` (new) | `field: String`, `scope: Scope`, `case: CaseRule` |
| `Scope` (new) | `globs: Vec<String>` (compiled to a `GlobSet`), `doc_types: BTreeSet<String>`; `All` when absent |
| `CaseRule` (new) | `Exact \| Ignore` (names: 001 term normalization; numberings: ASCII letters expanded to two-case classes, never `(?i)`, R6) |
| `Numbering` (new) | `name`, `description`, `pattern` (validated subset, compiled), `registers: BTreeSet<DocId>`, `register_types: BTreeSet<String>`, `scope: Scope`, `case: CaseRule`, `undefined: Advisory \| Finding`, `entries: bool` |
| `Schema` | `numberings: BTreeMap<String, Numbering>` |

## Mentions (`mentions.rs`)

| Type | Change |
|------|--------|
| `MentionKind` | `+ Path`, `+ Key` (order for ties: Address > Key > Name > Term; Path never ties) |
| `MentionStatus` | `+ Dismissed` |
| `Mention` | `+ notlink_command: String` |
| `Definition` (new) | `numbering`, `key` (as written), `folded_key`, `doc`, `form` (row, list item, heading of level 2–6), `range`, `line`, `owner` (innermost addressable item; the entry address for a row or list item when `entries`; a heading definition: the innermost addressable item containing the heading — anchored section, enclosing section or file — used only for citation resolution) |
| `KeyIndex` (new) | `BTreeMap<(numbering, folded_key), Vec<Definition>>`; duplicates within one register → `numbering.duplicate` |
| `UndefinedCitation` (new) | `path`, `line`, `column`, `source`, `numbering`, `key`, `text`, `status: Open \| Dismissed`, `hint: Vec<String>`, `notlink_command` (`null` for a strict numbering, which cannot be dismissed) |
| `AmbiguousKey` (new) | `numbering`, `key`, `definitions: Vec<Address>` |
| `ScopeMembership` (new) | per document: bitset over name sources and numberings (R9) |
| `PathIndex` (new) | `BTreeMap<String /* corpus path */, DocIndex>` for resolution (R5) |

Suggestion key: `(from: Address, to: String, text: String)` where `to` is an address or
`<numbering>:<key>`. Same key type for review lines and notlinks records.

## Not-a-link records (`notlinks.rs`, on `record_file.rs`)

| Type | Fields / rules |
|------|----------------|
| `Notlink` | `from`, `to`, `text`, `reason` (non-empty); key `(from, to, text)`; one JSON line |
| `NotlinksCheck` | `not_canonical: Option<u32>`, `conflicts: Vec<Vec<u32>>`, `malformed: Vec<Malformed>` |
| States | `applies` (key matches a current unlinked mention or open undefined citation of an advisory numbering) → `used` (the mention or citation is then dismissed); otherwise, including every record for a strict numbering's citation, `unused` |
| `NotlinksLoad` (new) | `records`, `problems: Vec<NotlinksProblem>` (`code`, `line`, `lines`, `message`), `malformed: bool` → input error `notlinks` in the mention-state readers only (spec FR-025) |

`EditPlan` gains `notlinks: Option<String>` (new file content), written by `fs::apply_plan` with
the other root files.

| Type | Change |
|------|--------|
| `FileEdit` (`edit/mod.rs`) | new raw-content variant for plumb plugin's corpus batch (research R3; plan.md calls it a variant too): `path: RelPath` (a corpus block file at the corpus root), `before: Option<String>` (`None`: must still be absent; `Some`: must equal the file's text on disk exactly, as read without BOM or line-ending normalization), `content: String` written unchanged (no BOM or CRLF restoration). The exact field layout follows today's `FileEdit` struct; only the semantics above are binding |

## Review (`review.rs`, new)

| Type | Fields |
|------|--------|
| `ReviewLine` (out) | key fields, `kind`, `suggested_type`, `locations: Vec<Location>`, `decision: null` |
| `Decision` (in) | key, `Accept{ref_type}` or `Reject{reason}`; source line number |
| `ApplyOutcome` | `edits`, counts (`accepted`, `rejected`, `already_linked`, `already_dismissed`, `undecided`), `refused: Option<{ lines: Vec<LineRefusal> }>` (contracts/cli.md) |
| `LineRefusal` | `line`, `code` (`review.*`), `message`, optional `rule`, `path`, `value` |

State: review lines are derived, never stored by plumb. Apply: parse → check all → in-memory
edits in key order → one validation → write all or nothing (R11).

## Entries (US6)

| Type | Change |
|------|--------|
| `Address` (`model.rs`) | third form `<doc-id>@<key>`; `is_entry()`, `entry_key()`; key alphabet `[A-Za-z0-9._-]+`; names entry nodes only (a heading-defined key is never an address; `<doc-id>@<key>` without an entry node is an unknown target) |
| Graph nodes | entry nodes with a `Contains` edge from the owner; `propagates()` unchanged (Contains propagates) |
| `LockNode` | entry addresses allowed (no `src`) |
| `snapshot::node_text` | entry branch: the entry's range |
| `canon::fingerprints` | takes entry ranges besides section ranges (same offset split) |
| Markers | inline reference marker inside an entry's row/item → a reference with the entry as source |

Relationships: `Numbering` 1–n `Definition`; `Definition` 0–1 entry node; `Mention(kind=Key)` →
`Definition.owner`; `Notlink` key ↔ `Mention`/`UndefinedCitation` key; `ReviewLine` key ↔ the
same.
