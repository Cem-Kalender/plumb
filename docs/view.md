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

## Safety

The text of the documents is untrusted input: a view file of a corpus you do not trust (for
example one attached to an outside contribution) is safe to open.

- **What is rendered**: the body of a document is turned by plumb, with its CommonMark parser,
  into a small tree of headings, paragraphs, lists, emphasis, strong text, inline code and code
  blocks. Only that tree is in the file; the page builds it from a fixed set of elements (`h2`
  to `h4`, `p`, `ul`, `ol`, `li`, `em`, `strong`, `code`, `pre`) with text nodes.
- **What is shown as text**: everything else. Titles, IDs, paths, folder names, field values
  and group names are always plain text, in the panel, the tooltip, the breadcrumb and the
  canvas. HTML in a body (inline or as a block) is shown literally; a link shows only its text
  and an image only its alternative text: link destinations and image sources are not in the
  file at all. HTML comments, and so plumb's markers, are removed. Footnotes stay as
  their literal text (`[^1]`). A title or value with a direction override (such as U+202E) is
  shown inside its own isolated run of text, so it cannot reorder the page's own words around
  it, and a long unbroken string wraps inside the panel.
- **Why the file is safe to open**: the data is a JSON block in which every `<`, `>` and `&`
  is escaped, so no text can end the block or start an element; the page reads it with
  `JSON.parse` and inserts strings only as text, never as markup (no `innerHTML`, no `eval`, no
  attribute taken from the data). A Content-Security-Policy in the file forbids every network
  request and every external resource (`default-src 'none'`; fonts and images only from
  `data:`), so the page can load nothing even by mistake, and it allows exactly one script, the
  page's own renderer (by its SHA-256 hash): an inline event handler or any other script
  added to the file does not run. Tests open a corpus full of
  `<script>`, `</script>`, `onerror=` and `javascript:` text in a real browser and check that
  nothing runs, nothing is loaded and every string is shown as written.

## The `[view]` table

Optional, in `plumb.toml`. Without it the view is titled `Knowledge graph`, grouped by folder,
and shows every document and every reference.

```toml
[view]
title = "Control catalogue"                          # default "Knowledge graph"
group_by = ["family", "dir"]                         # a key or a list of keys; default "dir"
exclude = [{ field = "status", eq = "withdrawn" }]   # default: nothing excluded
hide_ref_types = ["related"]                         # default: none
```

| Key | Value | Meaning |
|-----|-------|---------|
| `title` | non-empty string | The name in the page's title and header and in the report. |
| `group_by` | a key, or a non-empty list of keys without duplicates | How documents are grouped. A key is `dir` (the file's folder), `type` (the declared document type) or the name of a frontmatter field that some document type declares. A field declared as a list (`string-list`) by any document type cannot be a key. |
| `exclude` | list of `{ field = "<field>", eq = "<value>" }` or `{ field = "<field>", ne = "<value>" }` | Documents to leave out. `eq` holds when the field's value is the value (for a list field: the list contains it); `ne` holds when it does not, also when the field is missing. A document is left out when **any** entry holds. For a field that is an enum in every document type that declares it, the value must be one of its values. |
| `hide_ref_types` | list of reference types of the schema, without duplicates | References of these types are removed from the view entirely: not drawn, not counted, not listed, and not used for the layout. |

### How a document is grouped

The keys of `group_by` are tried in order; the first that **applies** groups the document:

- `dir` always applies: the file's folder, `(top level)` for files at the corpus root;
- `type` applies when the document has a declared document type;
- a field applies when the document's value for it is a string that is not empty or only
  whitespace; the group is named by the value as written.

When no key applies (possible only when the list does not end with `dir`), the document goes to
the group `(no <last key>)`, for example `(no family)` or `(no type)`. The page header and the
report say how many documents it holds (`(no family): 2 documents`), so a grouping that does not
fit the knowledge base shows.

A group is identified by its key and value: a folder literally named `(no family)` and the
`(no family)` group are two groups, and so are the folder `rules` and a field value `rules`.

plumb never infers categories. If the grouping you want is not in the schema (a family, an area,
a team), add a field to the document types, fill it in the documents and group by it.

### Examples

By folder (the default; the same as no `[view]` table):

```toml
[view]
group_by = "dir"
```

By document type; untyped documents go to `(no type)`:

```toml
[view]
group_by = "type"
```

By a field, falling back to the folder for documents without it, with withdrawn documents left
out and the informational `related` references hidden:

```toml
[view]
title = "Control catalogue"
group_by = ["family", "dir"]
exclude = [{ field = "status", eq = "withdrawn" }]
hide_ref_types = ["related"]
```

Left-out documents take their references with them: a reference from or to an excluded
document is not drawn and does not count towards any document's size. The report says what is
hidden (`hidden: 5 documents (status = withdrawn: 5)`, `hidden reference types: related`), and so
does the page header (`hiding 5 documents: status = withdrawn`). Hidden documents are not
findings: they never make the view incomplete. When every document is excluded, the page says
so ("All documents are hidden by [view] exclude.").

### Errors

Every error in the table is a schema error (exit 3) for **every** command, like any other error
in `plumb.toml`; nothing is written. Each names its key (`view.group_by[0]`) and code:

| Code | When |
|------|------|
| `unknown-key` | A key other than `title`, `group_by`, `exclude`, `hide_ref_types`, or an `exclude` entry key other than `field`, `eq`, `ne`. |
| `invalid-value` | A value of the wrong TOML type; an empty `title`; an empty `group_by` list; an `exclude` entry without `field` or without exactly one of `eq` and `ne`. |
| `unknown-field` | A field that no document type declares (with the closest declared field as a suggestion). |
| `list-field` | A `group_by` field declared as a list by some document type. |
| `unknown-value` | An `exclude` value outside the values of an enum-only field (with a suggestion). |
| `unknown-ref-type` | A `hide_ref_types` entry that is not a reference type (with a suggestion). |
| `duplicate` | A repeated `group_by` key or `hide_ref_types` entry. |
