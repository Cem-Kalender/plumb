# Contract: `plumb view` command line

Delta to [001's CLI contract](../../001-plumb-consistency-cli/contracts/cli.md) (global options,
discovery, exit-code table and precedence stay as they are). Requirement IDs refer to
[spec.md](../spec.md).

## Synopsis

```text
plumb [--root <dir>] [--cwd <dir>] [--format text|json] view [--out <path>] [--no-text]
```

| Option | Default | Meaning |
|--------|---------|---------|
| `--out <path>` | `plumb-view.html` | The view file, relative to the working directory (`--cwd`, else the process working directory). May lie outside the corpus root. |
| `--no-text` | off | Leave every document body out of the file (FR-034). |

Reads `plumb.toml` (including `[view]`, [config.md](config.md)) and the corpus; never reads or
writes `plumb.lock`, `plumb.acks`, `plumb.snapshot` or `plumb.escalations`. (So findings that
need the lock are reported as without it: a reference to a deleted document is
`ref.unknown-target`, not `ref.deleted-target`.) Never calls git, the
network or a browser.

## Writing (FR-003)

1. Build the view (core) from the loaded corpus; render the page ([html.md](html.md)).
2. Resolve the target: `cwd.join(out)`.
3. Refuse, writing nothing (exit 5, one `errors` entry, kind `input`, `path` = the target as
   reported below, `code` as listed):
   - the target is a symbolic link (`symlink`) — also for an explicit `--out`;
   - the target exists and is not a regular file (`not-a-file`), e.g. a directory or FIFO (never
     opened);
   - the target's parent directory does not exist (`missing-parent`); plumb creates no directory;
   - the target, after resolving the parent directory's symbolic links, is under the corpus root
     and is `plumb.toml`, `plumb.lock`, `plumb.acks`, `plumb.snapshot` or `plumb.escalations` at
     the root, or a corpus file (any path discovery would load) (`plumb-file`). plumb's file
     names are compared after Unicode compatibility normalization and case folding (NFKC, case
     fold), so `PLUMB.TOML`, `plumb.loc\u{212A}` (Kelvin sign) or `plumb.\u{17F}napshot` (long s)
     are refused even when they do not exist yet; an existing target is also compared by its
     on-disk name and, on unix, by file identity.
   The reported `path` is the target with its parent's links resolved (a corpus file reached
   through a linked folder is reported by its corpus path).
4. Write with the shared atomic writer (`crate::fs::write_atomic`: exclusive temporary file next
   to the target, sync, rename). A failure leaves the target untouched (exit 5, code `write`).

Messages contain no absolute path. `path` (in the result and in errors) is relative to the corpus
root, with leading `..` segments when the target lies outside it (as `guide`, via
`guide::relative_path`).

## Exit codes (FR-005)

| Code | When |
|------|------|
| 0 | Written; no findings and no input errors. |
| 1 | Written; validation reported findings (as `plumb graph`). `complete` is `false` only when they kept documents or references out (`not_shown`); a finding that hides nothing (e.g. `type.missing` on a document that still has an ID) exits 1 with `complete: true` and no "not shown" line. |
| 2 | Usage error (clap). |
| 3 | Schema error, including any `[view]` error; nothing written. |
| 5 | Input error (the file is still written from what was read, `complete: false`), or the write was refused or failed (`written: false`). |

Precedence as 001: 3, then 5, then 1, then 0.

## Text output

A rendering of the JSON result, fixed wording, one item per line:

```text
plumb view: wrote plumb-view.html (192413 bytes)
Knowledge graph: 20 documents, 38 links, 4 groups by folder
```

Then, only when they apply, in this order:

```text
grouped by family, then folder
hidden: 5 documents (status = withdrawn: 5)
hidden reference types: related
(no family): 2 documents
text left out (--no-text)
not shown: 2 documents and 3 references with validation findings (run `plumb validate`)
<finding lines, as plumb validate renders them>
<error lines, as other commands render them>
```

- The grouping phrase: `by folder` (`dir`), `by type`, `by <field>`; for a list, the first line
  says `by <first>` and a `grouped by …` line names the whole order (`<a>, then <b>, then …`,
  `dir` written as `folder`).
- On refusal or write failure the first line is `plumb view: nothing written: <message>`; the
  second line is omitted.
- Numbers are plain decimal digits (no separators); singular forms for 1 (`1 document`, `1 link`,
  `1 group`).

## Global behaviour

- `--root`/`--cwd` as every command; without a `plumb.toml` exit 3 (`no-corpus`).
- No MCP tool and no hook use this command (FR-037).
- Deterministic: the file and the output are byte-identical for the same input (FR-006); the
  determinism gate runs the command with shuffled listings and 1/8 threads and compares the
  written file and stdout.
