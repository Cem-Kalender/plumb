# Contract: the view page (behaviour, look, safety)

**The prototype is the visual and behavioural reference; deviations are listed explicitly.** The
production page is a faithful port of [reference/knowledge-graph.html](../reference/knowledge-graph.html)
(owner instruction, 2026-11-28; spec FR-027): same palette, per-group colours, typefaces and
sizes, circle and dot rendering, labels, panel layout, breadcrumb, buttons, legend line and hint
texts, and the same interactions and constants. Anything not stated below behaves as in the
prototype. Every intended difference is in [Deviations](#deviations-from-the-prototype); any other
difference is a defect.

Requirement IDs refer to [spec.md](../spec.md). The embedded data is internal (FR-037); its shape
is data-model.md `ViewData`.

## File structure (R9)

One HTML document, UTF-8, `\n` line endings, no external reference of any kind:

1. `<!doctype html>`, `<html lang="en">`, `<meta charset="utf-8">`, viewport
   `width=device-width, initial-scale=1, viewport-fit=cover`.
2. Content-Security-Policy meta: `default-src 'none'; script-src 'sha256-<hash>';
   style-src 'unsafe-inline'; font-src data:; img-src data:`, where `<hash>` is the base64
   SHA-256 of the text of the renderer's `<script>` element (item 7), computed when the page is
   assembled (review fix, polish: no `'unsafe-inline'` for scripts, so an event-handler
   attribute or any other inline script in the file never runs).
3. `<title>`: the configured title (default `Knowledge graph`), HTML-escaped.
4. `<style>`: `@font-face` rules with the embedded fonts (R8), then the prototype's style sheet
   with the deviations below.
5. Body: `<noscript>` ("This view needs JavaScript."), the prototype's skeleton (bar, canvas,
   zoom buttons, legend, tooltip, drawer with crumbs, close button, body and "more" hint) plus the
   search box.
6. `<script type="application/json" id="plumb-view-data">` with the data (Safety).
7. `<script>` with the renderer (plumb's own code; no library).

## Look (as the prototype)

- Tokens: `--bg #0d1017`, `--ink #e8ebf2`, `--ink-2 #a9b0c0`, `--ink-3 #737b8d`, `--panel #141821`,
  `--panel-2 #1b2030`, `--line #2a303d`, `--accent #8fb0ff`; `color-scheme: dark`; no light mode
  (FR-027).
- Fonts: `--font: "Inter", system-ui, -apple-system, "Segoe UI", sans-serif`; `--read: "Source
  Serif 4", Georgia, "Times New Roman", serif`; `--mono: ui-monospace, "SF Mono", Menlo, Consolas,
  monospace`; base 14 px; document text 16 px / 1.6 in the reading face.
- Group colour `i`: `hsl((i · 137.508 + 205) mod 360, 60%, 64%)`, `i` = group index (data order).
- Circles: fill at 0.13 opacity (0.24 when focused), stroke 0.55 (0.95 focused), faded by level;
  folder lines `0.6 + 7 · sqrt(w / max w)` wide; document dots `r · rs` with
  `rs = clamp(sqrt(k / kFit) · 0.9, 0.7, 2.4)`; hard links in the source group's colour, soft ones
  grey; the focused document's neighbourhood highlighted, the rest dimmed.
- Labels: group name (13.5 px, 600, group colour) with the top document's label as subtitle
  (11.5 px) when the circle is wider than 50 px on screen, trimmed to 34 characters with `…`;
  collision-avoiding label placement; at the document level up to 200 labels (incoming count ≥ 3,
  or all when zoomed past 4 × fit), group names above their circles.
- Legend line (bottom left, next to the zoom buttons) and level text (top right, hidden on
  phones) with the prototype's texts, "folders"/"folder" replaced by "groups"/"group" when the
  grouping is not by folder (deviation 5).

## Levels of detail and picking (FR-019–FR-021)

- `kFit` is the zoom after "show everything". Document opacity
  `a = clamp((k / kFit − 1.5) / (2.3 − 1.5), 0, 1)`; group opacity `1 − a` (crossfade range
  1.5–2.3 × fit).
- Dominant level: documents when `a ≥ 0.5`, else groups. Picking uses only the dominant level:
  a document when the pointer is within `max(8, r · rs + 3)` px of its dot (nearest wins); a group
  when inside its circle (smallest relative distance wins).
- Zoom bounds `0.4 × kFit` to `40 × kFit`. Wheel: factor `exp(−deltaY · 0.0015)` around the
  pointer; buttons: × 1.5 / ÷ 1.5 around the centre; pinch: distance ratio around the midpoint.
- Drag: a press followed by a movement of more than 3 px (|dx| + |dy|) pans and never opens
  anything; a release without such movement is a click. Click on nothing closes the panel.
- Fly-to: 450 ms ease-in-out (0 ms with `prefers-reduced-motion`). Opening a document from the
  panel or search flies to it at zoom `max(k, 3.5 × kFit)`, centred in the area not covered by the
  panel; "zoom in on this folder" fits the group circle with at least `2.6 × kFit`.
- Keeping the opened item in sight (deviation 17): the uncovered area is the canvas below the
  bar (its measured bottom edge, deviation 19) and left of the side panel (laptop) or above the
  bottom sheet (phone, 62 % of the height). Opening a group (circle, breadcrumb or link) flies,
  as fly-to, so that its circle is centred in the uncovered area when its centre is outside that
  area or closer to its edge than half the circle's on-screen radius (that margin at most a
  quarter of the area's width or height, so a large circle centred in the middle half stays
  where it is); the zoom is kept unless the circle does not fit, then it
  zooms out just enough (the fit with 8 % padding). Opening a document by clicking its dot flies
  at the same zoom to centre the dot when it is within 12 px of the area's edge or outside it.
  Scrolling the panel never moves the view.
- Hover: tooltip with label and `path · n link(s) to it` (document) or `name` and
  `n documents · click to open the folder` (group); pointer cursor over items, grab/grabbing for
  the canvas.

## Panel (FR-024, FR-025, FR-028, FR-029)

- Side panel `min(480px, 100vw)` wide on the right above 640 px viewport width; at or below, a
  bottom sheet from 38 vh with `max-height: 62dvh` and rounded top corners. Opens with a 0.22 s
  slide (none with reduced motion).
- **Folder view**: kind line (`Folder`, or the grouping key, or `Group` for `(no …)`), name (h2),
  stats line `n documents (<count> <type>, …) · linked with m other folders|groups`, button
  `Zoom in on this folder|group`, heading `Documents`, rows: colour swatch, label, file name
  (`dir`) or path (other keys), incoming count `n ←` (blank for 0); rows sorted by path in byte
  order (the data order of the members).
- **Document view**: kind line (document type, or `document` when untyped), label (h2), ID in
  the monospace face (deviation 9), fields as a definition grid (all declared fields except
  `title`, lists joined with `, `, empty lists as `—`), rendered body (or, with `--no-text`, the
  line "The text was left out of this view."), then `Links to (n)` and `Linked from (n)` lists:
  rows with swatch, label, path and reference type; hard links first, then by label.
- **Breadcrumb**: for `dir` grouping the path segments, each segment that is a group a button
  opening its folder view; for other keys `<key> / <group name>` (in the document view the group
  name is a button opening its group). A file at the corpus root starts with its group's name
  `(top level)` as a button (FR-025: a breadcrumb back to its group). Segments are matched to
  groups by identity (key `dir` and the folder), never by display name, so the root folder's
  `(top level)` and a real folder named `(top level)` each open their own group.
- **Scrolling**: the body scrolls on its own (`overflow-y: auto`, `overscroll-behavior: contain`),
  always-visible 12 px scrollbar (`::-webkit-scrollbar` styles; `scrollbar-width`/`-color` where
  unsupported), `scrollbar-gutter: stable`. The "Scroll for more ↓" hint shows while more than
  8 px remain below and hides at the end; recomputed on scroll, content change, resize and panel
  transition. Every newly opened folder or document starts with `scrollTop = 0`.
- Wheel and touch events over the panel never reach the canvas; `body { overflow: hidden }`, so
  the page itself never scrolls (`scrollHeight ≤ innerHeight`, `scrollWidth ≤ innerWidth`).
- Close button (✕) and Esc close the panel (Esc first closes open search results).

## Header (FR-026, FR-031)

- Title (configured, 16 px, 600) where the prototype had the corpus selector, then the meta line:
  `N documents in G folders|<key> values|groups · L links`, followed when they apply by
  ` · hiding n documents: <field> = <value>, …`, ` · hiding reference types: a, b`,
  ` · (no <key>): n documents`.
- When incomplete, one extra neutral line under the meta line:
  `Not shown: n documents and m references with validation findings (run plumb validate)`, or for
  input errors `Not shown: some files could not be read (run plumb validate)`; when both apply,
  `Not shown: n documents and m references with validation findings, and some files could not be
  read (run plumb validate)`. Counts of 1 are singular. Findings that hide nothing show no line.
- Nothing else: no change, staleness, acknowledgement or escalation state anywhere (FR-026).
- Empty view: the canvas area shows "This knowledge base has no documents to show." (plus
  "All documents are hidden by [view] exclude." when that is why).

## Search (FR-030)

- A box labelled "Find a document" in the bar (after the meta line on laptops; its own full-width
  row on phones), `type="search"`, 16 px text (no zoom-on-focus on phones). `/` focuses it when
  focus is not in a text field.
- Matching on every input: query trimmed and lowercased (`toLowerCase`), substring of the
  lowercased label, ID and path. Order: ID equal to the query; then ID or label starting with it;
  then other matches; within each class by path (byte order). At most 8 rows shown, then
  `n more — keep typing`; no match: `No document matches`.
- ↓/↑ move the highlight (wrapping), Enter chooses, Esc closes the list (second Esc closes the
  panel), click or tap chooses. Choosing flies to the document at the document level and opens its
  document view at the top. Keys typed in the box never pan or zoom the graph.

## Safety (FR-032, FR-033)

- The data block is JSON in which every `<`, `>` and `&` is written as `<`, `>`,
  `&`; it is read with `JSON.parse(textContent)`.
- Document-derived strings are inserted only as text (`textContent`, `createTextNode`, canvas
  `fillText`). The renderer never uses `innerHTML`, `outerHTML`, `insertAdjacentHTML`,
  `document.write`, `eval`, `Function`, string timers or inline event attributes, and never sets
  `href`, `src`, `style` or any attribute from data. Elements are created only from the fixed tag
  set `h2 h3 h4 p ul ol li em strong code pre` (body) plus the page's own chrome.
- Bodies arrive as a block tree (data-model.md `Block`), never as HTML or Markdown source; plumb
  markers are already removed; link destinations and image sources are not in the data.
- A test (task T046) greps the renderer source for the forbidden APIs.

## Test hook (R12)

`window.__plumbView`, frozen, read-only: `zoom()`, `fitZoom()`, `translate()`, `level()`,
`groups()` (`{name, x, y, r, members}`, `members` the count), `documents()` (`{id, x, y, r,
group}`), `toScreen(x, y)`, `selected()` (`{kind, index}` or `null`), `frames()` (redraw
durations in ms, last 512), `labels()` (the labels of the last frame: `{text, sub, x, y}`, screen
coordinates) and `groupLines()` (the group lines of the last frame: `{a, b, width}`, group
indices) — the last two so the tests read what was drawn (US1 T024).

## Deviations from the prototype

| # | Prototype | Production | Reason |
|---|-----------|------------|--------|
| 1 | Loads `graph.json`/`docs.json` with `fetch`; corpus selector. | Data embedded in the page; the configured title replaces the selector. | FR-002 (self-contained, works from disk). |
| 2 | Fonts from a web font service. | The same typefaces embedded as `woff2` (R8). | FR-002; look unchanged. |
| 3 | HTML strings with an `esc()` helper and `innerHTML`; a regex Markdown renderer on raw text. | DOM built with text nodes from a block tree rendered by plumb (CommonMark); code blocks as `pre`; links as text; markers removed in Rust. | FR-032, FR-033. |
| 4 | Grouping by folder, type or one field from a side file; one exclusion string. | `[view]` table: fallback list, `exclude` selectors, `hide_ref_types`, `title`. | FR-010–FR-014. |
| 5 | Texts always say "folders". | "groups"/"group" (and the key name in the meta line) when not grouped by folder. | Correct wording for categories. |
| 6 | No `(no …)` groups, no hidden-types or incompleteness notice. | Explicit `(no <key>)` groups with their header count; hidden types; the "Not shown" line. | FR-011, FR-014, FR-031. |
| 7 | Always includes text. | `--no-text` and its panel line. | FR-034. |
| 8 | No search. | The search box above, in the look of the prototype's bar select; its results list lies above the panel and the sheet, inside the window and never under the sheet (a long list scrolls itself with an always-visible scrollbar). While the side panel is open (laptops) the bar's items wrap within the area left of it, so the box is never under the panel; the level text, which the panel covered in the prototype, is not shown meanwhile. | FR-030; owner request (search, usable on the phone). |
| 9 | Document view without ID. | ID shown under the title. | Search matches IDs; the reader must see them. |
| 10 | Dot size and counts from links (pair × type); subtitle always the top member. | Distinct linking documents; no subtitle when no member has incoming links. | Clarification Q4, FR-019. |
| 11 | Layout by d3-force in node (trigonometric start, random-free). | Same forces and constants in Rust with `+ − × ÷ sqrt` (R2–R4); positions differ in detail. | FR-015, FR-016. |
| 12 | Linear picking scan; every item drawn each frame. | Spatial grid for picking, viewport culling, redraw timing ring buffer. | FR-036 (no visible difference). |
| 13 | `window.__kg` test hook. | `window.__plumbView` (R12). | Naming. |
| 14 | No `<noscript>`, no CSP. | Both. | Edge case "no JavaScript"; defence in depth. |
| 15 | The closed drawer keeps its shadow, which shows as a dark strip at the window's right edge (bottom edge on phones). | The closed drawer is hidden (`visibility: hidden`, no shadow) once it has slid out; it shows at once when opened. | Defect in the prototype (lead, US2). |
| 16 | Counts always plural ("1 documents", "linked with 1 other folders", "1 link to it"). | A count of 1 is singular in the stats line, the tooltip and the header ("1 document", "1 other folder", "1 link to it"). | Grammar; the header rule "Counts of 1 are singular" applied everywhere. |
| 17 | Opening a folder does not move the view; the opened circle can be under the drawer (laptop) or the sheet (phone), and a clicked dot can end up under the drawer. | The view flies so that the opened circle (or clicked dot) is centred in the area the panel leaves uncovered, zooming out only when the circle does not fit (see "Levels of detail and picking"). | Usability (owner, lead T041 review). |
| 18 | The tooltip (z-index 4) can be drawn under the open drawer (z-index 5). | The tooltip lies above the drawer (z-index 6). | Usability (lead T041 review). |
| 19 | `fitTo` and the panel geometry assume a 56 px bar. | The bar's measured bottom edge (re-measured on resize, when the panel opens or closes and when the fonts load) is the top of the area used by "show everything", fly-to and keeping the opened item in sight. | On phones the meta line, the notices and the search row wrap, so the bar is taller than 56 px (96 px on `view-nist`); circles were drawn under the header (lead US3 review). |

## Test obligations (SC-003)

Every row is at least one step of the browser suites (R11), on both viewports unless marked.

| Owner decision | Steps |
|----------------|-------|
| 1 No maintenance state | the page's own texts (header, legend, level line, panel chrome, hints; document-derived text excluded) contain none of `stale`, `acknowledg`, `escalat`, `plumb.lock`, `changed`; the data block has no such keys (all fixtures). |
| 2 Knowledge graph | canvas present; no list is the initial view; circles at load. |
| 3 Project-agnostic | same suites pass on invoicing (no config), view-nist (config) and generated corpora. |
| 4 Semantic zoom | group level at load; click circle → folder view (breadcrumb, rows, zoom button); zoom button → `level() ≥ 0.5`; hover dot → tooltip (laptop); click dot → document view (fields, text, links to/from with types, breadcrumb); link entry → flies and opens; crossfade picking at `a` just below/above 0.5. |
| 5 Grouping | view-nist: groups `QX`, `WK`; header counts; `(no …)` count on a fixture variant. |
| 6 Navigation | drag from empty space, from a circle and from a dot moves by the drag and opens nothing; wheel, buttons, pinch (phone: two-finger touch) zoom; fit restores `kFit`; Esc closes. |
| 7 Search | title, ID and path fragments; ↓/↑/Enter; Esc; tap on phone; excluded never found. |
| 8 Usability | panel scrollbar visible, hint shown then hidden at end, last element visible; wheel/swipe over the panel scrolls it and leaves `zoom()` and `translate()` unchanged; page never scrolls; new item at top; panel/sheet inside viewport; controls do not overlap. |
| 9 Look | the computed `background-color` of `body` is `#0d1017`; `document.fonts.check('16px "Source Serif 4"')` and Inter loaded from `data:`; no light-mode media rule. |
| Safety (US4) | hostile fixture: `window.__pwned` undefined after opening every document; no `img`, `a[href]`, `iframe`, `object` or `script` beyond the page's own two; hostile strings appear as text; CSP violation count 0. |
| Performance (US7) | 2,000 files: scripted pan/zoom across both levels; `frames()` bounds per SC-007. |
