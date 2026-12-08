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

## Clarifications

### Session 2026-12-08

- Q: When A's text mentions B and no decision has been made yet, should `plumb related` leave the pair out entirely or keep listing it without counting the mention? → A: Leave it out (unlinked and marked mentions exclude the pair, counted in `excluded.mentioned`); a dismissed mention lets the pair return, ranked on other evidence only (FR-001, FR-002).
- Q: When a broken file reference matches the end of several corpus files, list them or give no suggestion? → A: List them when there are at most 3 (sorted by path); with more, no suffix suggestion (FR-010).
- Q: When should `plumb mentions` call a defined term too common to review occurrence by occurrence? → A: When more than √N of the N scanned documents hold an open mention of it (D² > N), the rule `related` uses for non-distinctive words (FR-020).
- Q: What fix should plumb offer for a common term? → A: A new explicit setting `[mentions] quiet_terms` listing declared terms whose mentions are not reported (the term stays defined); the warning prints the line to add (FR-021, FR-024).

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

- **FR-010** For an unresolved path (008 FR-011), its decoded written path is normalised
  lexically as `path_resolution::normalize_segments` normalises a reading: empty components
  (only the one before a leading `/`; text with an inner empty component such as `x//Eis.md` is
  no path under 006's grammar and never an unresolved path) and `.` components are dropped, and
  a `..` removes the component before it. A `..` with no component before it (a leading `..`,
  or one left over after earlier `..` were resolved) is dropped: in a reading,
  `normalize_segments` resolves it against the base, or returns no reading when the base has no
  component left (the reading leaves the root); the written path alone has no base, so the
  suffix rule drops it. So `../Eis.md` and `x/../Eis.md` are `Eis.md`, and `x/./Eis.md` is
  `x/Eis.md`. The resulting components are compared by whole components with every corpus file
  path: when exactly one corpus file other than the mentioning file ends with those components,
  that file's path is the hint (`UnresolvedPath.hint`, existing field). Otherwise (no such file,
  2 or 3, or more than 3) the hint is the 0.1.8 hint: the closest corpus path by edit distance
  (`hints::NearIndex`), or none. When 2 or 3 such files exist they are also listed, sorted by
  path, in a new additive field `UnresolvedPath.matches` (omitted when empty); `matches` only
  adds to the hint, so both can be set. With more than 3, no list. The mentioning-file
  exclusion applies to suffix matches only: the 0.1.8 edit-distance hint is unchanged and may
  still name the mentioning file.
- **FR-011** The comparison is exact and case-sensitive, after the same decoding as the path
  resolution (008: percent-decoding). Text that contains `\` or whose decoding fails is no path
  (006's grammar, 008's readings), so it never has an unresolved entry and needs no hint rule.
  The hint stays advisory: it never resolves the path and never changes a status, which
  findings exist or an exit code (Principle V). Strict mode
  (`unresolved_paths = "finding"`): the `path.unresolved` finding's `suggestion` is always the
  path's `hint` (FR-010), so in either mode a 0.1.8 hint is replaced only by a single suffix
  match and never dropped. `matches` stay advisory and never enter the finding.
- **FR-012** Text output shows the hint as 0.1.8 does, and the `matches` as one line listing the
  paths; JSON gains only the optional `matches` (additive, schema regenerated).
- **FR-013** Cost: one index of corpus paths by file name, built at the first hint; `mentions`
  at 2,000 files stays within the 3% `ir` gate (research R8).

Each path is written in `notes/index.md` unless the row names the writing file; every row's
written path is unresolved (008: no reading names a corpus file). Edit distance is 0.1.8's
(`hints::closest`: distance ≤ 2 and 3·distance ≤ the decoded path's length in characters;
ties in byte order).

| Row | Written path | Corpus | Hint |
|-----|--------------|--------|------|
| P1 | `Eis.md` | `docs/concepts/Eis.md` only | `docs/concepts/Eis.md` |
| P2 | `concepts/Eis.md` | `docs/concepts/Eis.md` | `docs/concepts/Eis.md` |
| P3 | `Eis.md` | `a/Eis.md`, `b/Eis.md` | `matches` [`a/Eis.md`, `b/Eis.md`]; `hint` the 0.1.8 edit-distance hint, here `a/Eis.md` (distance 2, first in byte order) |
| P3b | `Eis.md` | `a/Eis.md`, `b/Eis.md`, `c/Eis.md`, `d/Eis.md` | no `matches` (more than 3); `hint` the 0.1.8 edit-distance hint `a/Eis.md` (distance 2, 3·2 ≤ 6, first in byte order) |
| P3c | `x/Eis.md`, written in `docs/c/x/Eis.md` (readings `docs/c/x/x/Eis.md`, `x/Eis.md`: no file) | `docs/a/x/Eis.md`, `docs/b/x/Eis.md` and the mentioning file | `matches` [`docs/a/x/Eis.md`, `docs/b/x/Eis.md`] (the mentioning file excluded); `hint` null (no path within edit distance 2) |
| P4 | `cepts/Eis.md` | `docs/concepts/Eis.md` | none from suffix (components, not characters); `hint` null (edit distance as before: `docs/concepts/Eis.md` is 8 edits away) |
| P5 | `../Eis.md` | `docs/concepts/Eis.md` | `docs/concepts/Eis.md` |
| P6 | `./x/Eis.md` | `docs/x/Eis.md` | `docs/x/Eis.md` |
| P7 | `eis.md` | `docs/Eis.md` | no suffix hint (case); `hint` null (edit distance as before: `docs/Eis.md` is 6 edits away) |
| P8 | `x/Eis.md`, written in `docs/x/Eis.md` (readings `docs/x/x/Eis.md`, `x/Eis.md`: no file) | `docs/x/Eis.md` is the only file ending with `x/Eis.md` | no suffix hint, no `matches`; `hint` null (`docs/x/Eis.md` is 5 edits away) |
| P9 | `Eiss.md` | `Eis.md` (at the corpus root) | no suffix hint; edit-distance hint `Eis.md` (distance 1, unchanged; `docs/Eis.md` would be 6 edits away, no hint) |
| P10 | `Eis.md#sec` link destination | `docs/Eis.md` | `docs/Eis.md` (fragment already dropped) |
| P11 | dismissed unresolved path | as P1 | hint still shown; status `dismissed` |
| P12 | `/concepts/Eis.md` (written from the root) | `docs/concepts/Eis.md` | `docs/concepts/Eis.md` |
| P13 | `x/./Eis.md` (a `.` component inside; readings `notes/x/Eis.md`, `x/Eis.md`: no file) | `docs/x/Eis.md` | `docs/x/Eis.md` |
| P14 | `Eis.md` under `unresolved_paths = "finding"` | `a/Eis.md`, `b/Eis.md` | `matches` both; `hint` and the finding's `suggestion` the 0.1.8 edit-distance hint `a/Eis.md` (as P3); finding, status and exit code unchanged |
| P15 | `Eis%20x.md` (percent-encoded) | `docs/Eis x.md` | `docs/Eis x.md` (decoded as 008 resolves) |
| P16 | `x/../Eis.md` (an inner `..`; readings `notes/Eis.md`, `Eis.md`: no file) | `docs/Eis.md` only | `docs/Eis.md` (normalised to `Eis.md` as a reading is) |
| P17 | `doc/Eis.md`, written in `docs/Eis.md` (readings `docs/doc/Eis.md`, `doc/Eis.md`: no file) | `docs/Eis.md` (the mentioning file) only | no suffix match (components `doc`, `Eis.md`); `hint` `docs/Eis.md`, the mentioning file itself, from the unchanged 0.1.8 edit-distance hint (distance 1): the exclusion applies to suffix matches only |

## US3: report the terms whose mentions are too common to review (P2)

- **FR-020** A declared term is **common** when the number of scanned documents holding an open
  (`unlinked`) mention of it, D, satisfies D² > N, N the number of scanned documents (documents
  with a usable ID): the rule 010 uses for words that are not distinctive (no hand threshold).
- **FR-021** `plumb mentions` (every mode that prints the summary, and the MCP tool through the same
  JSON) reports each common term: JSON `common_terms` (omitted when empty; additive) with `term`
  (its declared spelling, below), `defined_in` (the declaring document's ID), `documents` (D),
  `scanned` (N, the number of scanned documents the rule uses, counted over the whole corpus) and
  `mentions` (M, the open mention count); text, built from these members only: one line per term,
  after the counts, saying the term is mentioned in D of N documents (M mentions), then a line
  naming the `[mentions]` table of plumb.toml and, on its own line, the setting as valid TOML,
  `quiet_terms = [...]`, that would stop reporting their mentions (FR-024): it holds the existing
  `quiet_terms` entries (as written, in their order), then every listed common term (its declared
  spelling, in list order), so pasting it into `[mentions]` replaces the setting without losing an
  entry. Sorted by D descending, then term. A term's **declared spelling**, wherever plumb shows a
  term (`CommonTerm.term`, the `quiet-term.unknown` suggestion), is the spelling of its first
  declaration in (path, line) order, declarations on one line ordered by their text in byte order:
  the order `term.duplicate` sorts the declarations in to pick its value. One file declaring
  `Ledger` and on a later line `LEDGER` shows `Ledger` (row T23).
- **FR-022** Advisory only: never a finding, never changes statuses or exit codes; plumb never
  quiets a term on its own (explicit over inferred).
- **FR-023** Narrowed runs (`mentions <target>` and `mentions --touched`) count D and N over the
  whole corpus (the rule is about the term, not the narrowed view) but list a common term only
  when the narrowed result holds an open (`unlinked`) mention of it.

- **FR-024** `[mentions] quiet_terms = ["<term>", ...]` (optional, default empty; needs `[mentions]
  terms`): a listed term, matched as declared terms are (001 normalisation: case and whitespace),
  produces no term mentions in any status and is never common; it stays a declared term for every
  other rule (duplicate definitions, `uses-term` references, `plumb related` vocabulary, which
  counts its declaration and, its occurrences being no mentions, no citation). The scanner still
  matches a quiet term (longest match), so a shorter term inside it is not reported either. A quiet
  match still wins over shorter overlapping occurrences and hides them, as it would as a term
  mention (the scanner's leftmost-longest rule). Quieting acts only on terms the scanner indexes: a
  term is indexed when all its declarations (compared normalised) are in exactly one file, whose
  document has a usable, unambiguous ID, and its normalised form starts with a letter or digit. A
  quiet term the index drops (for example one declared in two files) has no effect on scanning,
  exactly as in 0.1.8 (it has no mentions, and a shorter declared term inside it is still reported,
  row T22). A value that is not a list of strings, a list without `[mentions] terms`, an empty entry
  or a term listed twice is a schema error (exit 3). A listed term that no document declares is the
  validation finding `quiet-term.unknown` (error, at `plumb.toml` on the line of the `quiet_terms`
  key, found by 009's spanned parse as `draft` lines are, with the closest declared term as hint,
  compared normalized and given in its declared spelling, FR-021): the schema is checked before
  documents are read, so a check against the documents is a finding, as 006's
  `numbering.unknown-register` and 007's `path-root.unknown` are (fail loudly; research R5). The
  setting appears in `plumb guide` (when set), docs/mentions.md and the example schema.

| Row | Situation | Expected |
|-----|-----------|----------|
| T1 | N = 9, term open-mentioned in 4 documents | common (16 > 9) |
| T2 | N = 9, term in 3 documents | not common (9 = 9) |
| T3 | term mentioned in many documents but every mention linked or dismissed | not common |
| T4 | `[mentions] terms` off | no `common_terms` |
| T5 | two common terms with equal D | ordered by term |
| T6 | narrowed run whose result holds no mention of the common term | not listed |
| T7 | narrowed run holding one open mention of it | listed with corpus-wide D and N (`documents`, `scanned`) |
| T8 | N = 1 | never common (D ≤ 1) |
| T9 | common term listed in `quiet_terms` | no mentions of it, not in `common_terms`; other terms unchanged |
| T10 | quiet term written in other case/whitespace than declared | matched (normalised) |
| T11 | `quiet_terms` names an undeclared term | finding `quiet-term.unknown` at the line of `quiet_terms` in plumb.toml, with closest declared term (exit 1) |
| T12 | `quiet_terms` without `[mentions] terms` | schema error |
| T13 | quiet term still defined in two documents | duplicate-definition finding unchanged |
| T14 | a document with `uses-term` reference to a quiet term | reference valid, unchanged |
| T15 | term listed twice in `quiet_terms` | schema error |
| T16 | quiet term `batch job` contains the declared term `batch` | no mention of `batch` inside `batch job`; `batch` elsewhere still mentioned |
| T17 | a mention marker whose only covered occurrence is of a quiet term | listed as an unused marker (it covers nothing) |
| T18 | quiet term declared in one document and written in others | `plumb related` vocabulary counts its declaration only, none of its occurrences; `plumb status` counts and the post-edit hook output hold no quiet occurrence |
| T19 | `quiet_terms` set and another term common | the setting line holds the existing entries, then the common term |
| T20 | `quiet_terms` with an entry empty after whitespace normalization (`""`, `"  "`) | schema error `invalid-value` (exit 3) |
| T21 | `quiet_terms` not a list of strings (`"Ledger"`, `[1]`) | schema error `invalid-value` (exit 3) |
| T22 | quiet term `batch job` declared in two documents (so not indexed); `batch` declared in one document | `batch` inside `batch job` still mentioned (as 0.1.8); duplicate-definition finding unchanged |
| T23 | one file declares `Ledger` and on a later line `LEDGER`; the term is common; `quiet_terms` names an undeclared term close to it (`Ledgr`) | `CommonTerm.term` is `Ledger`; the `quiet-term.unknown` suggestion is `Ledger` |

## Polish

- Version 0.1.9; CHANGELOG `## 0.1.9`; JSON schemas regenerated (additive); docs: docs/mentions.md
  (hint, common terms), docs/semantic-linking.md (US1 rule, new evaluation numbers),
  docs/benchmarks.md (wall-clock timings at 2,000 files recorded, research R8 and T027).

## Tasks

See [tasks.md](tasks.md).
