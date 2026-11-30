# Contract: syntax additions (emphasis-line definitions, their entries, path resolution)

Covers spec FR-010–FR-015, FR-021. Delta to 006's
[syntax.md](../../006-corpus-onboarding/contracts/syntax.md).

## Emphasis-line definitions (form `emphasis-line`, opt-in)

A paragraph of a register defines a key of a numbering whose `forms` lists `emphasis-line` when:

1. it is top-level (not inside a blockquote, list item, footnote or definition list; 006
   container rule);
2. its first inline element, with no text before it (leading indentation of the paragraph
   aside), is emphasis (`*…*`, `_…_`) or strong emphasis (`**…**`, `__…__`), in any nesting;
3. the rendered text of that element (code spans and links inside it render as their text, as in
   006), trimmed, starts with a key token followed by a token boundary, and the key ends inside
   the element;
4. the section rule of [schema-toml.md](schema-toml.md) holds.

**Title-line layout (0.1.4 amendment, 2026-11-30).** Conditions 2 and 3 may instead hold on the
paragraph's second line: when the paragraph's first line starts with strong emphasis (a title:
its first inline element, with no text before it, is `**…**`/`__…__`, or emphasis whose content
starts with strong emphasis as in `***…***`; the title holds no line break; any text may follow
it on the first line) and the first soft or hard line break of the paragraph lies outside every
inline element, the first inline element of the second line is read by conditions 2 and 3 (no
text before it on that line). The first line ends at that break only when the paragraph's source
before it holds no line ending: any inline construct whose source spans a line ending (a code
span, inline HTML or an HTML comment, a link or image destination, title or reference label), in
the title or after it, puts the key on a later line, and the paragraph defines nothing by this
layout. The key must start on the second physical line: when the second line's emphasis opens
with a hard break or with content that renders as whitespace or nothing (`*\`, `*&#32;`,
`*&nbsp;`, an empty link whose destination spans a line ending) and the key follows on a later
line, the paragraph defines nothing by this layout. The first line is tried first; at most one definition per paragraph. A key at the start of a third or later
line, or on a second line after a first line that does not start with strong emphasis, is a
citation.

| Paragraph (register, numbering `rfc`, pattern `RFC-[1-9][0-9]*`) | Definition |
|------------------------------------------------------------------|------------|
| `*RFC-12 · accepted*` | yes, `RFC-12` |
| `**RFC-12** · accepted` | yes |
| `***RFC-12 · accepted***` | yes |
| `` *`RFC-12` · accepted* `` | yes |
| `*[RFC-12](#rfc-12) · accepted*` | yes (link text inside the emphasis) |
| `*RFC-12 · accepted*` + line break + decision text (one paragraph) | yes |
| `See *RFC-12*` | no (text before the emphasis) |
| `[*RFC-12*](#x)` | no (first element is a link) |
| `*Status: RFC-12*` | no (emphasis text does not start with a key) |
| `*RFC-12a*` | no (no token boundary after the match; `RFC-12a` is not a token of the pattern) |
| `*RFC*-12` | no (the key does not end inside the emphasis) |
| `> *RFC-12 · accepted*` | no (blockquote) |
| `- *RFC-12 · accepted*` | not an emphasis line; a `list-item` definition when `list-item` is in `forms` |
| `**Records are kept.**` + line break + `*RFC-12 · accepted*` | yes (0.1.4: title line, key on the second line) |
| `**Retention rules** (who may delete what)` + line break + `*RFC-12*` | yes (0.1.4: text may follow the title) |
| `***Title***` + line break + `**RFC-12**` | yes (0.1.4) |
| `**RFC-11** · title` + line break + `*RFC-12*` | yes, `RFC-11` only (the first line is tried first) |
| `**Title**` + line break + plain line + line break + `*RFC-12*` | no (third line) |
| `Plain first line.` + line break + `*RFC-12*` | no (first line is not a bold title) |
| `*Italic title*` + line break + `*RFC-12*` | no (the title must be strong emphasis) |
| `**Title**` + line break + `See *RFC-12*` | no (text before the emphasis on the second line) |
| `**Broken` + line break + `title**` + line break + `*RFC-12*` | no (the title holds a line break) |
| ``**Title** `a`` + line break + `` b` `` + line break + `*RFC-12*` | no (a multi-line code span on line 1: the key is on line 3) |
| `**Title** <span` + line break + `class="x">y</span>` + line break + `*RFC-12*` | no (multi-line inline HTML) |
| `**Title** <!-- a` + line break + `b -->` + line break + `*RFC-12*` | no (multi-line HTML comment) |
| `**Title** [x](` + line break + `/u)` + line break + `*RFC-12*` | no (link destination spans a line ending) |
| `**Title** [x](/u "a` + line break + `b")` + line break + `*RFC-12*` | no (link title spans a line ending) |
| `**Title [x](` + line break + `/u)**` + line break + `*RFC-12*` | no (inside the title) |
| `**Title** ![x](` + line break + `/u.png)` + line break + `*RFC-12*` | no (image destination) |
| `**Title** [x][` + line break + `r]` + line break + `*RFC-12*` (with `[r]: /u`) | no (reference label) |
| `**Title**` + line break + `*\` + line break + `RFC-12*` | no (the key starts on line 3, after a hard break inside the emphasis) |
| `**Title**` + line break + `*&#32;` + line break + `RFC-12*` | no (line 2's emphasis renders as a space before the key on line 3; also with `&nbsp;`, CRLF, or a two-space hard break) |
| `**Title**` + line break + `***\` + line break + `RFC-12***` | no (key on line 3) |
| `**Title**` + line break + `*[](` + line break + `/u)RFC-12*` | no (key on line 3 after an empty link) |
| `*\` + line break + `RFC-12 · x*` | yes (rule 1, unchanged from 0.1.3: the first line's emphasis is read as rendered text) |
| ``**Title `a`` + line break + `` b`** `` + line break + `*RFC-12*` | no (the title holds a line ending) |

The key's position (line, column, `Definition.at`) is the match. A key token at the start of an
emphasized paragraph that does not satisfy the rules is a citation.

## Emphasis-line entries (`entries = true`)

| Definition form | Entry text and fingerprint range |
|-----------------|----------------------------------|
| `emphasis-line` | from the defining paragraph's first byte (0.1.4: a title line belongs to the entry) to the start of the first of: the next heading (any level), the next block that is a counting definition of any numbering of which the document is a register (the start of that block, so never the next entry's title line), the end of the document |

Everything in between belongs to the entry: further paragraphs, tables whose rows define nothing,
lists, code blocks, thematic breaks, HTML blocks. The managed block is outside every range
(006/FR-002). 001 canonicalization applies (trailing blank lines do not change the fingerprint).
Address, graph node, lock line and snapshot line: as 006 (`<doc-id>@<key>`, kind `entry`, owner
the innermost section containing the defining paragraph, or the file).

Inline reference markers (an HTML comment inside a paragraph, table row or list item) anywhere in
the entry's range are the entry's markers:

```markdown
*RFC-12 · accepted* <!-- plumb:requires policy-retention#scope -->
Invoices are kept for seven years.
```

`plumb link billing-decisions@RFC-12 requires <target>` writes the marker at the end of the
defining paragraph's first line, after one space (0.1.4: for the title-line layout, at the end of
the second line, the line holding the key; a backslash hard break ending that line is kept as
for the first line). A marker on a line of its own (an HTML block)
inside the entry stays `marker.misplaced`, as in 006.

## Path resolution (replaces 006 "Path mentions" resolution steps)

A candidate path `c` written in the file at corpus path `F` (directory `D`) resolves:

| Step | Base | Applies when |
|------|------|--------------|
| — | corpus root only | `c` starts with `/` |
| 1 | `D` | always |
| 2 | `R`, the declared path root with the longest `dir` such that `D == R` or `D` starts with `R + "/"` | such a root exists and `R != D` |
| 3 | corpus root | always |

The first step that yields a corpus file wins. `.` and `..` are normalized lexically from the
base; a result that leaves the corpus root resolves to nothing in that step (it may leave `R`).
Byte-exact matching, no percent-decoding and the no-mention cases are 006's.

Example, with root `services/billing` and corpus files `docs/decisions.md`,
`docs/policies.md`, `services/billing/docs/decisions.md`:

| Written in `services/billing/docs/guide/invoicing.md` | Resolves to |
|-------------------------------------------------------|-------------|
| `` `docs/decisions.md` `` | `services/billing/docs/decisions.md` (step 2) |
| `` `../decisions.md` `` | `services/billing/docs/decisions.md` (step 1) |
| `` `docs/policies.md` `` | `docs/policies.md` (step 3) |
| `` `/docs/decisions.md` `` | `docs/decisions.md` (corpus root only) |
| `` `../../../../docs/decisions.md` `` | `docs/decisions.md` (step 1: `D` four levels up is the corpus root) |
