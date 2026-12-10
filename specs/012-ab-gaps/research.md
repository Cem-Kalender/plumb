# Research: 0.1.10 gaps from the 0.1.9 trial

Decisions made at plan time. The ten clarify answers are in spec.md (Clarifications); this file
does not repeat them. Each concern gets one general rule stated on structure; every constant
comes from an existing rule (D² > N from 010/011, 006's defining forms, 011's suffix rule), never
from tuning on a corpus. Every claim about current behaviour below was checked against the code
at c1d5710 and, where marked "(observed)", by running plumb 0.1.9 on a scratch corpus.

## R1 Not-a-link records by containment (US1, FR-001–FR-003)

- **Current code**: `MentionIndex::build` (`crates/plumb-core/src/mentions.rs`) loads
  `dismissals: BTreeSet<OwnedKey>` from `notlinks::keys`; an occurrence is dismissed by exact
  membership of (source, target, text) in three places: `MentionIndex::statuses_doc` (mentions),
  `MentionIndex::undefined_status` (undefined citations) and `MentionIndex::path_status`
  (unresolved paths). `dismissed()` collects the keys of dismissed occurrences, and
  `notlinks::unused` / `notlinks::prune` treat every record whose key is not among them as unused.
  Observed: after `plumb anchor note-a Details` the record (`note-a`, `note-b`, `note-b`) still
  dismissed the occurrence above the heading but not the one below it (now `note-a#details`),
  and (`note-a`, `reg-dec`, `B2`) became unused and `notlink --prune` removed it (both its source
  and, after `plumb anchor reg-dec Log`, its target had moved: a key mention's target is the
  innermost anchored section containing the definition, `MentionIndex::definition_item`).
- **Decision**: replace the set by a record index grouped by text:
  `RecordIndex { by_text: BTreeMap<String, Vec<RecordRef>> }` with each record's `from` and `to`
  as written and parsed. `MentionIndex::applying(source, target_key, text) -> Vec<usize>`
  returns the records with that text whose `from` contains `source` (`from == source`, or `from`
  is in `Document::containers(source)` of the source's document) and whose `to` contains the
  target (`Document::containers` of the target's document for an address; string equality for
  `<numbering>:<key>` and `path:`). The three status sites call it; an occurrence is dismissed
  when the list is non-empty (and it is neither linked nor marked). `dismissed()` becomes
  `used_records()`: the owned keys of every record that applied to an occurrence it dismissed
  (spec FR-002: dismissed by it); `notlinks::unused` and `prune` take that set unchanged (their
  API compares record keys). Occurrences that are never dismissed stay so: undefined citations of
  a numbering with `undefined = "finding"` (006 FR-035) and paths under
  `unresolved_paths = "finding"` (008 FR-014), so records applying only to them stay unused.
- **`plumb notlink`** (`notlinks::notlink`): `mentions::status_of` becomes
  `mentions::covered_statuses(corpus, parsed, key) -> Vec<MentionStatus>`: the statuses of every
  occurrence the key would apply to, scanning only the document of `from` (only it can hold such
  occurrences, as today); the refusal order is FR-003's. `citation_state` and
  `unresolved_state` get the same containment.
- **Cost**: only occurrences whose text has a record are tested; a test walks the source's
  container chain (at most 6 sections and the document) and the target's: bounded, no corpus
  scan. `crate::work::lookup` accounting kept.
- **Upgrade effect**: a 0.1.9 record keyed on a document now also dismisses the occurrences with
  its text in that document's anchored sections, and one keyed on a document `to` those of its
  sections and entries (spec D6, D12). Listed in the CHANGELOG and, for the fixtures, in
  `guard_012.expected` (R11).
- **Alternatives**: (a) migration, `plumb anchor` rewriting the records it affects: needs a
  second writer in `anchor`, must split a document record into section records, and leaves
  decisions broken by anchors written by hand, by `rename-id` of a section and by merges;
  rejected. (b) exact keys plus an anchor refusal when records would move: blocks the discover
  loop; rejected.

## R2 The anchor's mention report (US1, FR-004–FR-007)

- **Decision**: `plan()` in `crates/plumb-core/src/edit/anchor.rs` already builds the applied
  corpus (`plan.apply(corpus)`) and parses it for its validation check. After the plan passes,
  a new `mentions::changes(before: (&Corpus, &Parsed), after: (&Corpus, &Parsed), at: AnchorAt)
  -> MentionChanges` (new file `crates/plumb-core/src/mention_changes.rs`, which calls
  `MentionIndex` through `pub(crate)` entry points) computes the report:
  1. the **affected documents** A: the anchored file F; every document holding an occurrence
     (any status) whose mentioned item, or one of whose candidates or definitions (an ambiguous
     path's candidates, a path mention's `other_candidates`, an ambiguous key's definitions), is
     a node of F, before (inbound scan of the before index, targets every node of F; paths by
     F's file name, as `inbound_hits` prefilters them) or after (after index, targets every node
     of F including the new section); every document holding, before the write, a name
     occurrence of an item that carries the anchored heading's title as a name (that occurrence
     may become ambiguous);
     every document declaring a reference or a mention marker whose target is the new address
     (a broken reference that now resolves can link a mention, a marker can start covering one);
     and, when a numbering's `sections` or `binds` names the new address, every document (its
     definitions or bound regions change, and every undefined citation's `hint` of that
     numbering can change, spec D22): the whole-corpus case;
  2. for each document of A, the scan and classification of `MentionIndex::scan_doc` /
     `classify_doc` on both indexes, giving the mentions, undefined citations, ambiguous keys,
     unresolved and ambiguous paths, unused markers and (US3) local keys of A;
     `ambiguous_names` from both indexes (the list is built from the name tables, no scan);
     `unused_notlinks` for the records whose `from` is in a document of A (a record applies only
     to occurrences of the document holding its `from`). An `ambiguous_keys` element is one per
     (numbering, key, definitions) however many documents cite it, so when one appears in the
     scans of A on one side only, the report also checks the documents outside A whose text
     contains the key (a byte search for the key as written, or folded under a case-`ignore`
     numbering, then their scans on the unchanged side) before listing it as added or removed;
     this is rare (a title name that starts or stops consuming the key's text) and bounded by the
     documents holding that text;
  3. before-positions in F at or below the marker line move one line down; elements are matched
     within their list by place, (path, line, column) for occurrences, (path, line, target) for
     unused markers (plus, when two markers on one line name the same target, their order among
     them on the line: `UnusedMarker` has no column, so the order is the scan's source order,
     the source offset `MentionIndex::unused` returns beside each element), (path, key) for
     local keys, the whole element for ambiguous keys and names and for records;
     pairs equal in every member drop out; a pair at one place that differs in any member
     (source, target, text, status, `hint`, candidates, `other_candidates`, commands) is
     `changed`, and counted as `moved` when its only differing members are `source` and the
     commands built from it (`link_command`, `notlink_command`); the rest form `added` and
     `removed` (data-model.md `MentionChanges`, `MentionChangeCounts`).
- **Not in the report**: `common_terms` and `common_names` (spec FR-004). Each element carries
  corpus-wide counts (D, N, mentions) of one item. A change inside A moves them (an occurrence
  of a term in A that a new title name consumes changes the term's D), but their before value
  needs the item's mentions in every document, a full scan, and the after value too; restricting
  them to A would report wrong counts. `plumb mentions` remains their source. The anchored
  title's own D is different: see R4 (Anchor).
- **Exactness** (every reported list): a document outside A has the same text, its hits resolve
  against IDs, anchors, names, keys and paths that the write did not change for it (no hit
  targets F before or after, no name hit can change ambiguity, no definitions or bindings it
  reads moved), its references and markers name nothing new, and the records that apply to its
  occurrences are the same; so its part of the mention state is unchanged. A reference that
  counts only after the write (a reference marker under the heading being anchored, ignored
  before with `anchor.required`, spec D26) has its source in F, so the mentions it links are in
  F, which is in A. The per-occurrence lists are unions of per-document parts, so A's parts give
  their difference exactly; `ambiguous_keys` is deduplicated across documents, hence step 2's
  check outside A; `ambiguous_names` comes from the indexes whole. SC-002 is tested by comparing
  the report with a full `mentions --all` diff of the reported lists (the public
  `mentions::mentions` with `MentionsRequest { targets: &[], touched: false, all: true }` before
  and after, every member of every element compared, `common_terms` and `common_names` left
  out; not the private `MentionIndex::everything()`) on every `ab012-*` fixture and on every
  heading of `semantic-anchor` and `ab012-titles` (property test `report_equals_full_diff`).
- **Cost**: two `MentionIndex` builds and two inbound scans (`MentionIndex::inbound_hits`, the
  prefiltered pass that `post_edit` uses, 15 ms at 2,000 files in docs/benchmarks.md T003 (p2)),
  plus the scans of A. A full `everything()` twice (about 2 × 45 ms in memory) would push
  `anchor` (112–137 ms today) past 200 ms. The budget class follows |A| (spec FR-009), with a
  numeric boundary: single-file while 10·|A| ≤ the number of documents (A ≤ 200 at 2,000).
  At the bound the report adds two index builds (2 × 1.71 ms, docs/benchmarks.md (n)), two
  prefiltered inbound scans (2 × 9.7–15 ms, (p2)) and the scans of A on both sides
  (2 × 200 documents × about 22 µs, the 45 ms full scan per document, ≈ 9 ms): about 43 ms on
  top of 112–137 ms, about 180 ms, under 200 ms (gate: `anchor_2000` with a small A and
  `anchor_2000_titles` with A = 200, wall clock under 200 ms, their `ir` increase recorded,
  R12). The bound is chosen to leave that margin; a larger fraction would let the scans of A
  approach the full-scan cost. Above it `anchor` is a corpus command, under 2 s, among them the
  two cases where A is every document: (a) a numbering's `sections` or `binds` names the new
  address (`anchor_2000_whole`), (b) the anchored document is a hub that every document
  mentions (`anchor_2000_hub`). Restricting the report to fit 200 ms there would drop real
  changes (definitions, hints and mentions of every citing document), which FR-004 forbids.
  (The `anchor_2000*` benches were superseded by the slim merge gate (PR #14, 2026-12-09); see R12.)
  |A| is computed by the report itself (the affected-document set), so each bench states its
  |A| in its header comment and asserts it once in its setup.
- **Notlinks**: the CLI loads `plumb.notlinks` non-strict (`crate::fs::load_notlinks(&root,
  &mut corpus, false)`, as `rename-id`); the core reports problems with
  `notlinks::advisory_state` (FR-007).
- **Dry run** (FR-005): `AnchorRequest.dry_run`; the CLI skips `apply_plan` when set; the result
  is the planned one with `created: false`, `dry_run: true`.
- **Alternatives**: counts only (rejected: the brief asks for every change); a full corpus diff
  (rejected: budget); a separate `plumb anchor --report` command (rejected: two commands for one
  write).

## R3 Title uniqueness (US2, FR-010)

- **Current code**: `name_tables` (`mentions.rs`) adds a title carrier for every anchored section
  (`doc.sections`, `heading_names::title` with the key of a counting `heading`-form definition,
  `heading_keys`); 008's rules 1–3 then resolve. Unanchored headings are not carriers, so the
  first anchor of a repeated chapter title creates a name (observed: two anchored `## Details`
  are listed in `ambiguous_names`; one anchored and one unanchored is a name).
- **Decision**: parsing keeps every top-level heading of level 2–6 it already collects for
  `build_sections` (`markdown::Heading`: level, line, start, text) as `Document.headings`
  (data-model.md `HeadingTitle`). `name_tables` counts titles over the documents of `ids`
  (usable, unambiguous IDs) with the same `title` function and `heading_keys` (keyed by document
  and heading start; a test checks `Heading.start` equals the definition block's `range.start`),
  under the heading entry's case (exact string, or `fold_name`); an anchored section is a carrier
  only when its title's count is 1. One count map, built once per index.
- **Rationale**: the ambiguity of a title must not depend on which identical headings happen to be
  anchored; with this rule anchoring never changes whether a title is a name, except for a title
  no other heading has.
- **Alternatives**: counting only anchored sections (0.1.9; the flood); counting per name scope
  (rejected: carriers are corpus-wide in 008, the scope is about mentioning files).

## R4 Common names and `quiet_names` (US2, FR-011, FR-012)

- **Decision**: mirror 011 R4/R5. In `mentions()`, in the loop over every mention that already
  counts terms, count per (mentioned item, carried value, source) the documents with an `unlinked`
  `name` mention and the mentions; `common_names()` beside `common_terms()` applies D·D > N and
  011 FR-023's narrowing. The carried value of an occurrence is the `NameCand.value` the scanner
  matched (exact spelling, or the smallest written spelling for a folded value).
- **Quiet**: `MentionsConfig.quiet_names` (+ `quiet_names_line` from the spanned parse,
  `key_line` as 011); each `NameCand` gets a `quiet` flag when an entry equals its value under its
  source's case. Today `MentionIndex::best_at` (`mentions.rs`, the per-length loop after
  `matched` is sorted) offers a name only when `resolve_names` gives one item and otherwise tries
  the next shorter length, so an ambiguous name consumes nothing. For a length group holding a
  quiet value, the loop instead offers `Cited::Nothing` at that length (011's quiet-term
  mechanism: it competes, consumes its text when it wins, adds no hit) when `resolve_names`
  gives an item or at least one carrier of the group is in scope for the mentioning document
  (the same scope test `resolve_names` applies to carriers), and stops; a group with no carrier in
  scope is skipped as today. Non-quiet groups are unchanged. Every consumer reads the scan, so
  all agree (spec FR-012, H21, H22).
- **Unknown entry**: `quiet-name.unknown` in a new `crates/plumb-core/src/validate/names.rs`
  (called from `validate/mod.rs`), using `mentions::carried_values(corpus, parsed)` (every field
  value and every title that FR-010 lets carry a name, with its source's case); suggestion by
  `hints::closest` over them.
- **Anchor** (FR-013): `title_name` from the after index's count map and, when it carries a name,
  D and N of the new section's name computed from the after state: D the documents holding an
  open name mention of it after the write, N the scanned documents (documents with a usable ID,
  known without a scan); never derived from the `added` list. D is exact over A: every open
  name mention of the new title after the write has the new section as its mentioned item (the
  title is a name of that section only, FR-010), a node of F, so the after inbound scan (which
  targets every node of F) puts its document in A, and the after scans of A see every such
  mention. Unlike `common_names` (R2, not in the report), no before value is needed: the name
  did not exist before the write.

## R5 Local key labels (US3, FR-020–FR-024)

- **Current code**: `MentionIndex::resolve_key` → `resolve_among` (step 1 a register's own
  definition, step 2 the pooled definitions of numberings with the document in scope); 008
  binding read first (`bindings.read_at`). Defining shapes: `numbering::block_form`,
  `numbering::defined_key` (private), used only for registers (`definitions_in`).
- **Decision**: `numbering::local_labels(n: &CompiledNumbering, doc: &Document) ->
  Vec<LocalLabel>`: for a document, every top-level block whose `block_form` is `TableRow`,
  `ListItem` or `Heading` (never `EmphasisLine`) and whose `defined_key` under that form matches
  n, with (key as written, folded key, line). `MentionIndex::build` computes, for every document
  that is a register of no numbering (`!numberings.iter().any(|n| n.is_register(doc))`) and every
  numbering that applies there (`numbering_applies`), the map `locals: BTreeMap<(doc, numbering,
  folded key), LocalLabel>`. In `resolve_key`, on the path without a binding (binding wins,
  FR-022), a key candidate at the token whose (doc, numbering, folded) is local makes the token a
  shadowed occurrence: it consumes up to the longest local candidate and returns
  `Cited::Nothing`, and the scan records it (`Scan.shadowed`) for the count.
- **Report**: `mentions()` builds `local_keys` from `locals` (first defining block per key) and
  the shadowed counts of the scans in scope; text via `render::mentions_summary`.
- **Consistency**: the scanner is the single place, so `strict_findings`, `status_counts`,
  `post_edit_block`, `inbound_hits`, `matched_ranges` and `plumb related` (which takes the scan's
  citations) agree (FR-024; spec K12, K13, K18, K21).
- **Cost**: per document and applying numbering, one `match_at` at the start of each top-level
  row, item and heading: linear; `mentions_full` gate within 3%.
- **Alternatives**: the enclosing section as scope (rejected in clarify: plans and logs cite
  their labels across sections); the numbering's `forms` (rejected: a register's forms say how
  it defines, not how other documents label); opt-in per numbering (rejected: the explicit
  override already exists, `binds`).

## R6 Other candidates of a path mention (US4, FR-030)

- **Current code**: `path_resolution::readings` (ranked bases: a leading `/` the corpus root only,
  `.`/`..` the file's directory only, else the directory, the containing path roots longest
  first, the corpus root), `candidates` (files with a usable, unambiguous ID, in rank order,
  deduplicated), `decide(cands, own, selected)` (marker, else the first, self tie →
  `Ambiguous`); only `MentionIndex::scan_paths` calls `decide`. Observed with 0.1.9:
  `` `CLAUDE.md` `` in `svc/guide.md` is a mention of `svc/CLAUDE.md`, `` `/CLAUDE.md` `` of the
  root file, `[x](CLAUDE.md)` in `svc/CLAUDE.md` an ambiguous path (destinations are read like
  code spans).
- **Decision**: resolution is unchanged (`readings`, `candidates`, `decide` untouched). In
  `scan_paths`, when `decide` returns `Mention(i)` and no marker selected (`selected` is
  `None`), the other entries of `cands` become the hit's `other_candidates` (path from
  `parsed.documents[c].path`, address from `targets[c]`, sorted by path); `Hit` carries them to
  `Mention.other_candidates` and the review line (union over its locations). Render and hook add
  one line per other candidate with the marker that selects it.
- **Rationale**: the nearest reading is released, deliberate behaviour (006, 007, 008) and
  changing it would make paths that resolve today ambiguous; the trial's error was a silent
  choice, so the fix is to show the alternative where the agent decides (the mention line, the
  review line, the hook) and to let an explicit marker choose. No new syntax: `/` and `./`
  already exist (008 FR-001).
- **Alternatives**: reporting every multi-candidate path as ambiguous (the first clarify answer;
  rejected at analyze round 1: it changes released outcomes and forces a marker on every
  correct nearest reading); a link destination's directory reading deciding (rejected with it).

## R7 Markers in table rows, suffix selection, stray markers (US4, FR-031–FR-033)

- **Table rows** (observed: `| x | y | <!-- plumb:see-also note-a -->` gives no finding and no
  edge; the same marker inside the last cell is `marker.misplaced`; a mention marker after the
  row is not even an unused marker): pulldown-cmark drops cells beyond the header's count. In
  `crates/plumb-core/src/parse/markdown.rs`, at `Event::End(TagEnd::TableRow | TagEnd::TableHead)`
  the collector looks at the source from the end of the row's last emitted cell to the end of the
  row's last line; each plumb comment there is handled as inline HTML of the row's last cell
  (`inline_html(…, entry_place = true)` for reference markers, which document assembly turns into
  an entry's reference or `marker.misplaced`; mention markers into the row block's
  `inline_markers`). Unit tests pin the source range pulldown-cmark reports for such rows.
- **Suffix selection**: `hints::SuffixIndex` (011) gives the corpus files whose path ends with the
  written path's normalised components; `scan_paths` resolves each inline marker of the block
  (`resolve_marker`) and lets it select a candidate (008) or a suffix match with a usable ID
  (`within` the file). With no reading candidate, a selecting marker turns the would-be
  unresolved path into a marked (or linked) mention; `is_unresolved` is checked after selection
  (today the `cands.is_empty()` branch of `scan_paths` runs before any marker is read, the
  comment there citing 008 FR-011's "A marker never makes it resolve", which FR-031 replaces).
  Observed with 0.1.9: `` `runbook.md` `` with a marker naming `deploy/runbook.md`'s ID is an
  unresolved path (hint `deploy/runbook.md`) and the marker `covers-nothing`.
  The index is the existing lazy `MentionIndex.suffix_hints` (`OnceLock`), built only when a
  block with a path has a marker.
- **Stray markers**: `Scan.block_paths: BTreeMap<block, Vec<BlockPath>>` (text and candidate
  paths of each path occurrence) feeds `MentionIndex::unused`: a marker with reason
  `CoversNothing` in such a block whose node's document is in no candidate and no suffix match of
  them becomes `UnusedReason::NotACandidate` with `paths`; `mentions()` lists those in every mode,
  `post_edit_block` returns those of the edited file, `render`/`hook` print them.

## R8 Generated files (US5, FR-040–FR-046)

- **Schema**: `CorpusDef.generated: Vec<String>` and `generated_line` (`schema/parse.rs`, the
  `[corpus]` known keys gain `generated`; globs checked with `GlobBuilder::literal_separator`,
  as `scope::CompiledScope`); `Corpus::is_generated(&RelPath)` over a `GlobSet` compiled once.
- **Writers**: one guard `edit::generated_refusal(corpus, plan: &EditPlan) -> Option<Refusal>`
  over `plan.files` (every `FileEdit` path), called by `edit::link::link`, `edit::rename::rename_id`
  (listing every generated file, `related`), `edit::new::new_doc` and
  `edit::anchor::plan` (as an `AnchorRefusal` with rule `generated.file`). `review::apply` does
  not call `edit::link::link`: it builds each line's edit from `syntax_checks`, `source_document`
  and `text_edit` (`crates/plumb-core/src/review.rs`), so it gets its own explicit guard: a line
  whose source document's file is generated is refused before `text_edit` with
  `link_refusal(n, &refusal)` (`review.link-refused`, rule `generated.file`), as `link` would
  refuse it. `plumb guide` (`crates/plumb/src/commands/guide.rs`, which reads `plumb.toml`
  only) refuses a target that is a corpus file (`fs::is_corpus_path`) matching `generated`,
  before `write_guide`; `view` already refuses every corpus file (004 FR-003). The corpus batch of
  `crates/plumb/src/commands/plugin.rs` (`batch.plan`, the managed-block `BlockEdit`s of
  `plumb_core::plugin`) refuses a generated instruction file; `edit::adopt` adds
  `Skipped { reason: "generated" }` before its other checks.
  `RuleCode::GeneratedFile` (`generated.file`) is a refusal code only:
  validation never emits it (as `anchor.*` codes in 010, but in `RuleCode` because `Refusal.rule`
  is a `RuleCode`).
- **Validation**: `generated.marker` in `validate/markers.rs` over the marker lines parsing
  recorded for a generated document (anchor markers, valid or rejected; reference markers of
  headings and entries; mention markers of marker blocks and inline); `generated.unknown` in a new
  `validate/generated.rs` (line from `CorpusDef.generated_line`).
- **Outputs**: `Mention.generated` set in `MentionIndex::mention`; the review line in
  `review.rs`; `plumb_related::segments::Segment.generated` with `anchor_command: None`,
  `anchor_name_required: false` and `anchor_hint: None` (no `anchor:` text line, spec FR-045),
  carried into `plumb_related::rank::Candidate.generated` by `Candidate::of` (the JSON of
  `related` entries and `sections` segments);
  `crates/plumb/src/hook/mod.rs` `post_edit` line; `guide.rs` a new `## Generated files`
  section directly after `## What plumb's results cover`, printed only when `generated` is set;
  `draft.rs` `CORPUS_Q`.
- **Alternatives**: inferring generated files from a header comment or folder name (rejected:
  words and conventions; Principle V); `type:` entries (rejected: generation is a file property).

## R9 Superseded nodes (US6, FR-050–FR-055)

- **Decision**: `RefType.replaces: bool` (`schema/parse.rs` `ref_types`, key `replaces`). New
  `crates/plumb-core/src/superseded.rs`: `Superseded::build(parsed, schema)` walks the graph's
  `EdgeKind::Ref` edges whose type has `replaces`, mapping target → sorted sources;
  `Superseded::of(&Address, &Parsed) -> Vec<Address>` unions the map over the address and
  `Document::containers` of it. Validation (`validate/superseded.rs`, `RuleCode::RefSuperseded`):
  for every hard `EdgeKind::Ref` (location `loc`) whose target is superseded and that FR-052 does
  not exempt. Outputs: `ImpactEntry.superseded_by` and `ImpactResult.superseded_by`
  (`impact.rs`), `RequirementEntry.superseded_by` (`output.rs`) and
  `RequirementsResult.superseded_by` (`requirements.rs`), `ExportNode.superseded_by`
  (`export.rs`, the `graph` JSON); `render::entry_line` and `render::requirement_line` append
  "(superseded by …)", which the hook's blocks use.
- **Alternatives**: a numbering status field (rejected in clarify); a finding for soft references
  (rejected: history and see-also references to old rules are legitimate).

## R10 Rule and error codes

New validation rules (`RuleCode`, contracts/findings): `quiet-name.unknown`, `generated.marker`,
`generated.unknown`, `ref.superseded`; refusal-only `generated.file`. New schema error codes:
`quiet-names-without-names`, `duplicate-quiet-name`, `duplicate-generated` (repeated entries of a
list key get their own code, as 011's `duplicate-quiet-term`; malformed values stay
`invalid-value`). New unused reason `not-a-candidate`. New JSON member on mentions and review
lines: `other_candidates`.
`RuleCode::ALL` grows from 51 to 56.

## R11 Guards and the survey of existing fixtures

- **guard_012** (`crates/plumb/tests/guard_012.rs`, harness as `guard_011`): every fixture corpus
  with a `plumb.toml` (`semantic-*`, `followups-*` and `ab012-*` excluded), the same commands and
  host hooks, plus `related --all --format json` on the related fixtures (`semantic-anchor`,
  `semantic-gold`, `semantic-related`, `followups-paths`, `followups-terms`), FNV-1a hashes,
  blessed on c1d5710 code in Setup. Unlike guard_011, 012 changes
  existing outputs by design, so the guard reads `guard_012.expected`: per (fixture, command), the
  story allowed to change it, from the survey below. A listed hash may differ only after its
  story's checkpoint and is re-blessed there, the diff reviewed member by member; every unlisted
  hash must stay equal through every phase.
- **Survey** (Setup task, on c1d5710 code, written to `guard_012.expected` with one comment line
  per class): (a) records that start to apply by containment (fixtures with `plumb.notlinks`);
  (b) titles carried by anchored sections that another heading shares (fixtures with
  `headings = true`: `resolution-titles`); (c) blocks of a defining shape starting with a key in
  documents that are no register (every fixture with numberings); (d) path mentions resolved by
  the ranking with two or more candidates (they gain `other_candidates` in `mentions --all` and
  the post-edit hook's mention lines; no outcome changes), and markers that become
  `not-a-candidate` (`resolution-paths` rows P17 and U10) or select a suffix match; (e) plumb
  comments after a table row's last cell; (f) `replaces`, `generated` and `quiet_names` are new
  keys, so no existing fixture changes by US5, US6 or FR-012; (g) `related --all` on the related
  fixtures where a pair moves in or out of `excluded.mentioned` (a record now dismissing by
  containment, a title no longer a name, a local label, a marker selecting a suffix match: US1–US4,
  spec FR-061); (h) `guide` text: the numbering sections of every fixture with numberings (US3,
  FR-025), the mentions section where `headings = true` (US2, FR-014), the path sections where
  `path_roots` or `unresolved_paths = "finding"` is set (US4, FR-034).
- **guard_012_paths** (`crates/plumb/tests/guard_012_paths.rs`, SC-005): for every fixture
  corpus with a `plumb.toml` (`semantic-*` and `followups-*` included, `ab012-*` excluded),
  `plumb mentions --all --format json`'s path elements: `entries` of kind `path`,
  `ambiguous_paths` and `unresolved_paths`, each with `other_candidates` removed (the only 012
  path addition) and compared whole with `guard_012_paths.golden.json` (readable JSON, not
  hashes). The golden is blessed once in Setup on the unchanged tree at c1d5710
  (`PLUMB_GUARD_012_PATHS_BLESS=1`), so it is the 0.1.9 output, before any story; it is never
  re-blessed. The only differences allowed are listed by (fixture, path, line, column) in
  `guard_012.expected`: a status that becomes `dismissed` because a record applies by
  containment (US1, class (a)), and an outcome a marker changes (US4 FR-031 suffix selection,
  FR-032 table-row markers; class (d)/(e)); every other path element stays equal through every
  phase.
- **Older guards** (006, 007, 008, 010, 011) skip `ab012-*` explicitly; where a story moves one
  of their hashes it is re-blessed in that story with the moved (fixture, command) pairs listed
  in the commit message, matching `guard_012.expected`.

## R12 Benchmarks and budgets

Superseded in part by the slim merge gate (PR #14, 2026-12-09): none of the new instruction
benches below was added. The gate keeps one `anchor` case at 200 files, which includes the
report; docs/benchmarks.md (012 section) records its `ir` increase. The other cases' paths are
measured by wall clock there. The wall-clock list below stands.

- Instruction benches (`crates/plumb-core/benches/instructions.rs`), each with its class and,
  for `anchor`, its |A| in the header comment (asserted once in setup):
  - single-file class (wall clock under 200 ms): `anchor_2000` (the existing case, a small A),
    grown by the report, its `ir` increase measured and recorded; new `anchor_2000_titles`
    (`{ headings = true }`, anchoring a heading whose title 199 other documents mention, so A
    holds 200 documents with the anchored file: the FR-009 bound);
  - corpus class (wall clock under 2 s): new `anchor_2000_whole` (the same corpus with a
    numbering whose `binds` names the address being anchored, so A is the whole corpus, spec
    FR-009 (a)); next to it, new `anchor_2000_hub` (the same corpus, anchoring a heading of a
    document that every document mentions, so A is the whole corpus through the inbound scan,
    FR-009 (b)); new `mentions_full_local_keys` (2,000 files, 30% with local labels),
    `paths_other_candidates` (the `resolution_paths` corpus with 25 shared file names, each
    path mention carrying `other_candidates`; `mentions`, corpus class), `validate_superseded`
    (500 `replaces` references);
  - `mentions_full`, the post-edit benches, `validate` and `plumb-related`'s within the 3% `ir`
    gate against main.
- Wall clock at 2,000 files in docs/benchmarks.md, every command of spec FR-062 in its class:
  single-file, under 200 ms: `anchor` and `anchor --dry-run` when A holds at most 10% of the
  documents (`anchor_2000`'s and `anchor_2000_titles`'s cases), `notlink <from> <to>`, `link`,
  `new`, `impact <id>` and `requirements <id>` (with `superseded_by`), `related <id>`, the
  post-edit hook; corpus, under 2 s: `anchor` when A holds more than 10% (both
  `anchor_2000_whole`'s and `anchor_2000_hub`'s cases), `rename-id`, `adopt`, `plugin`,
  `guide`, `init`, `notlink --prune`, `mentions` (listing, `--all`, `--review`, `--apply` with
  the durable flush excluded as in 006), `validate`, `check`, `status`, `lock`, `graph`,
  `sections`, `related --all`, the stop hook, `view` (unchanged from 004 FR-035).

## R13 Determinism

`sweep_012` in `crates/plumb/tests/determinism.rs`: `anchor --dry-run` (JSON) on `ab012-anchor`
and `ab012-titles`, `mentions --all` text and JSON on every `ab012-*`, `validate` on
`ab012-generated` and `ab012-superseded`, `impact`/`requirements`/`graph` on
`ab012-superseded`; shuffled file order, 1 and 8 threads, byte-identical. All new lists are
sorted by stated keys; D·D > N in integers.

## R14 Shipped text

Skills live in `crates/plumb-core/src/skills/`. The cap applies to the **expanded** body
(`skills::body()`: directive lines `{{preamble}}`, `{{workflow}}`, `{{rules}}` and
`{{mention-review}}` replaced by `PREAMBLE`, `guide::WORKFLOW`, `guide::RULES` and
`guide::Access::Mcp.mention_review_steps()`), which is what `plumb skill <name>` prints and what
`shipped_bodies_stay_under_the_text_cap` (`crates/plumb/tests/mcp_skill.rs`) measures: fewer
than 9,000 characters, so at most 8,999. The source files are much smaller and are not the
measure. Measured with `plumb skill <name>` (0.1.9 build) at c1d5710:

| Skill | body() | Headroom | 012 additions | Budget (body after) |
|---|---|---|---|---|
| `discover` | 4,454 | 4,545 | FR-008: anchoring keeps every decision; read `mention_changes` or run `--dry-run` first; a whole-document rejection uses document addresses; when the anchor's `title_name` says `common`, quiet it (`quiet_names`, see `maintain`) | at most 700 added (≤ 5,154) |
| `edit` | 7,290 | 1,709 | never edit a generated file (the hook's generated line; change the source and regenerate); when writing a path, a path mention's `other_candidates` and how to choose (`/`, `./`, or a mention marker naming the file); a hard reference to a superseded item (`ref.superseded`: point it to a replacement) | at most 900 added (≤ 8,190) |
| `maintain` | 5,173 | 3,826 | `quiet_names` as the fix for a `common_names` entry (`quiet-name.unknown`); `generated`: declare the globs, `generated.marker`/`generated.unknown`, a `generated.file` refusal means change the source and regenerate (rename-id after regenerating); `replaces` on a reference type and `ref.superseded`; a document listed in `local_keys` that cites the register row by row is bound in the numbering's `binds` | at most 1,800 added (≤ 6,973) |
| `onboard` | 8,999 | 0 | net zero. Preferably unchanged: the `[corpus]` draft question names `generated` itself (FR-046). Any added sentence is paid for by cutting or tightening existing text of at least equal length without losing meaning | ≤ 8,999 |
| `relate` | 8,995 | 4 | net zero, three accuracy edits only: the `{ headings = true }` bullet (FR-010: a title names its section only when no other heading has it; the clause "the mentioning document's own sections first" no longer applies to titles and goes), the path paragraph (a path mention's `other_candidates`; a marker naming the meant file), the numbering bullet (a key in a defining shape of a non-register document is its local label, `local_keys`; `binds` makes it a citation). Paid for by tightening, for example the opening sentence, the last sentence of the `coverage` bullet, the `path_roots` example's description and the "run `plumb validate` … again" sentence; a draft measured at analyze round 2 came to 19 characters net less | ≤ 8,995 |

The shared fragments (`PREAMBLE` in all five, `guide::WORKFLOW` in `edit`, `guide::RULES` in
`edit` and `relate`, the MCP mention-review steps in `onboard` and `relate`) stay byte-identical
in 012: the guide's new sentences (FR-014, FR-025, FR-034, the generated globs, the replacing
types) go in its corpus-specific sections, which no skill expands. Guidance that does not fit a
skill's budget goes to `plumb guide` and docs/, which have no cap. Each skill task measures the
body before and after (`plumb skill <name> | wc -m`, or the test) and records both numbers in its
commit message; `skills_docs.rs` gains `relate_and_onboard_do_not_grow_in_012` asserting
`relate` ≤ 8,995 and `onboard` ≤ 8,999 characters.

The example schema (`examples/schema/plumb.toml`) gains, in its commented `[mentions]` block,
`names` with `{ headings = true }` and a note on the title rule (a title names its section only
when no other heading has it), `quiet_names`; in `[corpus]`, a commented `generated`; and a
`[ref_types.supersedes]` with `replaces = true`.
