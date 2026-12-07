# Research: semantic linking

Decisions made at plan time. Owner decisions D1–D5 are in spec.md (Clarifications); this file
does not repeat them.

## R1 What "outside the deterministic core" means

- **Decision**: a separate workspace crate `plumb-related` (US3, US4). It depends on `plumb-core`;
  `plumb-core` does not depend on it (Cargo forbids the cycle, so no core result can call it).
  The CLI and MCP layers call it only from `related` and `sections`. `guard_010` asserts that
  `validate`, `check`, `lock`, `stale`, `impact`, `requirements`, `graph`, `coverage`, `status`
  and the hooks produce byte-identical output on every fixture, and a test greps that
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
  standard RRF constant). Families: lexical, mention, vocabulary, neighbourhood, schema.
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
  the sequence, compared exactly on collision). Minimum evidence: two distinct shared words.
- **Rationale**: general rules on corpus structure, language-independent (owner's demand).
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
  computes per-class precision@k/recall@k, prints a markdown table, asserts SC-005 floors. L2
  reads an optional JSON file of recipe hits; the documented recipe (docs) is run by the owner
  with any local model. The agent run of the US2 loop is owner-run with Claude, outside CI; its
  links and rejections are scored by the same harness from a `judgments.json` file.
