# Data Model: agent knowledge access (003)

Additions to 001's and 002's data models (`specs/001-plumb-consistency-cli/data-model.md`,
`specs/002-agent-context/data-model.md`). All types live in `plumb-core` and are IO-free. Output
types derive `Serialize` and, with the `json-schema` feature, `JsonSchema`; field order below is the
serialized order.

## Schema additions

### MentionsConfig (`[mentions]`, contracts/syntax.md)

| Field | Type | Rule |
|-------|------|------|
| `addresses` | `Option<String>` | A reference type of the schema; suggested type for address and name mentions. |
| `terms` | `Option<String>` | A reference type; enables term mentions; requires `[terms]`. |
| `names` | `Vec<String>` | Field names declared for at least one document type; not the terms field; no duplicates; default empty. |

Schema errors (exit 3, `code`): `unknown-ref-type`, `unknown-field`, `terms-without-terms`,
`duplicate-name-field`, `unknown-key`; a reference type named `mention`: `reserved-name`.

## Parsed model additions

### TextBlock (R1)

| Field | Type | Notes |
|-------|------|-------|
| `owner` | `NodeRef` | Innermost section (by anchor) or the file. Sections without a usable anchor fall back to the nearest enclosing section with one, else the file. |
| `text` | `String` | Block text; excluded inline elements replaced by `\u{0}`; breaks as one space. |
| `offsets` | `Vec<(u32, u32)>` | Block-text offset → source byte offset, run-length encoded. |
| `inline_markers` | `Vec<MentionMarker>` | Inline mention markers in this block. |

### MentionMarker

| Field | Type | Notes |
|-------|------|-------|
| `target` | `String` | As written (`<id>[#<anchor>]`). |
| `scope` | `Block` (the text block it is stored in) \| `Section(range)` | Inline vs marker-block form (FR-007). `Section` is the heading's section: the source range from the heading to the next heading of the same or a higher level, also for a heading without an anchor. |
| `line` | `u32` | Source line. |
| `range` | `Range<usize>` | Source byte range of the comment (for rename-id). |

`Document` gains `text_blocks: Vec<TextBlock>` and `mention_markers: Vec<MentionMarker>` (marker-block
form; inline ones are stored in their block).

## Mentions

### Mention (output)

| Field | Type | Notes |
|-------|------|-------|
| `path` | `RelPath` | File of the occurrence. |
| `line`, `column` | `u32` | 1-based; column in Unicode scalar values. |
| `source` | `Address` | Mentioning item. |
| `target` | `Address` | Mentioned item. |
| `kind` | `"address"` \| `"name"` \| `"term"` | |
| `text` | `String` | The matched text, from the block text, with every whitespace run (a line break, several spaces) as one space. |
| `status` | `"unlinked"` \| `"linked"` \| `"marked"` | |
| `ref_type` | `String \| null` | Suggested type (`[mentions].addresses` for address/name, `.terms` for term). |
| `link_command` | `String` | `plumb link <source> <ref_type or placeholder> <target>`; the placeholder is `<` + the hard reference types, then the soft ones, each by name, joined by `\|` + `>`. Each word single-quoted unless it has only `[A-Za-z0-9#/._:=@+-]` (the MCP tools' full-command quoting; an address stays unquoted, the placeholder is quoted). |
| `marker` | `String` | `<!-- plumb:mention <target> -->`. |

Sort: (`path`, `line`, `column`, `target`).

### UnusedMarker

`{ path, line, target, scope: "block" | "section", reason: "unknown-target" | "ambiguous-target" |
"covers-nothing" | "redundant" }` — `redundant`: every mention it covers is linked. Sort: (path, line).

### AmbiguousName

`{ name, field, documents: [Address] }` (documents sorted). Sort: (name, field).

### MentionsResult (`plumb mentions`)

| Field | Type |
|-------|------|
| `scope` | `{ targets: [String], touched: bool, all: bool }` |
| `entries` | `[Mention]` (unlinked only unless `all`) |
| `unused_markers` | `[UnusedMarker]` (only with `all`, else empty) |
| `ambiguous_names` | `[AmbiguousName]` |
| `counts` | `{ unlinked, linked, marked }` (always over the scope, independent of `all`) |
| `config` | `{ addresses: String\|null, terms: String\|null, names: [String] }` |
| `graph_findings` | `n` (002 meaning: declared items missing from the graph) |
| `refused` | `TargetError \| null` (unknown target in the narrowing list) |

### Linked rule state

Per document: `declared: BTreeMap<NodeRef, BTreeSet<Address>>`, the reference targets of each node
and its ancestors (R3). Not serialized.

## Coverage

### Selector

| Field | Type | Default |
|-------|------|---------|
| `doc_types` | `[String]` | `[]` = all types |
| `kind` | `"file"` \| `"section"` \| `"any"` | `any` |
| `where` | `[{ field, op: "=" \| "!=", value }]` | `[]` |

### CoverageRequest

`{ from: Selector, to: Selector, via: [String] (default ["class:hard"]), direction: "upstream" |
"downstream" (default upstream), max_depth: n | null, covered: bool }`.

### CoverageEntry

`{ address, kind: "file" | "section", doc_type, path, line }`.

### CoveredEntry

`CoverageEntry` + `{ witness: Address, distance: n, witness_path: [CycleStep] }` (named `witness_path` because `CoverageEntry.path` is the file path) — it uses 001's
`CycleStep` shape (`from`, `to`, `kind: "ref" | "contains"`, `type`, `path`, `line`), from the X
node to the witness in traversal order.

### CoverageResult

| Field | Type |
|-------|------|
| `request` | `CoverageRequest` as resolved (`class:` selectors kept as given; `via_types`: the expanded reference type names, sorted) |
| `from_count`, `to_count` | `n` |
| `covered_count`, `uncovered_count` | `n` |
| `uncovered` | `[CoverageEntry]` sorted by address |
| `covered` | `[CoveredEntry] \| null` (null unless `covered`) |
| `graph_findings` | `n` |
| `covers` | `"declared"` |
| `refused` | `{ rule: "unknown-doc-type" \| "ref.unknown-type" \| "unknown-field" \| "invalid-selector", value, message, fix, suggestion? } \| null` (an unknown reference type uses 001's rule `ref.unknown-type`, as every command that refuses one) |

Invariants: `covered_count + uncovered_count == from_count`; an X node with no witness outside its
own document within `max_depth` is uncovered.

## Reference profile

### ProfilePair

| Field | Type |
|-------|------|
| `from_type`, `to_type` | `String` (`(none)` for untyped) |
| `count` | `n` references |
| `sources` | `n` distinct source documents |
| `per_document` | `{ min: n, max: n }` over all documents of `from_type` (incl. zero) |
| `by_kind` | `{ file_to_file, file_to_section, section_to_file, section_to_section }` |
| `examples` | up to 3 `{ from, to, path, line }` (smallest (from, to)) |
| `constraints` | `[String]` descriptions of schema constraints that apply |

### RefTypeProfile

`{ ref_type, class, total: n, pairs: [ProfilePair] }` — pairs sorted by (from_type, to_type).

### ConstraintSuggestion

`{ rule: "forbid" | "min" | "max", ref_type, from, to, description, toml }` — `toml` is the complete
`[[constraints]]` block (contracts/syntax.md). Sort: (ref_type, from, to, rule).

### ProfileResult

`{ ref_types: [RefTypeProfile] (by name), suggestions: [ConstraintSuggestion], graph_findings: n,
refused: TargetError | null }`.

## Changed results

| Type | Change |
|------|--------|
| `ImpactResult` | + `mentions: [Mention]` (unlinked mentions, in other documents, of the queried items and of every listed dependent), + `covers: "declared"` |
| `RequirementsResult` | + `mentions: [Mention]` (unlinked mentions in the items' own text), + `covers: "declared"` |
| `StaleResult` | + `covers: "declared-hard"` |
| `StatusReport` | + `mentions: { touched: n, corpus: n }`; `next_step.kind` may be `link-mentions` |
| `ExportNode` (graph) | + `fields: { <field>: String \| [String] } \| null` |
| Post-edit hook | text block "Named without a declared reference" (contracts/cli.md) |

## State and lifecycle

Mentions, coverage and profile have no persistent state; everything is recomputed from files,
schema, lock and arguments per call. Mention markers are part of the source text and change with it.
