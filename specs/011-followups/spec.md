# Spec 011: 0.1.9 follow-ups from the 0.1.8 A/B run

Owner decision (2026-12-08): "do the 0.1.9 follow-up for 1, 2 and 3", built with the
build-review loop. Base: main at ca017e0 (0.1.8). Synthetic fixtures only (no client content).

The 0.1.8 A/B run on a 624-file client copy found three shortcomings; this spec fixes each with one
general, deterministic rule and an edge-case table with a test per row. Constitution I–VIII
apply unchanged (determinism, fail loudly, machine-first, explicit over inferred, budgets).

Measured on the client copy (local only, numbers not content):

- `plumb related` ranked pairs by mentions of every status, including mentions recorded as not a
  link and mentions still waiting for a decision in `plumb mentions`; the agent called the first
  `related --all` ranking mostly noise.
- 301 unresolved paths, 0 with a hint: 150 name the trailing components of exactly one corpus file
  (a bare file name or a partial path), which the edit-distance hint never reaches.
- 14,018 open term mentions from 15 terms; the ten terms mentioned in more than √N documents
  (N = 624) gave 13,959 of them. The agent turned term mentions off, losing the five distinctive
  terms too.

## US1: `plumb related` lists only relations the text does not state (P1)

010 framed `related` as the tool for relations with no textual trace; `plumb mentions` handles
every textual trace (with its own link, marker and not-a-link decisions). 0.1.8 still used mentions
as ranking evidence, so a pair waiting in `mentions` or already decided there came back in
`related`.

- **FR-001** A mention whose status is `unlinked` or `marked` excludes pairs from `related` exactly
  as a declared reference between its mentioning item and its target does (010 FR-031: the same
  containment rule, both orientations; FR-037 for `--all`: a document pair with such a mention
  anywhere is never listed). Such pairs are counted in a new `excluded.mentioned` (JSON, additive;
  text summary line). Counting order per excluded entry: `linked`, else `notlinked`, else
  `mentioned`.
- **FR-002** A mention with status `dismissed` (a not-a-link record applies) is no evidence: it
  feeds no signal family, and a key or term it cites does not count for the vocabulary family.
  `unlinked` and `marked` key and term citations still count for vocabulary (both sides citing a
  third item is not a trace between them).
- **FR-003** With FR-001 and FR-002 the mention family can never score a listed pair; it is
  removed from the ranking. Reciprocal-rank fusion runs over the remaining families (lexical,
  vocabulary, neighbourhood, schema). The JSON schema keeps the `mention` family member as
  optional (never produced since 0.1.9) so format 1 stays additive.
- **FR-004** The `discover` skill says: decide `plumb mentions` first; `related` lists only
  pairs without a textual trace, and `excluded.mentioned` counts the pairs left to `mentions`.
  The skill stays under the 9,000-character body cap.
- **FR-005** The 010 gold-corpus evaluation floors still hold (MRR ≥ 0.8, every planted target
  above every E4 decoy, the recall floors); docs/semantic-linking.md records the new numbers.
- **FR-006** Byte-identical output across runs and thread counts; `related <id>` stays within the
  200 ms budget at 2,000 files (FR-063 of 010), `--all` within 2 s.

| Row | Situation | Expected |
|-----|-----------|----------|
| R1 | subject s has an unlinked mention of candidate c | c not listed; `excluded.mentioned` +1 |
| R2 | c has an unlinked mention of s (other orientation) | not listed; `mentioned` +1 |
| R3 | the mention is in a section of s; s is the document | not listed (containment) |
| R4 | s is a section; the mention is in a sibling section of the same document | c listed (no containment), no mention reason |
| R5 | the mention targets a section inside c's document; c is that document | not listed |
| R6 | marked mention (mention marker) between s and c | not listed; `mentioned` +1 |
| R7 | dismissed mention only, c lexically related | c listed; no `mention` family; key/term of that mention not in vocabulary |
| R8 | both s and c cite key K, unlinked citations of a third item | vocabulary counts K |
| R9 | both cite K, one of the citations dismissed | K does not count for that side |
| R10 | pair linked and also mentioned | counted `linked` only |
| R11 | pair recorded `notlink --related` and also unlinked-mentioned | counted `notlinked` only |
| R12 | `--all`: document pair with an unlinked mention in any segment | never listed; counted `mentioned` |
| R13 | corpus without mentions configured | output as 0.1.8 except the family set (no `mention`) and `excluded.mentioned: 0` |

## US2: a hint for an unresolved path that names the end of one corpus file (P1)

- **FR-010** For an unresolved path (008 FR-011), its written path with leading `./` and `../`
  segments removed is compared by whole components with every corpus file path: when exactly one
  corpus file other than the mentioning file ends with those components, that file's path is the
  hint (`UnresolvedPath.hint`, existing field). Otherwise the hint is the existing closest corpus
  path by edit distance (`hints::NearIndex`), or none.
- **FR-011** The comparison is exact and case-sensitive, after the same decoding as the path
  resolution (008: percent-decoding, `\` as written stays as written). The hint stays advisory: it
  never resolves the path, never changes a status, finding or exit code (Principle V).
- **FR-012** Text output shows the hint as 0.1.8 does (no new wording needed if it already prints
  `hint`); JSON unchanged in shape.
- **FR-013** Cost: one index of corpus paths by file name, built at the first hint; no change to
  the timing of `mentions` beyond noise at 2,000 files.

| Row | Written path | Corpus | Hint |
|-----|--------------|--------|------|
| P1 | `Eis.md` | `docs/concepts/Eis.md` only | `docs/concepts/Eis.md` |
| P2 | `concepts/Eis.md` | `docs/concepts/Eis.md` | `docs/concepts/Eis.md` |
| P3 | `Eis.md` | `a/Eis.md`, `b/Eis.md` | edit-distance hint or none |
| P4 | `cepts/Eis.md` | `docs/concepts/Eis.md` | none from suffix (components, not characters); edit distance as before |
| P5 | `../Eis.md` | `docs/concepts/Eis.md` | `docs/concepts/Eis.md` |
| P6 | `./x/Eis.md` | `docs/x/Eis.md` | `docs/x/Eis.md` |
| P7 | `eis.md` | `docs/Eis.md` | no suffix hint (case); edit-distance hint as before |
| P8 | `Eis.md` | only the mentioning file is `docs/Eis.md` | no suffix hint |
| P9 | `Eiss.md` | `docs/Eis.md` | edit-distance hint (unchanged) |
| P10 | `Eis.md#sec` link destination | `docs/Eis.md` | `docs/Eis.md` (fragment already dropped) |
| P11 | dismissed unresolved path | as P1 | hint still shown; status `dismissed` |

## US3: report the terms whose mentions are too common to review (P2)

- **FR-020** A declared term is **common** when the number of scanned documents holding an open
  (`unlinked`) mention of it, D, satisfies D² > N, N the number of scanned documents (documents
  with a usable ID): the rule 010 uses for words that are not distinctive (no hand threshold).
- **FR-021** `plumb mentions` (every mode that prints the summary, and the MCP tool through the
  same JSON) reports each common term: JSON `common_terms` (omitted when empty; additive) with
  `term` (as declared), `defined_in` (the declaring document's ID), `documents` (D), `mentions`
  (open mention count); text: one line per term, after the counts, saying the term is mentioned
  in D of N documents (M mentions) and that a term this widespread is usually better removed from
  the declaring document's terms field than linked occurrence by occurrence. Sorted by D
  descending, then term.
- **FR-022** Advisory only: never a finding, never changes statuses or exit codes; no term is
  suppressed (explicit over inferred).
- **FR-023** Narrowed runs (`mentions <target>`) count D and N over the whole corpus (the rule is
  about the term, not the narrowed view) but list a common term only when the narrowed result
  holds one of its mentions.

| Row | Situation | Expected |
|-----|-----------|----------|
| T1 | N = 9, term open-mentioned in 4 documents | common (16 > 9) |
| T2 | N = 9, term in 3 documents | not common (9 = 9) |
| T3 | term mentioned in many documents but every mention linked or dismissed | not common |
| T4 | `[mentions] terms` off | no `common_terms` |
| T5 | two common terms with equal D | ordered by term |
| T6 | narrowed run whose result holds no mention of the common term | not listed |
| T7 | narrowed run holding one mention of it | listed with corpus-wide D and N |
| T8 | N = 1 | never common (D ≤ 1) |

## Polish

- Version 0.1.9; CHANGELOG `## 0.1.9`; JSON schemas regenerated (additive); docs: docs/mentions.md
  (hint, common terms), docs/semantic-linking.md (US1 rule, new evaluation numbers),
  docs/benchmarks.md (timings remeasured if the ranking work changes).

## Tasks

- T001 US1 tests first (R1–R13, gold-corpus floors), then FR-001–FR-006, discover skill text,
  contract json.md note in this spec folder.
- T002 US2 tests first (P1–P11), then FR-010–FR-013.
- T003 US3 tests first (T1–T8), then FR-020–FR-023.
- T004 Polish: version, CHANGELOG, schemas, docs, timings.

Checkpoints: one independent review per story (US1, US2, US3); Polish with the PR review.
