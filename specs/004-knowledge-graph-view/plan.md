# Implementation Plan: `plumb view`, a knowledge graph for humans

**Branch**: `004-knowledge-graph-view` | **Date**: 2026-11-28 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/004-knowledge-graph-view/spec.md`

## Summary

004 adds one command, `plumb view`, that writes one self-contained HTML file: a faithful port of
the approved prototype ([reference/](reference/)) with its data embedded.

- **Core additions** (`plumb-core`, IO-free):
  - `[view]` in the schema (`ViewConfig`, contracts/config.md);
  - `view/` module: view data from the graph export (grouping with fallback, `(no …)` groups,
    exclusion with 003's field conditions, hidden reference types, document-level link
    aggregation, labels, incoming counts) (R1, R7);
  - `view/layout.rs`: deterministic force layout with only `+ − × ÷ sqrt`, Barnes–Hut repulsion,
    grid collision, three phases and the scale-out overlap guarantee (R2–R4);
  - `view/body.rs`: Markdown subset to a block tree with the existing pulldown-cmark (R6);
  - the data-block serializer with `<`/`>`/`&` escaped (R5);
  - `ViewReport` output type with schemars; one fixed guide paragraph (FR-038).
- **CLI additions** (`plumb`, thin): `view` subcommand, page assembly from assets
  (`view_page.rs`: template, `view.js`, `view.css`, embedded fonts), the refusal rules on top of
  the shared atomic writer, text rendering.
- **Assets**: `crates/plumb/assets/view/` (renderer port of the prototype) and
  `crates/plumb/assets/fonts/` (Inter, Source Serif 4, Latin `woff2`, OFL texts).
- **No new Rust dependency.** Browser tests use node + one pinned `puppeteer-core`, outside the
  Cargo workspace and outside `cargo test` (R11).
- **Testing**: hand-written expectations for the view data on invoicing, `view-nist`, the hostile
  and error fixtures; layout property tests; byte-identity in the determinism gate; JSON golden and
  schema; an instruction-count benchmark; browser interaction suites on laptop and phone.

## Technical Context

**Language/Version**: Rust stable (toolchain 1.100), edition 2024, same workspace as 001–003.
Renderer: plain ECMAScript 2020 in one hand-written file, no build step. Browser tests: node ≥ 20.

**Primary Dependencies**: unchanged Rust set (pulldown-cmark, petgraph, serde, serde_json,
schemars, toml, blake3, rayon, clap, walkdir, globset). Test-only, outside the workspace:
`puppeteer-core` pinned to one exact version with a committed lock file.

**Storage**: none. Reads `plumb.toml` and corpus files; writes only the view file.

**Testing**: `cargo test` (core unit and fixture tests, CLI goldens with insta, determinism gate,
JSON Schema check); `node tests/browser/run.mjs` with `PLUMB_BIN` and `PLUMB_CHROME`. New
fixtures:
- `tests/fixtures/view-nist/`: a copy of 003's `nist-slice` corpus with a `[view]` table
  (`title`, `group_by = ["family", "dir"]`, `exclude` withdrawn); `nist-slice` itself is not
  touched (lead);
- `tests/fixtures/view-hostile/`: titles, fields, paths, headings and bodies with `<script>`,
  `</script>`, `onerror=`, `javascript:` links, raw HTML, comments, quotes and ampersands;
- `tests/fixtures/view-errors/`: one `plumb.toml` per `[view]` error code of contracts/config.md;
- `tests/fixtures/view-edge/`: root-level files, a `(no …)` group, untyped document, two
  reference types between one pair, intra-document references, a document with no links, a
  group with no links, a long folder and a long document (panel scrolling), a folder named `(no family)`, non-ASCII titles, a document without title
  and heading;
- the generated 2,000-file corpus (`plumb-fixtures generate --seed 1 --files 2000`).

**Target Platform**: as 001–003 for the binary; the page targets current Chrome (tested) and
other current browsers (standard features only, untested).

**Project Type**: CLI tool plus library (Cargo workspace), unchanged.

**Performance Goals**: `plumb view` < 2 s on 2,000 files on reference hardware, layout included
(layout estimate 50–150 ms, R2; spike first, T004); page redraw ≤ 50 ms max / 16 ms median at
2,000 documents on reference hardware (SC-007).

**Constraints**: byte-identical file on every platform (R4); no network, server, CDN or
third-party script; the file works from disk; document text inert (R5, R6); no change to any
existing output, finding, fixture or golden, except the generated guide and plugin outputs,
which gain the fixed `plumb view` paragraph (FR-038).

**Scale/Scope**:
- 1 new subcommand (22 in total), no MCP tool;
- 1 new `plumb.toml` table with 4 keys and 7 error codes;
- 1 new JSON result and schema;
- 1 HTML page (~1,200 lines of renderer and style ported from the prototype), 2 embedded fonts;
- 40 FRs.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Pre-design check (2026-11-28):

- [x] **I. Determinism**: the layout is a fixed-iteration simulation without randomness, with
  start positions and order fixed by sorted inputs; arithmetic restricted to correctly rounded
  IEEE operations, rounded output (R2–R4); collections ordered; no time or environment in the file.
- [x] **II. Schema single source**: grouping keys, exclusions and hidden types come from `[view]`,
  validated against the schema's types, fields and values; labels use the export's fields.
- [x] **III. Fail loudly**: `[view]` errors are schema errors (exit 3); documents and references
  kept out by findings are reported (`complete: false`, exit 1/5) and stated on the page.
- [x] **IV. Machine-first**: JSON result with format version and schema; exit codes from the
  shared table; `plumb graph` unchanged for agents.
- [x] **V. Explicit over inferred**: groups are folders, types or declared field values; no
  category or relation is created; the layout only places items (FR-018).
- [x] **VI. Performance**: under the 2-second target; instruction-count benchmark added; spike
  first.
- [x] **VII. Realistic corpora**: NIST-like, invoicing, generated 2,000-file, hostile and broken
  configuration fixtures with hand-written expectations.
- [x] **VIII. Minimal footprint**: no new Rust dependency; the file needs no service or network.

**Under strain (no violation; reviewers confirm at the US1 and US5 checkpoints)**:
- **II — the `title` field by name** (FR-009). The label rule names one frontmatter field. It is
  the field `plumb new --title` already writes (001/FR-034), so the convention exists; a schema
  without `title` falls back to headings and IDs and loses nothing. The alternative, a
  `[view] label` key, was not chosen because the lead's key list is closed apart from `title`;
  if the owner wants another field this is the place to add it.
- **II — `dir` and `type` keywords**: they shadow a field named `dir` (contracts/config.md). Same
  reasoning as 001's reserved frontmatter keys.
- **VI — browser-side interactivity** is not under the instruction-count gate (no deterministic
  counter exists for a browser); SC-007 is measured by the browser suite (strict only on reference
  hardware, lead).
- **VII — browser tests outside `cargo test`**: decided by the lead; they run as a separate CI
  job, so the fixture gate still covers them.
- **VIII — embedded fonts**: not a code dependency, but third-party assets (~110 KB) in the binary
  and every view file, under OFL 1.1 with licence texts committed (R8); the commit adding them
  states the one-line reason. `puppeteer-core` is a test-only dependency outside the workspace,
  pinned, with a one-line reason.
- **V — visual clustering**: the force layout visibly brings linked documents together; this is
  a picture of declared edges, not an inference, and nothing is named or recorded from it.

Post-design re-check (after Phase 1): all items still pass. The design adds one output file
(user-named, never a cache), no service and no Rust dependency. Every new output has a contract,
a schema and a golden plan.

## Project Structure

### Documentation (this feature)

```text
specs/004-knowledge-graph-view/
├── plan.md              # This file
├── research.md          # Phase 0: R1–R13
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1: end-to-end validation
├── contracts/
│   ├── cli.md           # command, options, writing and refusals, exit codes, text output
│   ├── output-json.md   # ViewReport
│   ├── view.schema.json # expected JSON Schema of the result
│   ├── config.md        # [view] table, errors, guide paragraph
│   └── html.md          # page: look, levels, picking, panel, search, safety, deviations, test obligations
├── reference/           # approved prototype (design reference, not production code)
├── checklists/requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
├── plumb-core/src/
│   ├── schema/parse.rs, schema/mod.rs  # CHANGED: [view] → ViewConfig
│   ├── coverage.rs        # CHANGED: Condition::matches_fields made public (R7)
│   ├── view/mod.rs        # NEW: build(), ViewData, grouping, exclusion, aggregation, labels, report
│   ├── view/layout.rs     # NEW: force layout, Barnes–Hut quadtree, grid collision, guarantee (R2–R4)
│   ├── view/body.rs       # NEW: Markdown subset → Block tree (R6)
│   ├── view/data.rs       # NEW: data-block JSON with escaping (R5)
│   ├── guide.rs           # CHANGED: fixed "Seeing the whole knowledge base" paragraph
│   └── output.rs          # CHANGED: ViewReport (+ schemars)
├── plumb/
│   ├── assets/view/       # NEW: template.html, view.css, view.js (port of the prototype)
│   ├── assets/fonts/      # NEW: Inter and Source Serif 4 Latin woff2, OFL texts, README (sources, SHA-256)
│   ├── src/cli.rs         # CHANGED: `view`
│   ├── src/commands/view.rs # NEW: thin command, refusals, write, report
│   ├── src/view_page.rs   # NEW: page assembly (R9)
│   └── src/render.rs      # CHANGED: text report
├── plumb-core/benches/instructions.rs # CHANGED: view build + layout on 2,000 files
└── plumb/tests/           # NEW: cli_view.rs; CHANGED: determinism.rs, cli_guide.rs goldens
tests/fixtures/            # NEW: view-nist, view-hostile, view-errors, view-edge
tests/browser/             # NEW: package.json, package-lock.json, run.mjs, load.mjs, ui.mjs, drag.mjs, explore.mjs, search.mjs, hostile.mjs, perf.mjs, README.md
schemas/view.schema.json   # NEW (generated)
docs/                      # NEW: view.md; CHANGED: benchmarks.md, exit-codes.md, ci.md; CHANGELOG.md
.github/workflows/ci.yml   # CHANGED: `browser` job
```

**Structure Decision**: no new crate. Semantics (data, layout, bodies, escaping) are in
`plumb-core` and testable in memory; the page is assets in the CLI crate; the command is thin, as
every other command.

## Order of work (for /speckit-tasks)

1. **Spike first**: layout on the generated 2,000-file corpus in release mode (R2), measured with
   the view build; stop and report if layout exceeds 600 ms or the command 1.5 s.
2. **Foundation**: `[view]` parsing and errors; view data model; fixtures (`view-nist`,
   `view-edge`, `view-hostile`, `view-errors`); fonts and licence files; browser test harness
   skeleton.
3. **US1** (file, report, defaults, layout, determinism, writer refusals) — MVP with a minimal
   page that already embeds the data and renders the group level.
4. **US2** (full prototype port: levels, picking, panels, navigation) and **US4** (safety) —
   US4's core parts (escaping, body tree) can run in parallel with US2.
5. **US3** (usability on both viewports), then **US5** (`[view]` in data and page), **US6**
   (search), **US7** (2,000 files, `--no-text`, frame times).
6. Polish: benchmarks, docs, CI job, determinism sweep, constitution review.

## Decisions made at plan time

1. **Layout engine**: in-house d3-force port with Barnes–Hut repulsion (R2); grid only for
   collision. Recorded with cost estimate; measured in the spike.
2. **Overlap guarantee** by uniform scale-out after the simulation (R2 step 4), so FR-017 holds by
   construction rather than by tuning.
3. **Body rendering in Rust** (R6) rather than the prototype's JavaScript Markdown: one parser,
   no HTML strings.
4. **CSP meta** and a forbidden-API scan of the renderer as safety evidence besides the hostile
   fixture (R5).
5. **Test hook** `window.__plumbView` shipped in the page (R12): read-only, so the tested page is
   the shipped page.
6. **`view-nist` is a copy** of `nist-slice` plus `[view]` (lead): no existing fixture or golden
   changes.

## Polish checks (T070)

Unchanged outputs (2026-11-28, branch `004-polish`): `main` already contains an earlier merge of
004, so the comparison is against the last `main` commit before 004 (`e4e5e05`, the spec 003
merge): `git diff e4e5e05 --diff-filter=M --stat -- tests/fixtures crates/*/tests/snapshots schemas
examples` lists exactly the nine guide and plugin outputs regenerated in T057
(`examples/claude-code/{plugin,project}/…/SKILL.md`, seven `tests/fixtures/guide/…SKILL.md`),
each with the same two added lines (the FR-038 paragraph and a blank line); no golden under
`crates/*/tests/snapshots` and no existing fixture or schema changed, nothing was deleted or
renamed (`--diff-filter=DR` is empty). Everything else is new: the 004 fixtures
(`view-edge`, `view-nist`, `view-hostile`, `view-errors`) and `schemas/view.schema.json`.

## Complexity Tracking

No constitution violations. Constitution review after the stories (T072, 2026-11-28):

- **I. Determinism**: the layout (`view/layout.rs`) uses only `+ − × ÷` and `sqrt` on `f64`,
  plus `round`, `ceil`, `min`/`max` and integer conversion, which are exact; constants are
  literals; collections are `BTreeMap`/`BTreeSet` and sorted vectors (no hash collections in
  core, clippy enforced); no time, randomness or environment reaches the file. Byte identity:
  `view_outputs` and the sweep over every fixture corpus and every `view-edge` variant
  (`sweep_004`, T069; default and `--no-text`, text and JSON, shuffled listings, 1 and 8
  threads) compare stdout, exit code and the written file. The CSP hash is a pure function of the
  embedded renderer. Pass.
- **II. Schema single source**: the `title` field by name (FR-009) and the `dir`/`type` keywords
  remain as recorded under "Under strain" (the field `plumb new --title` writes; keywords that
  shadow a field named `dir`, documented in contracts/config.md); every other grouping key,
  exclusion and hidden type is validated against the schema. Pass, as recorded.
- **V. Explicit over inferred**: groups come only from a folder, the declared `type` or a
  declared field value (`group_of`), or the `(no …)` group for documents without one; links only
  from export edges (declared references), never from mentions (no mentions code in
  `view/`); hidden reference types are removed entirely (including from `not_shown`, polish fix);
  the layout names and records nothing. Pass.

Deviations from the planning input:

| Deviation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Barnes–Hut quadtree | FR-035: repulsion inside dense groups at 2,000 files. | Grid cut-off: quadratic inside a group of 500 documents (R2). |
| Fonts embedded (~110 KB per file) | Owner: match the prototype's look; lead decision overriding "web fonts not required". | System stacks only: different metrics and reading face. |
| Node + puppeteer-core test suite outside Cargo | Lead decision 18: real interactions in a real browser. | Rust-only tests cannot click, scroll or swipe a page. |
| SHA-256 written out in `view_page.rs` (polish, CSP hash) | The CSP allows the renderer by its hash instead of `'unsafe-inline'` (review fix). | A hashing crate: a new dependency (Principle VIII) for one 60-line function checked with the FIPS 180-4 vectors. |
| Generated Unicode fold table for plumb's file names (`commands/view/fold_table.rs`, 586 entries) | `--out` refuses names that fold to plumb's files under NFKC and case folding (review fix). | A normalization crate: a new dependency (Principle VIII); the table covers only the characters of plumb's file names and a test checks that coverage. |
