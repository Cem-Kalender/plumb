# CLI contract: semantic linking

Every command takes `--format text|json` (default text) and the global `--root`. Exit codes per
`docs/exit-codes.md`: 0 success, 1 refused, 2 usage, 3 schema, 5 input.

## `plumb anchor <scope> <heading> [--line <n>] [--anchor <name>]`

- `scope`: corpus file path, document ID or section address.
- Text output: `anchored policy-retention#retention-periods (policies/retention.md:13)` or
  `already anchored: policy-retention#retention`; refusal: `refused: <rule> <path>:<line>
  "<value>"` plus the hint or the candidate commands.
- Writes only the one marker line (spec FR-006).

| Refusal | When |
|---|---|
| `anchor.no-document` | scope names nothing with a usable ID |
| `anchor.no-heading` | no heading with that text in scope (hint: closest) |
| `anchor.ambiguous-heading` | several; lists `plumb anchor … --line <n>` per candidate |
| `anchor.not-a-section` | the heading is inside a container |
| `marker.level1` | the heading is level 1 |
| `anchor.name-required` | non-ASCII letter or digit, or empty derived name |
| `anchor.format` / `anchor.duplicate` | `--anchor` invalid / already in the file |
| `anchor.exists` | already anchored and `--anchor` names another value |

## `plumb related <subject> [--limit <n>]`

- `subject`: document ID, section address or corpus file path with a usable ID; else
  `related.no-subject` (exit 1).
- Text output, one block per entry:

```text
1  0.032266  procedures/tapes.md  proc-tapes#rotation
   lexical #1: tape, cold, storage   neighbourhood #3: reg-storage-act
2  0.016129  policies/backup.md  (unanchored "Offsite copies" in policy-backup, line 22)
   anchor: plumb anchor policy-backup "Offsite copies"
   lexical #2: offsite, tape
excluded: 3 linked, 1 not related   omitted: 0
link:    plumb link <source> <reference type> <target>
reject:  plumb notlink <subject> <candidate> --related --reason <why>
```

## `plumb related --all [--limit <n>]`

- Ranks unordered document pairs across the corpus (FR-037, research R12); `--limit` default 50.
- `--all` with a subject argument, or neither a subject nor `--all`: `related.usage`, exit 2
  (`plumb: --all takes no subject` / `plumb: related needs a subject or --all`).
- With `--all`, `excluded` counts excluded (subject, segment) entries summed over all subjects,
  not pairs: a pair excluded from both sides counts twice.
- Text output, one block per pair (subject end first, reasons of the winning side):

```text
1  0.032787  procedures/archive.md (proc-archive) → policies/retention.md  policy-retention#retention-periods
   lexical #1: tape, cold, storage
2  0.016129  policies/hr.md (policy-hr) → policies/backup.md  (unanchored "Offsite copies" in policy-backup, line 22)
   anchor: plumb anchor policy-backup "Offsite copies"
   vocabulary #1: offsite
excluded: 41 linked, 2 not related   omitted: 17
link:    plumb link <source> <reference type> <target>
reject:  plumb notlink <subject> <candidate> --related --reason <why>
```

## `plumb sections [<file|id>...]`

- No argument: all documents with a usable ID. An argument naming nothing: `sections.unknown`.
- Text output: one line per segment (`path:line  address-or-(within › heading)  N words`);
  the JSON carries prose and signals.

## `plumb notlink <a> <b> --related --reason <why>`

- Records that `a` and `b` are not related (either order excludes the pair in `related`).
- Refused: `notlink.unknown` when an address does not resolve; `--text` with `--related` is a
  usage error (exit 2).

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

after any truncation notice; exit code, decision, `truncated` and `omitted` unchanged; no line
for a file without a usable ID.

## Shipped skill

`plumb skill` lists `onboard, relate, discover, edit, maintain`; `plumb skill discover` prints
the body; `--install` writes `plumb-discover/SKILL.md`.
