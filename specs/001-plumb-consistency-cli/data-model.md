# Data Model: plumb

All types live in `plumb-core`. Every collection that can reach output is a `BTreeMap`, a
`BTreeSet` or a `Vec` sorted before use (research R8). Requirement IDs refer to
[spec.md](spec.md).

## Input

### Corpus

The in-memory input to every core operation. The CLI builds it; the core never touches disk.

| Field | Type | Notes |
|-------|------|-------|
| `files` | `BTreeMap<RelPath, String>` | Corpus-relative path → UTF-8 content. Ordered by `RelPath` byte order. |
| `schema` | `Schema` | Parsed `plumb.toml`. |
| `lock` | `Option<Lock>` | Committed `plumb.lock`, if any. |
| `baseline` | `Option<Lock>` | Explicit baseline (`--baseline`); defaults to `lock`. |
| `acks` | `Acks` | Parsed `plumb.acks` (empty if absent). |

**RelPath**: corpus-relative, `/`-separated, valid UTF-8, no `.`/`..` segments. Non-UTF-8 paths and
content are errors (`file.encoding`). Paths are never absolute (Principle I).

### Schema (`plumb.toml`)

See [contracts/schema-toml.md](contracts/schema-toml.md) for the file format.

| Entity | Fields | Rules |
|--------|--------|-------|
| `Schema` | `version`, `corpus` (include/exclude globs), `id` (`IdFormat`), `anchor` (`AnchorFormat`), `doc_types`, `ref_types`, `constraints`, `terms` | Every description present (FR-002); unknown keys are errors. |
| `DocType` | `name`, `description`, `id_prefix`, `dir`, `fields: BTreeMap<String, FieldDef>` | `id_prefix` unique across types; `dir` is where `plumb new` creates files. |
| `FieldDef` | `name`, `description`, `required: bool`, `kind` (`string`, `string-list`, `date`, `enum[...]`) | Names `id`, `type`, `refs` are reserved. |
| `RefType` | `name`, `description`, `class` (`hard`/`soft`), `allow_cycles: bool` (default `false`) | `name` matches the marker keyword grammar; `anchor` is reserved. |
| `Constraint` | `description`, `from` (doc type), `to` (doc type), `selector` (ref type name or class), `kind`: `min(n)` / `max(n)` / `forbid` | Evaluated on the finished graph (FR-013a). |
| `IdFormat` | `slug_max_len` | ID = `<id_prefix>-<slug>`, slug `[a-z0-9]+(-[a-z0-9]+)*`. |
| `AnchorFormat` | `max_len` | Anchor = `[a-z0-9]+(-[a-z0-9]+)*`. |
| `TermsDef` | `field` (frontmatter field that declares terms), `description` | Normalization: case-fold + whitespace collapse (FR-036), nothing else. Case: Rust `str::to_lowercase`, the Unicode default lowercase mapping (deterministic, locale-independent; not full case folding, so `ß` ≠ `ss`). Whitespace: trimmed, every inner run of Unicode whitespace replaced by one space. |

## Parsed model

### Document

| Field | Type | Notes |
|-------|------|-------|
| `id` | `Option<DocId>` | From frontmatter `id`, only if it matches the slug grammar (address-safe). `DocId` and `AnchorId` are validated newtypes, byte-ordered. |
| `raw_id` | `RawScalar` | The `id` value as written: `Absent`, `Null`, `NotScalar(kind)` or `Scalar(text)` — distinguishes `id.missing` from an invalid value (`id.format`). |
| `raw_type` | `RawScalar` | The `type` value as written, same cases. |
| `doc_type` | `String` | From frontmatter `type`. |
| `path` | `RelPath` | Location only; never identity. |
| `frontmatter` | `Frontmatter` | Ordered key/value tree with line numbers (research R2). |
| `file_refs` | `Vec<Reference>` | From frontmatter `refs` (FR-007a). |
| `terms` | `Vec<TermDecl>` | From the schema's terms field. |
| `invalid_terms` | `Vec<InvalidTerms>` | Terms-field values that are not terms (the field is not a list, or an item is not a scalar), with line and what was found; reported as `field.invalid`. |
| `sections` | `Vec<Section>` | In document order. |
| `rejected_anchors` | `Vec<RejectedAnchor>` | Anchor markers whose argument breaks the anchor grammar: never sections, graph nodes or lock entries; reported as `anchor.format`. |
| `fingerprint` | `Fingerprint` | File fingerprint (FR-019, FR-020d). |
| `src` | `Fingerprint` | Source hash of the normalized content (FR-024), as recorded in the lock's file node. |

### Section

| Field | Type | Notes |
|-------|------|-------|
| `anchor` | `AnchorId` | From `<!-- plumb:anchor … -->` (FR-006a). |
| `level` | `u8` | 2–6 (FR-007c). |
| `heading_line` | `u32` | 1-based. |
| `range` | byte range | Heading start → next heading of same or higher level (or EOF). |
| `parent` | `Option<AnchorId>` | Nearest enclosing *anchored* section. |
| `ancestors` | `Vec<AnchorId>` | All enclosing anchored sections, nearest first. Containment skips ancestors whose anchor is ambiguous. |
| `refs` | `Vec<Reference>` | From reference markers under the heading (FR-007b). |
| `fingerprint` | `Fingerprint` | Over the canonical rendering of `range`, markers removed. Includes subsections. |

Unanchored headings are not sections; their content belongs to the enclosing anchored section or
the file. Headings nested in containers (blockquotes, list items, footnotes, definition lists)
are never sections and do not end a section's range; they are content (FR-007c).

### Address

`<doc-id>` or `<doc-id>#<anchor-id>`. Total order: plain byte order of the string, so a file sorts
directly before its sections (FR-017).

### Reference

| Field | Type | Notes |
|-------|------|-------|
| `source` | `Address` | File (frontmatter ref) or section (marker). |
| `target` | `Address` | As written. |
| `ref_type` | `String` | Must exist in schema. |
| `class` | `Hard` / `Soft` | From `RefType`. |
| `origin` | `Frontmatter` / `Marker` | |
| `loc` | `Location` | `RelPath` + 1-based line. |

### Fingerprint

128-bit truncated BLAKE3 of the canonical token stream, written as 32 lowercase hex characters
(research R3).

## Graph

Built after all documents are parsed and sorted. Nodes are inserted in `Address` byte order, so
petgraph indices — and therefore SCC discovery order — are deterministic.

| Edge kind | Direction | Used by |
|-----------|-----------|---------|
| `Ref { hard }` | source → target | impact, stale, cycles, constraints, graph export |
| `Ref { soft }` | source → target | impact (`--soft`), constraints, graph export |
| `Contains` | parent (enclosing anchored section, or the file) → section | impact propagation and cycle detection (FR-015, FR-018a) |

All edges point in dependency direction ("A → B" means A depends on B). A `Ref` edge goes from
the declaring source to the target. A `Contains` edge goes from the parent to the section,
because the parent's content includes the section: a change to the section is a change to the
parent (FR-015).

**Ambiguous identities** never become nodes or edges: an ID declared by more than one document
(those documents, their sections and their references are left out), and an anchor declared
more than once in its file (those sections and their references are left out; their
subsections are contained by the nearest unambiguous ancestor or the file). References to an
ambiguous address are not edges; validation reports them as `ref.ambiguous-target`. The graph
exposes the ambiguous IDs and section addresses, and keeps its petgraph internals private
behind sorted accessors.

**Propagation graph** = hard `Ref` edges + `Contains` edges. A change to node *n* affects every
node that can reach *n* in this graph (following edges backwards from *n*).

## Results

### Finding

| Field | Type | Notes |
|-------|------|-------|
| `rule` | `RuleCode` | Stable code, see [contracts/findings.md](contracts/findings.md). |
| `path`, `line` | `RelPath`, `u32` | |
| `value` | `String` | Offending value. |
| `message` | `String` | |
| `fix` | `String` | Always present (FR-010). |
| `suggestion` | `Option<String>` | Deterministic hint, computed after findings are final (Principle I). |
| `related` | `Vec<Location>` | Other locations (duplicates, cycle example). |

Findings are sorted by (`path`, `line`, `rule`, `value`). There is one severity: error.

### CycleComponent

`members: Vec<Address>` (byte-sorted), `example: Vec<CycleStep>`, `allowed: bool` and
`disallowed: Vec<CycleStep>`. A `CycleStep` is `from`, `to`, `kind` (`ref` or `contains`), and
for references `type`, `path` and `line`. Example = shortest cycle through `members[0]`, with
ties broken by lexicographic order of the address sequence (FR-018b). `disallowed` = the
component's internal hard references whose type has `allow_cycles = false`, sorted; the component
is allowed (no finding) exactly when it is empty.

### ValidateResult

`findings: Vec<Finding>`, `cycles: Vec<CycleComponent>` (every cyclic component, allowed ones
included), `counts: BTreeMap<rule, n>`, `files: n` (corpus files validated).

### GraphExport

The `graph` result (FR-039). `nodes: Vec<ExportNode>` — `address`, `kind` (`file` / `section`),
`doc_type` (`null` if missing or undeclared), `path`, `line` (1 for a file, heading line for a
section), `parent` (containing node; `null` for a file) — sorted by address. `edges:
Vec<ExportEdge>` — `from`, `to`, `type`, `class`, `path`, `line` of each declared reference that is a
graph edge — sorted by (`from`, `type`, `to`, `path`, `line`). `cycles: Vec<CycleComponent>` (as in
ValidateResult). `findings: Vec<Finding>` (the validation findings; empty exactly when the export
is complete apart from input errors). Containment is not an edge. Ambiguous, unresolved,
self- and unknown-type references are not edges; documents without a usable or with an
ambiguous ID and ambiguous sections are not nodes.

### ImpactEntry

`address`, `distance: u32` (≥ 1), `class` (`hard` / `soft`), `via: Vec<Location>` (every reference
that reaches this entry at its shortest distance). Sorted by (`distance`, `address`). Direct
(distance 1) and transitive entries are in separate lists.

Entries are the affected addresses that are the source of a hard reference to an affected
address; changed items (FR-015) are never entries, and addresses reached only through
containment (the file of a dependent section) are not entries. `via` holds every reference on a
shortest path to the entry, including a reference of one of its sections when the entry is
reached through that section (containment costs 0). In the `soft` list every entry has
`distance` 1 and `class` `soft`; an address that is a hard dependent is listed only once, as hard.

### TargetError

Why `impact` refused its target: `rule` (`ref.unknown-target`, `ref.unknown-anchor`,
`ref.ambiguous-target`, `ref.deleted-target`, `ref.malformed`, `id.missing`, `id.format`),
`value` (the target), `message`, `fix`, optional `suggestion` (the closest existing, unambiguous
ID, anchor of the same file, or corpus path, by the R14 distance rule).

### OutputError

An entry of the envelope's `errors` list: an input or schema error that is not a finding
(exit codes 3–5). All fields are always present; optional ones are `null` when not applicable.

| Field | Type | Notes |
|-------|------|-------|
| `kind` | `String` | `schema`, `no-corpus` (exit 3: no `plumb.toml` found); `no-baseline` (exit 4: `stale` without a lock or `--baseline`); `input`, `lock`, `acks` (exit 5; `acks`: a malformed `plumb.acks` line). `usage` is reserved (exit 2). |
| `path` | `Option<RelPath>` | Corpus-relative path (`plumb.toml` for schema errors, `.` for the root); `null` for `no-corpus` and `usage`. Never absolute. |
| `line` | `Option<u32>` | 1-based line, when the error has one (lock entries). |
| `key` | `Option<String>` | Dotted `plumb.toml` key, for schema errors. |
| `code` | `Option<String>` | Stable machine-readable category, for schema errors (e.g. `missing-key`, `invalid-glob`, `unreadable`). Additive in format 1. |
| `message` | `String` | Human-readable text; deterministic, no absolute paths. |

Errors are sorted by (`kind`, `path`, `line`, `key`, `code`, `message`).

### StaleEntry

`dependent: Address`, `dependency: Address`, `baseline_fp`, `current_fp` (or `deleted`),
`status`: `unresolved` / `updated` / `acknowledged`. Sorted by (`dependent`, `dependency`).

An entry exists for each current hard reference (`dependent` = its source) whose target is in
the baseline with a different fingerprint, or is in the baseline and no longer in the corpus
(`deleted`). A target that is not in the baseline is new and never stale (FR-025d). `updated`:
the dependent's fingerprint differs from its baseline entry, or it has none; otherwise
`unresolved` (`acknowledged` with US4). Ambiguous addresses are not compared (validation reports
them).

## Files on disk

### Lock (`plumb.lock`)

See [contracts/lock-format.md](contracts/lock-format.md).

| Entry | Fields |
|-------|--------|
| header | `plumb_lock` (format version) |
| `node` | `addr`, `path`, `fp` — one per file and anchored section; file nodes also carry `src`, the source hash (128-bit BLAKE3 of the normalized content: `\r\n` → `\n`, leading BOM removed — never raw disk bytes), which defines "touched file" (FR-024) |
| `edge` | `from`, `type`, `to` — one per resolved reference (a graph edge, hard or soft; references with findings such as an unknown or ambiguous target are not written) |

**Lifecycle**: written only by `plumb lock` (after the completion check passes) and rewritten by
`plumb rename-id`. A new address has no entry (never stale); a removed address disappears at the
next lock (FR-025d). Never hand-merged (FR-025c).

### Acknowledgement (`plumb.acks`)

See [contracts/lock-format.md](contracts/lock-format.md) (`plumb.acks` section).

| Field | Notes |
|-------|-------|
| `dependent` | Address of the stale source. |
| `dependency` | Address of the changed target. |
| `fp` | Dependency fingerprint being acknowledged. |
| `reason` | Non-empty text. |

**State transitions**:

```text
             ack (dependent stale vs dependency, reason given)
  (none) ───────────────────────────────────────────────► active
  active ── dependency fingerprint changes ─────────────► inert (no effect; dependent stale again)
  inert ─── plumb ack --prune (fp ≠ fp in current lock) ─► removed
  active/inert ── plumb rename-id ──────────────────────► same state, addresses rewritten
```

Lock never removes entries (FR-030).

### Edit plan

`new`, `link` and `rename-id` produce an `EditPlan` in the core: a sorted list of
`(RelPath, Vec<ByteEdit>)` plus new lock and acks contents. The CLI applies it (research R15), so
the core stays IO-free and every edit is snapshot-testable. Each `FileEdit` has `path`, `kind`
(`create` / `modify`), `before` (the normalized content the byte ranges refer to; empty for a new
file) and `edits`; the CLI refuses to apply a plan to a file whose normalized content on disk is
no longer `before`, and restores the file's CRLF line endings and byte-order mark. The command
result is `EditResult` (`edits`, `refused: Refusal`), see contracts/output-json.md.
