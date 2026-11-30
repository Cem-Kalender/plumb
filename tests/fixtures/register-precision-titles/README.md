# Register precision: title lines (0.1.4)

Synthetic corpus for the 0.1.4 amendment of spec 007 FR-010 (b) and FR-012: `emphasis-line`
definitions whose emphasized key line sits under a bold title line in the same paragraph. Every
name and sentence is invented. `README.md`, `variants/` and `expected/` are not corpus files.
Tests copy the corpus to a temporary directory and put the chosen schema in place as
`plumb.toml`.

## Schemas

| File | `rfc` (`RFC-[1-9][0-9]*`, register `decisions-log`) |
|------|------|
| `plumb.toml` | `forms = ["emphasis-line"]`, `entries = true` |
| `variants/none.toml` | `entries = true`, default forms (nothing in the register defines) |

## Planted items

`docs/decisions.md` (ID `decisions-log`, type `register`), section `## Log` (anchor `log`):

| Key | Paragraph lines | Key line | Layout | Definition |
|-----|-----------------|----------|--------|------------|
| `RFC-1` | 11–12 | 12 | bold-only title line, then `*RFC-1 · …*`; body in a second paragraph (14) | yes |
| `RFC-2` | 16–18 | 17 | bold title followed by plain text on the same line; key line ends in a backslash hard break | yes |
| `RFC-3` | 20–22 | 21 | bold title ending in a two-space hard break; `_…_` key line | yes |
| `RFC-4` | 24–25 | 25 | `***…***` title; `**RFC-4** · accepted`; body in a second paragraph (27) | yes |
| `RFC-5` | 29–31 | 31 | bold title, plain second line, key on the third line | no (citation) |
| `RFC-6` | 33–34 | 34 | plain first line, key on the second line | no (citation) |
| `RFC-7` | 36–37 | 36 | no title: key on the first line (0.1.3 layout) | yes |
| `RFC-8` | 39–41 | 40 | bold title with trailing text; key in a code span inside the emphasis | yes |

`RFC-1` and `RFC-2` are consecutive decisions: `RFC-1`'s entry ends at the start of `RFC-2`'s
paragraph (line 16), so it does not hold `RFC-2`'s title line. `RFC-4`'s entry holds the
paragraphs of `RFC-5` and `RFC-6` (they define nothing) and ends at `RFC-7`'s paragraph.

`docs/guide.md` (ID `doc-guide`) cites `RFC-1` … `RFC-8` on lines 8–10.

## Truth set (`expected/`)

Hand-written from the rules of the amended contract (contracts/syntax.md), not produced by plumb.
Items carry `variants` (`none`, `plumb`). Columns are 1-based in Unicode scalar values.

| File | Content |
|------|---------|
| `undefined.json` | every undefined `rfc` citation: with `none.toml` the 7 register keys outside code spans (source `decisions-log#log`; `RFC-8` on line 40 is in a code span, which citations never come from) and the 8 guide citations; with `plumb.toml` `RFC-5` and `RFC-6` in the register (source the entry `decisions-log@RFC-4` that contains them) and in the guide |
| `key-mentions.json` | the 6 guide citations of defined keys (`plumb`), each targeting its entry |
| `entries.json` | the 6 entries with `plumb.toml`: address, path, `first_line` (the paragraph's first line, the title line when there is one), `line` (the key line), `last_line` (the last non-blank line of the entry's range), parent |
