# Research: register precision (007)

Phase 0 of [plan.md](plan.md). Every item records the decision, the rationale and the
alternatives considered. Code references are to `main` at 0.1.2 (commit `30b943a`).

## R1. Where the definition rule lives today, and how forms are applied

**Today**: `numbering::defining_form(block)` (crates/plumb-core/src/numbering.rs) accepts a
top-level non-header `TableRow`, a top-level `ListItem` and a `Heading` of level ≥ 2, and rejects
every `Paragraph`. It is called by `definitions_in` (used by `KeyIndex::build` for citations and
`numbering.duplicate`, and by `parse::parse_document_with` for entries) and by
`containing_address` (the suggestion for an entry address that names no entry). So one function
decides definitions for every consumer (spec FR-007).

**Decision**: `defining_form` takes the compiled numbering and the document:
`defining_form(n, doc, block) -> Option<Form>`; the block's `BlockForm` maps to a `Form`
(`TableRow`, `ListItem`, `Heading`, `EmphasisLine`), and the result is `Some` only when that form
is in `n.forms` and the block passes the section filter (R2). `CompiledNumbering` gains `forms`
(a small bit set) and `sections` (R2). `defined_key` gains the emphasis case (R3). The default
`forms` is `{TableRow, ListItem, Heading}`, so the decision for every 0.1.2 schema is unchanged
bit for bit (guarded by `guard_007`).

**Alternatives considered**: a second filter in each consumer (four places to keep in step,
Principle II); a separate "definition table" config listing columns or list names (more schema
surface than the evidence needs).

## R2. Section restriction: address model and range test

**Decision**: `sections` holds 001 section addresses `<doc-id>#<anchor>`, parsed with the
existing `Address` parser at schema load (a file or entry address, or a parse failure, is the
schema error `invalid-value`). `CompiledNumbering.sections: BTreeMap<String, BTreeSet<String>>` (document ID → anchors).
For a register document whose ID is a key of that map, a block counts only when its start offset
lies in the range of a section of that document whose anchor is in the set and is declared once
(`Document.sections[i].range`, heading to the next heading of the same or higher level, so
subsections are included). An anchor declared twice (already `anchor.duplicate`) matches no
section.

**Rationale**: plumb names sections only by explicit anchors (001); heading slugs are not
addresses anywhere (006/FR-013 ignores them) and change when a heading is retitled. An address
names one register, so restrictions are per register, and registers not named keep 006 behaviour.

**Alternatives considered**: heading slugs (no slug algorithm in plumb, unstable under edits);
bare anchors applied to every register (ambiguous with several registers, and silent when a
register lacks the anchor); excluded sections instead of included ones (the evidence's register
has one definition area and several citing areas, and an allow-list fails loudly when the anchor
is missing).

## R3. Recognizing a leading emphasis

**Today**: the text collector (`parse/markdown.rs`, `TextCollector`) ignores
`Start/End(Emphasis | Strong | …)` events; the block text holds the rendered text only.

**Decision**: add `TextBlock.lead_emphasis: Option<Range<u32>>` (block-text offsets). When a
`Paragraph` block opens, the collector expects its first inline event; if that event is
`Start(Emphasis)` or `Start(Strong)` it records the block-text start (0) and tracks nesting until
the matching `End`, recording the end offset. Any other first event (text, code span, link,
inline HTML) leaves it `None`. Only top-level paragraphs are considered by the recognizer
(006 container rule, `TextBlock.top_level`). `defined_key` for the `EmphasisLine` form matches the
key at the trimmed start of the block text, as for other forms (including the code-span case),
and requires the match end ≤ `lead_emphasis.end` (spec FR-010 (c)). (0.1.4 amendment: a second
field `title_emphasis` records the second line's leading emphasis after a bold title line, by the
same state machine continued past the title; it moves to the second line only when the source
from the paragraph's start to the first break holds no line ending, so any inline construct whose
source spans a line ending cancels it; see data-model.md.)

**Rationale**: pulldown-cmark already delivers the emphasis events in the single pass; recording
one range costs nothing for other blocks and needs no second parse.

**Alternatives considered**: re-parsing the paragraph source for `*`/`_` delimiters (duplicates
CommonMark's delimiter rules, wrong for `*ADR*-12` and intraword underscores); accepting any
paragraph starting with a key (that is inference from position again, Principle V).

## R4. Emphasis-line entry range

**Decision**: in document assembly (`parse/mod.rs`, where entries are built), the entry range of
an emphasis-line definition is `paragraph start .. min(next heading start, next counting
definition block start, document end)`. "Counting definitions" are those of **every** numbering
of which the document is a register. To keep 0.1.2 schemas at today's cost and output,
`parse_document_with` keeps its entries-only list for creating entries and for the
misplaced-marker condition, and additionally receives the other compiled numberings; it
computes their definitions **only** for a document that is a register of an `entries = true`
numbering whose `forms` include `emphasis-line` (for every other document nothing extra is
scanned, so the `onboarding_*` benchmarks do not move). Heading starts come from the parsed headings. The managed
block is already outside all blocks (006/FR-002), so it never extends a range.

**Rationale**: ending at every heading keeps an entry inside one innermost section (006/FR-050),
so containment, lock and snapshot lines and change propagation stay a tree; ending at the next
definition of any numbering keeps entries disjoint, which `Document::entry_at` assumes.

**Alternatives considered**: ending at a heading of the same or higher level than the enclosing
section's heading (lets an entry contain subsections, inverting containment); ending at the next
blank line (a decision text has several paragraphs, as in the evidence).

## R5. Inline reference markers in emphasis-line entries; `link` position

**Today**: inline markers are attributed by `Document::entry_at(r.at)`, a range lookup; markers
outside an entry are `marker.misplaced`. `edit/link.rs::entry_edit` writes at the end of a row's
first cell or a list item's first line.

**Decision**: no attribution change: with R4's range, `entry_at` attributes every inline marker in
the entry's text to it (spec FR-013). HTML-block markers on their own line are not inline markers
and stay `marker.misplaced`. `entry_edit` already writes at the end of the key's line for every
non-table form, which is the end of the defining paragraph's first line; the one new case is a
first line ending in a backslash hard break (`*RFC-12 · accepted*\`), where the marker goes
before the `\` so the hard break is kept. The texts that say entries are "table rows and list
items" (`numbering::unknown_entry`'s fix, the misplaced-marker fix in `parse/mod.rs`, the guide's
entries paragraph and per-numbering "Entries:" line) name emphasis-line entries only when the
numbering concerned has `entries = true` and `emphasis-line` in its forms; otherwise they are
byte-identical to 0.1.2 (spec FR-030).

**Alternatives considered**: limiting markers to the defining paragraph (an extra rule that the
range lookup does not need, and a surprise for authors who add a reference below the text).

## R6. Path resolution with roots

**Today**: `mentions::resolve_path(index, from, c)` tries the mentioning file's directory, then
the corpus root; `MentionIndex::path_target` is its only production caller; the inbound
prefilter keys on the raw last segment (the file name), which roots do not change.

**Decision**: `resolve_path(index, roots, from, c)`, `roots` sorted by descending `dir` length
(ties impossible: duplicates are schema errors). Step 2 uses the first root `r` with
`from` starting with `r + "/"` (whole segments), and is skipped when that root is the file's own
directory (same lookup as step 1). Leading `/`: corpus root only, unchanged. The roots are taken
from `schema.mentions.path_roots` once per `MentionIndex`.

**Alternatives considered**: all containing roots, innermost first (more than one sub-project
level of relative paths is not in the evidence and makes a wrong match likelier); inferring roots
from instruction files (Principle V, spec FR-023).

## R7. The two findings

**Decision**: `numbering.unknown-section` in `validate/numbering.rs`, next to
`numbering.unknown-register`, same location (`plumb.toml`, line 1) and the existing
`Pending::closest` hint (anchors of that register, or document IDs). `path-root.unknown` in a new
`validate/path_roots.rs`: a root contains a corpus file when some corpus path starts with
`dir + "/"`; the hint is `Pending::closest` over the directories that contain corpus files. Both
are errors (plumb findings have one severity) and so make `plumb lock` refuse, like
`numbering.unknown-register`. Rule codes are added to `RuleCode` in Foundation; the JSON Schemas
that enumerate rule codes are regenerated (additive).

**Alternatives considered**: schema errors (exit 3): the schema must stay valid without a corpus
(`plumb guide`, `plumb new` and schema checks run on an empty corpus), as 006 decided for
`numbering.unknown-register`.

## R8. Guide text

**Decision**: `guide.rs::numbered_items` keeps its fixed paragraph and per-numbering lines; for a
numbering with non-default `forms` it adds "defined by: …" listing the forms in their contract
names and plain words ("an emphasized paragraph start"), and with `sections` "definitions only
in: `<addresses>`". A new function adds, only when `path_roots` is non-empty, a short "Paths in
sub-projects" paragraph listing each root's `dir` and description and the resolution order. No
text changes for schemas without these keys (FR-030, FR-032).

## R9. Performance

**Decision**: no spike. The recognizer adds a bit test and, for restricted registers, a range
check per candidate block; the collector records one optional range per paragraph; entry-range
computation is linear in a register's blocks; path resolution adds at most one map lookup per
candidate path. Polish adds gungraun cases (`register_precision_*`: a 10,000-line emphasis-line
register with `sections` and `entries = true`; path mentions with two path roots on the
2,000-file onboarding corpus) and confirms the 3% gate on existing cases.

## R10. Fixture design

**Decision**: one hand-written corpus `tests/fixtures/register-precision/` (about 25 files) with
`plumb.toml` declaring all three features, plus `variants/` schemas: `none.toml` (0.1.2
equivalent: both numberings, no `forms`, `sections`, `entries` or `path_roots`), `us1.toml`
(`none.toml` plus `adr`'s `forms` and `sections`), `us2.toml` (only the `rfc` numbering, with
`emphasis-line` and `entries = true`: without the `adr` numbering its false duplicates cannot
block `lock`, so US2 is testable without US1), `us3.toml` (no numberings, plus `path_roots`:
testable without US1 and US2). Tests copy
the corpus to a temporary directory with the chosen schema (the 006 `numbering/variants/`
pattern). The truth set lives in `expected/`: `duplicates-0.1.2.json` (the false duplicates
reproduced with `none.toml`), `undefined.json` (the planted dangling citations per numbering),
`key-mentions.json`, `path-mentions.json` (every path mention below `services/billing/` with
its expected target), `entries.json`. The broken fixture
`tests/fixtures/register-precision-errors/` has one schema per schema error under `schemas/` and
a corpus with two real duplicate pairs (two `ADR-7` table rows inside the definition section
`decisions#adr-log`, and `RFC-5` as an emphasis line and a table row), three unknown section
addresses, an anchor declared twice in a second register of `adr` (`decisions-archive`, also named
in `sections`, so the `ADR-7` section stays intact), and one misspelled path root.

**Check (T005)**: no existing schema uses the new keys: no `forms`, `sections` or `path_roots`
key in any `*.toml` of `tests/fixtures/` (outside `register-precision*`), `examples/` or the
schema generated by `crates/plumb-fixtures` (the onboarding benchmark corpus). No register of an
existing fixture (`entries`, `entries-errors`, `numbering`, `numbering-schema-errors/unknown-register`,
`onboarding`, `review-apply`) or of the generated onboarding corpus has a paragraph that starts
with emphasis (`*`, `_`, `**`, `__`): emphasized keys occur only in table cells (`numbering`:
`**ADR-12**`, `_ADR-13_`) and list items (`**B20**`), which keep their 006 forms. So the opt-in
`emphasis-line` form changes nothing for them, as `guard_007` confirms.

**IDs (T001)**: plumb IDs are `<id_prefix>-<slug>` with a non-empty slug, so the spec's example
ID `decisions` cannot be a document ID. The fixture's root register is `decisions-log`
(type `register`, prefix `decisions`, which also gives `decisions-archive` in the errors
fixture), its definition section `decisions-log#adr-log`; `billing-decisions` is kept (type
`billing`). The spec's and contracts' `decisions#adr-log` examples stand for this address.
