# Unlinked mentions

plumb's results (impact, requirements, stale, check) follow **declared** references only. Text
that names another item without declaring a reference is invisible to them. `plumb mentions`
finds such text — exact names only, never guesses — and tells you how to resolve each one.
Mentions are **advisory**: they never fail `validate`, `check`, `lock` or CI, never block the
stop hook, and never change a finding, an exit code, a graph edge, a dependent or a staleness
result.

Specification: `specs/003-agent-knowledge-access/` (spec.md FR-001–FR-013,
contracts/syntax.md, contracts/cli.md); path mentions: `specs/006-corpus-onboarding/` (spec.md
FR-010–FR-014, contracts/syntax.md "Path mentions").

## What counts as a mention

| Kind | Matches | Case | Boundary |
|------|---------|------|----------|
| address | an unambiguous document ID, or `<id>#<anchor>` of an unambiguous section (a `#anchor` that is no section of that document falls back to the ID) | exact | the characters around it are not ASCII letters, digits, `-` or `_` |
| name | a value of a field listed in `[mentions] names` (each item of a list field), carried by exactly one document | exact | as for addresses, at each end of the value whose character there is a letter, digit, `-` or `_` (a value such as `§ 4` or `(A)` is its own boundary at its non-letter end) |
| term | a term declared in exactly one file (the `[terms]` field), only with `[mentions] terms` | case-insensitive; any whitespace run counts as one space | the characters around it are not Unicode letters or digits |
| path | an inline code span holding only a path, or a link or image destination, that resolves to a corpus file (see [Paths](#paths)) | exact, byte for byte | the whole code span or destination |

Scanned for addresses, names and terms: body text, headings, list items, table cells (each cell
on its own), link text, and the text between inline HTML tags. Not scanned: frontmatter, code
spans, fenced and indented code, HTML comments (all plumb markers), the HTML tags themselves,
link and image destinations, image text, autolinks. Text split by emphasis (`**late** fee`) is
joined. Code spans and link and image destinations are read for paths only, so a path mention
never overlaps another mention; a link such as `[rule-x](rules/x.md)` gives an address mention
(its text) and a path mention (its destination), and one declared reference links both.

Matches never overlap: the earliest-starting match wins, then the longest; at equal start and
length an address wins over a name and a name over a term. Not a mention: the item's own file
or one of its sections, and the document's own names and terms. An ID or anchor declared twice,
and a name carried by two documents, are never matched (ambiguous names are listed).

The **mentioning item** is the innermost anchored section containing the text, or the file.
The **mentioned item** is the section or file the address names, the document carrying the
name, the file declaring the term, or the file (or section) the path names.

## Paths

A path mention is read from exactly two places:

- an **inline code span** whose whole content (spaces around it removed) is a path, as
  instruction files usually write them: `` `docs/decisions.md` ``; its position is the start of
  the content;
- the **destination of a markdown link or image**, inline (`[the register](../docs/decisions.md)`,
  position: the start of the destination) or reference-style (`[the register][reg]` with
  `[reg]: ../docs/decisions.md`, position: the link; a definition no link uses gives nothing).

A path is `/`-separated segments ending in a file name with a `.` (`docs/decisions.md`,
`../rules/x.md`, `/rules/x.md`); a link destination may add `#<fragment>`. Not a path: anything
with a URL scheme or a `:` (`https://…`, `docs/x.md:12`), a query `?`, whitespace (a sentence in a
code span), glob characters (`*`, `?`, `[`, `]`), a trailing `/`, or a backslash. Destinations are
taken as written: `my%20file.md` is not decoded, so it names only a file literally called
`my%20file.md`. (A link destination is read as Markdown reads it: backslash escapes and
entities such as `&amp;` are decoded first; percent-encoding never is.) A last segment of `.` or
`..` (`docs/x.md/.`) is not a file name and not a path.

Resolution: relative to the mentioning file's directory first (as markdown renderers do), then
relative to the corpus root (as instruction files usually write paths); a leading `/` means the
corpus root only. `.` and `..` are normalized; a path that leaves the corpus root names nothing.
Matching is byte-exact, also on case-insensitive file systems (`Docs/X.md` does not name
`docs/x.md`). A path that names no file, an excluded or non-corpus file, or a file without a
usable, unambiguous ID is no mention and no finding. A fragment equal to an anchor of that file
names that section; any other fragment (a heading slug) is ignored and the file is meant.

`text` is the path as written (for a link, without its `#fragment`). Not sources: fenced and
indented code blocks, autolinks, raw HTML, HTML comments, frontmatter, and plumb's managed block
in instruction files. A `plumb:` comment inside a code span is code, never a marker. The file's
own path is a self mention and not reported. A markdown link still never declares a reference:
path mentions are advisory like every mention.

## Linked, marked, unlinked

A mention of item T in mentioning item N is

1. **linked** when N, a section enclosing N, or N's file declares a reference of any type (hard
   or soft, frontmatter or marker) to T, to a node enclosing T, or to a node inside T;
2. else **marked** when a mention marker naming T or a node enclosing T applies to it;
3. else **unlinked**.

Only unlinked mentions are reported by default.

## Resolving a mention

Each unlinked mention comes with both resolutions:

- **Declare the reference** when the text depends on or refers to the named item:
  `plumb link <source> <type> <target>`. Whether the reference is hard (changes to the target
  must be reviewed) or soft is your decision; the suggested type comes from `[mentions]`, else
  the command shows a placeholder naming the schema's hard and soft types.
- **Mark it as a plain mention** when it is not a dependency, with a mention marker:

  ```markdown
  The weekly report lists proc-archiving<!-- plumb:mention proc-archiving --> runs as well.
  ```

  Inline (inside a paragraph, heading, list item or table row) the marker covers the mentions
  in that block. As a line of a heading's marker block it covers the section and its
  subsections; a marker block with only mention lines needs no anchor marker:

  ```markdown
  ## Step 3 — Escalation
  <!-- plumb:anchor step-3 -->
  <!-- plumb:mention rule-reminders -->
  ```

  A mention marker is not a reference: no edge, no constraint count. A marker that names an
  unknown or ambiguous item, covers no mention, or covers only linked mentions is **unused**
  (`plumb mentions --all` lists it; never a finding). Elsewhere (a standalone comment outside a
  marker block, under a level-1 heading) it is `marker.misplaced` / `marker.level1`; one that
  does not parse is `marker.malformed`. `plumb rename-id` rewrites mention markers like
  reference markers.

There is no other way to dismiss a mention: no ignore list, no configuration.

## `[mentions]` in `plumb.toml`

```toml
[mentions]
addresses = "see-also"     # suggested type for address and name mentions (optional)
terms = "uses-term"        # enables term mentions; suggested type (optional; needs [terms])
names = ["code"]           # frontmatter fields whose values name their document (optional)
```

Without the table only address mentions are reported, with no suggested type. An unknown
reference type or field, `terms` without `[terms]`, a duplicate or the terms field in `names`,
or an unknown key is a schema error (exit 3).

## Where mentions are shown

| Where | What |
|-------|------|
| `plumb mentions [<target>…] [--touched] [--all]` | Unlinked mentions of the corpus, of mentioning items in the given files, IDs or sections (subsections included), or in files changed since the lock; with `--all` also linked and marked ones and unused markers. Counts per status, ambiguous names. Exit 0; 1 for a refused target. |
| Post-edit hook | After the dependents and requirements: the unlinked mentions in the edited file and the unlinked mentions, in other documents, of its changed items. Cut first under the output cap. |
| `plumb impact` | `mentions`: unlinked mentions, in other documents, of the queried items and of every listed dependent (a what-if question about a regulation reaches the rule text that names its dependent). |
| `plumb requirements` | `mentions`: unlinked mentions in the queried item's own text. |
| `plumb status` | `Unlinked mentions: <t> in touched files, <c> in the corpus`; the next step `link-mentions` only when nothing else is open, a lock exists and a touched file has an unlinked mention (before `plumb lock`); without a lock only the counts. |
| MCP | the `mentions` tool; `mentions` in the `impact`, `requirements` and `status` results. |
