# Research: agent knowledge access (003)

Decisions for the open technical questions of [plan.md](plan.md). Each entry: decision, rationale,
alternatives. 001's and 002's research decisions stay in force (`specs/001-plumb-consistency-cli/
research.md`, `specs/002-agent-context/research.md`).

## R1 Text extraction for mentions

**Decision**: the existing single pulldown-cmark pass in `parse/markdown.rs` additionally records,
per document, a list of **text blocks**: one per paragraph, heading, table row (cells joined with a
boundary character, so no match spans two cells) and tight list item text. Each block holds its text, built from `Text` events with soft and hard breaks rendered as
one space and every excluded inline element (code span, inline HTML, autolink, image) replaced by a
single boundary character (`\u{0}`), plus an offset map from block text back to source byte offsets.
Link text is included; link and image destinations are not part of any `Text` event. Code blocks,
HTML blocks (including all marker blocks) and frontmatter produce no block. Each block records its
innermost section (or the file).

**Rationale**: one parse (the post-edit budget is dominated by reading and parsing, docs/benchmarks.md:
≈ 19 ms parse + graph and ≈ 67 ms end to end on 2,000 files); exact exclusion of code and markers is
already what 001 needs for marker recognition (FR-007e); matching across emphasis (`**grace**
period`) works because the block text joins adjacent `Text` events.

**Alternatives**: a second regex pass over raw text (cannot exclude code and markers exactly);
matching per `Text` event (misses terms split by emphasis).

## R2 Matching addresses, names and terms (no new dependency)

**Decision**: build one `MentionIndex` per run from the graph and schema:
- **addresses**: a hash map from every unambiguous document ID to its node, and per document the
  set of unambiguous anchors;
- **names** (FR-001a): a map from first token to candidate names (full string, documents carrying
  it); a value carried by more than one document goes to `ambiguous_names` instead;
- **terms** (FR-002): normalized terms (001 `TermsDef` normalization) keyed by their first word,
  only terms declared in exactly one file.

The scanner walks each block once over **tokens** (maximal runs of ASCII letters, digits, `-` and
`_`) and **words** (maximal runs of Unicode letters and digits, for terms):
- at a token: if it equals an ID, try `#` + following token as an anchor of that document
  (longest); else try names starting with this token (full string compare plus end boundary);
- at a word: try terms starting with this word (normalized compare over the following words);
- candidates at the same start are ranked by length, then address > name > term; the winner
  consumes its range (leftmost-longest, FR-003). Line and column (1-based, Unicode scalar values)
  come from the offset map.

Cost is linear in text size times the small number of candidates per first token. No
aho-corasick dependency (Principle VIII); it would be the fallback if R13's measurement fails.

**Rationale**: exact, case-sensitive for addresses and names, normalized for terms, deterministic,
no heuristics (Principle I); token boundaries give FR-001's "longer token" rule for free
(`rule-payment-terms-v2` is one token).

**Alternatives**: aho-corasick (a dependency for something a hash lookup does in linear time);
regex alternation of all IDs (compile cost per run on 2,000 IDs).

## R3 Linked and marked status

**Decision**: per document, precompute for every node N of the document the set of reference
targets declared by N and its ancestors (file plus enclosing sections), as addresses. A mention of T
at N is **linked** if some target U in that set satisfies `U == T`, or U encloses T (U is T's file,
or a section on T's ancestor chain), or T encloses U (same document and U's anchor is a descendant of
T, or T is U's file). Ancestry uses the section tree already built by `parse/sections.rs`. References
of any type count, including references that have findings but resolve (a reference that does not
resolve is not in the graph and does not link). A mention is **marked** if a mention marker naming T
or an enclosing node of T applies (R4). Linked wins over marked (a marker made redundant by a later
reference is reported as unused).

**Rationale**: FR-005/Q3; linear (each mention checks a small set by address prefix).

## R4 Mention marker parsing

**Decision**:
- `parse/markers.rs` recognizes the keyword `mention` (reserved like `anchor`), argument
  `doc-id ["#" anchor-id]`. The schema parser rejects a reference type named `mention`
  (`reserved-name`, exit 3).
- **Marker block** (001 placement): a `mention` line is allowed like a reference marker; it does not
  require an anchor marker (it creates no reference) but, like references, needs the heading to have
  an anchor when other references exist (unchanged rule). Scope: the section and its subsections.
- **Inline** (`inline_html` in `parse/markdown.rs`): a `plumb:mention` comment inside a paragraph,
  heading, table row or list item text is no longer `marker.misplaced`; it is recorded with its block.
  Scope: mentions in that block. Every other inline `plumb:` comment stays `marker.misplaced`.
- A standalone `plumb:mention` HTML block outside a marker block is `marker.misplaced`; a
  `plumb:mention` comment that does not parse is `marker.malformed` (001 rules unchanged).
- Markers naming an unknown or ambiguous address, or covering no mention, are **unused** (listed
  by `mentions --all`, never a finding).
- Mention markers are not references: they are not in `refs`, not graph edges, not counted by
  constraints, not in fingerprints' reference handling (they are part of the section text like any
  marker line, 001's fingerprint rules apply unchanged).

**Rationale**: Q1 decision C; no change to existing findings except that a previously misplaced
inline `plumb:mention` comment becomes valid (no 001/002 fixture contains one; checked by T004).

**Checked** (T004, 2026-11-27): no file under `tests/fixtures/`, `examples/` or `schemas/` of this
repository, and none under the eval repository's `evals/agent/` (the `kb` and `nist` schemas of
R15 and the copies in its recorded runs), contains a `plumb:mention` comment or a
`[ref_types.mention]` reference type. The change of the inline comment's meaning and the new
reserved name affect no existing corpus.

## R5 Inbound mentions in the post-edit hook and impact

**Decision**: inbound mentions (FR-010 (b), FR-011) need the mentions of the changed or queried
items anywhere in the corpus. The hook already parses every corpus file (no cache). The scan runs
over all documents with a **prefilter**: a document is scanned only if its raw text contains (as a
plain substring) the ID of a mentioned-item candidate, one of its names, or — when terms are
enabled — the lowercase form of one of its terms on the lowercased text. The prefilter only skips
work; the result is identical to a full scan (tested by T020 against the full scan on fixtures and
the generated corpus).

**Rationale**: keeps the hook far below 200 ms even with term mentions on every file; exactness is
preserved because a document without the substring cannot contain a match.

**Alternatives**: a persistent mention index (an on-disk cache; allowed only as an optimization and
unnecessary at this size).

## R6 Coverage traversal (linear, exact)

**Decision**: generalize the propagation predicate of `graph.rs` (hard reference or containment) to
a `RefFilter` (set of reference type names; `class:hard`/`class:soft` expand to names). Per-item
semantics (FR-016) is defined by the existing `requirements` (upstream) and `impact` (downstream)
0-1 BFS with that filter and no soft special case (selected soft types are followed transitively).

Exact multi-source computation: a 0-1 BFS **from the Y set in the reverse direction** of the per-item
traversal, where every node keeps at most **two labels (distance, witness) from distinct witness
documents**. Rationale for two: a Y node in X's own document never covers X (spec FR-016, plan
decision 1), so X needs the nearest witness outside its own document; with two labels from distinct
documents, one of them is always outside X's document. Each node accepts at most two labels, so the
BFS is linear in nodes + edges. Containment edges cost 0 and are followed with the same direction
rules as requirements/impact (downward containment only for reached targets; X's enclosing items
contribute their own references). `--max-depth` prunes labels above the limit. Ties are broken by
witness address, so the witness and its path are deterministic; the path is rebuilt from
predecessor pointers stored with each label.

**Gate**: a property test compares, on every coverage fixture and on random queries over the
generated corpora, the multi-source result with the brute-force per-item traversal (SC-008). If
exact equality cannot be reached for an edge case, the fallback is batching X by document (one
reverse BFS per document of X that contains Y nodes), recorded here and in docs/benchmarks.md.

**Alternatives**: per-item BFS (quadratic: 2,000 × graph); including same-document witnesses
(requires unbounded label sets for exactness and makes "named by another document" questions need
an extra filter).

## R7 Selectors and field values

**Decision**: field values come from the parsed frontmatter (`parse/frontmatter.rs`), as written
(strings; `string-list` items; enums and dates as their string form). `=`/`!=` compare byte-exactly;
for lists, membership. A section inherits its file's type and fields. A field name must be declared
for at least one of the selected document types (or any type when none is selected), else the query
is refused (`unknown-field`, with the closest field name as suggestion, `hints.rs`). Unknown document
or reference types are refused like `link` refuses them. Selector syntax on the CLI:
`--from <type>[,<type>…]`, `--from-kind file|section|any`, `--from-where <field>=<value>` and
`--from-where <field>!=<value>` (repeatable); same for `--to`. An empty type list means all types.

## R8 Reference profile and suggestions

**Decision**: counts come from graph edges (document type of an endpoint = its file's type;
`(none)` for untyped). Per-document min/max counts reuse the counting function of
`validate/constraints.rs` (references counted across frontmatter and all section markers, 001
FR-013a), so a suggested `min`/`max` is checked by exactly the code that validates it. Suggestion
rules are FR-023's; the "already stated" check compares with existing constraints of the same
`from`/`to` and a selector equal to the type (any limit) or `class:<class of the type>` (`forbid`
and `max` only; a class-level minimum does not state a minimum for one type). TOML text is rendered
by hand in canonical key order (`description`, `from`, `to`, `selector`, `min`/`max`/`forbid`) with
generated descriptions:
- forbid: `"No document of type <from> has a reference of type <ref> to a document of type <to>
  (observed by plumb ref-profile)."`;
- min: `"Every document of type <from> has at least one reference of type <ref> to a document of
  type <to> (observed by plumb ref-profile)."`;
- max: `"No document of type <from> has more than one reference of type <ref> to a document of type
  <to> (observed by plumb ref-profile)."`.

A test adds all suggestions to the schema and validates the same corpus (SC-009).

## R9 Declared-only statement

**Decision**: `impact` and `requirements` results gain `covers: "declared"`, `stale` gains
`covers: "declared-hard"` (additive). The text output renders it as one fixed final line:
- impact/requirements: `Covers declared references only; text that names an item without a
  reference: plumb mentions.`
- stale: `Covers declared hard references only; soft references never make anything stale.`

The MCP `guidance.message` appends the same sentence. The post-edit hook's dependents block ends
with the impact sentence.

## R10 Graph `fields`

**Decision**: `ExportNode` gains `fields: BTreeMap<String, FieldValue> | null` (string or list of
strings), file nodes only, declared fields of the document's type plus the terms field, as written,
in field-name byte order. Undeclared keys (findings) are omitted. Additive in format 1; the graph
JSON Schema documents it (FR-029).

## R11 MCP tools

**Decision**: three tools appended to 002's list, in this order: `coverage`, `mentions`,
`ref_profile`. Parameters:
- `coverage`: `from` and `to` objects `{doc_types?: [enum], kind?: "file"|"section"|"any", where?:
  [{field, op: "="|"!=", value}]}`, `via?: [string]` (enum of reference types plus `class:hard`,
  `class:soft`), `direction?: "upstream"|"downstream"`, `max_depth?`, `covered?: bool`, `limit?`;
- `mentions`: `targets?: [string]`, `touched?: bool`, `all?: bool`, `limit?`;
- `ref_profile`: `ref_type?` (enum).

Field names in `where` are not enums (they vary per type); the command refuses unknown ones.
Results, caps and guidance follow 002's MCP contract; uncovered and mention lists are cut at whole
entries above 40,000 characters with the truncation object.

## R12 Status next step

**Decision**: `StatusReport` gains `mentions: { touched: n, corpus: n }`; the next-step rule gains
kind `link-mentions` between `wait-on-user` and `lock`, with command `plumb mentions --touched`.
Touched files are 002's (fingerprint differs from the baseline lock, or new). Without a lock, every
file is touched (002 rule), so the corpus count drives it only then.

**Amended** (lead decision, US1 review): without a lock the counts are shown but `link-mentions`
is never the next step (every file is touched then); the next step stays the first lock.

## R13 Performance (checked first)

**Decision**: before any story work, task T003 measures on the seed-1 2,000-file generated corpus,
extended with mentions by the generator (`--mentions`: a fixed share of sections naming IDs, names
and terms): text-block extraction, index build, full scan, and the inbound scan with prefilter for
one changed file. Targets: full scan < 150 ms (so `mentions` < 2 s with margin), post-edit hook
end to end < 200 ms. Results go to docs/benchmarks.md; gungraun benchmarks are added for
`mentions` (full), the post-edit path with mentions, `coverage` (L3 shape) and `ref-profile`.
Stop and report if the hook exceeds 120 ms end to end (leaves margin for slower hardware).

**Measured** (T003, 2026-11-27, docs/benchmarks.md "Mentions (003)"): on
`plumb_fixtures::with_mentions(1, 2000)` (23,269 text blocks, 2,186 mentions) the full scan takes
41.5 ms, the index build 1.7 ms, the inbound scan with prefilter 0.6 ms for a rule file and 9.7 ms
for a definition file (lowercase prefilter for its terms); text-block extraction adds about
0.4–2 ms to the parse. The post-edit hook end to end with the mention work added (measurement
build) is about 103 ms median against about 101 ms without it. Both are under the stop rule (120 ms
hook, 150 ms scan); the design stands without the aho-corasick fallback. The prefilter checks the
documents' text blocks rather than the raw file text: a name split by emphasis or written with an
entity is in the block text but not in the raw text, so only the block text keeps the result
identical to the full scan.

## R14 rename-id

**Decision**: `edit/rename.rs` already rewrites reference markers by keyword; `mention` markers
(block and inline) are rewritten with the same address rule. Inline occurrences are located by the
recorded comment range.

## R15 Eval re-run (lead, eval repository)

**Decision**: harness changes on branch `002-agent-eval` only:
- part 1/2 kb: `proc-dunning#step-2` text names `rule-payment-terms#standard-term` (declared
  references unchanged), re-locked with the new plumb;
- part 2 L3 and part 3 cov-* in the scripts-blocked variant (A / `plugin`) with the new plugin;
- part 3a AU: schema plus `plumb ref-profile` suggestions computed on the reference conversion of
  the other families; and a deterministic replay of the two recorded wrong `enhances` links;
- part 2 Q1/Q2 and part 1 S1 with the changed fixture.
Scoring, rubric and graders as before; results in `evals/agent/results/after-003.md`.
