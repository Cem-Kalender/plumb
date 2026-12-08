# CLI contract: 0.1.9 follow-ups

Exit codes per `docs/exit-codes.md`, unchanged: 0 success, 1 findings or refusal, 2 usage,
3 schema, 5 input. Every text form below is a rendering of contracts/json.md.

## `plumb related` (US1, done)

Footer: `excluded: <n> linked, <n> not related, <n> mentioned   omitted: <n>`. Entries never
show a `mention` family.

## `plumb mentions`: unresolved paths (US2, FR-012)

The 008 line is unchanged; with `matches`, one more line follows it:

```text
Unresolved path notes/index.md:7:3 Eis.md (note-index); closest: a/Eis.md
  matches: a/Eis.md, b/Eis.md
Unresolved path notes/index.md:9:3 concepts/Glas.md (note-index); closest: docs/concepts/Glas.md
```

The `; closest:` tail renders `hint` (FR-010: the single suffix match, else the 0.1.8
edit-distance hint), the `matches:` line renders `matches`; both may appear, as here. A
dismissed path (with `--all`) keeps `, not a link` at the end of its first line.

Post-edit hook (every host), unresolved-paths block of the edited file: the entry gains the
same `  matches: …` line, before its `  or not a link: …` line:

```text
- notes/index.md:7 unresolved path Eis.md (note-index); closest: a/Eis.md
  matches: a/Eis.md, b/Eis.md
  or not a link: plumb notlink note-index path: --text Eis.md --reason '<why>'
```

## `plumb mentions`: common terms (US3, FR-021)

After the counts lines (and the undefined-citations line, if any), one line per common term,
then a line naming the `[mentions]` table and the setting on its own line, valid TOML to paste
into that table:

```text
Common term `Batch` (defined in def-batch): open mentions in 4 of 9 documents (6 mentions); too common to review one by one.
Common term `Ledger` (defined in def-ledger): open mentions in 4 of 9 documents (11 mentions); too common to review one by one.
To stop reporting their mentions, set in plumb.toml under [mentions]:
quiet_terms = ["Batch", "Ledger"]
```

Each line renders one `CommonTerm` (contracts/json.md): `term`, `defined_in`, then "open
mentions in <`documents`> of <`scanned`> documents (<`mentions`> mentions)". Lines follow
`common_terms` order: `documents` descending, then `term` (equal D here, so `Batch` before
`Ledger`).

The `quiet_terms = [...]` line lists the existing `quiet_terms` entries first (as written, in
their order), then every listed common term (its declared spelling, in list order) (FR-021, row
T19: with `quiet_terms = ["Batch"]` set and `Ledger` common the line is `quiet_terms = ["Batch",
"Ledger"]`); each a TOML basic string (`"` and `\` escaped, control characters, tab included,
as `\uXXXX`). A term's declared spelling, here and in each `Common term` line, is the spelling
of its first declaration in (path, line) order, the order `term.duplicate` uses to pick its
value (spec FR-021, row T23: one file declaring `Ledger`, then `LEDGER`, shows `Ledger`).
Without common terms none of these lines is printed. The lines appear in every listing mode
(default, `--all`, targets, `--touched`); a refused target prints only its refusal, as before.

## `[mentions] quiet_terms` (US3, FR-024)

```toml
[mentions]
terms = "uses-term"
quiet_terms = ["Ledger", "batch  job"]   # matched as declared terms are: case, whitespace
```

Quieting acts only on terms the scanner indexes (every declaration of the normalized term in
exactly one file, whose document has a usable, unambiguous ID); an entry whose term the index
drops (for example declared in two files) changes no scan, as in 0.1.8 (spec FR-024, row T22).
A quiet match still wins over shorter overlapping occurrences and hides them, as it would as a
term mention.

| Problem | Kind | Code / rule |
|---|---|---|
| not a list of strings (row T21), or an entry empty after whitespace normalization (row T20) | schema error, exit 3 | `mentions.quiet_terms` `invalid-value` |
| the key without `[mentions] terms` | schema error, exit 3 | `mentions.quiet_terms` `quiet-terms-without-terms` |
| two entries equal after normalization | schema error, exit 3 | `mentions.quiet_terms` `duplicate-quiet-term` |
| an entry no document declares | finding (error), exit 1 | `quiet-term.unknown` at `plumb.toml:<line of the quiet_terms key>` (above: line 3), suggestion the closest declared term in its declared spelling (row T23) |

Guide (`plumb guide`, MCP `guide`), only when the list is non-empty, in "What plumb's results
cover": ``Mentions of the terms `Ledger` and `batch  job` are not reported (`[mentions]
quiet_terms`); they remain defined terms.`` (entries as written, each in backticks, joined with
`, ` and with ` and ` before the last; one entry: "Mentions of the term …").
