# mentions-basic (003 T017)

The scanner cases of contracts/syntax.md "What a mention is", all in `procedures/one.md`; the
expected mentions are hand-written in `crates/plumb-core/tests/mentions.rs`.

- `rules/alpha.md`: `rule-alpha` with `#scope` and the nested `#limits`.
- `rules/beta.md`: `rule-beta`, `code: late fee` (a name).
- `rules/gamma.md`: `code: rule-beta` (a name equal to an ID) and the anchor `twice` declared
  twice (ambiguous).
- `rules/dup-1.md`, `rules/dup-2.md`: the ID `rule-dup` declared twice (ambiguous).
- `definitions/late-fee.md`, `definitions/schedule.md`: the terms `late fee` and
  `late fee schedule`.
- `procedures/one.md`: address mentions of files and sections, an unknown anchor, longer tokens,
  `_`/`-` boundaries, the excluded positions (frontmatter, code span, HTML comment, raw HTML
  tags, fenced and indented code, link destination, autolink, image), link text, a list item,
  a table row (cells never joined), emphasis, a non-ASCII line (columns in Unicode scalar
  values), self mentions, ambiguous ID and anchor, and the overlap order (address > name >
  term at equal start and length; a longer match wins).
