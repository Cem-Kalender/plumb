# Research: semantic linking

Decisions made at plan time. Owner decisions D1–D5 are in spec.md (Clarifications); this file
does not repeat them.

## R1 What "outside the deterministic core" means

- **Decision**: a separate workspace crate `plumb-related` (US3, US4). It depends on `plumb-core`;
  `plumb-core` does not depend on it (Cargo forbids the cycle, so no core result can call it).
  The CLI and MCP layers call it only from `related` and `sections`. `guard_010` asserts that
  `validate`, `check`, `lock`, `stale`, `impact`, `requirements`, `graph`, `coverage`, `status`
  and the hooks (post-edit with the FR-027 line removed, R11) produce byte-identical output on
  every fixture, and a test greps that
  `crates/plumb/src/commands/` uses `plumb_related` only in `related.rs` and `sections.rs`.
- **Rationale**: a crate boundary is checked by the compiler, a module boundary only by review.
- **Alternatives**: a module in `plumb-core` behind a feature flag (the flag would be on in the
  shipped binary; the boundary is review-only); a separate binary (breaks Principle VIII's
  single binary).

## R2 Segments, not anchored sections, as the unit

- **Decision**: US3/US4 work on segments (spec Terms): every top-level heading of level 2–6 starts
  one, anchored or not; nested anchored sections are separate segments, so no word is indexed
  twice. Owner text blocks come from `Document.text_blocks` and the headings list.
- **Rationale**: the brief asks for section-to-section links "between files whose sections have
  no anchors yet"; anchored-only units would hide them.
- **Alternatives**: anchored sections with subsections included (duplicates words across nested
  units, biases BM25); whole documents (no section-level reading list).

## R3 Prose without IDs, keys, paths and anchors

- **Decision**: `plumb-core::mentions` gains `pub fn matched_ranges(&Parsed, &Corpus) ->
  Vec<(path, block index, Range<u32>, kind)>`: the ranges the scan consumes as address, key or
  path occurrences (every status, including self, ambiguous and undefined), after 008's rules.
  Prose = block text with those ranges and every `\u{0}` boundary replaced by one space. Names
  and terms stay words (they are readable text) and are also `mention`/`vocabulary` evidence.
  Anchors, link destinations, code, markers and frontmatter never reach a text block (003).
- **Rationale**: one source for "what is an identifier" (the scanner), no second tokenizer.
- **Alternatives**: a regex for ID-like tokens (a hand rule that drifts from the scanner).

## R4 Platform-stable scores

- **Decision**: counts are integers; `ln` is `detln.rs`, using only IEEE-754 `+ − × ÷` (exponent
  reduction by `f64::to_bits`, then the atanh series to a fixed number of terms), which are
  correctly rounded on every platform. BM25 per word is summed over the query words in sorted
  word order; fusion sums families in fixed order. Printed scores are rounded to 6 decimals with
  a fixed formatter; ranking compares exact `f64` values with the spec's tie-breaks.
- **Rationale**: `f64::ln` is libm and may differ in the last bit between platforms; that would
  break byte identity across the release targets.
- **Alternatives**: fixed-point integers throughout (more code, same result); accept per-platform
  differences (violates FR-062).

## R5 Ranking by reciprocal-rank fusion

- **Decision**: each family ranks candidates with evidence; score = Σ 1/(60 + rank) (the
  standard RRF constant). Families: lexical, mention, vocabulary, neighbourhood, schema (an
  unmet `min` constraint only: a met one says nothing about which document is missing and would
  list every document of the other type for every subject).
- **Rationale**: families have incomparable scales; fusion by rank needs no per-family weights,
  which would be tuned constants per corpus.
- **Alternatives**: a weighted sum (hand-tuned weights); lexical first with structure as
  tie-break (hides structure-only relations, class E2).

## R6 No new dependency; exact inverted index

- **Decision**: `BTreeMap<word, Vec<(segment, tf)>>` built per call, segments numbered in path
  then line order; parallel tokenization per file with results merged in that order (rayon,
  already a dependency). No LSH or approximate index (spec Out of scope).
- **Rationale**: at 2,000 files (~20,000 segments) an exact index is a few MB and built in tens of
  milliseconds; exactness keeps recall measurable.
- **Alternatives**: `tantivy` or similar (large dependency, own tokenizer and scoring).

## R7 Stop words and boilerplate

- **Decision**: stop word = document frequency over half the segments (computed per call);
  boilerplate = a segment whose folded word sequence equals one in another document (hash of
  the sequence, compared exactly on collision). Minimum evidence: two distinct shared words, at
  least one of them **distinctive** (df² ≤ N; added 2026-12-08, owner).
- **Rationale**: general rules on corpus structure, language-independent (owner's demand).
- **Distinctive words (2026-12-08)**: the first gold measurement (US5) showed that the half rule
  removes only `the` from a corpus of short segments (69 segments: `and` in 22, `a` in 20, `of`
  in 12, boilerplate segments not counted), so any two documents sharing two function words
  were candidates and every subject's list was full. The rule is stated from first principles, not fitted to the gold corpus: a word
  in df segments joins df(df − 1)/2 pairs of segments. Evidence is useful when it is sparse,
  that is when the pairs it proposes grow with the corpus (N) rather than with its square. A
  word with df² ≤ N joins fewer than N/2 pairs, so the candidates made by distinctive words
  stay linear in N at any corpus size; a word in a fixed share of the segments (a quarter, say)
  joins a fixed share of all N² pairs and proposes noise at every size. The rule needs no word
  list and no language; integer arithmetic (df · df ≤ N) keeps it exact. A non-distinctive
  shared word still adds its BM25 term (its low IDF already weighs it), so scores of listed
  candidates do not change; only candidacy does.
- **Alternatives (distinctive words)**: a quarter of the segments (still a fixed share: N²/32
  pairs); an IDF cut-off in nats (the same as a df cut-off, but its value has no derivation);
  a per-language function-word list (rejected by the owner's rules).
- **Alternatives**: per-language stop lists (hand lists); TF-IDF cut-offs tuned per corpus.

## R8 Anchor naming and insertion

- **Decision**: name rule FR-004 on the heading text the parser already builds
  (`Section.heading_text` / 008 heading titles); insertion through `EditPlan` with `LineEdits`
  as `link` inserts marker lines; refusals reuse `Refusal`. Free-suffix search scans the file's
  anchors (valid and rejected) in one set.
- **Rationale**: one write path for all edits (atomic, line-ending preserving).

## R9 `related` not-a-link records

- **Decision** (D2 default): `Notlink` gains `kind: Option<Related>`; a related record is
  `{"from","to","kind":"related","reason"}`, key (from, to, kind), canonical order unchanged.
  `plumb notlink <a> <b> --related --reason` requires both addresses to resolve (refusal
  `notlink.unknown` otherwise), not a current listing. Mention readers skip related records;
  `--prune` removes a related record only when an address no longer resolves.

## R10 Evaluation harness

- **Decision**: `semantic_eval.rs` runs the library functions directly (no process per subject),
  computes per-class precision@k/recall@k, prints a markdown table, asserts SC-005 floors: L1
  recall@10 per class; over the E1 and E2 planted links, the mean reciprocal rank of the target
  (1 / the position of its first listed segment in the subject's `related` list, 0 when absent)
  ≥ 0.8, and every planted target listed above every listed E4 decoy of its subject (owner,
  2026-12-08). Precision@k (hits in the top k ÷ entries listed in the top k) is printed, not
  asserted: with one planted target per subject and a full list it cannot exceed 1/k, so a
  precision floor measures the truth set's density rather than the ranking. L2
  reads an optional JSON file of recipe hits; the documented recipe (docs) is run by the owner
  with any local model. The agent run of the US2 loop is owner-run with Claude, outside CI; its
  links and rejections are scored by the same harness from a `judgments.json` file.

## R11 Post-edit pointer line (FR-027)

- **Decision**: `hook/mod.rs` `post_edit` appends, for each edited corpus file whose document has
  a usable ID, in input order, the line ``Semantic candidates: `plumb related <id>` (skill
  `discover`).`` after the capped text (after any truncation notice). The lines are a fixed
  tail: `cap` runs with the budget `CAP` minus their length plus newlines, so the total stays
  within `CAP` and the tail is never cut. Near the cap the capped part therefore keeps fewer
  entries than in 0.1.7, and its truncation notice counts them (`truncated`, `omitted` follow
  the capped part). The tail is bounded: when the lines (each with its newline) would take more
  than a quarter of `CAP` (`POINTER_SHARE`), one line replaces them: ``Semantic candidates:
  `plumb related <id>` for each of the N edited documents (skill `discover`).`` (N = 1: `for
  the one edited document`). A file without a
  usable ID (or not in the corpus) gets no line; when only such files were edited the hook stays
  silent as in 0.1.7. Exit code, decision and `complete` are unchanged. Every host adapter
  renders the same text, so every post-edit golden gains these lines; a golden whose text was
  cut at the cap also keeps fewer entries.
- **Rationale**: static text costs nothing per edit (no index, Principle V/VI); the agent learns the
  command at the moment it has a subject. A tail outside the cap keeps 005's cap behaviour intact.
- **Alternatives**: computing the top candidates in the hook (cost per edit; a candidate list in
  the core's output path); a pointer only when the file is new (misses changed documents).

## R12 `related --all` (FR-037)

- **Decision**: build the index and signal tables once; run the single-subject ranking for every
  document with a usable ID (rayon over subjects, results collected in subject path order);
  `--limit` does not apply per subject. A document pair {A, B} linked anywhere (a reference or
  `related` record between any node of A and any node of B) is never listed: FR-031's predicate
  with the two documents' file nodes, since every node of a document is enclosed by its file.
  Each entry (subject document A, candidate segment in B)
  is keyed by the unordered document pair {A, B}; per pair keep the entry with the higher exact
  score, ties to the entry whose subject path sorts first. Pairs are sorted by score descending,
  then the lower end's (path, line), then the higher end's (path, line), where the subject end's
  line is 1; cut to `--limit` (default 50). `excluded` sums the excluded (subject, segment)
  entries over all subjects (same meaning as single-subject); `omitted` counts pairs not shown.
- **Rationale**: identical scores to `plumb related <A>` for the winning entry (R26 testable by
  comparing with the single-subject output); one index for all subjects keeps 2,000 files under
  2 s (FR-063).
- **Alternatives**: one global query per segment pair (quadratic, new scoring); per-subject top-n
  before merging (a pair's score would depend on `--limit`).
