# Research: 0.1.9 follow-ups

Decisions made at plan time. The owner's four answers are in spec.md (Clarifications); this file
does not repeat them. Each concern gets one general rule; constants come from the owner's
answers (at most 3 matches) or from a derivation (D² > N), never from tuning on a corpus.

## R1 US1 as built, and its review follow-up

- **Decision**: US1 is d5fb454 (FR-001–FR-005, the hand-written expected files and goldens) and
  24a8b48 (rows R1–R13, `crates/plumb-related/tests/related_mentions.rs`). The independent
  review passed it with one finding and three nits, handled in one open task (T008):
  - **F1**: since FR-001 the test `evidence_lands_on_the_smallest_segment`
    (`crates/plumb-related/tests/related.rs`) only asserts that note-ferry's pair with
    note-decisions is excluded; it no longer tells "evidence on the smallest segment holding the
    item" (FR-033 of 010) from "evidence on the segment of the item's node" (`#log`). The
    review's suggestion, a third note citing `D3`, cannot restore it: any open citation of `D3`
    is a mention of `note-decisions#log`, which excludes both the Pending segment (its node is
    `#log`, R3/R5 containment) and `#log` itself, so neither can be listed for the citing
    subject. A reference declared inside `### Pending` is impossible too (markers count only in a
    heading's marker block; an unanchored heading's markers are ignored, `anchor.required`). The
    restored assertion uses co-citation, evidence that is no mention: a new note
    `notes/dredge.md` references both note-walrus and the entry `note-decisions@D3` (a reference
    target located in Pending). For subject note-walrus, neighbourhood evidence must land
    on the Pending segment (the smallest segment holding the entry D3) with `within` =
    `note-decisions#log`, and `note-decisions#log` must not be listed. The defining side of
    `D3` is asserted through `plumb sections` (`Segment.signals` keys: `D3` in the Pending
    segment, not in Log). Both run on an in-memory copy of the fixture (`corpus()` plus the
    inserted and changed files), so the hand-written `expected/*.json` and the CLI goldens do not
    change.
  - **Nits**: `discover.md` line 21 says `excluded.mentioned` "counts the candidates such a
    mention kept out"; contracts/json.md counts only entries *with evidence*: add "with
    evidence". Rewrap the lines over 100 columns that US1 added (the doc comment at
    `crates/plumb-related/src/rank.rs:302`, the `PLUMB_EVAL_EMBEDDINGS` sentence at
    `docs/semantic-linking.md:161`). Version 0.1.9 and the CHANGELOG belong in Polish (T029,
    T030), not in a story commit.
- **Rationale**: F1 is a test-strength loss, not a behaviour bug; the fix keeps the 010 rule
  under test without moving the shared fixture's expectations.

## R2 Suffix hint for an unresolved path (US2, FR-010, FR-011)

- **Decision**: `hints::SuffixIndex`, built once at the first unresolved path (a `OnceLock`
  next to `path_hints` in `MentionIndex`) from `corpus_files`: a `BTreeMap<&str, Vec<&str>>`
  from file name (last `/` component) to the corpus paths with that name, each list sorted.
  For a written path:
  1. decode it as the existing hint does (`path_resolution::decoded`; a decodable escape is
     decoded, row P15). An unresolved path always decodes: `readings` already decoded every
     segment and returns `None` (no path, so no unresolved entry) when one fails, and
     `valid_path` rejects `\` (spec FR-011); a `None` here is handled defensively as no hint
     and no `matches`;
  2. split on `/` into components and normalise them lexically as
     `path_resolution::normalize_segments` normalises a reading (one stack walk, spec FR-010):
     the empty component before a leading `/` (row P12; the only empty component a path can
     have: `valid_path` rejects empty segments, so `x//Eis.md` is no path) and `.` components
     are dropped (`x/./Eis.md` is `x/Eis.md`, row P13); a `..` pops the component before it
     (`x/../Eis.md` is `Eis.md`, row P16); a `..` with nothing to pop is dropped (`../Eis.md`
     is `Eis.md`, row P5). That last case is the one place the walk differs from
     `normalize_segments`, which returns `None` there (`out.pop()?`: the reading leaves the
     root); a reading has a base to leave, the written path alone has none, and its trailing
     components still name the file. The last component is never `.` or `..` (`readings`
     returns `None` for such text), so the walk leaves at least one component;
  3. look up the last component; keep the paths whose last k components equal the k
     normalised components byte for byte (whole components, case-sensitive) and that are not
     the mentioning file's path (this exclusion applies to suffix matches only: the 0.1.8
     edit-distance hint of step 4 is unchanged and may name the mentioning file);
  4. one match: `hint` = that path, `matches` empty. Otherwise `hint` = the 0.1.8
     edit-distance hint (`NearIndex::near(decoded).first()`), or `null`; and with 2 or 3
     matches `matches` = them (already sorted), in addition to that `hint` (both set in row
     P3: `Eis.md` is 2 edits from `a/Eis.md`); with none or more than 3, `matches` empty.
- **Rationale**: component comparison is the one rule that catches a bare file name and a
  partial path alike (the 150 measured cases) without character-level guessing (`cepts/Eis.md`
  is not `concepts/Eis.md`, row P4). The file-name index makes each lookup one map access plus
  a scan of the few same-named files, so all hints stay near-linear. The limit 3 is the
  owner's (Clarifications, Q2); above it a list is no help.
- **One hint rule for both modes** (spec FR-010, FR-011, rows P3, P14): `hint` is computed
  once by step 4 and the strict finding `path.unresolved` takes it as its `suggestion`, always
  (validate/paths.rs already passes `hint` and needs no change). A 0.1.8 hint is replaced only
  by a single suffix match and never dropped, in either mode, also when `matches` lists 2 or 3
  files; `matches` never enter the finding. The finding's existence, rule, value, message,
  fix, status and exit code are unchanged. (An earlier draft set `hint` to `null` beside
  `matches`; that dropped a 0.1.8 hint in the default mode and needed a second rule for strict
  mode.)
- **Alternatives**: suffix by characters (matches `cepts/Eis.md`, wrong); a case-folded
  comparison (contradicts 008's byte-exact paths, row P7); listing every match (unbounded,
  rejected by the owner); a suffix trie over reversed components (same results, more code).

## R3 Showing the matches (FR-012)

- **Decision**: JSON: `UnresolvedPath.matches` (`Vec<String>`, `skip_serializing_if` empty).
  Text (`render::unresolved_path_line`, used by `plumb mentions`): the 0.1.8 line unchanged,
  then, when `matches` is non-empty, one more line `  matches: <path>, <path>[, <path>]`.
  Post-edit hook (`hook/mod.rs`, unresolved-paths block): the same line inside the entry,
  before its `or not a link:` line. `plumb status` shows counts only (unchanged); `--review`
  lines carry no hint (unchanged).
- **Rationale**: one line per path occurrence stays greppable; the matches line has a fixed
  prefix that scripts and agents can find.

## R4 Common terms (US3, FR-020, FR-021, FR-023)

- **Decision**: in `mentions::mentions`, the loop over `everything.mentions` (whole corpus, before
  narrowing) also counts, per declared term (normalized, 001), the set of mentioning documents and
  the number of mentions with kind `term` and status `unlinked`. N = the number of documents with a
  usable ID (the documents the scan reads). A term is common when D·D > N (integers). `common_terms`
  lists each with its declared spelling (below), `defined_in` (the declaring document's ID, the
  mention's target document), `documents` = D and `mentions` = M, both corpus-wide; sorted by (D
  descending, declared spelling in byte order); each entry also carries `scanned` = N, so the text
  line "in D of N documents (M mentions)" is built from JSON members only (Principle IV). A narrowed
  or `--touched` run lists a common term only when its scope holds an open mention of it (one
  counted in `counts.unlinked`). No new scan: the counts come from mentions the run already has.
- **Decision (spelling)**: the term index keys a term by its normalized form, so the spelling
  shown is chosen by one rule, used for `CommonTerm.term`, the setting line and the
  `quiet-term.unknown` suggestion (spec FR-021): the spelling of the term's first declaration
  in (path, line) order. `validate::terms::check` sorts a term's declarations as
  `(path, line, written)` tuples and takes the first as `term.duplicate`'s value, so
  declarations on one line (a flow list `[Ledger, LEDGER]`: `TermDecl.line` is the item's
  line) fall to the written text in byte order; the spelling rule uses that same sort. An
  indexed term's declarations are all in one file, so for it the rule picks the lowest line
  (row T23: `Ledger` on an earlier line than `LEDGER` gives `Ledger`).
- **Derivation** (the same as 010 research R7 for distinctive words): a term open-mentioned in D
  documents asks for D decisions, one per document; the review work grows with N only while
  D² ≤ N. A term in a fixed share of the documents asks for a fixed share of N, at every corpus
  size, and is the measured noise (10 terms, 13,959 of 14,018 mentions at N = 624). No hand
  threshold.
- **Text**: after the counts lines, one line per common term, then a line naming the
  `[mentions]` table of plumb.toml and the setting on its own line as valid TOML
  (`quiet_terms = [...]`), built from `config.quiet_terms` (existing entries first, as
  written, in their order) followed by every listed common term in list order (spec FR-021, row T19; contracts/cli.md). One
  combined line, not one per term: two per-term `quiet_terms = […]` lines cannot both be
  pasted into one TOML table, and a line without the existing entries would drop them when
  pasted.
- **Alternatives**: counting mentions instead of documents (one long document would make a
  term common); a fixed share of N (rejected by the owner's rule); computing over the narrowed
  scope only (a term would be common in one view and not in another; FR-023).

## R5 `[mentions] quiet_terms` (FR-024)

- **Decision (gap, spec FR-024 and row T11 amended)**: spec FR-024 asked for a schema error
  when a listed term is declared by no document. Schema errors (exit 3) come from parsing
  `plumb.toml` alone, before any document is read, so that check cannot be one. The project
  rule for a `plumb.toml` value that names corpus content is a validation finding:
  `numbering.unknown-register` (006) and `path-root.unknown` (007). So:
  - schema errors (parse time, `mentions.quiet_terms`): not a list of strings (row T21), or an
    entry empty after whitespace normalization (row T20) (`invalid-value`); the key without
    `[mentions] terms` (`quiet-terms-without-terms`, row T12, like 003's
    `terms-without-terms`); two entries equal after normalization (`duplicate-quiet-term`,
    row T15);
  - finding `quiet-term.unknown` (error, at `plumb.toml` on the line of the `quiet_terms` key,
    value the entry as written, hint the closest declared term by `hints::closest` over the
    normalized entry and declared terms, given in its declared spelling (R4 "spelling", row
    T23)): an entry that no
    document declares (row T11). `validate` fails, `lock` refuses, as for
    `path-root.unknown`.
- **Decision (line)**: the finding's line is the line of the `quiet_terms` key, found as 009
  finds `draft` lines (`schema/parse.rs` `draft_lines`): a second, spanned parse
  (`toml::de::DeTable::parse`), walked to the table `mentions`, whose key `quiet_terms` gives
  its span and `LineIndex` its line. Dotted keys (`mentions.quiet_terms = …`) and inline
  tables (`mentions = { quiet_terms = … }`) parse to nested `DeTable`s, so the same walk finds
  them. `draft_lines`' lookup is generalized to take the key name; the parser runs it only when
  `quiet_terms` is non-empty and stores the line with the list
  (`MentionsConfig.quiet_terms_line`, internal), and 1 only if the spanned parse fails, as for
  drafts. This is better than the line 1 of 007's `path-root.unknown`, which predates 009's
  spanned parse.
- **Decision (matching)**: entries are normalized with `validate::terms::normalize_term` (case
  and whitespace, 001). `MentionIndex::new` keeps a quiet term in the term index with a quiet
  flag; the scanner matches it as any term (longest first), so its occurrences consume their
  text; the chosen match of a quiet term is then not added to the document's hit list (the
  scanner's per-document output, before `statuses_doc` and `classify_doc`), which every path
  that turns hits into mentions or statuses reads (`everything`, `post_edit`, narrowing,
  `status_of`). A quiet match competes in the scanner's leftmost-longest choice exactly as a
  term mention does, so it still wins over shorter overlapping occurrences and hides them
  (spec FR-024). So no consumer (`mentions`, `--review`, `status`, hooks, `view`, `related`)
  sees a quiet occurrence; a shorter declared term inside a quiet one is not reported there
  (new row T16: quieting one term never creates mentions of another); and a mention marker
  that covered only quiet occurrences covers nothing and is listed as an unused marker, as any
  such marker is (new row T17).
- **Decision (indexed terms only)**: quieting acts through the term index, which
  (`MentionIndex::build`, mentions.rs) holds a normalized term only when every declaration of
  it is in exactly one file (one document index), that document's ID is usable and
  unambiguous (it is in `ids`), and the term's leading word is not empty (it starts with a
  letter or digit). One file declaring `Ledger` and `LEDGER` is indexed (row T23). A quiet
  entry whose term the index drops (for example declared in two files) changes
  nothing in the scan, exactly as in 0.1.8: the term has no mentions, and a shorter declared
  term inside it is still reported (row T22); its `term.duplicate` finding is unchanged. It is
  still a declared term, so it is no `quiet-term.unknown`.
- **Decision (other rules)**: a quiet term stays declared: `term.duplicate` (T13) and
  `uses-term` references (T14) are unchanged. `plumb related` vocabulary counts its declaration
  (the declaring document's head segment) and no citations, because citations are mentions and a
  quiet term has none (FR-024's "`plumb related` vocabulary" made precise in the spec, row
  T18; `plumb status` and the post-edit hook read the same hit list, so they hold no quiet
  occurrence either). A quiet
  term is never common (it has no open mentions, T9).
- **Rationale**: one filter point means one behaviour; keeping the match prevents a quieted term
  from turning into mentions of a shorter term.
- **Alternatives**: removing quiet terms from the index (T16 would report the shorter term
  inside every quiet occurrence); dropping quiet mentions after their status is decided (a
  marker would count as used by an occurrence nobody sees); a schema error after the corpus
  scan (a new kind of exit-3 error that depends on documents, unlike every other schema
  error); a `quiet` status on mentions (changes counts and every consumer; FR-024 says no
  mentions).

## R6 Guide, docs and example schema (FR-024)

- **Decision**: `guide.rs` adds one sentence to "What plumb's results cover" only when
  `quiet_terms` is non-empty: mentions of the listed terms are not reported (`[mentions]
  quiet_terms`), and they remain defined terms. Without the key the guide is byte-identical
  to 0.1.8 (guards stay green). `docs/mentions.md`: the setting in the `[mentions]` block and a
  "Common terms" subsection (rule, output, fix), the hint rule in "Missing files".
  `examples/schema/plumb.toml` gets a commented `[mentions]` example with `terms` and
  `quiet_terms`: the example schema feeds the generated benchmark corpora
  (`plumb_fixtures::EXAMPLE_SCHEMA`), so an active table would move every bench.
- **Rationale**: the agent learns about the setting at the moment it matters, from the
  `plumb mentions` text that names the common term and prints the line.

## R7 Guards for advisory output changes

- **Decision**: `crates/plumb/tests/guard_011.rs` (harness as `guard_010`, same fixture set and
  commands, `semantic-*` and `followups-*` excluded), blessed at Setup on the US1 head with
  `PLUMB_GUARD_011_BLESS=1`. Before hashing it removes exactly the advisory output 011 adds or
  changes: in JSON, the members `matches` and `hint` of every unresolved path, the `suggestion` of
  every `path.unresolved` finding (strict mode takes `hint`, FR-011) and the member `common_terms`;
  in text, the `; closest: …` tail and the `matches:` line of unresolved paths, the suggestion of a
  `path.unresolved` finding, the common-term lines and the two setting lines (the line naming
  `[mentions]` and the `quiet_terms = [...]` line). No guarded corpus is strict today
  (resolution-paths' strict schema is `variants/strict.toml`, not a corpus `plumb.toml`), so the
  finding normalization is a guard against a future strict fixture, not a current hash change. It
  stays green without re-blessing through US2, US3 and Polish, which proves that nothing else
  changed. The older guards (`guard_006`–`guard_010`) hash outputs that may now contain a suffix
  hint or common terms (any fixture with a term in more than √N documents); a story commit that
  changes one re-blesses it and lists the moved (fixture, command) hashes in its message; guard_011
  green is the evidence. Each older guard (006, 007, 008, 010) skips `followups-*` explicitly when comparing and
  when re-blessing (a re-bless re-enumerates every fixture), so the new fixtures, never 0.1.8
  inputs, cannot enter an older golden.
- **Rationale**: the guards exist to prove "no other output changed"; a normalizing guard
  states that claim exactly, and the re-bless of older guards stays reviewable.

## R8 Performance

- **Decision**: instruction benches (gate: 3% `ir` against main):
  - US1: `crates/plumb-related/benches/instructions.rs` (`related` one subject, `related
    --all`, `sections`), unchanged benches; FR-006 holds when they pass the gate.
  - US2: `resolution_paths` (50 unresolved paths at 2,000 files, `mentions::all_suggestions`)
    adds the suffix index build and 50 lookups: within 3%. Its 50 unresolved paths are
    `rules/retired-*.md`, names no corpus file has, so each lookup is a miss (one map access);
    a miss does not bound a hit, which also compares the trailing components of each
    same-named path. So a new `resolution_paths_hits` runs the same corpus with 25 of the 50
    replaced by hits: the bare file name or trailing components of an existing corpus file
    that no reading reaches (the setup asserts each is unresolved and has a suffix match).
    Its `ir` stays within 3% of `resolution_paths` on the same build, the two differing only
    in those 25 path texts and their hint work.
  - US3: new `mentions_run_terms`: `mentions::mentions` (whole run, common terms counted) on
    `plumb_fixtures::with_mentions(1, 2000)` (terms enabled); `mentions_full` and the post-edit
    benches unchanged within 3% (an empty `quiet_terms` costs one flag test per term hit).
  - Wall-clock in `docs/benchmarks.md` at 2,000 files: `related <id>` and the post-edit hook
    under 200 ms; `related --all`, `mentions` and `validate` under 2 s.
- **Rationale**: the two new computations ride on existing passes; the benches confirm it.

## R9 Determinism

- **Decision**: `sweep_011` in `crates/plumb/tests/determinism.rs`: `mentions --all` (text,
  JSON) on `followups-paths` and `followups-terms`, `validate` on `followups-terms-errors`, and
  `related` on `semantic-related`, each with shuffled file order at 1 and 8 threads, byte-equal.
  Sorted structures only (`BTreeMap`, sorted vectors); no hash-map iteration reaches output.
