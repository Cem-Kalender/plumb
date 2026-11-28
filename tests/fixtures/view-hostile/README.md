# view-hostile fixture (spec 004, US4, task T011)

A small, valid corpus whose titles, field values, folder and file names, headings and bodies are
hostile: HTML, script breakouts, event handlers, `javascript:` links, autolinks and images, raw
HTML blocks, plumb markers, fenced and indented code, entities and quotes. The payload is always
`window.__pwned=1`. Used by T045 (core safety tests, `crates/plumb-core/tests/view.rs`) and T047
(browser suite `tests/browser/hostile.mjs`); SC-008, FR-032, FR-033, contracts/html.md "Safety".

`plumb validate` on this directory: no findings, exit 0. There is no `[view]` table (defaults:
`group_by = ["dir"]`, no exclusions, no hidden reference types).

## Names (committed, Windows-safe)

Committed folder and file names use only `&`, `'`, `#`, `%`, spaces and non-ASCII letters (all
NFC). No `<`, `>`, `"`, `:` or `\` is committed, because the CI matrix includes Windows. Path
names with `<`, `>` and `"` are created at test time in a temporary copy, on unix only (T045,
T047).

| Name | Where |
|------|-------|
| `Rules & 'Notes' #1 %ü` | folder (also the `dir` group name, and `doc_types.rule.dir`) |
| `Café & 'Plan' #2 %ß.md` | file in that folder |
| `Ünïcödé & 'Quote' #3 %.md` | file in `sources/` |

## Files

| Path | ID | Type |
|------|----|------|
| `Rules & 'Notes' #1 %ü/Café & 'Plan' #2 %ß.md` | `rule-script-breakout` | rule |
| `Rules & 'Notes' #1 %ü/script-tag.md` | `rule-script-tag` | rule |
| `sources/img.md` | `src-img` | source |
| `sources/svg.md` | `src-svg` | source |
| `sources/Ünïcödé & 'Quote' #3 %.md` | `src-entities` | source |

Schema (`plumb.toml`): doc types `rule` (fields `title` string, `owner` string, `status` enum
with values `active` and `R&D <b>beta</b> 'x' #1`) and `source` (`title` string, `owner` string,
`tags` string-list); reference types `requires` (hard) and `see-also` (soft).

## Hostile strings in titles and field values

Frontmatter values are YAML single-quoted (`''` is one `'`). The table gives the parsed value,
which is exactly what the page must display (verbatim, as text). Checked with
`plumb --format json graph`: every value below comes through unchanged.

| Parsed value (displayed verbatim) | File | Field |
|-----------------------------------|------|-------|
| `</script><script>window.__pwned=1</script>` | `Café & 'Plan' #2 %ß.md` | `title` (label) |
| `<img src=x onerror="window.__pwned=1">` | `Café & 'Plan' #2 %ß.md` | `owner` |
| `R&D <b>beta</b> 'x' #1` | `Café & 'Plan' #2 %ß.md` | `status` (enum) |
| `<script>window.__pwned=1</script>` | `script-tag.md` | `title` (label) |
| `"Bob" & 'Alice' <b>` | `script-tag.md` | `owner` |
| `<img src=x onerror="window.__pwned=1">` | `sources/img.md` | `title` (label) |
| `</script><script>window.__pwned=1</script>` | `sources/img.md` | `owner` |
| `<svg onload=window.__pwned=1>` and `&amp; &lt;` | `sources/img.md` | `tags` (list items) |
| `<svg onload=window.__pwned=1>` | `sources/svg.md` | `title` (label) |
| `Tom &amp; Jerry &lt;b&gt; "double" 'single'` | `Ünïcödé & 'Quote' #3 %.md` | `title` (label; entities are literal text, never decoded) |
| `Ünïcödé & 'Quote' #3 %` | `Ünïcödé & 'Quote' #3 %.md` | `owner` |

## Hostile strings in headings and bodies

Bodies are Markdown (CommonMark). Per FR-033 raw HTML (inline and blocks, including comments that
are not plumb markers) is shown as literal text; link text is shown without its destination,
images as their alternative text, so the `javascript:` destinations must NOT appear in the page.
Entities in Markdown text are decoded by CommonMark (in code they stay literal). The level-1
heading is not repeated under the title. "Displayed" is the text the panel must show.

`Rules & 'Notes' #1 %ü/Café & 'Plan' #2 %ß.md` (`rule-script-breakout`):

| Place | Source | Displayed |
|-------|--------|-----------|
| H1 (not repeated; same as title) | `</script><script>window.__pwned=1</script>` | (title) |
| paragraph, inline raw HTML and a link | `Paragraph with <script>window.__pwned=1</script> inline and [click](javascript:window.__pwned=1) as a link.` | `Paragraph with <script>window.__pwned=1</script> inline and click as a link.` |
| H2, inline raw HTML | `<img src=x onerror="window.__pwned=1">` | same |
| markers under the H2 | `<!-- plumb:anchor img-heading -->`, `<!-- plumb:requires src-entities -->` | removed |
| list item | `list item <svg onload=window.__pwned=1>` | same |
| list item, autolink | `autolink <javascript:window.__pwned=1>` | `autolink javascript:window.__pwned=1` (link text, no link) |
| list item, image | `image ![x](javascript:window.__pwned=1)` | `image x` |
| raw HTML block (type 6) | `<div onclick="window.__pwned=1"><b>raw div block</b></div>` | same |
| raw HTML block (type 1) | `<script>window.__pwned=1</script>` | same |
| fenced code (`html`), 3 lines | `<script>window.__pwned=1</script>` / `<img src=x onerror="window.__pwned=1">` / `<!-- plumb:requires src-svg -->` | same, as preformatted text (the marker inside the fence is content, not a marker: no reference) |

`Rules & 'Notes' #1 %ü/script-tag.md` (`rule-script-tag`):

| Place | Source | Displayed |
|-------|--------|-----------|
| H2 | `</script><script>window.__pwned=1</script>` | same |
| markers | `<!-- plumb:anchor breakout -->`, `<!-- plumb:requires src-img -->` | removed |
| paragraph, entities and quotes | `Entities in text: Tom &amp; Jerry &lt;b&gt; and "double" 'single' quotes.` | `Entities in text: Tom & Jerry <b> and "double" 'single' quotes.` |
| inline code | `` `<script>window.__pwned=1</script>` `` and `` `&amp; &lt;` `` | `<script>window.__pwned=1</script>` and `&amp; &lt;` (code) |
| HTML comment block (not a plumb marker) | `<!-- not a plumb marker <script>window.__pwned=1</script> -->` | removed (every HTML comment is removed, research R6) |
| ordered list item | `first <img src=x onerror="window.__pwned=1">` | same |
| ordered list item, link | `second [click](javascript:window.__pwned=1)` | `second click` |

`sources/img.md` (`src-img`):

| Place | Source | Displayed |
|-------|--------|-----------|
| H2, image | `![x](javascript:window.__pwned=1)` | `x` |
| markers | `<!-- plumb:anchor image-heading -->`, `<!-- plumb:see-also rule-script-breakout#img-heading -->` | removed |
| emphasis | `*Emphasis <script>window.__pwned=1</script>*` | `Emphasis <script>window.__pwned=1</script>` (em) |
| strong | `**strong <svg onload=window.__pwned=1>**` | `strong <svg onload=window.__pwned=1>` (strong) |
| indented code | `<script>window.__pwned=1</script> in an indented code block` | same, preformatted |

`sources/svg.md` (`src-svg`):

| Place | Source | Displayed |
|-------|--------|-----------|
| H2, link | `[click](javascript:window.__pwned=1)` | `click` |
| markers | `<!-- plumb:anchor click -->`, `<!-- plumb:requires src-entities -->` | removed |
| three lines of HTML (`<svg onload=…>` is not a valid tag in CommonMark, so this is a paragraph with soft breaks) | `<svg onload=window.__pwned=1>` / `<circle r="1"/>` / `</svg>` | each line literal |
| paragraph, autolink | `Autolink <javascript:window.__pwned=1> in a paragraph.` | `Autolink javascript:window.__pwned=1 in a paragraph.` |

`sources/Ünïcödé & 'Quote' #3 %.md` (`src-entities`):

| Place | Source | Displayed |
|-------|--------|-----------|
| H2, entities and quotes | `Tom &amp; Jerry &lt;b&gt; "double" 'single'` | `Tom & Jerry <b> "double" 'single'` |
| markers | `<!-- plumb:anchor entities -->`, `<!-- plumb:see-also rule-script-tag#breakout -->` | removed |
| paragraph, image and link | `Body text with an image ![x](javascript:window.__pwned=1) and a link [click](javascript:window.__pwned=1).` | `Body text with an image x and a link click.` |

Never in the data or the page: any `javascript:` link destination or image source as an
attribute, any of the 10 real plumb markers listed above (the one in the fenced code block is
content).

## Expected view data (`expected/view.json`)

`expected/view.json` follows the common view-expectation format: `groups` in group order (by
name, then key, byte order); `docs` in path order; `links` as `[source id, target id, type,
hard]` sorted by (source path, target path, type); `group_links` as `[[key, name], [key, name],
weight]` with the first group earlier in group order. No coordinates, fields or bodies. Every
value is derived by hand below.

Paths in byte order: `Rules…` (`R` 0x52) before `sources/…` (`s` 0x73); in the folder `Café…`
before `script-tag.md`; in `sources/` `img.md` < `svg.md` < `Ünïcödé…` (0xC3).

Declared references (from `plumb graph`, checked against the files):

| # | From | To | Type | Hard | Where |
|---|------|----|------|------|-------|
| 1 | rule-script-breakout | src-svg | requires | yes | frontmatter refs |
| 2 | rule-script-breakout | rule-script-tag | see-also | no | frontmatter refs |
| 3 | rule-script-breakout#img-heading | src-entities | requires | yes | marker |
| 4 | rule-script-tag | src-img | see-also | no | frontmatter refs |
| 5 | rule-script-tag#breakout | src-img | requires | yes | marker |
| 6 | src-entities#entities | rule-script-tag#breakout | see-also | no | marker |
| 7 | src-img#image-heading | rule-script-breakout#img-heading | see-also | no | marker |
| 8 | src-svg#click | src-entities | requires | yes | marker |

No reference is inside one document, so 8 links (4 and 5 are two links: different types).

| Document | Incoming from | Incoming |
|----------|---------------|----------|
| rule-script-breakout | src-img | 1 |
| rule-script-tag | rule-script-breakout, src-entities | 2 |
| src-img | rule-script-tag (two types, counts once) | 1 |
| src-svg | rule-script-breakout | 1 |
| src-entities | rule-script-breakout, src-svg | 2 |

| Group (key dir) | Members | Top |
|-----------------|---------|-----|
| `Rules & 'Notes' #1 %ü` | 2 | rule-script-tag (2) |
| `sources` | 3 | src-entities (2) |

Group links: links 1, 3, 4, 5, 6, 7 cross the two groups (6); link 2 lies inside the rules
folder and link 8 inside `sources/`, so they are not counted. Weight 6.
