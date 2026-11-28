# Research: `plumb view` (004)

Decisions for the open technical questions of [plan.md](plan.md). Each entry: decision,
rationale, alternatives. The research decisions of 001–003 stay in force
(`specs/00{1,2,3}-*/research.md`).

## R1 Where the view is built

**Decision**: the view data (documents, links, groups, layout, rendered bodies) is computed in
`plumb-core` as a pure function of the loaded `Corpus` and the schema's `ViewConfig`
(`plumb_core::view`), starting from the existing graph export (`export::export`: file nodes with
`fields`, edges, findings). The HTML page (template, renderer script, style sheet, fonts) lives in
the CLI crate as assets (`crates/plumb/assets/view/`, `crates/plumb/assets/fonts/`) included with
`include_str!`/`include_bytes!`; `crates/plumb/src/view_page.rs` assembles the file and
`crates/plumb/src/commands/view.rs` is the thin command.

**Rationale**: the core stays IO-free and testable in memory (grouping, exclusion, aggregation,
layout, escaping of the data block); starting from the export guarantees the view shows exactly
what `plumb graph` exports (no second graph semantics); the page is presentation, which the core
never contains.

**Alternatives**: building from the raw graph (`graph.rs`) — a second mapping of nodes to files
that could drift from the export; putting the assets in the core — mixes presentation into the
library.

## R2 Layout algorithm and its cost on 2,000 files

**Decision**: an in-house, single-threaded, velocity-Verlet force simulation in the style of
d3-force (the prototype's engine), ported with only `+ − × ÷` and `sqrt` on `f64`:

- **Common machinery**: positions and velocities; per tick, every force adds to velocities using
  d3's order: many-body and centring read the positions at the start of the tick; link and
  collision forces read position plus the velocity accumulated so far and update velocities in
  place, in fixed index order (as d3 does; amended after the Phase 1 review), then
  `v *= 0.6` (velocity decay, literal) and `x += v`; `alpha` starts at `1.0` and is multiplied by
  a literal decay factor per tick (`0.977237220955810…`, i.e. d3's `1 − 0.001^(1/300)` written out
  as a literal); the iteration count is fixed per phase. Nodes are processed in index order
  (index = sorted order of the inputs), and every sum is accumulated in that order.
- **Repulsion (many-body)**: Barnes–Hut quadtree, rebuilt each tick, θ = 0.9, opening criterion
  `w² < θ² · d²` (no square root); force `strength · α · dx / d²` as d3 (no square root either);
  distance cut-off as a squared comparison. Children are visited in fixed quadrant order.
- **Collision**: uniform grid with cell size `2 · r_max`; each node checks its own and the 8
  neighbouring cells in fixed order; overlap needs one `sqrt` per overlapping pair.
- **Links**: spring force as d3-force's `forceLink`: target distance and strength per link,
  `sqrt` for the current length; same-group links short and strong (hard 0.6, soft 0.15, as the
  prototype), cross-group links weak.
- **Centring**: `forceX`/`forceY` towards the group centre (documents) or the origin (groups).
- **Phases** (FR-015), as the prototype:
  1. groups: start on a sunflower spiral (R3), link force weighted by group link weight,
     many-body −300, centring 0.06, collision on the estimated radius `14 + 9·sqrt(n)`, 400 ticks;
  2. documents: start on a sunflower spiral around their group's centre, links (same-group
     short/strong, cross-group weak), many-body −14 with cut-off 160, pull to the group centre
     0.12, collision on the dot radius + 1.2, 400 ticks;
  3. group de-overlap: each group as one disc (centre = members' centroid, radius = farthest
     member distance + dot radius + 6), link and collision forces as the prototype's second pass,
     500 ticks; then members move rigidly with their group.
  4. **guarantee** (FR-017): after phase 3, if any two discs still overlap (closer than
     `r_i + r_j + 14`), all group centres are scaled away from their common centroid by the
     smallest factor that separates every overlapping pair (`max (r_i + r_j + 14) / d_ij`,
     a pure division after one `sqrt` per pair); scaling multiplies every pairwise distance by the
     same factor, so one step suffices. Coincident centres (d = 0) are first separated by an
     index-based literal offset. Members move rigidly with their group, so containment holds.
- **Cost**: with N = 2,000 documents, Barnes–Hut needs about N · log₄N · c ≈ 2,000 × 6 × 8 ≈ 10⁵
  interactions per tick, × 400 ticks ≈ 4 × 10⁷ interactions plus links (~10⁴ per tick) and
  collisions (a few per node): estimated 50–150 ms on reference hardware, inside the 2-second
  budget next to load and graph build (≈ 70 ms end to end today, docs/benchmarks.md). Measured
  first (task T004) with a stop-and-report rule.

**Rationale**: matches the approved prototype's look (same forces, constants and tick counts);
Barnes–Hut keeps repulsion O(N log N) even when hundreds of documents share one group circle,
where a fixed cut-off grid degenerates (500 documents in a 160-unit cell are ~2,000 × 4,500 pairs
per tick ≈ 3.6 × 10⁹ over 400 ticks).

**Alternatives**:
- **Grid cut-off for repulsion**: simpler, but quadratic inside dense groups (above); kept only for
  collision, where the collision force itself keeps cells sparse.
- **All-pairs repulsion**: 2,000² × 400 = 1.6 × 10⁹; too slow.
- **A crate (fdg, forceatlas2)**: not designed for cross-platform bit identity, uses
  trigonometry or randomness; a dependency for ~400 lines (Principle VIII).
- **Running d3-force in the browser**: positions computed per viewer, not byte-identical, and a
  third-party script (lead decision 10).

## R3 Start positions without trigonometry

**Decision**: the sunflower spiral (index `i`, radius `step · sqrt(i + 1)`, angle `i · 2.399963`)
is produced by repeated rotation of a unit vector with the literal constants
`c = cos(2.399963) = -0.737368…` and `s = sin(2.399963) = 0.675490…` (written to 17 significant
digits): `(x, y) ← (x·c − y·s, x·s + y·c)`. Rounding drift over 2,000 steps is deterministic and
irrelevant to the picture.

**Rationale**: FR-016 forbids `sin`/`cos`; IEEE 754 `+ − × ÷ sqrt` are correctly rounded on every
platform, so the sequence is identical everywhere.

**Alternatives**: a precomputed table of unit vectors (2,000 literals in the source); a square
spiral (visibly different start, longer settling).

## R4 Cross-platform bit identity

**Decision**: all layout arithmetic is `f64`; no `mul_add`, no `powf`/`exp`/`ln`/trigonometry, no
`f64::hypot` (implementation-defined accuracy), no parallel reductions; constants are literals.
Rust never contracts `a * b + c` into a fused multiply-add without explicit `mul_add`, and
`f64::sqrt` is IEEE-correct. Coordinates and radii are rounded to one decimal before output
(round half away from zero: `(x * 10.0).round() / 10.0`, where `round` is exact; group radii get 0.5 of slack and are rounded up with `ceil`, and group circles are separated by a 14-unit gap, so containment and non-overlap still hold for the rounded values) and written with
a fixed formatter (shortest round-trip representation of the rounded value, as serde_json).
A core test pins the layout of a small fixture to hand-checked rounded coordinates, and the
determinism gate checks byte identity on every view fixture.

**Rationale**: Principle I extends to "same input, same bytes on every platform"; rounding removes
noise below display precision.

**Alternatives**: fixed-point integer arithmetic (identical by construction but a full port of
the force model; kept as the fallback if a platform difference is ever found).

## R5 The embedded data block and escaping

**Decision**: the page carries one `<script type="application/json" id="plumb-view-data">`
element holding the view data as compact JSON (serde_json, keys in a fixed order), in which every
`<` is written as `<` (and, for robustness, `>` as `>` and `&` as `&`). The
renderer reads it with `JSON.parse(element.textContent)`. Every document-derived string is
inserted with `textContent` / `createTextNode`; the renderer never assigns `innerHTML`,
`outerHTML`, `insertAdjacentHTML`, `document.write` or event-handler attributes, and never sets
`href`, `src` or `style` from data. Colours are derived from group indices, never from data.
A Content-Security-Policy `<meta>` (`default-src 'none'; script-src 'sha256-<hash of the
renderer>'; style-src 'unsafe-inline'; font-src data:; img-src data:`) blocks any network access
and any script but the renderer (no event-handler attribute runs) as a second line of defence.

**Rationale**: `<` is the only character that can end a script element's raw text
(`</script>`); escaping it inside JSON strings keeps the JSON valid. Text-only insertion makes the
page safe by construction (FR-032); the CSP proves "no network" in the browser test.

**Alternatives**: HTML-escaping strings and using `innerHTML` (the prototype's approach — one
missed call is an injection); base64-encoding the data (opaque, larger, still needs safe
rendering).

## R6 Rendering bodies (Markdown subset)

**Decision**: bodies are converted in Rust with the existing pulldown-cmark dependency into a
small block tree (data-model.md `Block`, `Inline`), embedded as JSON and turned into DOM nodes by
the renderer with `createElement` for a fixed set of tags (`h2`–`h4`, `p`, `ul`, `ol`, `li`,
`em`, `strong`, `code`, `pre`) and text nodes for content:
- headings (levels 1–6 mapped to `h2`–`h4` as the prototype; the first level-1 heading omitted),
  paragraphs, lists (nested), emphasis, strong, inline code, fenced and indented code (`pre`);
- link: its text only; image: its alt text; autolink: its text;
- HTML comments (all plumb markers) removed; any other inline or block HTML, tables, block quotes,
  footnotes and rules kept as literal text (tables: one paragraph per row, cells joined by ` | `);
- soft breaks as spaces, hard breaks as line breaks (`\n` in a text run, shown with
  `white-space: pre-wrap` only in `pre`).

**Rationale**: one parser for the whole project (no second Markdown dialect in JavaScript, as the
prototype's regex renderer); deterministic; safe because no HTML string is ever produced.

**Alternatives**: the prototype's regex Markdown in JavaScript on raw text (not CommonMark,
mis-renders nested emphasis, and needs the raw body with markers in the file); rendering to an
HTML string in Rust (one escaping bug from injection).

## R7 Grouping, exclusion and aggregation

**Decision**:
- Documents are the export's file nodes; their fields come from `ExportNode.fields` (003/FR-028),
  their type from `doc_type`, their path from `path`.
- `dir` = the path up to the last `/` (`(top level)` without one); `type` = `doc_type` when
  non-null; a field applies when its value is a non-empty string (list kinds are rejected by the
  schema, clarification Q2).
- Group identity is `(key, value)`, the explicit `(no <key>)` group has `value = null`; groups are
  sorted by (display name, key) in byte order, which also fixes their colour index.
- `exclude` reuses 003's `coverage::Condition` semantics (the matching function is made public
  as `Condition::matches_fields`); entries are OR-ed.
- Links: for each export edge, map both ends to their file address (`parent` chain, or the part
  before `#`), drop self, excluded and hidden-type edges, and deduplicate on (source, target,
  type) with a `BTreeSet`.
- Incoming count: distinct sources per target (clarification Q4). Group link weight: number of
  links between two different groups, unordered pair.

**Rationale**: one meaning for field conditions across `coverage` and `view`; ordered collections
only (Principle I, clippy's `disallowed_types`).

**Alternatives**: grouping on raw frontmatter (would include undeclared keys the schema does not
know, against Principle II).

## R8 Fonts

**Decision** (lead, 2026-11-28): embed the prototype's typefaces as base64 `woff2` in `@font-face`
rules: Inter (weights 400, 500, 600) and Source Serif 4 (400, 600, the optical-size axis as the
prototype requests), Latin subset only. The files are the Latin-subset `woff2` files that the
prototype's font request resolves to (Inter and Source Serif 4 are both served as variable fonts,
so this is one file per family covering the weights), downloaded once during implementation,
committed under `crates/plumb/assets/fonts/` with the SIL Open Font License 1.1 text of each
family (`Inter-OFL.txt`, `SourceSerif4-OFL.txt`) and a `README.md` naming the source, version and
SHA-256 of each file. The prototype's fallback stacks are kept unchanged.
- **Size cost**: about 45–50 KB (Inter, Latin, variable) + 55–70 KB (Source Serif 4, Latin,
  variable) ≈ 100–120 KB of `woff2`, ≈ 135–160 KB base64 per view file and the same in the binary
  (measured and recorded in task T005).
  **Measured (T005)**: `Inter-latin.woff2` 48,432 bytes (base64 64,576) and
  `SourceSerif4-latin.woff2` 122,168 bytes (base64 162,892): 170,600 bytes of `woff2` in the
  binary and 227,468 bytes of base64 per view file. Source Serif 4 is about twice the estimate:
  the served file carries the whole `wght` 200–900 and `opsz` 8–60 design space (Inter's
  `wght` 100–900). Google Fonts serves the full weight range of each family, not only the
  requested weights; the files are kept unmodified (no subsetter, R8 alternatives).
- **Licence**: OFL 1.1 permits bundling and embedding with software, including commercial
  software, provided the licence text accompanies the fonts and the fonts are not sold on their
  own; the names "Inter" and "Source Serif" are not Reserved Font Names that would forbid use of
  unmodified files. The licence texts ship in the repository and are referenced from the
  `@font-face` comment in the page.

**Rationale**: the owner asked for the prototype's look; system fallbacks alone change metrics and
the reading face. Embedding keeps the file self-contained and offline (Principle VIII).

**Alternatives**: system font stacks only (the feature description's original choice, overridden
by the lead); subsetting further to the characters used (per-corpus fonts; breaks determinism of
the asset and needs a subsetter).

## R9 HTML assembly and size

**Decision**: `view_page.rs` writes, in order: doctype, `<html lang="en">`, head (charset, viewport
`width=device-width, initial-scale=1, viewport-fit=cover`, CSP, `<title>` = configured title
HTML-escaped, `<style>` = fonts + `view.css`), body (`<noscript>` message, the static skeleton of
the prototype: bar, canvas, zoom buttons, tooltip, search, drawer), the data block, then
`<script>` = `view.js`. No byte depends on anything but the assets and the view data; line endings
are `\n`. Expected size: ≈ 40 KB page + fonts ≈ 150 KB + data (invoicing ≈ 30 KB; 2,000 files
≈ 2–4 MB with text, ≈ 0.4 MB with `--no-text`).

## R10 Interactivity at 2,000 documents

**Decision**: the renderer is a port of the prototype's canvas drawing with three additions for
scale: (1) a uniform screen-space grid of document positions rebuilt on zoom/pan end, used for
picking instead of a linear scan; (2) culling of dots and lines outside the viewport; (3) a cap
of 200 document labels per frame (as the prototype). Redraws are coalesced with
`requestAnimationFrame`. The renderer records each redraw's duration in a ring buffer exposed to
the tests (R12).

**Rationale**: the prototype draws all links each frame (≈ 10⁴ lines at 2,000 files), which is
inside one frame budget on canvas; picking is the only per-pointer-move linear work.

**Alternatives**: WebGL (a large hand-written renderer for no visible gain at this size).

## R11 Browser interaction tests

**Decision**: `tests/browser/` holds a node project (`package.json` with `puppeteer-core` pinned
to one exact version and `package-lock.json` committed; no other dependency) and the scripts:
`run.mjs` (builds the view files for the four corpora with the plumb binary from `PLUMB_BIN` into
a temporary directory and runs each suite), `ui.mjs` (from the prototype's `ui-test.mjs`),
`load.mjs` (offline load, groups at load), `drag.mjs` (from `drag-test.mjs`, now with assertions), `explore.mjs` (levels, picking, panels,
fly-to, Esc, fit, zoom buttons, wheel and pinch), `search.mjs`, `hostile.mjs`, `perf.mjs`.
- Chrome is given by `PLUMB_CHROME` (required; the script fails with a clear message without it).
- Launch with `ignoreDefaultArgs: ['--hide-scrollbars']` so scrollbars are shown (the prototype's
  setting), headless.
- Viewports: laptop `1280×700`, DPR 1, mouse; phone `390×844`, DPR 2, `isMobile`, `hasTouch`
  (taps via `page.touchscreen`, swipes via CDP `Input.synthesizeScrollGesture`, pinch via CDP
  `Input.dispatchTouchEvent` with two points).
- Performance bounds (SC-007): strict 50 ms max / 16 ms median only with
  `PLUMB_REFERENCE_HW=1`; otherwise report the numbers and fail only above 100 ms (lead).
- Output: one `PASS`/`FAIL` line per check, screenshots into `PLUMB_SHOTS` when set, exit code 1
  on any failure.
- CI: a separate job in `.github/workflows/ci.yml` (`browser`), after the build job, using the
  runner's installed Chrome (`PLUMB_CHROME` from the setup action's output); not part of
  `cargo test`.

**Rationale**: lead decision 18; the prototype's tests are the starting point; one pinned
dependency outside the binary.

## R12 Test hook in the page

**Decision**: the renderer exposes a frozen read-only object `window.__plumbView` with
`zoom()`, `fitZoom()`, `translate()`, `level()` (document opacity), `groups()`,
`documents()` (id, x, y, group), `toScreen(x, y)`, `selected()` and `frames()` (redraw durations),
like the prototype's `window.__kg`. It reads state only; it cannot change the view or load
anything.

**Rationale**: the tests need screen coordinates of circles and dots to click them like a user;
deriving them from pixels would be brittle. The hook adds no capability to the page.

**Alternatives**: no hook (tests would guess positions); a build flag (two variants of the page,
against "test what ships").

## R13 Measured performance

To be filled by task T004 (layout spike on the generated 2,000-file corpus) and task T067 (end to
end): the numbers go to `docs/benchmarks.md` "View (004)", the outcome here.

**Measured (T004, 2026-11-28, reference machine, release)**: on `generate(1, 2000)` (2,000
documents in 4 folders of about 500, 9,248 links) the layout alone takes 363.8 ms and the view
build without the page (parse, graph, validation, export, view input, layout) 396.5 ms; on
`generate(1, 1000)` 143.9 ms and 160.1 ms. Both are under the stop-and-report limits (600 ms,
1.5 s); no fallback is used. The layout is above R2's estimate of 50–150 ms because the dense
folders open the quadtree deeply (many-body 245 ms of the 2,000-file layout). The command end
to end is measured when `plumb view` exists (T030, T067).

**Measured (T004 re-run after T030, 2026-11-28, same machine)**: `plumb view` end to end with
the release binary (load from disk, build, page assembly, atomic write; median of 21 runs) takes
470.2 ms on the 2,000-file corpus (1,191,870 bytes written, no bodies yet) and 177.9 ms on the
1,000-file one; the layout alone 369.0 ms and `view::build` 397.8 ms (2,000 files). Under the
1.5 s stop-and-report limit and the 2 s budget.

**Measured (T067, 2026-11-28, same machine)**: with the body trees (US2), `plumb view` end to
end on the 2,000-file corpus takes 511.7 ms (3,211,318 bytes written) and 487.9 ms with
`--no-text` (1,212,298 bytes); on 1,000 files 203.3 ms and 192.4 ms (median of 21 runs). SC-006
holds with a wide margin. In the browser (`perf.mjs`, `PLUMB_REFERENCE_HW=1`, headless Chrome)
the longest redraw of the scripted pan and zoom sequence is at most 7.9 ms and the median at
most 1.0 ms on both viewports over three runs (SC-007: 50 ms, 16 ms). The prototype's renderer
was already inside the bound at this size, as the rationale of R10 expected; the picking grid and
the culling are kept (pixel-identical, checked) for the linear pointer-move work and the
off-screen drawing. File sizes against R9's estimate: the data block is 2.94 MB with text
(estimate 2–4 MB) and 0.94 MB with `--no-text` (estimate ≈ 0.4 MB: labels, paths, fields and
coordinates of 2,000 documents and 9,248 links take more than estimated); fonts and page add
268,870 bytes.
Numbers in docs/benchmarks.md "View (004)".
