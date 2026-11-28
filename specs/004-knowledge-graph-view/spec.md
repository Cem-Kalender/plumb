# Feature Specification: `plumb view`, a knowledge graph for humans

**Feature Branch**: `004-knowledge-graph-view`

**Created**: 2026-11-28

**Status**: Draft

**Input**: User description: "Feature 004: `plumb view`, a knowledge graph for humans" — full text
in the feature description handed to `/speckit-specify` (owner decisions 1–9 and lead decisions
10–20 are binding). The approved prototype is kept as design reference, not production code, in
[reference/](reference/): `knowledge-graph.html` (the page), `plumb-view.mjs` (a generator reading
`plumb graph --format json` plus the files), `ui-test.mjs` and `drag-test.mjs` (real-interaction
browser tests).

## Overview

plumb is first an agent's tool: the agent keeps the knowledge base consistent through plumb's
commands, hooks and MCP tools. The human who owns the knowledge base still needs to see its
**overall shape**: where knowledge is concentrated, which documents matter most (many others rely
on them), how areas connect, and which areas stand alone.

`plumb view` writes one self-contained HTML file that shows the corpus as a knowledge graph with
**semantic zoom**: zoomed out, areas (groups) are circles; zoomed in, documents are dots and
declared references are lines. A side panel shows a folder or a document. Two earlier attempts
that showed change detail and lists were rejected as information dumps; the semantic-zoom
prototype was approved ("This looks perfect"). The view shows no maintenance state at all.

**Users**: the human owner of the knowledge base (primary for this feature), reviewers who open
the file attached to a pull request or published by CI, and agents or CI that run the command
(they read its stdout report, never the page).

**Terms used in this spec** (in addition to 001's, 002's and 003's):

- **View file**: the HTML file `plumb view` writes.
- **Document**: a corpus file that is a graph file node (a usable, unambiguous ID; 001/FR-039).
- **Group**: the set of documents that share a grouping value (FR-010–FR-015); drawn as a circle
  when zoomed out.
- **Grouping key**: one entry of `group_by`: `dir` (the file's folder), `type` (the document
  type) or a frontmatter field name.
- **`(no <key>)` group**: the explicit group of documents for which no grouping key applies.
- **Link**: a document-level link: one per (source document, target document, reference type)
  for which at least one declared reference from the source file or one of its sections to the
  target file or one of its sections exists in the graph (FR-007).
- **Incoming count**: the number of distinct other documents with at least one drawn link to a
  document (FR-008).
- **Folder view / document view**: the two contents of the side panel (FR-024, FR-025).
- **Level of detail**: what the graph shows at the current zoom: groups (zoomed out) or
  documents (zoomed in), crossfading in between (FR-020).
- **Dominant level**: the level whose opacity is at least one half at the current zoom; picking
  follows it (FR-021).

## Clarifications

### Session 2026-11-28 (product lead)

- Q: When findings or input errors keep documents or references out of the view, does the page
  say so? → A: Yes. The file is still written (exit 1 for findings, 5 for input errors, as
  `graph`), and the page header carries one neutral line "Not shown: <n> documents and <m>
  references with validation findings (run `plumb validate`)" (FR-005, FR-031).
- Q: What if `group_by` names a list-valued field? → A: A configuration error (exit 3) when any
  document type declares that field with a list kind (FR-012).
- Q: Are `hide_ref_types` removed entirely or only not drawn? → A: Removed entirely: not drawn,
  not counted, not listed, not used by the layout; the header names them (FR-014).
- Q: What does a dot's size count? → A: Distinct other documents linking to it (also the folder
  view's incoming count); group line weights count document-level links (FR-008, FR-019).
- Q: Does `[view]` get a page title? → A: Yes, an optional `title` string, default "Knowledge
  graph", used in the page's `<title>` and header; approved as an addition to the lead's key list
  (FR-012, FR-026).
- Lead confirmations of the draft's own choices: write refusals exit 5 and missing parents are not
  created; reported path relative to the root as `guide`; `(top level)` group; groups identified
  by (key, value); `exclude` entries `{field, eq|ne}` matched with OR, enum values checked; subtitle
  and label rules; body subset rendering; search order; no MCP tool. The interactivity bound
  (SC-007) is strict only on reference hardware (opt-in by an environment flag); in CI it is
  measured and reported and fails only above 100 ms for a single redraw. The NIST-like view
  fixture is a separate copy (`view-nist`), so no existing fixture or golden changes. The
  production browser tests take the Chrome path from an environment variable.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Generate the view of a corpus with no configuration (Priority: P1) 🎯 MVP

As the owner of a knowledge base, I run `plumb view` in my corpus and get one HTML file I can open
from disk, attach to a pull request or publish from CI. With no configuration, documents are
grouped by folder, labelled by title, sized by how many documents link to them, and linked by
their declared references. The command tells me (and CI) what it wrote and what is missing.

**Why this priority**: Without the file there is nothing to look at; every other story builds
on it. It is also the only part agents and CI touch.

**Independent Test**: On the invoicing fixture with no `[view]` table, run `plumb view` and
`plumb view --format json`; confirm the file is written atomically at `plumb-view.html` in the
working directory, the report states 20 documents in 4 groups (`definitions`, `procedures`,
`regulations`, `rules`) by folder with the hand-counted link count, the file contains no network
reference, and that repeated runs with shuffled file enumeration and 1 or 8 threads produce a
byte-identical file and report.

**Acceptance Scenarios**:

1. **Given** the invoicing fixture with no `[view]` table, **When** `plumb view` runs in its
   root, **Then** `plumb-view.html` is written, exit code 0, and the text report names the path,
   the byte size, 20 documents, the link count, 4 groups and "grouped by folder".
2. **Given** the same corpus, **When** `plumb view --format json` runs, **Then** stdout is the
   plumb envelope (`plumb_format`, `command: "view"`, `complete`, `result`, `errors`) and
   `result` matches the committed JSON Schema and the hand-written expectation.
3. **Given** the same corpus, **When** the command runs twice, with shuffled enumeration and
   with 1 and 8 threads, **Then** the view file and the report are byte-identical each time.
4. **Given** `--out reports/kb.html` (relative to the working directory, parent existing),
   **Then** the file is written there; **Given** an `--out` that is a symbolic link, a
   directory, `plumb.toml`, `plumb.lock`, `plumb.acks`, `plumb.snapshot`, `plumb.escalations` or
   a corpus file, **Then** nothing is written, the existing file is unchanged and the command
   exits 5 with an error naming the path and the reason.
5. **Given** a corpus with validation findings (a document without an ID, a broken reference),
   **When** `plumb view` runs, **Then** the file is still written, the report lists the findings
   that kept documents or references out of the view, `complete` is `false` and the exit code
   is 1 (as `plumb graph`).
6. **Given** any corpus, **Then** the view file contains no reference to a network resource (no
   `http:`, `https:` or protocol-relative URL loaded by the page, no web font), no timestamp, no
   absolute path and nothing from the environment.
7. **Given** a document without a `title` field, **Then** its label is its first heading's text,
   or its ID when it has no heading.

---

### User Story 2 - See the shape and explore it (Priority: P1)

As the owner, I open the view file and see my knowledge base zoomed out: each group is a circle
sized by its documents, lines between circles are weighted by the links between groups, and each
circle shows its name and its most-linked document. I click a circle to see the folder's
documents; I zoom in, and documents become dots sized by how many documents link to them; I
hover to see a title and path and click to read the document with its fields, text and links,
following links from document to document.

**Why this priority**: This is the approved design; it is what the owner asked for.

**Independent Test**: The browser interaction test on the invoicing view (laptop viewport)
clicks the largest circle and checks the folder view; clicks "zoom in on this folder" and checks
that documents dominate; hovers and clicks a dot and checks the document view; follows a "linked
from" entry; drags starting on a circle and on a dot without opening anything; zooms with the
wheel, the buttons and a pinch; uses "show everything" and Esc.

**Acceptance Scenarios**:

1. **Given** the invoicing view opened in a browser, **When** it finishes loading, **Then** the
   whole graph is fitted to the window at the group level: 4 circles, each labelled with its
   folder name and, as a subtitle, the title of its document with the highest incoming count.
2. **Given** the group level, **When** the user clicks the `rules` circle without moving,
   **Then** the side panel opens the folder view: breadcrumb, the folder name, its 6 documents
   with file name, title and incoming count, and a "zoom in on this folder" button.
3. **Given** the folder view, **When** the user clicks "zoom in on this folder", **Then** the
   graph flies to that group and the document level is dominant.
4. **Given** the document level, **When** the user hovers a dot, **Then** a tooltip shows its
   title and path; **When** the user clicks it, **Then** the document view shows its type, title,
   frontmatter fields, rendered text, "links to" and "linked from" lists with the reference type
   of each entry, and a breadcrumb back to its folder.
5. **Given** the document view, **When** the user clicks an entry of "linked from", **Then** the
   graph flies to that document and the panel shows it, scrolled to the top.
6. **Given** a press on a circle or a dot followed by a movement beyond a small threshold before
   release, **Then** the graph pans by the movement and no panel opens or changes.
7. **Given** the wheel, a trackpad pinch, a two-finger touch pinch, or the + and − buttons,
   **Then** the graph zooms (around the pointer or pinch centre; around the centre for buttons);
   **Given** "show everything", **Then** the whole graph fits again; **Given** Esc, **Then** the
   panel closes.
8. **Given** a zoom inside the crossfade range, **Then** both levels are visible with
   complementary opacity, and a click selects an item of the dominant level only.

---

### User Story 3 - Use it comfortably on a laptop and a phone (Priority: P1)

As the owner, I can read long folders and long documents in the panel on a laptop and on a phone:
the panel scrolls on its own with a visible scrollbar and a "scroll for more" hint, the page
itself never scrolls, scrolling the panel never zooms the graph, every newly opened item starts
at the top, and on a phone the panel is a bottom sheet I can use with touch.

**Why this priority**: The owner made usability an acceptance criterion, not polish; earlier
attempts failed on exactly these points.

**Independent Test**: The browser interaction tests run on a laptop viewport (1280×700, mouse)
and a phone viewport (390×844, touch), with scrollbars shown, on the invoicing view, an edge-case
view with a long folder and a long document, and the 2,000-file view: open a long folder, scroll the panel with the real device (wheel / touch swipe),
check the panel content moved, the zoom did not change and the page did not scroll; open a
document from the list and check it starts at the top; scroll to its end and check the last line
is visible and the hint is gone; close the panel.

**Acceptance Scenarios**:

1. **Given** a folder or document whose content is taller than the panel, **Then** the panel shows
   an always-visible scrollbar and a "scroll for more" hint; **When** scrolled to the end, **Then**
   the hint disappears and the last element is fully visible.
2. **Given** the pointer or finger over the panel, **When** the user scrolls or swipes, **Then**
   the panel content scrolls and the graph's zoom and position do not change.
3. **Given** any interaction, **Then** the page itself never scrolls horizontally or vertically.
4. **Given** a scrolled panel, **When** another folder or document is opened, **Then** the panel
   starts at the top.
5. **Given** the phone viewport, **Then** the panel is a bottom sheet that fits the screen, taps
   open circles, dots and list entries, and a swipe inside the sheet scrolls only the sheet.
6. **Given** both viewports, **Then** the panel, the header, the zoom buttons and the search box
   lie fully inside the viewport and do not cover each other.

---

### User Story 4 - Open a view of untrusted content safely (Priority: P1)

As a reviewer, I can open a view file of a corpus I do not trust (for example one attached to an
outside contribution) without any of its text being interpreted as markup or script.

**Why this priority**: Document text is untrusted input; a view file published by CI or attached
to a pull request must be inert.

**Independent Test**: On the hostile-content fixture (titles, field values, paths, headings and
bodies containing `<script>`, `</script>`, `<img src=x onerror=…>`, `javascript:` links, HTML
comments and quotes), generate the view, open it in a real browser, open every document, and
confirm that no injected script runs, no element from document text exists in the page, and the
hostile strings are shown as literal text.

**Acceptance Scenarios**:

1. **Given** a title `</script><script>window.__pwned=1</script>`, **Then** the embedded data
   block is not terminated early and `window.__pwned` stays undefined.
2. **Given** a body with `<img src=x onerror="window.__pwned=1">` and raw HTML blocks, **Then**
   they are shown as literal text and no `img` element exists in the panel.
3. **Given** a body link `[click](javascript:window.__pwned=1)`, **Then** only the link text is
   shown, as plain text; no clickable element carries the destination.
4. **Given** plumb markers (`<!-- plumb:… -->`) in a body, **Then** they are not shown.
5. **Given** a field value or path with `"`, `'`, `&`, `<` and `>`, **Then** it is shown
   exactly as written in the tooltip, panel, breadcrumb and search results.

---

### User Story 5 - Group by category and hide what does not belong (Priority: P2)

As the owner of a catalogue-style knowledge base, I set a `[view]` table in `plumb.toml` to group
documents by a category the schema already has (the document type or a frontmatter field, with a
fallback), to hide documents such as withdrawn items, and to leave out reference types I do not
want drawn. Mistakes in this table are reported like other schema errors, so a typo never gives a
silently empty view.

**Why this priority**: Folder grouping already gives a sensible view of most corpora (US1); some
corpora (the NIST-like catalogue) need categories.

**Independent Test**: On the NIST-like view fixture (a copy of 003's `nist-slice` with a
`[view]` table) with `group_by = ["family", "dir"]` and
`exclude = [{ field = "status", eq = "withdrawn" }]`, the report and the page show one group per
family code, the withdrawn controls and enhancements are absent with their links, and the header
states how many documents are hidden and why; each malformed `[view]` table of the error fixture
exits 3 with the expected key, code and suggestion.

**Acceptance Scenarios**:

1. **Given** `group_by = "family"` on the NIST-like view fixture, **Then** documents are grouped by
   their `family` value (`QX`, `WK`); the family documents themselves carry the field and join
   their family's group.
2. **Given** `group_by = ["family", "dir"]` and a document without a `family` value, **Then** it
   is grouped by its folder.
3. **Given** `group_by = "family"` and a document without a `family` value, **Then** it is in the
   group `(no family)`, and the page header and the report state how many documents are in it.
4. **Given** `exclude = [{ field = "status", eq = "withdrawn" }]`, **Then** the withdrawn
   documents and every link to or from them are absent from the page, the counts and the layout;
   the header says "hiding <n> documents: status = withdrawn" and the report lists the count per
   selector.
5. **Given** `hide_ref_types = ["related"]`, **Then** no `related` link is drawn, counted or
   listed, and the header names the hidden reference types.
6. **Given** `group_by = "famly"` (a field no document type declares), an unknown key in
   `[view]`, an unknown reference type in `hide_ref_types`, or an `exclude` entry with an unknown
   field or without exactly one of `eq` and `ne`, **Then** every plumb command exits 3 with a
   schema error naming the `view.*` key, a stable code and, where one exists, a suggestion.
7. **Given** `group_by = "type"`, **Then** groups are the document types, and documents without a
   declared type are in `(no type)`.
8. **Given** `plumb guide`, **Then** the generated guide mentions `plumb view` and the `[view]`
   table in fixed text.

---

### User Story 6 - Find a document (Priority: P2)

As the owner, I type part of a title, ID or path into a "find a document" box, move through the
results with the keyboard, and choose one; the graph flies to that document and opens it.

**Why this priority**: With hundreds of documents, finding a known one by panning is slow; the
graph is still the primary view.

**Independent Test**: In the browser test on the invoicing and NIST-like views, type a fragment
of a title, of an ID and of a path, use arrow keys and Enter, and check the document view opens
for the chosen document at the document level; check Esc clears the results; check the same with
taps on the phone viewport.

**Acceptance Scenarios**:

1. **Given** the query `payment`, **Then** the results list every document whose title, ID or
   path contains it, case-insensitively, in a defined order, each showing title and path.
2. **Given** results, **When** the user presses ↓/↑, **Then** the highlighted result moves;
   **When** Enter, **Then** the graph flies to that document at the document level and opens its
   document view, scrolled to the top.
3. **Given** a query that matches nothing, **Then** the box says no document matches.
4. **Given** focus in the box, **When** Esc, **Then** the results close (and a second Esc closes
   the panel); typing in the box never zooms or pans the graph.
5. **Given** an excluded document, **Then** it is never a search result.

---

### User Story 7 - Large corpora stay fast (Priority: P3)

As the owner of a 2,000-file knowledge base, `plumb view` finishes within the usual command
budget and the page stays interactive while I pan and zoom; for very large corpora I can leave the
document text out of the file.

**Why this priority**: The budget is a project rule (Principle VI); most corpora are smaller.

**Independent Test**: On the generated 2,000-file corpus, run `plumb view` on reference hardware
and check it completes in under 2 seconds including layout; run the browser test that pans and
zooms across both levels and check the frame times; run with `--no-text` and check the file has no
bodies and the document view says the text was left out.

**Acceptance Scenarios**:

1. **Given** the generated 2,000-file corpus, **When** `plumb view` runs on reference hardware,
   **Then** it completes in under 2 seconds, layout included.
2. **Given** the 2,000-file view in a browser, **When** the test pans and zooms through both
   levels, **Then** no single redraw takes longer than the interactivity bound (SC-007).
3. **Given** `--no-text`, **Then** the view file contains no document body text, the report says
   text was left out, and every document view shows fields and links and says that the text was
   left out of this view.

---

### Edge Cases

- **Empty corpus** (no documents, or all excluded): the file is written and the page says the
  knowledge base has no documents to show (and, when all were excluded, by which selectors);
  exit 0 unless findings exist.
- **One group only**: the group level shows one circle; the layout still meets FR-017.
- **A document with no links**: drawn at minimum size inside its group; incoming count 0.
- **A group with no links to other groups**: drawn as a circle with no lines; it stands alone
  visibly.
- **Links inside one document** (section to section of the same file): not drawn, not counted.
- **Several references between the same two documents with the same type**: one link.
- **Two reference types between the same two documents**: two links; one line drawn per pair at
  the document level, highlighted when either is; both listed in the panel with their types.
- **Files at the corpus root** with `dir` grouping: their group is `(top level)`.
- **A grouping value equal to the text of an explicit group label** (a folder named
  `(top level)`, a field value `(no family)`): it is a different group; groups are identified by
  key and value, not by display name.
- **Empty string value or empty list** for a grouping field: treated as no value.
- **Sections**: not drawn; references from and to sections count for their documents.
- **Documents with findings** (no usable ID, duplicate ID): absent from the view, listed in the
  report and stated in the header (FR-031).
- **Input errors** (unreadable or non-UTF-8 files): the view is still written from what was read;
  exit 5; header and report say so.
- **Very long titles, paths and field values**: truncated with an ellipsis in labels and rows,
  shown in full in the document view and tooltip; nothing overflows the panel horizontally.
- **Non-ASCII text** (titles, folder names): shown as written; ordering is by bytes, never locale.
- **Existing file at `--out`**: replaced atomically; never through a symbolic link.
- **Browser without JavaScript**: the page shows a short static message that the view needs
  JavaScript.
- **Window resize or phone rotation**: the graph keeps its centre and the panel adapts
  (side panel above 640 px width, bottom sheet at or below).

## Requirements *(mandatory)*

Requirement numbers are new in this spec. "001/FR-0xx", "002/FR-0xx" and "003/FR-0xx" refer to
specs 001–003. Every requirement of 001–003 stays in force except where "Changes to 001–003"
says otherwise.

### Functional Requirements

**Command and file (US1)**

- **FR-001**: plumb MUST provide `plumb view [--out <path>] [--no-text]` with the global options
  (`--root`, `--cwd`, `--format text|json`). It writes one view file: by default
  `plumb-view.html` in the working directory; `--out` is relative to the working directory.
- **FR-002**: The view file MUST be self-contained: the data, the renderer script and the style
  sheet are embedded, and so are the prototype's typefaces (Inter 400/500/600 and Source Serif 4
  400/600, Latin subset, under their open font licence, with the prototype's fallback stacks); it
  loads nothing from the network or from other files and works opened from disk. The renderer is
  plumb's own code shipped in the binary, with no third-party script library.
- **FR-003**: The file MUST be written atomically (a temporary file next to the target, then a
  rename) with plumb's shared writer. The write MUST be refused, with nothing written and exit
  5, when the target is a symbolic link or exists and is not a regular file, or is one of
  plumb's own files under the corpus root (`plumb.toml`, `plumb.lock`, `plumb.acks`,
  `plumb.snapshot`, `plumb.escalations`) or a corpus file. A missing parent directory is an error
  (exit 5); plumb does not create directories for the view.
- **FR-004**: The command's stdout MUST report, in text and in JSON (envelope `command: "view"`,
  explicit format version, committed JSON Schema): the path written (relative to the corpus root,
  with leading `..` segments when outside it, as `guide`), the byte size, the title, the counts of
  documents, links and groups, the grouping as resolved, whether text is included, the excluded
  documents (count per `exclude` selector), the hidden reference types, the `(no …)` groups with
  their document counts, and the findings and input errors that kept items out of the view.
- **FR-005**: Exit codes follow the shared table (001 contracts/cli.md): 0 when written and
  complete; 1 when written but validation findings kept documents or references out of the view;
  2 usage; 3 schema error (including `[view]`); 5 when any input could not be read (the file is
  still written from what was read) or the write failed or was refused. Precedence as 001.
- **FR-006**: The view MUST be byte-identical for the same input (files, schema, arguments):
  independent of file enumeration order, thread count, time, locale and environment. It contains
  no timestamp, absolute path, host or user name.

**View data (US1, US5)**

- **FR-007**: The view's documents are the graph's file nodes minus excluded ones (FR-013). Its
  links are the document-level aggregation of the graph's edges: one link per (source document,
  target document, reference type) with at least one edge from the source file or one of its
  sections to the target file or one of its sections; edges within one document, edges of hidden
  reference types (FR-014) and edges to or from excluded documents are dropped. Each link keeps
  its reference type and class (hard or soft). Section-level detail stays in `plumb graph`.
- **FR-008**: A document's incoming count is the number of distinct other documents with at least
  one link to it in the view. It sets the dot size and is shown in folder views and tooltips.
- **FR-009**: A document's label is its `title` frontmatter value when that is a non-empty
  string, else the plain text of its first heading, else its ID.
- **FR-010**: Grouping MUST default to the file's folder (the corpus-relative parent directory;
  `(top level)` for files at the root). `group_by` (FR-012) can set it instead to `type`, a
  frontmatter field name, or a list of these and `dir` tried in order: the first key that applies
  to a document groups it. `dir` always applies; `type` applies when the document has a declared
  type; a field applies when the document has a non-empty value for it.
- **FR-011**: A document to which no key applies MUST be placed in the explicit group
  `(no <last key>)`; the page header and the report MUST state how many documents are in each such
  group. Groups are identified by (key, value); no category is ever inferred from links,
  names or layout (Principle V).
- **FR-012**: `plumb.toml` MAY contain a `[view]` table, validated like the rest of the schema
  (exit 3 for every command, with key, code, message and suggestion where one exists), with
  optional keys:
  - `group_by`: a string or a non-empty list of strings, each `dir`, `type` or a field name
    declared by at least one document type; no duplicates; a field that any document type
    declares with a list kind is an error;
  - `exclude`: a list of selectors `{ field = "<name>", eq = "<value>" }` or
    `{ field = "<name>", ne = "<value>" }` with the field condition meaning of `plumb coverage`
    (003/FR-015: a list field contains the value; a missing field never satisfies `eq` and always
    satisfies `ne`); the field must be declared by some document type; for an enum field the
    value must be one of its declared values;
  - `hide_ref_types`: a list of reference type names of the schema;
  - `title`: a non-empty string naming the knowledge base on the page (default
    `Knowledge graph`).
  Unknown keys, unknown names and wrong value types are errors.
- **FR-013**: A document is excluded when any `exclude` selector matches it. Excluded documents
  and their links are absent from the data, the counts, the layout and the search; the page header
  states how many documents are hidden and by which selectors.
- **FR-014**: References of a type in `hide_ref_types` are not drawn, counted, listed or used by
  the layout; the page header names the hidden types.

**Layout (US1)**

- **FR-015**: Positions MUST be computed by plumb at generation time with a deterministic
  force-directed layout: fixed start positions, a fixed iteration count, no randomness. Groups are
  laid out first (attracted by their link weights), then documents around their group (hard links
  pulling more strongly than soft ones), then a pass that moves whole groups apart until no two
  group circles overlap.
- **FR-016**: For identical results on every platform the layout MUST use only addition,
  subtraction, multiplication, division and square root, evaluated in a fixed order, with
  constants written as literals; coordinates and radii are rounded before output.
- **FR-017**: The layout MUST satisfy: every coordinate is finite; no two group circles overlap;
  every document lies inside its group's circle (the circle is computed to cover its members).
- **FR-018**: The layout only places items; it never creates, removes or infers a relation or a
  group (Principle V).

**Page: levels of detail, panel, navigation (US2)**

- **FR-019**: At the group level each group is a circle with an area growing with its document
  count, labelled with the group name and, as a subtitle, the label of its member with the highest
  incoming count (ties by ID; no subtitle when no member has incoming links); lines between
  circles are weighted by the number of links between the two groups (either direction).
- **FR-020**: At the document level each document is a dot sized by its incoming count and
  coloured by its group; links are lines, hard ones more visible than soft ones. The two levels
  crossfade over a fixed zoom range relative to the fitted zoom.
- **FR-021**: A click (press and release without movement beyond a small threshold) selects an
  item of the dominant level only; a click on empty space closes the panel. A press followed by
  movement pans and never opens or changes anything.
- **FR-022**: Navigation MUST support: drag to pan (also when the drag starts on a circle or dot);
  zoom with the wheel, a trackpad pinch, a two-finger touch pinch, and + and − buttons; a "show
  everything" button that fits the whole graph; Esc to close the panel. Zoom is bounded.
- **FR-023**: Hovering a document (document level) shows a tooltip with its label, path and
  incoming count; hovering a group shows its name and document count. Selecting or hovering a
  document highlights it and its linked documents.
- **FR-024**: The folder view MUST show a breadcrumb, the group's kind (folder or the grouping key)
  and name, its document count, its documents (file name, label, incoming count; ordered by path),
  and a "zoom in on this folder" (or group) button that flies to the group at the document level.
  Each document entry opens its document view.
- **FR-025**: The document view MUST show the document type, label, ID, the declared frontmatter
  fields (field-name order, as `plumb graph`'s `fields`), the rendered text (FR-033), "links to"
  and "linked from" lists (each entry: label, path, reference type; clicking flies to and opens
  that document), and a breadcrumb back to its group.
- **FR-026**: The page's title and header MUST show the configured `title` (FR-012). The header
  MUST state the number of documents, links and groups and the
  grouping, plus the hidden documents (FR-013), the hidden reference types (FR-014), the
  `(no …)` group counts (FR-011) and incompleteness (FR-031) when they apply. It shows nothing
  else about state: no change, staleness, acknowledgement or escalation information anywhere.
- **FR-027**: The page MUST follow the approved prototype (`reference/knowledge-graph.html`) as
  closely as possible, as its visual and behavioural reference: the single dark look (palette,
  per-group colours, typefaces and sizes, circle and dot rendering, labels, panel layout,
  breadcrumb, buttons, legend line, hint texts; no light mode) and its interactions (semantic-zoom
  thresholds and crossfade, picking, folder view, document view, fly-to, drag, zoom and pinch,
  Esc, scroll behaviour, the phone bottom sheet). It deviates only where this spec requires it:
  embedded data instead of side files, embedded fonts instead of a font service, `[view]`
  grouping and exclusion, `(no <key>)` groups and their header count, the incompleteness line,
  `--no-text`, safe text rendering, and the added search box. The deviations are listed in
  contracts/html.md.

**Page: usability (US3)**

- **FR-028**: The panel MUST scroll independently with an always-visible scrollbar and a
  "scroll for more" hint that is shown while content remains below and disappears at the end; the
  last element is fully visible at the end. Scrolling or swiping over the panel MUST NOT zoom or
  pan the graph. The page itself MUST NOT scroll in either direction. Every newly opened folder or
  document starts at the top.
- **FR-029**: The page MUST work at 1280×700 with a mouse and at 390×844 with touch: above 640 px
  width the panel is a side panel; at or below, a bottom sheet. Header, search box, zoom buttons
  and panel stay inside the viewport and do not overlap.

**Search (US6)**

- **FR-030**: The page MUST provide a "find a document" box matching the query case-insensitively
  as a substring of label, ID and path; results ordered by match strength (exact ID, then ID or
  label prefix, then other matches), then path; at most a fixed number shown with the total. The
  results are keyboard navigable (↓, ↑, Enter, Esc) and tappable; choosing one flies to the
  document at the document level and opens its document view.

**Honesty and safety (US1, US4)**

- **FR-031**: When findings or input errors kept items out of the view, the page header MUST say
  so in one neutral line with the number of missing documents and references and the command that
  lists them (`plumb validate`), and the report and exit code say so (FR-004, FR-005)
  (Principle III).
- **FR-032**: All document-derived text (labels, IDs, paths, field values, group names, bodies) is
  untrusted. The data MUST be embedded as an inert JSON data block in which `<` is escaped, so no
  content can end it; the renderer MUST insert document-derived text only as text (never parsed as
  markup), and MUST NOT create links, images or other elements with document-provided attributes.
- **FR-033**: Bodies are rendered as a small Markdown subset: headings, paragraphs, lists,
  emphasis, inline code (fenced and indented code as preformatted text). Link text is shown as
  plain text without its destination; images as their alternative text; plumb markers are
  removed; any other raw HTML and everything outside the subset are shown as literal text. The
  document's first level-1 heading is not repeated under the title.
- **FR-034**: `--no-text` MUST leave every body out of the view file; the document view then shows
  fields and links and states that the text was left out of this view; the report says so.

**Performance (US7)**

- **FR-035**: `plumb view` on the generated 2,000-file corpus MUST complete in under 2 seconds on
  reference hardware, layout included, and be covered by the instruction-count benchmarks
  (Principle VI).
- **FR-036**: The 2,000-file page MUST stay interactive: pan and zoom without visible stalls at
  both levels (SC-007).

**Interface boundaries and guidance**

- **FR-037**: `plumb graph --format json` stays the agents' interface and is unchanged. The view
  file's embedded data is an internal detail, not a contract, and no MCP tool is added
  (Principle IV).
- **FR-038**: The generated guide (`plumb guide`, the plugin's skill) MUST mention `plumb view` and
  the `[view]` table in fixed text, generated from schema plus fixed text only (Principle II),
  byte-identical for the same inputs.
- **FR-039**: The browser interaction tests MUST run as a separate script with node, a pinned
  `puppeteer-core` and an installed Chrome, outside `cargo test`, documented and runnable locally
  and in CI, never a dependency of the binary; the Chrome executable is given by an environment
  variable. They really click, tap, scroll, swipe and drag,
  with scrollbars shown, on the laptop (1280×700) and phone (390×844, touch) viewports, on: the
  invoicing fixture (no configuration), the NIST-like view fixture with `group_by` and `exclude`, the
  2,000-file generated corpus (performance), and the hostile-content fixture.
- **FR-040**: No part of this feature may use an LLM, embeddings, fuzzy matching, a network, a
  server, file watching, git, or randomness.

### Changes to 001–003

| Item | Change |
|------|--------|
| 001 schema-toml contract | New optional `[view]` table (FR-012). |
| 001 contracts/cli.md | New command `view` (FR-001–FR-005). |
| 001 exit codes | Unchanged; `view` uses the shared table. |
| 002/FR-048–FR-051 (guide) | Fixed text naming `plumb view` and `[view]` (FR-038). |

### Key Entities

- **View configuration**: page title, grouping keys (ordered), exclude selectors, hidden reference
  types.
- **View document**: ID, label, type, path, group, incoming count, position, size, fields, body
  (unless `--no-text`).
- **View link**: source and target document, reference type, class.
- **Group**: key, value (display name), members, position, radius, top document, links to other
  groups with weights.
- **View report**: path, bytes, counts, grouping, text included, excluded counts, hidden types,
  `(no …)` groups, findings and errors.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the invoicing fixture with no configuration, the view shows exactly 4 groups and
  20 documents, with the hand-counted links and incoming counts (100% match with the hand-written
  expectation).
- **SC-002**: On the NIST-like view fixture with `group_by = ["family", "dir"]` and the withdrawn
  exclusion, the view shows one group per family and none of the withdrawn items (hand-written
  expectation, 100%).
- **SC-003**: Each owner decision 1–9 is checked by at least one automated browser interaction
  test step that uses real clicks, taps, wheel scrolls, swipes or drags, on both the laptop and
  the phone viewport where it applies, with scrollbars shown; all steps pass.
- **SC-004**: The view file and the report are byte-identical in 100% of determinism runs
  (shuffled enumeration, 1 and 8 threads, repeated runs) on every view fixture and the generated
  corpus.
- **SC-005**: On every view fixture and on generated corpora, layouts have 0 non-finite
  coordinates, 0 overlapping group circles and 0 documents outside their group circle.
- **SC-006**: `plumb view` on the 2,000-file corpus completes in under 2 seconds on reference
  hardware (recorded in the benchmark documentation) and is under the instruction-count gate.
- **SC-007**: In the 2,000-file browser test on reference hardware, no redraw during the scripted
  pan and zoom sequence takes longer than 50 ms, and the median is under 16 ms. This bound is
  asserted only when the run is marked as reference hardware (an environment flag); elsewhere
  (CI) the times are measured and reported, and the test fails only when a single redraw exceeds
  100 ms.
- **SC-008**: On the hostile-content fixture, 0 injected scripts run and 0 elements derived from
  document markup exist in the page after opening every document; every hostile string is shown
  as literal text.
- **SC-009**: Every malformed `[view]` table in the error fixture yields exit 3 with the expected
  key, code and suggestion (100% match).
- **SC-010**: The owner can answer, from the view of the invoicing fixture alone, how the folders
  compare in size, which document most others rely on, and which folders are linked — checked by
  the browser test reading the same facts from the page (a folder's circle covers its members' dots, as in the prototype, so circle sizes follow member
  counts wherever those differ by half or more;
  the largest dot is `def-invoice`, the drawn group lines are exactly the linked folder pairs).

## Assumptions

- **Binding decisions** (owner 1–9, lead 10–20 of the feature description) are fixed; this spec
  makes them precise. The owner added (2026-11-28) that the production page is a faithful port of
  the prototype, deviating only where this spec requires it (FR-027); where they differ (search
  box, embedded data instead of side files, generation in plumb), the spec wins.
- **Fonts** (lead decision, 2026-11-28, overriding the feature description's "web fonts are not
  required"): the prototype's typefaces are embedded in the file so the look matches; still no
  network access.
- **Write refusals exit 5**, as 001's refused writes through symbolic links; a missing parent
  directory is not created (unlike `guide`), because the target is chosen by the user and a typo
  should not create directories.
- **Incoming count** counts distinct linking documents ("sized by how many documents link to
  them"); group line weights count links (pairs and types), as the prototype did.
- **Label source** is the `title` field by name, as `plumb new --title` already writes it
  (001/FR-034); a corpus without a `title` field falls back to headings and IDs, so nothing is
  hardcoded beyond the existing convention.
- **Browser support**: the tests run in Chrome; the page uses only standard web features and is
  expected to work in other current browsers, untested.
- **Reference hardware** is the one named in the benchmark documentation.

### Non-goals

- Inferring categories or relations; clusters of clusters above about 2,000 files.
- Showing maintenance state (changes, staleness, acknowledgements, escalations).
- Replacing `plumb graph` JSON for agents; an MCP tool for the view.
- Editing, a live server, file watching, RDF, a light theme, a stored layout (v1).
