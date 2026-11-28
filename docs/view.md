# The knowledge graph view

`plumb view` writes one self-contained HTML file that shows the knowledge base as a knowledge
graph, for the people who own it: where knowledge is concentrated, which documents many others
rely on, how areas connect and which areas stand alone. Agents and CI run the command and read
its report; they never need the page. For machine use, `plumb graph --format json` stays the
interface.

Specification: `specs/004-knowledge-graph-view/` (spec.md, contracts/cli.md,
contracts/output-json.md, contracts/html.md).

## What the view shows

- **Zoomed out**, each group of documents is a circle sized by its documents, labelled with its
  name and, when the circle is large enough on screen, the title of its most linked document.
  Lines between circles are weighted by the number of links between the two groups.
- **Zoomed in**, documents are dots sized by how many other documents link to them, coloured by
  their group, with their declared references as lines.
- **Groups** are folders by default: the folder a file is in, `(top level)` for files at the
  corpus root. The `[view]` table can group by document type or a frontmatter field instead (see
  below).
- **Labels** are the `title` field, else the document's first heading, else its ID.
- **Links**: one per (source document, target document, reference type). References from or to
  a section count for its document; references within one document are not drawn.

What it does **not** show: no maintenance state of any kind (changes, staleness,
acknowledgements, escalations), no inferred categories or relations, nothing that is not a
declared reference. Documents and references that validation findings keep out of the graph are
not drawn either; the page header then says how many (`Not shown: …`, run `plumb validate`).

## Command

```text
plumb [--root <dir>] [--cwd <dir>] [--format text|json] view [--out <path>] [--no-text]
```

| Option | Default | Meaning |
|--------|---------|---------|
| `--out <path>` | `plumb-view.html` | The file to write, relative to the working directory. It may lie outside the corpus. |
| `--no-text` | off | Leave the document text out of the file. |

`plumb view` reads `plumb.toml` and the corpus files only; it never reads or writes
`plumb.lock`, `plumb.acks`, `plumb.snapshot` or `plumb.escalations`, and never calls git, the
network or a browser. The file is written atomically (a temporary file next to the target, then
a rename). plumb refuses, writing nothing, when the target is a symbolic link, exists and is not a
regular file, has no existing parent directory (plumb creates none), or is one of plumb's own
files or a corpus file (also through a linked folder).

The same input always gives the same file, byte for byte: no timestamp, absolute path, host or
user name is in it, and the layout is computed by plumb with a deterministic algorithm.

## Output

```text
plumb view: wrote plumb-view.html (192413 bytes)
Knowledge graph: 20 documents, 38 links, 4 groups by folder
```

When validation findings keep documents or references out of the view, a line says how many,
followed by the findings as `plumb validate` prints them; input errors follow as for every
command. A refused or failed write prints `plumb view: nothing written: <reason>`.

`--format json` writes the plumb envelope with `command: "view"`; the result has the path
(relative to the corpus root, `..` when outside it), the byte size, the title, the counts, the
grouping, whether text is included, the excluded documents, hidden reference types, `(no …)`
groups, `not_shown` and the findings. Schema: `schemas/view.schema.json`. The data embedded in
the page is internal and may change between versions.

## Exit codes

| Code | When |
|------|------|
| 0 | Written; no findings, no input errors. |
| 1 | Written; validation reported findings (as `plumb graph`). When they kept documents or references out, `complete` is `false` and the report and page say how many. |
| 2 | Usage error. |
| 3 | Schema error (including `[view]`); nothing written. |
| 5 | A corpus file could not be read (the file is still written from the rest), or the write was refused or failed. |

## Opening and sharing the file

Open the file from disk in a browser; it needs no server and no network. Everything is inside:
the data, the renderer (plumb's own script, no library), the style sheet and the two typefaces
(Inter and Source Serif 4, Latin subset, under the SIL Open Font License 1.1; the licence texts
are in plumb's source under `crates/plumb/assets/fonts/`). The file can be attached to a pull
request or published by CI as a build artefact. Without JavaScript the page only says that the
view needs it.

**Browser support**: the page is tested in Chrome (laptop and phone sizes) and uses only
standard web features, so other current browsers are expected to work; they are not tested.

## The `[view]` table

Optional, in `plumb.toml`: `title` (the name on the page, default `Knowledge graph`),
`group_by`, `exclude` and `hide_ref_types`. The full description follows with grouping by
category (spec 004, user story 5); errors in the table are schema errors (exit 3) for every
command.
