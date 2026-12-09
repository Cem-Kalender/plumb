# ab012-titles

012 US2 (spec FR-010–FR-014, rows H1–H23): a heading title names its section only when no other
heading of the corpus has it; a name too common to review (D² > N) is reported in
`common_names` with the `quiet_names` setting that quiets it; `plumb anchor` reports the title's
name status in `title_name`. Synthetic content only. `names = ["code", { headings = true }]`
(heading entry `case` default `exact`); numbering `dec` (`B[1-9][0-9]*`, `forms = ["heading"]`,
register `reg-dec`). N = 9: `notes/a.md` … `notes/h.md` (`note-a` … `note-h`) and
`regs/decisions.md` (`reg-dec`). This README is excluded by `plumb.toml`. Every key citation
outside `reg-dec` is written in prose, never in a defining shape.

`expected/mentions.json`: the `result` of `plumb --format json mentions` on the base, written by
hand.

## Base

| Row | Where |
|-----|-------|
| H1 | `## Requirements` unanchored in `note-a` (a.md:15) and `note-b` (b.md:11); the text "Requirements" in `note-c` … `note-g` (line 8, `note-c` line 10). The row's tests anchor `note-a`'s. |
| H2 | `## Retention periods` anchored `retention-periods` in `note-a` (a.md:19), the only heading with that title; "Retention periods" at c.md:8:5 |
| H4 | `reg-dec`'s `## B1: Use one database` (decisions.md:8, a `heading`-form definition of `dec`, anchored `b1`) and `note-b`'s `## Use one database` (b.md:15, anchored); "Use one database" at c.md:12 (after the prose key `B1`, a key mention of `reg-dec#b1`) |
| H8 | `## Ferry` anchored `ferry` in `note-a` (a.md:24); `note-b` has `code: Ferry` |
| H10 | `## Layout` anchored `layout` in `note-a` (a.md:29); "Layout" open in `note-d` (twice, d.md:10:5 and 10:36), `note-e` (e.md:10:5), `note-g` (g.md:10:5), `note-h` (h.md:8:5): 4 documents, 5 mentions; `note-c` holds none |
| H12 | `note-f` has `code: Harbour`; "Harbour" open in `note-a` (a.md:8:5), `note-b` (b.md:9:5), `note-g` (g.md:12:5), `note-h` (h.md:10:5): 4 documents, 4 mentions |
| — | `## Scope` anchored `scope` in `note-a` only (a.md:10); "Scope" at h.md:12:5 (a name mention of `note-a#scope`, the witness of H3, H5–H7, H9) |

## Variants (built in memory by the tests; N stays 9)

| Row | Change |
|-----|--------|
| H1 | `plumb anchor note-a Requirements` |
| H3 | `## Scope` anchored `scope` added to `note-b` |
| H5 | `## SCOPE` added to `note-b`; heading entry `case = "ignore"`, and the default `exact` |
| H6 | `> ## Scope` (in a blockquote) added to `note-b` |
| H7 | `# Scope` (level 1) added to `note-b` |
| H9 | `misc/x.md` without frontmatter, holding `## Scope` (included by `[corpus]`; the CLI test writes it to disk, since the example schema excludes `drafts/**`) |
| H11 | `note-e` without "Layout" (3 documents) |
| H13 | `quiet_names = ["Layout"]` |
| H14 | `quiet_names = ["layout"]`, heading entry `case = "ignore"`, and the default `exact` |
| H17 | `quiet_names = ["Layuot", "Nope"]` |
| H19 | `note-a`'s `## Layout` without its anchor marker; `plumb anchor note-a Layout --dry-run` |
| H20 | one "Layout" added to `note-c` (5 documents) |
| H21 | heading entry `case = "ignore"`; `## Night fares` anchored in `note-a`, `## Fares` anchored in `note-b`, "Night fares" in `note-c`; `quiet_names = ["Night fares"]` |
| H22 | heading entry `case = "ignore"`; `code: Night fares` on `note-d` and `note-e`, `## Fares` anchored in `note-b`, "Night fares" in `note-c`; `quiet_names = ["Night fares"]` |
| H23 | H1 (anchored); H13 |
| H24 | heading entry `{ headings = true, case = "ignore", scope = [a, d, e, g, h] }`; `code: Layout` on `note-c`; "The Layout is tall." in `note-b`; `quiet_names = ["layout"]` |

H21 and H22 set the heading entry's `case = "ignore"` so that the shorter title `Fares` matches
the text "fares" inside "Night fares" (under `exact` it never would, and the rows would hold
trivially); H24 sets it so that the quiet entry `layout` quiets the folded title only, not the
exact `code` value `Layout`. H15, H16 and H18 are in `../ab012-titles-errors/`.
