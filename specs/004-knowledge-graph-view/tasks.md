---

description: "Task list for 004: plumb view, a knowledge graph for humans"
---

# Tasks: `plumb view`, a knowledge graph for humans

**Input**: Design documents from `/specs/004-knowledge-graph-view/` (plan.md, spec.md,
research.md, data-model.md, contracts/, quickstart.md, reference/). The conventions of 001–003
apply unchanged.

**Tests**: MANDATORY (Constitution Principle VII). In every story phase the test tasks come first.
Their expectations are hand-written: expected JSON, text, counts, exit codes and browser checks are
written by hand from the fixture files, the spec and the contracts, never generated from the
implementation and then accepted. Each story has:
- fixture corpora, clean and deliberately broken, with expected results asserted exactly;
- JSON golden tests against the committed JSON Schema;
- coverage in the CLI determinism test (`crates/plumb/tests/determinism.rs`: shuffled listing, 1
  and 8 threads), comparing the **written view file** as well as stdout;
- for page behaviour, browser interaction steps in `tests/browser/` (node, pinned
  `puppeteer-core`, installed Chrome from `PLUMB_CHROME`, scrollbars shown, laptop 1280×700 mouse
  and phone 390×844 touch), run outside `cargo test`.

**Phase exit gate** (every phase): `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`,
`cargo test -p plumb-core --features json-schema` (committed `schemas/` match),
`cargo bench --workspace --no-run`; from US1 on also
`node tests/browser/run.mjs` for the suites that exist so far.

**Reference**: the page is a faithful port of `specs/004-knowledge-graph-view/reference/knowledge-graph.html`
(contracts/html.md); every page task ports the named prototype part and applies only the listed
deviations.

**Organization**: tasks are grouped by user story (spec.md US1–US7).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: user story from spec.md (US1–US7)
- **[LEAD]**: run or reviewed by the project lead, not by a builder

## Path Conventions

As 003: `crates/plumb-core/` (IO-free core), `crates/plumb/` (CLI and page assets),
`crates/plumb-fixtures/`, `tests/fixtures/`, `tests/browser/` (new, node), `schemas/`, `docs/`.
Core tests in `crates/plumb-core/tests/`, CLI tests in `crates/plumb/tests/`, insta snapshots under
each crate's `tests/snapshots/`.

---

## Phase 1: Setup — layout spike, fonts, browser harness (Shared)

**Purpose**: confirm early that the layout fits the budget on 2,000 files (research R2, R13), get
the font assets and licences in place (R8), and create the browser harness every page story uses
(R11).

**⚠️ STOP-AND-REPORT RULE**: if T004 measures the layout above 600 ms, or the whole view build
(load + export + view data + layout + page assembly, release build) above 1.5 s, on the generated
2,000-file corpus, the builder stops and reports the numbers to the project lead before any later
task starts. Covered fallbacks: fewer ticks for the document phase (e.g. 300), θ = 1.2, or a
coarser collision grid.

- [X] T001 Create the module skeleton `crates/plumb-core/src/view/mod.rs` (registered in `crates/plumb-core/src/lib.rs`) with the input types the spike needs: documents (index, group index, incoming count) and links (source, target, hard) taken from `export::export(&corpus)` by folder grouping (research R1, R7; data-model.md `ViewDoc.group`, `ViewDoc.incoming`, `ViewLink.s`, `ViewLink.t`, `ViewLink.hard`)
- [X] T002 Implement the layout in `crates/plumb-core/src/view/layout.rs` (research R2–R4): sunflower start by literal rotation (R3), d3-order ticks (R2) with literal velocity and alpha decay, Barnes–Hut many-body (θ 0.9, no `sqrt` in the opening test or force), grid collision, link springs, centring, the three phases with the prototype's constants and tick counts, the scale-out overlap guarantee, rounding (`ViewGroup.x`, `ViewGroup.y`, `ViewGroup.r`, `ViewDoc.x`, `ViewDoc.y`, `ViewDoc.r`; data-model.md); only `+ − × ÷ sqrt`, `round`, `ceil`, comparisons
- [X] T003 Add a wall-clock benchmark `view_layout` and `view_build` to `crates/plumb-core/benches/wallclock.rs` on `plumb_fixtures::generate(1, 2000)` (and the 1,000-file corpus), plus an end-to-end timing script note for the release binary
- [X] T004 Measure T002/T003 (release, reference hardware): layout alone, view build without the page, and the command once T030 exists (re-run then); record the numbers in `docs/benchmarks.md` (new "View (004)" section) and the outcome in `specs/004-knowledge-graph-view/research.md` R13 ("Measured"). **Stop** per the rule above.
- [X] T005 [P] Add the fonts under `crates/plumb/assets/fonts/`: the Latin-subset `woff2` files that the prototype's font request resolves to (Inter covering 400/500/600, Source Serif 4 covering 400/600 and the optical-size axis), `Inter-OFL.txt` and `SourceSerif4-OFL.txt` (SIL OFL 1.1 texts of each family), and `README.md` naming source, version, subset and SHA-256 of each file; record the byte sizes and the base64 cost in research.md R8; the commit message carries the one-line reason (Principle VIII)
- [X] T006 [P] Create the browser harness `tests/browser/`: `package.json` (private, `"type": "module"`, only `puppeteer-core` pinned to one exact version at least two weeks old), committed `package-lock.json`, `.gitignore` (`node_modules/`), and `run.mjs`: reads `PLUMB_BIN` and `PLUMB_CHROME` (fails with a clear message when missing), builds the view files for `tests/fixtures/invoicing`, `tests/fixtures/view-nist`, `tests/fixtures/view-hostile`, `tests/fixtures/view-edge`, a temporary copy of `tests/fixtures/validate-broken` (incomplete view; exit 1 expected), the `all-excluded` variant of `view-edge` (empty view; variants are built from a temporary copy with the variant's `plumb.toml`) and a generated 2,000-file corpus (`plumb-fixtures generate --seed 1 --files 2000`) into a temporary directory, launches headless Chrome with `ignoreDefaultArgs: ['--hide-scrollbars']`, defines the two viewports of research R11 (laptop 1280×700 DPR 1 mouse; phone 390×844 DPR 2 `isMobile` `hasTouch`), a `check(label, ok, info)` helper printing `PASS`/`FAIL`, optional screenshots into `PLUMB_SHOTS`, runs every suite module found and exits 1 on any failure; `tests/browser/README.md` documents running it locally and in CI

**Checkpoint**: budget confirmed (or the lead has chosen a fallback); fonts and harness in place.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: the `[view]` schema table, the shared fixtures, the view data types and the report
type every story builds on.

**⚠️ CRITICAL**: no user story work starts before this phase is complete.

### Tests first

- [X] T007 [P] Write `[view]` schema tests in `crates/plumb-core/tests/schema.rs` with one hand-written `plumb.toml` per case under `tests/fixtures/view-errors/<case>/plumb.toml` (schema of the invoicing fixture plus a small `[view]` table) and a `tests/fixtures/view-errors/README.md` table of case → expected `key`, `code`, message and suggestion: a valid table with all four keys; a string `group_by`; each error code of contracts/config.md (`unknown-key` with suggestion, `invalid-value` for each listed case, `unknown-field` in `group_by` and in `exclude` with suggestion, `list-field`, `unknown-value` with suggestion, `unknown-ref-type` with suggestion, `duplicate` in `group_by` and `hide_ref_types`); several errors in one table sorted by key then code
- [X] T008 [P] Write a CLI test in `crates/plumb/tests/cli_view.rs` that, for two `view-errors` cases, `plumb validate`, `plumb graph` and `plumb view` all exit 3 with the same `errors` entry (`kind: "schema"`, `key`, `code`) in JSON and the same error line in text
- [X] T009 [P] Write the fixture `tests/fixtures/view-nist/`: a copy of the corpus files of `tests/fixtures/nist-slice/` (markdown files and `plumb.toml`, not `expected/`, lock or snapshot) whose `plumb.toml` adds `[view]` with `title = "Control catalogue"`, `group_by = ["family", "dir"]` and `exclude = [{ field = "status", eq = "withdrawn" }]`; `README.md` states it is a copy (003 fixtures stay untouched) and gives the hand-derived table: per document its group, label, incoming count and excluded flag; the shown links by type; the group link weight; then `expected/view.json` written by hand from that table (documents, groups with members and top document, links, group links, excluded counts; data-model.md `ViewData`, `ViewReport`)
- [X] T010 [P] Write the fixture `tests/fixtures/view-edge/` with `README.md` and hand-written `expected/view.json`: files at the root (`(top level)` group), a folder named `(no family)`, an untyped document, a document without `title` but with a heading and one with neither (label = ID), two reference types between one document pair, references between sections of one document and from a section to another file's section, a document with no links, a folder with no links to others, non-ASCII titles and folder names (byte order), a `family` field on some documents only, a folder `long/` with 40 documents (a folder list taller than the panel on both viewports) and one document `long/handbook.md` whose body is at least three laptop screens long; plus variant schemas `variants/<name>.toml` for `group_by = "type"`, `group_by = "family"` (`(no family)` group), `group_by = ["family", "dir"]`, `exclude` with `ne`, a list field condition, `hide_ref_types`, and `all-excluded` (an `exclude` selector that matches every document), each with its hand-written `expected/<name>.json`
- [X] T011 [P] Write the fixture `tests/fixtures/view-hostile/` with `README.md` listing every hostile string and where it sits: titles, field values, a folder and a file name using only characters every CI platform can check out (`&`, `'`, `#`, `%`, spaces and non-ASCII letters; no `<`, `>`, `"`, `:` or `\\` in committed names, because the CI matrix includes Windows), headings and bodies containing `<script>window.__pwned=1</script>`, `</script><script>window.__pwned=1</script>`, `<img src=x onerror="window.__pwned=1">`, `<svg onload=…>`, `[click](javascript:window.__pwned=1)`, an autolink `<javascript:…>`, an image `![x](javascript:…)`, raw HTML blocks, `<!-- plumb:… -->` markers, a fenced code block with HTML, `&amp;`/`&lt;` entities and quotes; the corpus validates cleanly; path names with `<`, `>` and `"` are created at test time in a temporary copy on unix only (T045, T047)
- [X] T012 [P] Write the hand-written expected view data of the invoicing fixture in `crates/plumb-core/tests/expected/view-invoicing.json` (no change to `tests/fixtures/invoicing/`): 20 documents with label, group, incoming count; 4 groups with members and top document; the 38 links by (source, target, type); the 4 group links with weights (count by reading each file's frontmatter `refs` and section markers by hand; quickstart.md lists the independent cross-check)

### Implementation

- [X] T013 Parse `[view]` in `crates/plumb-core/src/schema/parse.rs` and `crates/plumb-core/src/schema/mod.rs` (`ViewConfig.title`, `ViewConfig.group_by`, `ViewConfig.exclude`, `ViewConfig.hide_ref_types`, `ViewConfig.configured`; `GroupKey`, `ExcludeSelector`; data-model.md; errors of contracts/config.md) until T007 passes; add `"view"` to the allowed top-level keys
- [X] T014 Make the field-condition match public in `crates/plumb-core/src/coverage.rs` as `Condition::matches_fields(&self, fields)` (research R7), used by `coverage` unchanged; all coverage tests and goldens stay green
- [X] T015 Add the view data types to `crates/plumb-core/src/view/mod.rs` (`ViewData.v`, `ViewData.title`, `ViewData.grouping`, `ViewData.text`, `ViewData.hidden`, `ViewData.not_shown`, `ViewData.groups`, `ViewData.docs`, `ViewData.links`, `ViewData.group_links`; `ViewGroup.key`, `ViewGroup.name`, `ViewGroup.explicit`, `ViewGroup.members`, `ViewGroup.top`; `ViewDoc.id`, `ViewDoc.label`, `ViewDoc.type`, `ViewDoc.path`, `ViewDoc.fields`, `ViewDoc.body`; `ViewLink.type`; data-model.md) and `ViewReport` with schemars to `crates/plumb-core/src/output.rs` (`ViewReport.written`, `.path`, `.bytes`, `.title`, `.documents`, `.links`, `.groups`, `.grouping`, `.text`, `.excluded`, `.hidden_ref_types`, `.ungrouped`, `.not_shown`, `.findings`; data-model.md); generate `schemas/view.schema.json`
- [X] T016 Add a test in `crates/plumb-core/tests/json_schema.rs` that `schemas/view.schema.json` accepts and rejects the same sample documents as `specs/004-knowledge-graph-view/contracts/view.schema.json` (one valid report, one missing each required field, one with a wrong `op`)

**Checkpoint**: foundation ready; US1 can start.

---

## Phase 3: User Story 1 — Generate the view of a corpus with no configuration (P1) 🎯 MVP

**Goal**: `plumb view` writes one self-contained, byte-identical HTML file with the data embedded,
the layout computed, the group level drawn as in the prototype, and a complete text/JSON report;
refusals and incompleteness handled.

**Independent Test**: spec US1 (invoicing, no configuration: 20 documents, 4 groups by folder,
38 links; byte identity; refusals; findings → exit 1 and written).

### Tests first (hand-written expectations)

- [X] T017 [P] [US1] Write view data tests in `crates/plumb-core/tests/view.rs`: invoicing against T012's expectation; `view-edge` default grouping against T010's `expected/view.json` (`(top level)`, the literal `(no family)` folder as a separate group, label fallbacks FR-009, one link per pair and type, intra-document references dropped, section references counted for their documents, incoming count = distinct sources, top document ties by ID and `None` when all are 0, byte order of non-ASCII names); a corpus with findings (copy of `tests/fixtures/validate-broken/`): the missing documents and references are counted in `ViewData.not_shown` (data-model.md) and the export's findings are in the report
- [X] T018 [P] [US1] Write layout property tests in `crates/plumb-core/tests/view_layout.rs` (SC-005): on invoicing, `view-nist` (default grouping), `view-edge` and generated corpora (seeds 1–5 at 200 files; seed 1 at 2,000 files): every coordinate and radius finite; no two group circles overlap using the rounded values (`dist ≥ r_a + r_b`); every member inside its circle (`dist + r_m ≤ r_g`); a one-group corpus; a corpus whose groups start at coincident centres; an empty corpus; plus a source scan of `crates/plumb-core/src/view/layout.rs` that fails on `sin`, `cos`, `tan`, `atan`, `exp`, `ln`, `log`, `powf`, `powi`, `mul_add`, `hypot`, `rand` and `f32`; plus an insta snapshot of the rounded invoicing layout (reviewed by hand once: groups apart, documents around their group) that detects any platform or refactoring drift (the snapshot is checked on every OS of the CI matrix, which proves cross-platform identity of the layout)
- [X] T019 [P] [US1] Write CLI goldens in `crates/plumb/tests/cli_view.rs`, text and JSON hand-written from contracts/cli.md and contracts/output-json.md, on a temporary copy of the invoicing fixture: default path `plumb-view.html` in `--cwd`; `--out reports/kb.html`; the report numbers (20, 38, 4, `["dir"]`, `bytes` equal to the written file's size); the JSON validates against `schemas/view.schema.json`; exit 0
- [X] T020 [P] [US1] Write refusal tests in `crates/plumb/tests/cli_view.rs`: `--out` naming a symbolic link (to a file and to a missing target), a directory, a FIFO (unix, never opened), `plumb.toml`, `plumb.lock`, `plumb.acks`, `plumb.snapshot`, `plumb.escalations`, a corpus file, a corpus file reached through a parent-directory symlink, and a missing parent directory: each exits 5, `written: false`, the `errors` entry has the code of contracts/cli.md, the target bytes are unchanged and no temporary file is left; an existing regular file is replaced atomically
- [X] T021 [P] [US1] Write incompleteness tests in `crates/plumb/tests/cli_view.rs`: on a copy of `tests/fixtures/validate-broken/` the file is written, exit 1, `complete: false`, `not_shown` and `findings` as hand-written; with an unreadable or non-UTF-8 corpus file (as 001's input-error tests) the file is written from the rest, exit 5, `complete: false`
- [X] T022 [P] [US1] Write file-content checks in `crates/plumb/tests/cli_view.rs` on every view fixture: the file starts with `<!doctype html>`, contains exactly one `plumb-view-data` block and the CSP meta of contracts/html.md, contains no `http:`, `https:`, `//` URL, `@import`, `url(` other than `data:`, `<link`, `fetch(` or `XMLHttpRequest`, no absolute path (the temporary directory's path, the user's home), no timestamp-like value of the current date, the configured or default `<title>`, and the `<noscript>` message
- [X] T023 [P] [US1] Add view cases to `crates/plumb/tests/determinism.rs` (`view_outputs`): invoicing, `view-nist`, `view-edge`, `view-hostile` and the generated 1,000-file corpus, text and JSON, with `--out` into the run's temporary directory; compare stdout and the written file's bytes across shuffled listings and 1/8 threads (SC-004)
- [X] T024 [P] [US1] Write the browser suite `tests/browser/load.mjs` (both viewports, invoicing and `view-nist`): the page loads from `file://` with request interception counting 0 network requests and 0 CSP violations (`securitypolicyviolation` listener); `__plumbView.groups()` has the hand-written group names and member counts; `level()` is 0 at load and the whole graph is inside the canvas area; each circle's label and subtitle text match the expectation (read from the test hook's label data); owner decision 1 (contracts/html.md "Test obligations" row 1: no maintenance wording in the page's own texts, no such keys in the data block); owner decision 9 (row 9: `body` background `#0d1017`, both embedded typefaces loaded from `data:` URLs, no light-mode rule); SC-010 on invoicing: circle areas ordered as the member counts, the largest dot is `def-invoice`, the drawn group lines are exactly the 4 hand-written pairs; the incomplete corpus (`validate-broken` copy) shows the "Not shown: …" header line of contracts/html.md and the complete ones do not (FR-031); an empty corpus (all documents excluded by a `[view]` variant) shows the empty-view message

### Implementation

- [X] T025 [US1] Implement `view::build` in `crates/plumb-core/src/view/mod.rs` for default folder grouping (research R7): documents from the export's file nodes (`ViewDoc.id`, `ViewDoc.label` by FR-009, `ViewDoc.type`, `ViewDoc.path`, `ViewDoc.fields` from `ExportNode.fields`), groups (`ViewGroup.key`, `ViewGroup.name`, `ViewGroup.members`, `ViewGroup.top`), link aggregation, incoming counts, group links, `ViewData.not_shown`, `View.complete` and `View.errors` (data-model.md) and the report counts; sorting as data-model.md; until T017 passes for the default-grouping cases
- [X] T026 [US1] Finish the layout from T002 against T018 and wire it into `view::build` (positions and radii into `ViewGroup` and `ViewDoc`, data-model.md); re-run T004's layout numbers
- [X] T027 [US1] Implement the data-block serializer `crates/plumb-core/src/view/data.rs` (research R5): compact JSON of `ViewData` with keys in data-model.md order and `<`, `>`, `&` written as `<`, `>`, `&`; a unit test that the output never contains `<`, parses back to the same value, and that `</script>` in a title cannot appear in the output
- [X] T028 [US1] Port the prototype's page skeleton and style to `crates/plumb/assets/view/template.html` and `crates/plumb/assets/view/view.css` (contracts/html.md "File structure" and "Look": tokens, fonts with `@font-face` placeholders for the embedded files, bar, canvas, zoom buttons, legend, tooltip, drawer, crumbs, hint; the title in place of the corpus selector, deviation 1), and the group-level drawing, fit, resize and data loading from the embedded block to `crates/plumb/assets/view/view.js` (prototype `setup`, `resize`, `fitTo`, `fit`, `draw` group part, `label`, colours), with the read-only test hook `window.__plumbView` of research R12
- [X] T029 [US1] Implement page assembly in `crates/plumb/src/view_page.rs` (research R9): doctype, head with charset, viewport, CSP, HTML-escaped `<title>`, `<style>` with the two `@font-face` rules carrying the base64 fonts from `crates/plumb/assets/fonts/` (`include_bytes!`, base64 encoded by a small in-house encoder) and `view.css`, the body skeleton, `<noscript>`, the data block from T027, then `view.js`; `\n` line endings; no other input
- [X] T030 [US1] Add `plumb view [--out <path>] [--no-text]` to `crates/plumb/src/cli.rs` and `crates/plumb/src/commands/view.rs` (contracts/cli.md): load, build, assemble, the refusal checks in order (symlink, not a regular file, missing parent, plumb-owned or corpus file after resolving the parent's links), `crate::fs::write_atomic`, `ViewReport.path` via `guide::relative_path` and `ViewReport.bytes` (data-model.md), exit codes and precedence; `--no-text` accepted and passed through (behaviour in US7)
- [X] T031 [US1] Add the text report to `crates/plumb/src/render.rs` with the fixed wording and line order of contracts/cli.md (singular forms, grouping phrase, "nothing written" form) until T019–T021 pass
- [X] T032 [US1] Write `docs/view.md` (what the view shows and does not show, the command, output, exit codes, opening and sharing the file, browser support, the `[view]` table placeholder filled in US5) and add `view` to `docs/exit-codes.md` and `CHANGELOG.md`

**Checkpoint**: US1 independently testable (MVP: a deterministic file showing the group level);
exit gate passes.

---

## Phase 4: User Story 2 — See the shape and explore it (P1)

**Goal**: the full prototype port of semantic zoom, picking, folder view, document view with
rendered text and links, fly-to and navigation.

**Independent Test**: spec US2 browser steps on invoicing (laptop and phone).

### Tests first (hand-written expectations)

- [X] T033 [P] [US2] Write body-tree tests in `crates/plumb-core/tests/view_body.rs` with hand-written expected `Block` trees (data-model.md `Block`, `Inline`; research R6) for: headings of levels 1–6 (first level-1 omitted, levels mapped to 2–4), paragraphs with soft and hard breaks, nested ordered and unordered lists, emphasis and strong (nested), inline code, fenced and indented code as `Pre`, link → its text only, image → alt text, autolink → its text, HTML comments and plumb markers removed (inline and marker blocks), inline and block HTML kept as literal text, a table as one paragraph per row with ` | `, block quotes and rules as text; on `tests/fixtures/invoicing/rules/payment-terms.md` the full expected tree
- [X] T034 [P] [US2] Write the browser suite `tests/browser/explore.mjs` (contracts/html.md "Test obligations", rows 2, 4 and 6; invoicing, both viewports; taps on the phone): at load circles, no list; click the `rules` circle → folder view with breadcrumb, kind `Folder`, name, stats line, 6 rows in path order with file name, label and incoming count, the zoom button; click it → `level() ≥ 0.5`; hover a dot (laptop) → tooltip with label, path and count; selecting a dot highlights it and exactly its linked documents (test hook `selected()` and the neighbourhood list); click a dot → document view with kind, label, ID, fields grid, body text, `Links to (n)` and `Linked from (n)` with reference types (hand-written for `def-invoice`); click a "Linked from" row → `selected()` is that document and the panel shows it at the top; breadcrumb folder button → folder view; zoom just below and just above the crossfade midpoint and click the same screen point → group vs document selected; wheel zoom around the pointer, + and − buttons (×1.5), fit restores `fitZoom()`, Esc closes the panel; click on empty space closes it
- [X] T035 [P] [US2] Write the browser suite `tests/browser/drag.mjs` from `reference/drag-test.mjs` with assertions, both viewports (mouse drag on the laptop; one-finger touch drag on the phone): a drag of (200, 80) px starting on empty space, on a circle and (document level) on a dot moves `translate()` by (200 ± 1, 80 ± 1) and opens or changes no panel; a two-finger pinch on the phone (CDP touch events) and a ctrl+wheel trackpad pinch on the laptop change `zoom()` around the midpoint; zoom stays within 0.4–40 × `fitZoom()`

### Implementation

- [X] T036 [US2] Implement `crates/plumb-core/src/view/body.rs` (research R6) with the existing pulldown-cmark, producing data-model.md `Block` (`Heading`, `Para`, `List`, `Pre`) and `Inline` (`Text`, `Em`, `Strong`, `Code`, `Break`), and fill `ViewDoc.body` (data-model.md) in `view::build` until T033 passes
- [X] T037 [US2] Port the document level to `crates/plumb/assets/view/view.js` (prototype `draw` document part, `docAlpha` with the 1.5–2.3 crossfade, dot radii and `rs`, hard/soft link styling, neighbourhood highlight, document labels) and `pick` with the dominant level (contracts/html.md "Levels of detail and picking")
- [X] T038 [US2] Port the folder view to `view.js` (prototype `openGroup`, `row`, `crumbsFor`, `zoomGroup`; contracts/html.md "Panel": kind line, stats line, rows, button), building every element with `createElement` and `textContent` (no `innerHTML`, contracts/html.md "Safety")
- [X] T039 [US2] Port the document view to `view.js` (prototype `openDoc`, `relRow`; contracts/html.md "Panel": kind, label, ID (deviation 9), fields grid, the body built from the block tree with the fixed tag set, links lists ordered hard first then by label, breadcrumb) and fly-to (prototype `flyTo`, 450 ms, reduced motion)
- [X] T040 [US2] Port navigation to `view.js` (prototype pointer, wheel, pinch, buttons, fit, Esc, tooltip `tipFor`, cursor classes) with the 3 px drag threshold and zoom bounds, until T034 and T035 pass on the laptop viewport
- [ ] T041 [US2] [LEAD] Review screenshots of `explore.mjs` (`PLUMB_SHOTS`) side by side with the prototype on the same corpus at the same viewports; every visible difference is either in the deviation table of contracts/html.md or filed as a defect and fixed in `view.js`/`view.css`

**Checkpoint**: US2 independently testable; exit gate passes.

---

## Phase 5: User Story 3 — Use it comfortably on a laptop and a phone (P1)

**Goal**: the prototype's panel scrolling, hint, no page scroll, top-on-open, bottom sheet and
touch, proven on both viewports.

**Independent Test**: spec US3 browser steps on invoicing and `view-nist`.

### Tests first (hand-written expectations)

- [X] T042 [P] [US3] Write the browser suite `tests/browser/ui.mjs` from `reference/ui-test.mjs` (contracts/html.md "Test obligations", row 8), with scrollbars shown, on `view-edge` (the `long/` folder and `long/handbook.md`), the 2,000-file view (a folder of several hundred documents) and invoicing (no page scroll, top-on-open), both viewports (wheel on the laptop, `Input.synthesizeScrollGesture` touch swipes on the phone): open the largest group → folder view fits the viewport, page does not scroll in either direction, the list is taller than the panel and the hint is shown, the panel's vertical scrollbar has a non-zero width (`offsetWidth − clientWidth ≥ 8`); scroll the panel with the real device → `scrollTop > 300`, `zoom()` and `translate()` unchanged, page still not scrolled; open a document from the list → its view starts at `scrollTop = 0`; scroll to the end → last element fully visible and the hint hidden; open another document while scrolled → top; close button hides the panel; on the phone the panel is a bottom sheet (top ≥ 38 % of the height, inside the viewport); header, search box, zoom buttons and panel bounding boxes lie inside the viewport and do not intersect; rotate the phone viewport to 844×390 and repeat the fit and no-scroll checks

### Implementation

- [X] T043 [US3] Port the panel's scrolling and hint behaviour to `crates/plumb/assets/view/view.js` and `view.css` (prototype `moreHint`, the scroll, mutation, resize and transition listeners, `scrollTop = 0` on every open, `overscroll-behavior: contain`, always-visible scrollbar styles, `scrollbar-gutter`, `body { overflow: hidden }`), and make wheel and touch events over the panel stop at the panel
- [X] T044 [US3] Port the phone layout (prototype `@media (max-width: 640px)` bottom sheet, safe-area insets, `fitTo` accounting for the sheet, level text hidden) and the search box's reserved place in the bar for both viewports (the box itself in US6), until T042 passes on both viewports — *US3 status: phone layout and bottom sheet as the prototype; the bar's height is measured (deviation 19), so the search row US6 adds (`#find`) is accounted for in fit and reveal geometry; no separate reserved slot was added (US6 owns the box and its CSS).*

**Checkpoint**: US3 independently testable; exit gate passes.

---

## Phase 6: User Story 4 — Open a view of untrusted content safely (P1)

**Goal**: document text is inert in every place it appears.

**Independent Test**: spec US4 on `view-hostile` in a real browser.

### Tests first (hand-written expectations)

- [X] T045 [P] [US4] Write core safety tests in `crates/plumb-core/tests/view.rs` on `tests/fixtures/view-hostile/` (and, on unix, a temporary copy with a folder and file named with `<script>`-like text and quotes): the data block contains no `<` at all and no `</script`; parsing it back gives the hostile strings exactly as written; no `Block` or `Inline` carries a link destination or image source; plumb markers are absent from every body
- [X] T046 [P] [US4] Write a renderer source scan in `crates/plumb/tests/cli_view.rs` over `crates/plumb/assets/view/view.js`: fails on `innerHTML`, `outerHTML`, `insertAdjacentHTML`, `document.write`, `eval(`, `new Function`, `setTimeout("`/`setInterval("`, any `.setAttribute(` whose first argument is not a string literal from the allow-list `aria-label`, `aria-expanded`, `aria-selected`, `role`, `tabindex`, `data-index`, `hidden`, `.href =`, `.src =`, `fetch(`, `XMLHttpRequest`, `import(`; and over `template.html` for inline event attributes — *US4 status: the allow-list also holds `aria-activedescendant` (literal name; the search box sets it to `found-<index>`, US6), found by this scan after the US6 merge.*
- [X] T047 [P] [US4] Write the browser suite `tests/browser/hostile.mjs` on `view-hostile`, both viewports (contracts/html.md "Test obligations", Safety row): open every group and every document (via the test hook's coordinates and the panel rows), hover every dot (laptop), search for each hostile title (after US6, skipped until the box exists); then `window.__pwned` is undefined, the DOM has no `img`, `a[href]`, `iframe`, `object`, `embed` or `svg` from content and exactly the page's two `script` elements, the CSP violation count is 0, and each hostile string appears verbatim in the panel's `textContent` (SC-008) — *US4 status: passing on `view-hostile` and (not on Windows) `view-hostile-names` (a copy with a folder and a file named with `<`, `>`, `"`), both viewports, including the search step through `#find` after the US6 merge (each hostile title typed and chosen opens that document).*

### Implementation

- [X] T048 [US4] Harden `crates/plumb/assets/view/view.js` until T046 and T047 pass: every string from the data inserted with `textContent`/`createTextNode` or canvas `fillText`; tooltip, breadcrumb, rows and fields built as elements; colours from group indices only
- [X] T049 [US4] Confirm the CSP meta and `<noscript>` in `crates/plumb/src/view_page.rs` against contracts/html.md and add the "Safety" section to `docs/view.md` (what is rendered, what is shown as text, why the file is safe to open)

**Checkpoint**: US4 independently testable; exit gate passes.

---

## Phase 7: User Story 5 — Group by category and hide what does not belong (P2)

**Goal**: `[view]` grouping with fallback, `(no …)` groups, exclusion, hidden reference types and
the title, in the data, the report and the page; the guide paragraph.

**Independent Test**: spec US5 on `view-nist` and the `view-edge` variants; `view-errors` exit 3.

### Tests first (hand-written expectations)

- [X] T050 [P] [US5] Extend `crates/plumb-core/tests/view.rs`: `view-nist` against T009's `expected/view.json` (groups `QX` 10 and `WK` 9, 5 withdrawn hidden with their links, 23 links, group link weight 3, title); every `view-edge` variant against its expectation (`type` with `(no type)`, `family` with `(no family)` and its `ViewReport.ungrouped` entry, fallback to `dir`, `exclude` with `ne`, a list field containing the value, a document matching two selectors counted once in `ViewReport.excluded` documents and in both `by` entries, `hide_ref_types` removing links from counts, incoming counts, group weights and the layout input; data-model.md)
- [X] T051 [P] [US5] Write CLI goldens in `crates/plumb/tests/cli_view.rs` on `view-nist` and two `view-edge` variants, text and JSON hand-written (the `grouped by family, then folder`, `hidden: 5 documents (status = withdrawn: 5)`, `hidden reference types: …` and `(no family): n documents` lines of contracts/cli.md)
- [X] T052 [P] [US5] Update the guide goldens for the fixed "Seeing the whole knowledge base" paragraph of contracts/config.md in `crates/plumb-core/tests/guide.rs` and `crates/plumb/tests/cli_guide.rs` (hand-written expected paragraph and its position after the scripting section), and list the committed generated guides and plugin bundles that must be regenerated (`examples/`, `tests/fixtures/guide/`)
- [X] T053 [P] [US5] Extend the browser suites for `view-nist` (contracts/html.md "Test obligations", rows 3 and 5): `tests/browser/explore.mjs` checks the header title `Control catalogue`, the meta line `19 documents in 2 family values · 23 links · hiding 5 documents: status = withdrawn`, the folder view kind `family` and breadcrumb `family / QX`, wording "group" on the zoom button; on the `view-edge` `family` variant the header's `(no family): n documents`; the level and legend texts say "groups" — *US5 status: header, meta line, groups, `(no family)` count, hidden types, level/legend wording and the all-excluded view are checked in `tests/browser/load.mjs`; the folder-view kind `family`, breadcrumb `family / QX` and "group" zoom button wording follow after US2 integrates (the folder view is US2's; lead ruling). Done with the US2 integration: `tests/browser/explore.mjs` (`nonFolder`) checks on `view-nist` group `QX` (kind `family`, breadcrumb `family / QX`, stats line, rows by path, "Zoom in on this group", tooltip, a member's breadcrumb button) and on the `view-edge` `family` variant's `(no family)` group (kind `Group`).*

### Implementation

- [X] T054 [US5] Implement grouping keys, fallback and `(no <key>)` groups (`ViewGroup.explicit`; data-model.md), exclusion with `Condition::matches_fields` (`ViewData.hidden`, `ViewReport.excluded`), hidden reference types (`ViewReport.hidden_ref_types`) and the title (`ViewData.title`) in `crates/plumb-core/src/view/mod.rs` until T050 passes
- [X] T055 [US5] Render the grouping, hidden and ungrouped lines in `crates/plumb/src/render.rs` until T051 passes
- [X] T056 [US5] Port the header meta line and the deviation-5 wording (folders/groups, key name) to `crates/plumb/assets/view/view.js` (contracts/html.md "Header", "Panel" kind and breadcrumb rules) until T053 passes — *US5 status: the header meta line is ported; the panel kind and breadcrumb rules follow after US2 integrates (lead ruling). Done with the US2 integration (the US2 panel already follows them; checked by T053's `nonFolder` steps).*
- [X] T057 [US5] Add the fixed paragraph to `crates/plumb-core/src/guide.rs` (FR-038), regenerate the committed guides and plugin bundles found in T052 with `plumb guide`/`plumb plugin`, until T052 and `guide --check`/`plugin --check` pass
- [X] T058 [US5] Write the `[view]` section of `docs/view.md` (keys, applying keys, `(no …)` groups, errors, examples for folder, type and field grouping; never infer categories)

**Checkpoint**: US5 independently testable; exit gate passes.

---

## Phase 8: User Story 6 — Find a document (P2)

**Goal**: the "find a document" box of contracts/html.md "Search".

**Independent Test**: spec US6 browser steps on invoicing and `view-nist`.

### Tests first (hand-written expectations)

- [X] T059 [P] [US6] Write the browser suite `tests/browser/search.mjs` (contracts/html.md "Test obligations", row 7), both viewports (keyboard on the laptop, taps on the phone): on invoicing, `payment` lists the hand-written results in the contract's order (exact ID, prefix, others, by path) with title and path; an ID fragment and a path fragment (`procedures/dun`) find their documents; ↓/↑ wrap; Enter → `selected()` is the document, `level() ≥ 0.5`, panel at the top; no match → `No document matches`; Esc closes the list, a second Esc closes the panel; typing `+`, `-` and arrow keys in the box leaves `zoom()` and `translate()` unchanged; `/` focuses the box; on `view-nist` a withdrawn control's code is never a result; more than 8 matches show `n more — keep typing`

### Implementation

- [X] T060 [US6] Implement the search box in `crates/plumb/assets/view/template.html`, `view.css` and `view.js` (contracts/html.md "Search"; prototype bar styles; deviation 8), results built with text nodes, until T059 passes; enable the search part of T047

**Checkpoint**: US6 independently testable; exit gate passes.

---

## Phase 9: User Story 7 — Large corpora stay fast (P3)

**Goal**: 2,000 files under budget with layout; interactive page; `--no-text`.

**Independent Test**: spec US7 (timing on reference hardware, frame times, `--no-text`).

### Tests first (hand-written expectations)

- [ ] T061 [P] [US7] Write `--no-text` tests: in `crates/plumb-core/tests/view.rs` every `ViewDoc.body` is `None` and `ViewData.text` is false (data-model.md); in `crates/plumb/tests/cli_view.rs` the invoicing file contains no sentence of any body (three hand-picked sentences), the report says `text: false` and prints `text left out (--no-text)`, and the file is smaller than with text; add `--no-text` to T023's determinism cases
- [ ] T062 [P] [US7] Extend `tests/browser/explore.mjs` with a `--no-text` invoicing view: the document view shows fields and links and the line "The text was left out of this view."
- [ ] T063 [P] [US7] Write the browser suite `tests/browser/perf.mjs` on the generated 2,000-file view (laptop and phone): a scripted sequence of 40 wheel zoom steps through both levels, 20 drags at each level and a fly-to; read `__plumbView.frames()`; with `PLUMB_REFERENCE_HW=1` assert max ≤ 50 ms and median ≤ 16 ms (SC-007), otherwise print the numbers and fail only when a single redraw exceeds 100 ms; also check a click picks the dot under the pointer within one frame
- [ ] T064 [P] [US7] Add an instruction-count benchmark `view_2000` (view build including layout, body trees and data-block serialization, in memory; page assembly is constant concatenation in the CLI and is covered by the end-to-end timing of T067) to `crates/plumb-core/benches/instructions.rs` under the existing gungraun gate

### Implementation

- [ ] T065 [US7] Implement `--no-text` in `crates/plumb-core/src/view/mod.rs` (`ViewInput.text`, `ViewDoc.body`; data-model.md) and the panel line in `crates/plumb/assets/view/view.js` until T061 and T062 pass
- [ ] T066 [US7] Add the screen-space picking grid, viewport culling and the redraw timing ring buffer to `view.js` (research R10) until T063 passes; verify T034 and T035 still pass
- [ ] T067 [US7] Measure `plumb view` end to end on the generated 2,000-file corpus (release binary, reference hardware, with and without `--no-text`; file sizes) and the browser frame times with `PLUMB_REFERENCE_HW=1`; record in `docs/benchmarks.md` "View (004)" and research.md R13 (SC-006, SC-007)

**Checkpoint**: all stories done.

---

## Phase 10: Polish & Cross-Cutting Concerns

- [ ] T068 [P] Add the `browser` job to `.github/workflows/ci.yml` (after the build job: release binary as artifact, node setup, `npm ci` in `tests/browser`, an installed Chrome given as `PLUMB_CHROME`, `node run.mjs`; not part of `cargo test`) and describe it in `docs/ci.md` and `tests/browser/README.md`
- [ ] T069 [P] Run a determinism sweep `sweep_004` in `crates/plumb/tests/determinism.rs` over every fixture corpus with `plumb view` (default and `--no-text`), comparing the written file and stdout (SC-004)
- [ ] T070 [P] Check that no existing fixture, golden or committed output changed except the guide/plugin outputs regenerated in T057 (`git diff main --stat -- tests/fixtures crates/*/tests/snapshots schemas examples`), and record the result in plan.md
- [ ] T071 Run quickstart.md end to end and fix any divergence in docs or code
- [ ] T072 Review against the constitution (plan.md Constitution Check), especially Principle I (layout arithmetic and byte identity), Principle II (the `title` field and the `dir`/`type` keywords) and Principle V (no inferred group or relation); record the result and any deviation in plan.md's Complexity Tracking
- [ ] T073 [LEAD] Owner acceptance: the owner opens the invoicing, `view-nist` and 2,000-file views on a laptop and a phone and confirms decisions 1–9 against the prototype; the lead records the outcome in `specs/004-knowledge-graph-view/plan.md`

---

## Dependencies & Execution Order

### Phase dependencies

- **Phase 1** blocks everything (stop-and-report on budget failure). T005 and T006 run in parallel
  with T001–T004.
- **Phase 2** depends on Phase 1 and blocks all stories. T007–T012 in parallel; T013–T016
  sequential (T015 after T013).
- **US1** depends on Phase 2.
- **US2** depends on US1 (it extends `view.js` and the page assembled in US1).
- **US3** depends on US2 (panel contents to scroll).
- **US4**: its core tests (T045) and source scan (T046) can start after US1; T047/T048 after US2
  (they open every panel).
- **US5** depends on US1 for the core and render parts (T050–T052, T054, T055, T057, T058) and on
  US2 for the page parts (T053, T056).
- **US6** depends on US2 (and US3's reserved place in the bar, T044).
- **US7** depends on US1 (T061, T064, T065 core) and US2 (T062, T063, T066).
- **Polish** depends on all stories; T073 on a release build.

### Parallelization plan

| Wave | Runs in parallel | Shared-file risk |
|------|------------------|------------------|
| 1 | T001 → T002 → T003 → T004; T005; T006 | none |
| 2 | T007–T012; then T013 → T014 → T015 → T016 | `schema/parse.rs` |
| 3 | US1 tests T017–T024 in parallel; T025–T032 sequential | `view/mod.rs`, `view.js` |
| 4 | US2 (T033–T041) ‖ US4 core (T045, T046) ‖ US5 core (T050–T052, T054, T055, T057, T058) ‖ US7 core (T061, T064, T065 core part) | `view/mod.rs` (US5 and US7 core: sequential merges); `cli_view.rs` (separate test functions) |
| 5 | US3 (T042–T044); then US4 page (T047–T049), US5 page (T053, T056), US6 (T059, T060), US7 page (T062, T063, T066) | `view.js`, `view.css`: one builder at a time, or separate sections merged in order |
| 6 | T067; T068–T070 in parallel; then T071, T072, T073 | `docs/` |

### Within each story

- Tests first; they fail before the implementation.
- Core before CLI; CLI before page; page tasks keep every earlier browser suite green.

## Parallel Example: User Story 1

```text
Builder A: T017 view data tests       Builder B: T018 layout properties
Builder C: T019–T022 CLI tests        Builder D: T023 determinism, T024 browser load suite
Then one builder: T025 → T026 → T027 → T028 → T029 → T030 → T031 → T032
```

## Implementation Strategy

### MVP first (US1)

Phases 1–3: the spike settles the budget, then `plumb view` writes the deterministic file with the
group level drawn and the full report. Stop and validate: open the invoicing file, check the
report, run the determinism gate.

### Incremental delivery

1. US2 (explore) and US3 (usability): the owner's approved experience on both viewports.
2. US4 (safety) before any file of an outside corpus is shared.
3. US5 (configuration) for catalogue-style corpora; US6 (search); US7 (scale).
4. Polish, CI browser job, owner acceptance.

### Notes

- Every page task ports a named part of the prototype; differences not in the deviation table of
  contracts/html.md are defects.
- Commit after each task or logical group; every commit that adds a dependency or third-party
  asset states its one-line reason.
