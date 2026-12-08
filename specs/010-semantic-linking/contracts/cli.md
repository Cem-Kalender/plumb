# CLI contract: semantic linking

Every command takes `--format text|json` (default text) and the global `--root`. Exit codes per
`docs/exit-codes.md`: 0 success, 1 refused, 2 usage, 3 schema, 5 input.

## `plumb anchor <scope> <heading> [--line <n>] [--anchor <name>]`

- `scope`: corpus file path, document ID or section address.
- Text output: `anchored policy-retention#retention-periods (policies/retention.md:12)` or
  `already anchored: policy-retention#retention`; refusal: `refused: <rule> <path>:<line>
  "<value>"` plus the hint or the candidate commands.
- Writes only the one marker line (spec FR-006).
- Every `plumb anchor` command plumb prints (the candidates of `anchor.ambiguous-heading`, the
  closest-heading hint of `anchor.no-heading`, the `anchor:` line of `plumb related`, text and
  JSON alike) has one form: the options first, then `--`, then the scope and the heading:
  `plumb anchor [--line <n>] [--anchor <name>] -- <scope> <heading>`. A word is printed plain
  only when its first byte is an ASCII letter or digit, `.` or `/` and every other byte is in
  `[A-Za-z0-9#/._:=@+-]`; every other word is single-quoted (`'` as `'\''`), so the command
  runs as printed in sh, bash and zsh with their default options whatever the heading text
  (under zsh's non-default `extendedglob`, a `#` inside a plain word is a glob operator, as in
  every address plumb printed before 010). MCP
  `anchor` passes the same argv (`--line=<n>`, `--anchor=<name>`, `--`, scope, heading).

| Refusal | When |
|---|---|
| `anchor.no-document` | scope names nothing with a usable ID |
| `anchor.no-heading` | no heading with that text in scope (hint: closest) |
| `anchor.ambiguous-heading` | several; lists `plumb anchor --line <n> -- <scope> <heading>` per candidate |
| `anchor.not-a-section` | the heading is inside a container |
| `marker.level1` | the heading is level 1 |
| `anchor.name-required` | non-ASCII letter or digit, or empty derived name |
| `anchor.format` / `anchor.duplicate` | `--anchor` invalid / already in the file |
| `anchor.format` | the heading already has a marker whose anchor is invalid (at that marker's line, the anchor as written) |
| `anchor.exists` | already anchored and `--anchor` names another value |
| `anchor.duplicate` | the heading's anchor is declared by another marker of the file too (at the heading's marker line; hint: rename one of the two markers) |
| the finding's own rule | the anchor would introduce a validation finding (e.g. `constraint.forbid` when it activates a reference a constraint forbids) |

- General rule: a validation finding that the edit would introduce (compared with `validate`
  before, by rule, path and value) refuses under its own rule with its path, value and message,
  nothing written; the line is the finding's line on disk (a line of the edited file after the
  marker is named one line earlier, a finding on the marker itself names the heading).
- After planning, the marker is read back from the edited text as the heading's anchor; failing
  that, `marker.misplaced` at the heading. No input reaches this: the marker is a whole line
  directly after the heading's last line, and the heading is never nested, so it is always read
  as the heading's anchor. It is an internal check against a future parser change.

## `plumb related <subject> [--limit <n>]`

- `subject`: document ID, section address or corpus file path with a usable ID; else
  `related.no-subject` (exit 1).
- Text output, one block per entry:

```text
1  0.032266  procedures/tapes.md  proc-tapes#rotation
   lexical #1: tape, cold, storage   neighbourhood #3: reg-storage-act
2  0.016129  policies/backup.md  (unanchored "Offsite copies" in policy-backup, line 22)
   anchor: plumb anchor -- policy-backup 'Offsite copies'
   lexical #2: offsite, tape
3  0.015873  notes/archiv.md  (unanchored "Übersicht" in note-archiv, line 9)
   anchor: plumb anchor --anchor <name> -- note-archiv 'Übersicht'  (choose a name: the heading has no ASCII name)
   lexical #3: kranich, schleuse
excluded: 3 linked, 1 not related   omitted: 0
link:    plumb link <source> <reference type> <target>
reject:  plumb notlink proc-tapes <candidate> --related --reason <why>
```

- The `reject:` line names the subject as given resolved (its address); with `--all` it keeps
  `<subject>`.
- An empty list prints `plumb related: no candidates for <subject address>`, then the three
  footer lines (`--all`: `plumb related: no candidate pairs`).
- An unanchored heading without a derived name (D1 or empty) prints the `anchor:` line with
  `--anchor <name>` and the note in parentheses; its JSON has `anchor_command: null` and
  `anchor_name_required: true`.

## `plumb related --all [--limit <n>]`

- Ranks unordered document pairs across the corpus (FR-037, research R12); `--limit` default 50.
  A pair with a reference or `related` record between any node of one document and any node of
  the other is never listed, even when other sections of the two have evidence.
- `--all` with a subject argument, or neither a subject nor `--all`: `related.usage`, exit 2
  (`plumb: --all takes no subject` / `plumb: related needs a subject or --all`).
- With `--all`, `excluded` counts excluded (subject, segment) entries summed over all subjects,
  not pairs: a pair excluded from both sides counts twice.
- Text output, one block per pair (subject end first, reasons of the winning side):

```text
1  0.032787  procedures/archive.md (proc-archive) → policies/retention.md  policy-retention#retention-periods
   lexical #1: tape, cold, storage
2  0.016129  policies/hr.md (policy-hr) → policies/backup.md  (unanchored "Offsite copies" in policy-backup, line 22)
   anchor: plumb anchor -- policy-backup 'Offsite copies'
   vocabulary #1: offsite
excluded: 41 linked, 2 not related   omitted: 17
link:    plumb link <source> <reference type> <target>
reject:  plumb notlink <subject> <candidate> --related --reason <why>
```

## `plumb sections [<file|id>...]`

- No argument: all documents with a usable ID. An argument is a corpus file path or a
  document ID; one naming neither (a section address included) is refused: `sections.unknown`,
  exit 1, the first such argument, with the closest document ID in the hint; for an address
  inside a document (`<id>#<anchor>`, `<id>@<key>`) whose `<id>` is a usable ID the hint names
  that document instead.
- Text output: one line per segment (`path:line  address-or-(within › heading)  N words`), then
  `skipped: <path> (no usable ID)` per skipped file; `plumb sections: no segments` when none;
  a refusal prints `refused: sections.unknown "<arg>"` and the indented hint. The JSON carries
  prose and signals.

```text
policies/retention.md:1  policy-retention  9 words
policies/retention.md:9  policy-retention#retention-periods  10 words
policies/retention.md:14  (policy-retention › Offsite copies)  12 words
```

## `plumb notlink <a> <b> --related --reason <why>`

- Records that `a` and `b` are not related (either order excludes the pair in `related`).
- Refused (exit 1, nothing written): `notlink.unknown` when an address does not resolve;
  `notlink.already-dismissed` when the pair is already recorded, in either order, whatever the
  reason; `notlink.never-listed` when the two are the same item or one contains the other (a
  document and its section, a section and a section inside it): `plumb related` never lists
  such a pair. `--text` with `--related` is a usage error (exit 2).

## MCP tools

`anchor` {scope, heading, line?, anchor?}, `related` {subject?, all?, limit?}, `sections` {targets?}:
results equal the CLI JSON `result`, with the standard `exit_code`, `guidance`, `truncation`
(list limit applies to `entries`, `pairs` and `segments`). `related` with `all: true` equals
`plumb related --all`; `all: true` with `subject`, or neither, is `related.usage` (exit 2). `notlink` gains `related: bool`.

## Post-edit hook (FR-027, research R11)

Every host's post-edit output ends, per edited document with a usable ID in input order, with:

```text
Semantic candidates: `plumb related policy-retention` (skill `discover`).
```

after any truncation notice; the cap keeps room for the lines, so near the cap the capped part
keeps fewer entries (counted by its notice); exit code and decision unchanged; no line for a file
without a usable ID. When the lines would take more than a quarter of the cap, one line replaces
them: ``Semantic candidates: `plumb related <id>` for each of the N edited documents (skill
`discover`).`` (one document whose line alone is too long: `for the one edited document`).

## Shipped skill

`plumb skill` lists `onboard, relate, discover, edit, maintain`; `plumb skill discover` prints
the body; `--install` writes `plumb-discover/SKILL.md`.
