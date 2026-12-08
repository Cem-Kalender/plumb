# Contract: syntax (path readings, corpus domain, heading titles, code spans)

Delta to 006's syntax "Path mentions" and 007's "Path resolution" (replaced for readings).

## US1: path readings

Sources and candidate-path grammar are 006's. For a candidate path `c` in the file `F` (directory
`D`), code span or link destination alike (a destination's `#fragment` removed first, 006/FR-013):

| `c` (after decoding) | Bases, nearest first |
|----------------------|----------------------|
| starts with `/` | the corpus root |
| first segment `.` or `..` | `D` |
| otherwise | `D`; each path root `R` with `D == R` or `D` starting with `R + "/"`, longest first; the corpus root |

Decoding: per segment, `%` plus two hex digits becomes that byte; any other `%` stays. A segment
decoding to invalid UTF-8 or containing `/`, or a decoded last segment `.` or `..`, makes the
occurrence name nothing. Each base joins the decoded segments and normalizes `.`/`..` lexically;
leaving the corpus root names nothing. Equal paths are one reading at the nearer rank.

Candidates, outcome: spec FR-002–FR-004.

Examples (roots `services`, `services/billing`; written in
`services/billing/docs/guide/invoicing.md`):

| Written | Outcome |
|---------|---------|
| `` `docs/decisions.md` ``, `[x](docs/decisions.md)` | `services/billing/docs/decisions.md` |
| the same with `<!-- plumb:mention decisions-log -->` in the paragraph | root `docs/decisions.md`, marked |
| `` `/docs/decisions.md` `` | root `docs/decisions.md` |
| `` `../decisions.md` `` | `services/billing/docs/decisions.md` |
| `` `docs/shared.md` `` (in `services/docs/` and root) | `services/docs/shared.md` |
| `` `my%20notes.md` `` | `services/billing/docs/guide/my notes.md` |

In `services/billing/CLAUDE.md`: `` `CLAUDE.md` `` → ambiguous (self tie); `` `./CLAUDE.md` `` →
self; `` `/CLAUDE.md` `` → root `CLAUDE.md`.

## US2: corpus domain

A reading lies in the domain when it stays inside the corpus root, matches a `[corpus] include`
pattern and no `exclude` pattern, with discovery's glob options (001 "Discovery"); one compiled
matcher (`scope::CorpusPatterns`) serves discovery and this test. A path with no candidate is
unresolved when no reading names a corpus file and every reading lies in the domain.

## US4: heading titles

With `{ headings = true }`, each anchored section that is a graph node carries one name:

1. the heading's rendered text (003: emphasis joined, code spans and link text as text, markers
   removed), whitespace runs collapsed to one space, trimmed;
2. when the heading is a counting `heading`-form definition of a key (006/007), that key and then
   every leading character that is not a Unicode letter or digit removed;
3. empty → no name.

| Heading | Title |
|---------|-------|
| `## *Retention* periods` | `Retention periods` |
| `## 8.2 Retention periods` (defines `8.2`) | `Retention periods` |
| `## 8.2 Retention periods` (defines nothing) | `8.2 Retention periods` |
| `## ADR-12: Use one database` (defines `ADR-12`) | `Use one database` |
| `## ADR-12` (defines `ADR-12`) | no name |

Matching uses 003/006 name boundaries and the source's `case`. Resolution: spec FR-031.

## US4: code spans (`code_spans = true`)

A code span (content trimmed of surrounding spaces) that does not resolve as a path (spec FR-033) is
matched for address, key, name, heading-title and term mentions; a match counts only when it covers
the whole content. Position: the content's start. Tie order 006/FR-033 (address > key > name > term).
Excluded sources stay excluded (006); a `plumb:` comment inside a code span is content.
