# Canonicalization: what counts as a change

plumb decides whether a dependency changed by comparing **fingerprints** (spec FR-019–FR-020d,
research R3). A fingerprint is computed over a canonical rendering of the parsed markdown, never
over raw bytes. These rules are the only definition of a "formatting-only change": two versions
of a section or file have the same fingerprint if and only if their canonical renderings are
equal. Every rule has a fixture pair in `tests/fixtures/canon/<pair>/` (`before.md`,
`after.md`, `expected.json`), checked by `crates/plumb-core/tests/canon.rs`.

## How a fingerprint is computed

- The body is parsed with pulldown-cmark (tables enabled) into a stream of tokens:
  1. **Markers are removed.** Every `plumb:` marker (anchor and reference markers, in HTML blocks
     or inline) is dropped. Other HTML is content: it is kept, each line trimmed, blank lines
     dropped. A malformed `plumb:` comment is not a marker and stays (validation reports it).
  2. **Whitespace is normalized in text.** Adjacent text is joined, a soft line break becomes a
     space, every run of spaces, tabs and line breaks becomes one space, and text is trimmed at
     the start and end of each block (paragraph, heading, list item, table cell, …). Spaces next
     to emphasis or links are kept as one space, so `a *b*` and `a*b*` differ.
  3. **Tight and loose lists are the same.** A paragraph directly inside a list item is not a
     token (blank lines between items do not matter); two paragraphs in one item still differ
     from one.
  4. **Only semantic attributes are kept**: heading level, ordered/unordered list and the start
     number, link and image destination and title, code block info string (an indented code
     block has none), table column alignment.
  5. **Code is byte-exact.** Inline code and code block text keep every character.
  6. **Emphasis and list bullet characters are not recorded** (`*`/`_`, `**`/`__`, `-`/`*`/`+`):
     the parse does not carry them.
  7. **A hard line break is content** (two trailing spaces or a backslash before a line break).
  8. Each token is hashed as kind, length and bytes, so different streams cannot collide by
     concatenation. The hash is BLAKE3, truncated to 128 bits and written as 32 hex characters.
- **Section fingerprint**: the tokens inside the section's byte range — from its heading to the
  next heading of the same or a higher level — so it includes its subsections and its heading.
- **File fingerprint** (rule 9): the frontmatter as parsed data (keys sorted; `id` and `refs`
  removed; values as parsed scalars, so quoting style does not matter), followed by every body
  token. Frontmatter that does not parse is hashed as its raw text.
- **Line endings and byte order mark**: files are normalized before parsing (`\r\n` → `\n`, a
  leading UTF-8 BOM removed), so a CRLF checkout changes no fingerprint and touches no file.

## FR-020a — formatting (no change)

| Rule | Fixture pair (`tests/fixtures/canon/…`) | File fingerprint |
|------|------|------|
| blank lines | `a-blank-lines` | same |
| emphasis marker style | `a-emphasis-marker` | same |
| indentation | `a-indentation` — indented paragraph continuation line: no structural change | same |
| line endings | `a-line-endings` — after.md is derived in the test: CRLF line endings and a UTF-8 BOM | same |
| list marker style | `a-list-marker` | same |
| list marker style | `a-list-marker-plus` | same |
| whitespace inside markers | `a-marker-whitespace` | same |
| reflow in a list item | `a-reflow-list-item` | same |
| reflow | `a-reflow-paragraph` | same |
| whitespace in a table cell | `a-table-cell-spacing` — cells cannot wrap; padding and delimiter width are whitespace | same |
| rule 3 tight vs loose list | `a-tight-loose-list` | same |
| whitespace | `a-trailing-whitespace` — a single trailing space or tab is not a hard break | same |

The line-endings pair has no committed `after.md`: the test derives it from `before.md` (CRLF
line endings plus a BOM), so git's end-of-line handling cannot change it.

## FR-020b — content (a change)

| Rule | Fixture pair (`tests/fixtures/canon/…`) | File fingerprint |
|------|------|------|
| adding emphasis | `b-add-emphasis` | different |
| adding a list item | `b-add-list-item` | different |
| heading text | `b-heading-text` | different |
| link target | `b-link-target` | different |
| number | `b-number` | different |
| removing emphasis | `b-remove-emphasis` | different |
| removing a list item | `b-remove-list-item` | different |
| table cell | `b-table-cell` | different |
| text | `b-text` | different |

## FR-020c — derived rules

When in doubt, a change is content: a false "stale" is preferred over a missed one. Any
difference that remains in the parsed structure and is not listed under FR-020a or FR-020d is
content.

| Rule | Fixture pair (`tests/fixtures/canon/…`) | File fingerprint |
|------|------|------|
| whitespace in a code block is content | `c-code-block-whitespace` | different |
| rule 4 code block info string | `c-code-info-string` | different |
| frontmatter key order | `c-frontmatter-key-order` | same |
| frontmatter quoting style | `c-frontmatter-quoting` | same |
| frontmatter value change | `c-frontmatter-value` | different |
| rule 7 hard break is content | `c-hard-break` | different |
| rule 4 heading level | `c-heading-level` | different |
| rule 1 other HTML is content | `c-html` | different |
| whitespace in inline code is content | `c-inline-code-whitespace` | different |
| rule 4 ordered list start number | `c-ordered-start` | different |
| remaining structural difference | `c-structure-blockquote` | different |
| Section.fingerprint includes subsections | `c-subsection` | different |

## FR-020d — dependency metadata (never a change by itself)

Markers, the frontmatter `refs` map and the frontmatter `id` are not content. Adding, removing
or rewriting them never changes a fingerprint; a text change made at the same time still does.

| Rule | Fixture pair (`tests/fixtures/canon/…`) | File fingerprint |
|------|------|------|
| adding an anchor marker | `d-add-anchor` | same |
| adding a frontmatter reference | `d-add-frontmatter-ref` | same |
| adding a reference marker | `d-add-ref-marker` | same |
| the id field is excluded | `d-frontmatter-id` | same |
| marker change together with a text change | `d-marker-and-text` | different |
| removing an anchor marker | `d-remove-anchor` | same |
| removing a frontmatter reference | `d-remove-frontmatter-ref` | same |
| removing a reference marker | `d-remove-ref-marker` | same |
| rewriting an anchor marker | `d-rewrite-anchor` | same |
| rewriting a frontmatter reference | `d-rewrite-frontmatter-ref` | same |
| rewriting a reference marker | `d-rewrite-ref-marker` | same |

## Not fingerprints: the source hash

`plumb.lock` also records, per file, a source hash `src` over the normalized file content
*including* markers and frontmatter. It does not decide staleness; it decides which files are
"touched" since the last lock (FR-024), so a marker-only or `refs`-only edit counts as a touch
and its findings block `plumb lock`.
