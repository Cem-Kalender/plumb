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
  `used_records()`: the owned keys of every record that applied to an occurrence it dismissed;
  `notlinks::unused` and `prune` take that set unchanged (their API compares record keys).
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
     (any status) whose mentioned item is a node of F, before (inbound scan of the before index,
     targets every node of F) or after (after index, targets every node of F including the new
     section); every document holding, before the write, a name occurrence of an item that
     carries the anchored heading's title as a name (that occurrence may become ambiguous);
     every document declaring a reference or a mention marker whose target is the new address
     (a broken reference that now resolves can link a mention, a marker can start covering one);
     and, when a numbering's `sections` or `binds` names the new address, every document (its
     definitions or bound regions change, spec D22);
  2. for each document of A, the scan and classification of `MentionIndex::scan_doc` /
     `classify_doc` on both indexes, giving the mentions, undefined citations, unresolved and
     ambiguous paths, unused markers and (US3) local keys of A; `ambiguous_names` and (US2)
     `common_names` from both name tables; `unused_notlinks` for the records whose `from` is in
     a document of A;
  3. before-positions in F at or below the marker line move one line down; elements are matched
     by (list, path, line, column) for occurrences, (path, line) for markers, the whole element
     for names and records; equal elements drop out; the rest form `added`, `removed` and
     `changed` (data-model.md `MentionChanges`).
- **Exactness**: a document outside A has the same text, its hits resolve against IDs, anchors,
  names, keys and paths that the write did not change for it (no hit targets F before or after,
  no name hit can change ambiguity, no definitions or bindings it reads moved), its references
  and markers name nothing new, and the records that apply to its occurrences are the same; so
  its part of the mention state is unchanged. SC-002 is tested by comparing the report with a
  full `mentions --all` diff (`everything()` before and after) on every `ab012-*` fixture and on
  every heading of `semantic-anchor` and `ab012-titles` (property test `report_equals_full_diff`).
- **Cost**: two `MentionIndex` builds and two inbound scans (`MentionIndex::inbound_hits`, the
  prefiltered pass that `post_edit` uses, 15 ms at 2,000 files in docs/benchmarks.md T003 (p2)),
  plus the scans of A. A full `everything()` twice (about 2 × 45 ms in memory) would push
  `anchor` (112–137 ms today) past 200 ms. Gate: `anchor_2000` wall clock under 200 ms, its `ir`
  increase recorded (R12).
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
  source's case; the scanner's name offer in `MentionIndex::best_at` competes as today and a
  chosen quiet match is not added to the hits (011's quiet-term mechanism), so every consumer
  agrees.
- **Unknown entry**: `quiet-name.unknown` in a new `crates/plumb-core/src/validate/names.rs`
  (called from `validate/mod.rs`), using `mentions::carried_values(corpus, parsed)` (every field
  value and every title that FR-010 lets carry a name, with its source's case); suggestion by
  `hints::closest` over them.
- **Anchor** (FR-013): `title_name` from the after index's count map and, when it carries a name,
  D and N of the new section's name from the report's added mentions (all in A).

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

## R6 Path outcome without a nearest guess (US4, FR-030)

- **Current code**: `path_resolution::readings` (ranked bases), `candidates` (files with a usable
  ID, in rank order, deduplicated), `decide(cands, own, selected)` (marker, else the first, self
  tie → `Ambiguous`); only `MentionIndex::scan_paths` calls `decide`.
- **Decision**: `candidates` also returns, per candidate, the index of the nearest reading that
  names it (`RankedCandidate { doc, reading }`); `decide(cands, own, selected, link: bool)`:
  a selected candidate wins (self → `SelfMention`); else for a link or image destination
  (`LinkDest`, not a code span) a candidate from reading 0 that is the file's directory (the path
  is not `/`-absolute) wins; else one candidate → `Mention`/`SelfMention`, two or more →
  `Ambiguous`. `resolve_path` (test helper) is unchanged. The 008 hand-written expectations in
  `crates/plumb-core/tests/resolution_paths.rs`, `path_mentions.rs` and
  `tests/fixtures/resolution-paths/` that FR-030 changes are updated, each listed in
  `guard_012.expected` (R11).
- **Rationale**: a code span has no defined base; the nearest reading was an inferred choice.
  A Markdown link's directory reading is the link's actual target (GitHub and CommonMark
  renderers resolve it so), so it stays decisive.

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
  unresolved path into a marked (or linked) mention; `is_unresolved` is checked after selection.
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
  `edit::anchor::plan` (as an `AnchorRefusal` with rule `generated.file`); `review::apply` gets it
  through `link`'s refusal (`review.link-refused`, rule `generated.file`); the corpus batch of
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
  `review.rs`; `plumb_related::segments::Segment.generated` and `anchor_command: None`;
  `crates/plumb/src/hook/mod.rs` `post_edit` line; `guide.rs` corpus section;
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
`quiet-names-without-names`, `duplicate-quiet-name`. New unused reason `not-a-candidate`.
`RuleCode::ALL` grows from 51 to 56.

## R11 Guards and the survey of existing fixtures

- **guard_012** (`crates/plumb/tests/guard_012.rs`, harness as `guard_011`): every fixture corpus
  with a `plumb.toml` (`semantic-*`, `followups-*` and `ab012-*` excluded), the same commands and
  host hooks, FNV-1a hashes, blessed on c1d5710 code in Setup. Unlike guard_011, 012 changes
  existing outputs by design, so the guard reads `guard_012.expected`: per (fixture, command), the
  story allowed to change it, from the survey below. A listed hash may differ only after its
  story's checkpoint and is re-blessed there, the diff reviewed member by member; every unlisted
  hash must stay equal through every phase.
- **Survey** (Setup task, on c1d5710 code, written to `guard_012.expected` with one comment line
  per class): (a) records that start to apply by containment (fixtures with `plumb.notlinks`);
  (b) titles carried by anchored sections that another heading shares (fixtures with
  `headings = true`: `resolution-titles`); (c) blocks of a defining shape starting with a key in
  documents that are no register (every fixture with numberings); (d) path occurrences with two
  or more candidates, and link destinations whose 008 self tie becomes a self mention; (e) plumb
  comments after a table row's last cell; (f) `replaces`, `generated` and `quiet_names` are new
  keys, so no existing fixture changes by US5, US6 or FR-012.
- **Older guards** (006, 007, 008, 010, 011) skip `ab012-*` explicitly; where a story moves one
  of their hashes it is re-blessed in that story with the moved (fixture, command) pairs listed
  in the commit message, matching `guard_012.expected`.

## R12 Benchmarks and budgets

- Instruction benches (`crates/plumb-core/benches/instructions.rs`): `anchor_2000` grows by the
  report (measured, recorded, wall clock under 200 ms); new `anchor_2000_titles` (anchoring a
  heading whose title 200 documents mention), `mentions_full_local_keys` (2,000 files, 30% with
  local labels), `paths_ambiguous` (the `resolution_paths` corpus with 25 shared file names),
  `validate_superseded` (500 `replaces` references); `mentions_full`, the post-edit benches,
  `validate` and `plumb-related`'s within the 3% `ir` gate against main.
- Wall clock at 2,000 files in docs/benchmarks.md: `anchor` and `--dry-run`, the post-edit hook,
  `related <id>` under 200 ms; `mentions`, `validate`, `related --all` under 2 s.

## R13 Determinism

`sweep_012` in `crates/plumb/tests/determinism.rs`: `anchor --dry-run` (JSON) on `ab012-anchor`
and `ab012-titles`, `mentions --all` text and JSON on every `ab012-*`, `validate` on
`ab012-generated` and `ab012-superseded`, `impact`/`requirements`/`graph` on
`ab012-superseded`; shuffled file order, 1 and 8 threads, byte-identical. All new lists are
sorted by stated keys; D·D > N in integers.

## R14 Shipped text

`discover` (FR-008), `relate` (local keys, `not-a-candidate`, writing paths with `/`, `./` or a
marker), `maintain` (`generated`, `replaces`, `quiet_names`), `onboard` (deciding `generated`
in the draft), `edit` (never edit generated files; a hard reference to a superseded item); each
under the 9,000-character cap (`shipped_bodies_stay_under_the_text_cap`).
