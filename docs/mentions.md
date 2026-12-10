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
| key | a citation of a key that a register of a numbering defines (see [Numberings](#numberings)) | the numbering's `case` (ASCII only) | as for addresses |

Scanned for addresses, names and terms: body text, headings, list items, table cells (each cell
on its own), link text, and the text between inline HTML tags. Not scanned: frontmatter, code
spans, fenced and indented code, HTML comments (all plumb markers), the HTML tags themselves,
link and image destinations, image text, autolinks. Text split by emphasis (`**late** fee`) is
joined. Code spans and link and image destinations are read for paths only (with `[mentions]
code_spans = true` a code span is also read as a whole, see [Section titles and code
spans](#section-titles-and-code-spans)), so a path mention never overlaps another mention; a link such as `[rule-x](rules/x.md)` gives an address mention
(its text) and a path mention (its destination), and one declared reference links both.

Matches never overlap: the earliest-starting match wins, then the longest; at equal start and
length an address wins over a key, a key over a name and a name over a term. Not a mention: the item's own file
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
code span), glob characters (`*`, `?`, `[`, `]`), a trailing `/`, or a backslash; this grammar
is checked on the path as written. (A link destination is read as Markdown reads it: backslash
escapes and entities such as `&amp;` are decoded first.) A last segment of `.` or `..`
(`docs/x.md/.`) is not a file name and not a path.

Which file a path names is decided by [Path resolution](#path-resolution) below. Matching is
byte-exact, also on case-insensitive file systems (`Docs/X.md` does not name `docs/x.md`). A path
that names an excluded or non-corpus file, or only a file without a usable, unambiguous ID, is no
mention; a path that names no file at all is listed as an unresolved path (see
[Missing files](#missing-files)). A fragment equal to an anchor of that file names that section; any
other fragment (a heading slug) is ignored and the file is meant.

`text` is the path as written (for a link, without its `#fragment`, not decoded). Not sources:
fenced and indented code blocks, autolinks, raw HTML, HTML comments, frontmatter, and plumb's
managed block in instruction files. A `plumb:` comment inside a code span is code, never a marker.
A markdown link still never declares a reference: path mentions are advisory like every mention.

### Path resolution

A path is read by its own syntax, the same way in a code span and in a link or image destination
(0.1.7, spec 008 US1). Each segment is first percent-decoded (`%` and two hex digits become that
byte, any other `%` stays: `my%20notes.md` names `my notes.md`); a segment that decodes to
invalid UTF-8 or contains `/`, or a decoded last segment `.` or `..`, makes the path name nothing.
The path then has **readings**, one per base, nearest first:

| The decoded path | Readings, nearest first |
|------------------|-------------------------|
| starts with `/` | the corpus root only |
| first segment `.` or `..` (`./x.md`, `../x.md`) | the mentioning file's directory only |
| anything else | the file's directory, then every declared [path root](#path-roots-sub-projects) containing the file, longest first, then the corpus root |

`.` and `..` are normalized from each base; a reading that leaves the corpus root names nothing.
Two readings with the same path are one. The **candidates** are the corpus files with a usable,
unambiguous ID that the readings name, each at its nearest reading's rank. Then:

1. An **occurrence marker** selects: a mention marker inline in the path's own block (the same
   paragraph, heading, list item or table row) that names the target of a candidate or of a
   **suffix match** (the file, or its section for a destination with a fragment) or a node
   enclosing it selects that file, whatever its rank. A suffix match (0.1.10, spec 012 US4) is a
   corpus file with a usable, unambiguous ID whose path ends with the written path's components,
   as the hint below compares them: `` `runbook.md` `` with `<!-- plumb:mention dep-runbook -->`
   names `deploy/runbook.md` even when no reading reaches it, and so resolves a path that would
   otherwise be unresolved. The mention is then marked (or linked, when a reference also covers
   it), and the marker counts as used, also when it selects the mentioning file itself (a self
   mention). A marker naming a suffix match that is no candidate selects only when no marker of
   the block names a candidate. Markers in one block that select different files select none. A
   marker naming a node inside the file (`dep-readme#steps` for `README.md`) selects nothing.
   Declared references never select.
2. Otherwise the **nearest-ranked candidate** wins.
3. **Self tie**: when that nearest candidate is the mentioning file and a farther reading names
   another candidate, the path is an **ambiguous path**: not a mention, not dropped, listed in
   `ambiguous_paths` of `plumb mentions` (every listing mode, never as `--review` lines) with its
   candidates (each with a `link_command`, `null` for the mentioning file), counted in `plumb
   status` (`Paths: … ambiguous …`, never the next step) and shown by the post-edit hook for the
   edited file. A mentioning file that is the only candidate, or that a marker selects, is a self
   mention and not reported.

Examples, with path roots `services` and `services/billing`, written in
`services/billing/docs/guide/invoicing.md` unless stated:

| Written | Names |
|---------|-------|
| `` `docs/decisions.md` `` or `[log](docs/decisions.md)` | `services/billing/docs/decisions.md` (nearest), though the root has `docs/decisions.md` too |
| the same with `<!-- plumb:mention decisions-log -->` (the root file's ID) in the same list item | the root `docs/decisions.md`, marked |
| `` `/docs/decisions.md` `` | the root `docs/decisions.md` |
| `` `../decisions.md` `` | `services/billing/docs/decisions.md` (the file's directory only) |
| `` `docs/shared.md` ``, which exists in `services/docs/` and at the root | `services/docs/shared.md` (the outer root) |
| `` `my%20notes.md` `` | `services/billing/docs/guide/my notes.md` |
| `` `CLAUDE.md` `` in `services/billing/CLAUDE.md`, the root has `CLAUDE.md` too | an ambiguous path (a remark such as "(repo root)" after it changes nothing) |
| `` `./CLAUDE.md` `` there | a self mention |
| `` `/CLAUDE.md` `` there | the root `CLAUDE.md` |
| `` `CLAUDE.md` `` in the root `CLAUDE.md` | a self mention |

To resolve an ambiguous path, write it from the corpus root with `/`, relative to the file with
`./`, or put a mention marker naming the meant document in the same block.

**Other candidates** (0.1.10, spec 012 US4). The ranking above is unchanged, so no path that names
a file changes its target; but when the nearest reading wins (no marker selected) and other
readings name other candidates, the mention lists them in `other_candidates`, one
`{ path, address }` each, sorted by path, the mentioning file included (omitted when there are
none: always for a marker-selected or self mention and for an ambiguous path). The `--review` line
of the mention's key carries the union over its locations, and the text output and the post-edit
hook print one line per other candidate under the mention:

```text
svc/guide.md:8:14  svc-guide names agent-svc (path), no declared reference
  another reading names CLAUDE.md (agent-root); if that file is meant: <!-- plumb:mention agent-root -->
```

The list is advisory: it never changes a status, a count, a finding (only the self tie is
`path.ambiguous` under strict paths), `--apply` or `lock`. Read it before accepting a path
mention; if the other file is meant, write `/CLAUDE.md` (the corpus root) or `./…` (this file's
directory), or put the printed marker in the same block.

**Markers in table rows** (0.1.10). A plumb comment after a table row's last cell, on the row's own
line (`` | `README.md` | deploy notes | <!-- plumb:mention dep-readme --> ``), belongs to that row
as if written at the end of its last cell: a mention marker is an inline marker of the row, a
reference marker is the row's (an entry's reference in an entry row, else `marker.misplaced`).
Before 0.1.10 such comments were dropped silently.

**A marker that names no candidate** (0.1.10). An inline mention marker in a block with a path,
that covers no mention and names a file that is no candidate and no suffix match of any path in
that block, is an unused marker with reason `not-a-candidate`, with `paths` (each path of the
block: `text` and its candidates' paths). Unlike other unused markers it is listed in every
listing mode of `plumb mentions` (not only `--all`) and by the post-edit hook for the edited file,
with the line
`Marker <!-- plumb:mention note-ferry --> at docs/ops.md:10 names no file its paths can name (`README.md`: README.md); name one, or write the path from the corpus root (/…) or this file's directory (./…).`
It stays advisory: never a finding, never a reason for `lock` to refuse.

### Missing files

A path whose readings name no candidate is an **unresolved path** (0.1.7, spec 008 US2) when no
reading names a corpus file at all (with or without an ID) and every reading lies in the
**corpus domain**: inside the corpus root, matched by `[corpus] include` and by no `exclude`
(the paths discovery would load if a file existed there). Otherwise it is silent: plumb never
reports a path to an excluded or non-corpus file, or one leaving the corpus root, since it
cannot know whether that file exists. A path that names nothing by the decoding rule above is
silent too, only a marker selecting a suffix match (above) makes a path resolve, and a file
without a usable ID reports nothing. With `[mentions] code_spans = true`, a code span matched as a whole as an address, key,
name or term (see [Code spans](#section-titles-and-code-spans)) is that mention and never an
unresolved path.

| Written (in `docs/missing.md`, `include = ["**/*.md"]`, `README.md` excluded) | Outcome |
|------|---------|
| `` `docs/retired.md` ``, no such file under any reading | unresolved |
| `` `Docs/Decisions.md` `` (the corpus has `docs/decisions.md`) | unresolved, hint `docs/decisions.md` |
| `` `100%25.md` `` | unresolved (decoded `100%.md`) |
| `` `./docs/policies.md` ``, only the root has it | unresolved (`./` reads the file's directory only) |
| `` `README.md` ``, `` `src/main.rs` ``, `` `../../../x.md` `` | nothing (excluded, not `*.md`, outside the root) |
| a path naming only a corpus file without an ID | nothing (the file exists) |
| `` `invoicing.md` ``; one corpus file ends with it, `services/billing/docs/guide/invoicing.md` | unresolved, hint `services/billing/docs/guide/invoicing.md` (the one suffix match) |
| `` `Eis.md` ``; two corpus files end with it, `a/Eis.md` and `b/Eis.md` | unresolved, `matches` both; hint `a/Eis.md` (the closest by edit distance) |

`plumb mentions` lists them in `unresolved_paths` (open ones; `--all` adds dismissed ones),
sorted by path, line and column, each with its mentioning item, `text` (the path as written),
`status`, an advisory `hint`, advisory `matches` (below) and the `notlink_command`;
`counts.unresolved_paths` (open) and `counts.unresolved_dismissed`. Narrowing applies by
mentioning item; `impact` and `requirements` never list them. Text:
`Unresolved path <path>:<line>:<column> <text> (<source>); closest: <hint>`, followed by
`  matches: <path>, <path>[, <path>]` when the path has matches. `plumb status` counts them in
`mentions.unresolved_paths` and its `Paths:` line (never the next step), and the post-edit hook
lists those of the edited file (the `matches:` line before the entry's `or not a link:` line).

**Hint and matches** (0.1.9, spec 011 US2). A path often names the end of a corpus file: a bare
file name or a partial path. The written path is decoded (percent-escapes, as above) and
normalised lexically as a reading is: the leading `/` and `.` components are dropped, an inner
`..` removes the component before it, and a `..` with nothing before it is dropped (the written
path alone has no base to leave). Its components are then compared, whole and case-sensitive,
with the trailing components of every corpus file other than the mentioning file:

- exactly one such file: it is the `hint`;
- otherwise (none, 2 or 3, more than 3): the `hint` is the closest corpus path to the decoded
  path by edit distance (at most 2 edits and at most a third of its length; ties in byte order),
  which may be the mentioning file, or `null`;
- 2 or 3 such files: they are also listed in `matches`, sorted by path (omitted otherwise, also
  with more than 3), in addition to the `hint`.

So `concepts/Eis.md` matches `docs/concepts/Eis.md`, but `cepts/Eis.md` does not (components,
not characters), nor does `eis.md` match `docs/Eis.md` (case). Both are advisory: they never
resolve the path and never change a status, a count, which findings exist or an exit code.

Fix one by correcting the path (or creating the file). When the path is meant as written (an
example, a file outside the knowledge base), record it as not a link:
`plumb notlink <from> path: --text <path as written> --reason <why>`; one record dismisses every
occurrence with that key. `--review` writes one line per open key (`"kind": "unresolved"`, `to`
is `path:`), which can only be rejected (an accept is `review.accept-unresolved`).

**Strict paths.** With `[mentions] unresolved_paths = "finding"` every unresolved path is the
validation error `path.unresolved` and every ambiguous path (self tie) the error `path.ambiguous`,
at the occurrence with the path as written as value; `plumb lock` refuses them. The
`path.unresolved` finding's `suggestion` is always the path's `hint` (above); its `matches` never
enter the finding. Such paths cannot be recorded as not a link: `plumb notlink … path:` is refused
with `notlink.strict-paths`, `--review` writes no line for them and `--apply` refuses one with
`review.strict-paths`; `notlink_command` is `null`, and an existing record is unused (validation
never reads `plumb.notlinks`). The guide then has a `## File paths` section, and the closing line of
`plumb mentions` names these paths as the exception to "Mentions are advisory". The default is
`"advisory"`.

### Path roots (sub-projects)

A repository that holds a sub-project often writes paths relative to the sub-project's own
directory: in `services/billing/docs/guide/invoicing.md`, `` `docs/decisions.md` `` means
`services/billing/docs/decisions.md`, not the corpus root's `docs/decisions.md`. Declare such a
directory as a path root:

```toml
[mentions]
path_roots = [
  { dir = "services/billing", description = "Billing service sub-project; its instruction file and docs write paths relative to services/billing." },
]
```

- `dir`: a directory relative to the corpus root, `/`-separated segments (not empty, `.` or
  `..`; no whitespace, `\`, `*`, `?`, `[`, `]`, `:` or `#`; no leading or trailing `/`); the same
  `dir` twice is a schema error. `description` is required.
- A root contains a file when the file's directory is the root's `dir` or below it (whole
  segments: `services/billingx/` is not below `services/billing`). Every containing root is a
  reading, longest first: with nested roots (`services` and `services/billing`) a file below
  `services/billing/` reads the billing root, then `services`. A root equal to the file's
  directory is the same reading as the directory's.
- Matching is byte-exact, as for every path.
- A root that contains no corpus file is the finding `path-root.unknown` (error, at
  `plumb.toml` line 1, value the `dir`, with the closest directory that contains corpus files
  as a hint), so a misspelled root fails `validate` and `plumb lock` refuses instead of silently
  resolving nothing differently.
- plumb never detects sub-projects itself: only the roots written in `path_roots` count, not
  instruction files, build files or the repository layout.
- Path roots decide which document a path mention names and whether a path is ambiguous (a
  self tie, above); like every path mention the result is advisory. The guide gets a "Paths in
  sub-projects" section listing the roots.

## Linked, marked, unlinked

A mention of item T in mentioning item N is

1. **linked** when N, a section enclosing N, or N's file declares a reference of any type (hard
   or soft, frontmatter or marker) to T, to a node enclosing T, or to a node inside T;
2. else **marked** when a mention marker naming T or a node enclosing T applies to it;
3. else **dismissed** when `plumb.notlinks` has a record with its key (below);
4. else **unlinked**.

Only unlinked mentions are reported by default; `--all` also lists linked, marked and dismissed
ones.

## Resolving a mention

Each unlinked mention comes with three resolutions:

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

- **Record that it is not a link** (006), without editing the text:
  `plumb notlink <source> <target> --text <text> --reason <why>` (the mention's
  `notlink_command`, with the reason to fill in). See "Not a link" below.

**A mention in a generated file** (0.1.10; a file matched by `[corpus] generated`) has
`generated: true` in `plumb mentions` and in its `--review` line, and its text line ends with
` (generated file: record it as not a link or declare the reference in its source)`. plumb never
writes into such a file: `plumb link` refuses with `generated.file`, `--apply` refuses the line
(`review.link-refused` with rule `generated.file`), and a mention marker there is the finding
`generated.marker`. So such a mention offers neither: it has no `link_command` and no `marker`
(no `link:` or `or mark as a plain mention:` line, none in the post-edit hook, and no "if that
file is meant" line for its other candidates), and its review line has `suggested_type: null`;
only `notlink_command` remains. Record it as not a link (`plumb.notlinks` is no generated file), or declare
the reference in the source the file is generated from. Mentions *of* a generated document
from other files are resolved as usual.

## Not a link (`plumb.notlinks`)

`plumb.notlinks`, at the corpus root next to `plumb.acks`, holds reviewed "not a link" decisions,
one JSON line per record after a header line, sorted by key and deduplicated:

```jsonl
{"plumb_notlinks":1}
{"from":"policies-retention#scope","to":"def-glossary","text":"Glossary","reason":"the word, not the document"}
```

The key is (`from`, `to`, `text`): the mentioning item, the mentioned item and the mention's
text exactly as `plumb mentions` shows it (for a path mention the path as written). For an
undefined citation `to` is `<numbering>:<key>`, for an unresolved path `path:` (0.1.7; 0.1.6
reports such a record as malformed).

A record **applies by containment** (0.1.10): it applies to every occurrence with its `text`
whose mentioning item `from` contains (`from` itself, or a section or entry inside it) and whose
mentioned item `to` contains (for an undefined citation or an unresolved path, `to` must be equal).
So a decision survives every new anchor: after `plumb anchor` (or an anchor written by hand,
`rename-id` of a section, a merge) the occurrence now in a section of `from`, or now naming a
section or entry of `to`, is still covered; a section does not contain its sibling. An
occurrence a record applies to, neither linked nor marked, is **dismissed**: not listed without
`--all`, not shown by the hooks, `impact`, `requirements` or MCP, and not counted as unlinked by
`status`. A record is **used** when it dismisses at least one current occurrence (two records
applying to one occurrence are both used); otherwise it is **unused** (the text was removed, or a
reference or mention marker now covers it): `plumb mentions --all` lists it in
`unused_notlinks`, and `plumb notlink --prune` removes exactly the unused records. Two
occurrences are never dismissed, so a record applying only to them is unused: an undefined
citation of a numbering with `undefined = "finding"` and a path under `unresolved_paths =
"finding"`.

`plumb notlink <from> <to> --text <x>` considers the occurrences with text `x` the record would
apply to: it writes the record when one of them is unlinked, and otherwise refuses with
`notlink.already-dismissed` (one is dismissed), `notlink.not-unlinked` (all are linked or marked)
or `notlink.no-mention` (there are none). So `from` may be a document whose sections hold the
occurrences. `--review` lines and `--apply` keep exact keys.

**Upgrade effect** (0.1.10): a record written by 0.1.9 keyed on a document now also dismisses the
occurrences with its text in that document's anchored sections, and one whose `to` is a document
those naming its sections and entries. Such occurrences leave the unlinked lists; nothing else
changes.

**Anchoring reports the change.** `plumb anchor` (and `--dry-run`, which writes nothing) returns
`mention_changes`: every element of `plumb mentions --all` the anchor adds, removes or changes
(`common_terms` and `common_names` excepted), with `counts`; a change whose only difference is
the mentioning item and the commands built from it is counted as `moved` (the decision is kept).
With `{ headings = true }` it adds `title_name`: the title, whether it is a name (`carries_name`:
no other heading has it) and how many headings have it, and for a name the documents with an
open mention of it after the write, N and whether it is common (see
[Common names](#common-names)); when common, `quiet_names` holds the setting the text prints.

Only `plumb notlink` (`--prune`, `--normalize`) and `plumb rename-id` write the file, always in
canonical form. Add `plumb.notlinks merge=union` to `.gitattributes`; after a union merge,
`plumb notlink --normalize` repairs the order. The readers report its problems in
`notlinks_problems` (`notlinks.not-canonical`, `notlinks.conflict`, `notlinks.malformed`),
never as validation findings: a malformed line is an input error (exit 5, the result still
printed) for `plumb mentions`, `plumb status` and `plumb notlink`, and only makes the mention
lists of `impact`, `requirements`, `anchor` (0.1.10) and the post-edit hook incomplete
(`complete: false`, exit code unchanged). `validate`, `lock`, `stale`, `check` and the stop hook never read the file, so a
record never changes their results. `rename-id` rewrites the records and keeps malformed lines as
they are.

From 010, `plumb notlink <a> <b> --related --reason <why>` writes a **related record**
(`{"from":"<a>","to":"<b>","kind":"related","reason":"<why>"}`, no `text`): `a` and `b` are not
related. `plumb related` then leaves out every entry a reference between `a` and `b` would
leave out: the pair itself in either direction, and any pair of a node in a containment relation
with one end (the end itself, a section inside it or the document or section around it) and a
node in a containment relation with the other; these are counted in `excluded.notlinked`. Both
must be addresses that resolve (else `notlink.unknown`); the pair need not be listed at the
time. A pair already recorded, in either order, is refused (`notlink.already-dismissed`), and so
is the same item twice or a document or section with the other inside it
(`notlink.never-listed`): `plumb related` never lists those. Mention readers ignore related records (they are never
unused); `--prune` removes one only when an address no longer resolves. `plumb related` reads
the file like `impact`: a malformed line makes the result incomplete, never an error. plumb
0.1.7 and earlier do not know the `related` kind and read such a line as malformed
(`notlinks.malformed`, exit 5 for `mentions`, `status` and `notlink`): upgrade every plumb that
reads the repository before writing one.

A record is reviewed in the diff like a mention marker. Never record a real dependency as not a
link: declare the reference instead.

## Numberings

A numbering (`[numberings.<name>]` in `plumb.toml`, specification:
`specs/006-corpus-onboarding/contracts/schema-toml.md`) declares the keys of a register, such as
`ADR-12`, and where they are cited:

```toml
[numberings.adr]
description = "Architecture decisions. Cite a decision by its key, for example ADR-12."
pattern = "ADR-[1-9][0-9]*"     # a whole token; a small regular-expression subset
registers = ["register-decisions"]   # document IDs; `register_types` for document types
scope = ["policies/**", "type:procedure"]   # citing files (optional; default the whole corpus)
case = "ignore"                 # ASCII letters only (optional; default "exact")
undefined = "finding"           # optional; default "advisory"
binds = ["doc:procedure-intake"]   # 0.1.7, optional: regions where these keys are meant
ambiguous = "finding"           # 0.1.7, optional; default "advisory"
```

**Definitions.** In a register, a key is defined by a top-level table row whose first cell starts
with it (not a header row), a top-level list item that starts with it, or a heading of level 2 to
6 that starts with it; emphasis and a code span around the key are fine. A key defined twice in
one register is the finding `numbering.duplicate` at both places; a register ID that names no
document is `numbering.unknown-register`.

**Which blocks define keys: `forms` and `sections`** (0.1.3, specification:
`specs/007-register-precision/contracts/schema-toml.md`). A register often cites its own keys
outside the place that defines them: an "Open questions" table whose rows start with `ADR-3
(scope of …)`, a reading list whose first item starts with `ADR-40`. By default every such row,
item or heading defines its key again, which gives false `numbering.duplicate` findings and
blocks `plumb lock`. Two optional keys say which blocks define keys:

```toml
[numberings.adr]
description = "Architecture decisions, defined in the decision log table of docs/decisions.md. Cite a decision by its key, for example ADR-12."
pattern = "ADR-[1-9][0-9]*"
registers = ["decisions-log"]
forms = ["table-row"]                 # default ["table-row", "list-item", "heading"]
sections = ["decisions-log#adr-log"]  # default: whole register documents
```

- `forms`: the block forms that define keys, a non-empty set of `table-row`, `list-item`,
  `heading` and `emphasis-line` (the last is opt-in; its rules: `specs/007-register-precision/contracts/syntax.md`). Without it a numbering keeps the
  three 006 forms, so existing schemas define keys as before.
- `sections`: section addresses `<doc-id>#<anchor>` (the anchor of a heading, `<!-- plumb:anchor
  adr-log -->`). In a register named by one of them, only blocks that start inside one of its
  named sections (subsections included) define keys; a register named by none of them is not
  restricted. An anchor the register declares twice (`anchor.duplicate`) names no section.

A key at the start of any other block of the register is a citation like any other: of the
register's own counting definition when there is one (nothing is reported, as for any citation
of a register's own key), otherwise an undefined citation (`citation.undefined` with
`undefined = "finding"`). With the schema above, the open-question rows cite `ADR-3` … and define
nothing, and the reading-list item starting with `ADR-40` is an undefined citation of `ADR-40`,
as is every policy that cites it. Two definitions inside the definition section are still
`numbering.duplicate`. `forms` and `sections` decide every use of definitions: citations, `key`
mentions, duplicates, entries, the lock and snapshot entry lines, and the guide.

**Emphasized definition lines: `emphasis-line`** (0.1.3, opt-in; specification:
`specs/007-register-precision/contracts/syntax.md`). Some registers write each item as a
paragraph whose first line is emphasized, followed by its text:

```markdown
*RFC-12 · accepted*
Invoices are sent on the first working day of the month.
```

With `emphasis-line` in `forms` (for example `forms = ["emphasis-line"]`), such a paragraph
defines its key when it is top-level (not in a blockquote, list item or footnote), its first
inline element is emphasis or strong emphasis (`*…*`, `_…_`, `**…**`, nested as well) with no
text before it, and the emphasized text, trimmed, starts with the key as a whole token that ends
inside the emphasis (a code span or link inside the emphasis is read as its text). So
`**RFC-12** · accepted`, `` *`RFC-12` · accepted* `` and `*[RFC-12](#rfc-12) · accepted*` define
`RFC-12`; `See *RFC-12*`, `[*RFC-12*](#x)`, `*Status: RFC-12*`, `*RFC-12a*`, `*RFC*-12` and
`> *RFC-12*` do not (a key at their start is a citation). Without the form, emphasized paragraphs
define nothing, as in 0.1.2. An emphasis-line definition and another counting definition of the
same key in one register are `numbering.duplicate` at both lines.

Many registers put a bold title line above the key line, in the same paragraph (0.1.4):

```markdown
**Records are kept for seven years.**
*ADR-12 · accepted · 2026-03-01*

**Retention rules** (who may delete what)
*ADR-13 · accepted*
```

Such a paragraph defines the key of its second line: its first line starts with strong emphasis
(`**…**` or `__…__`, also `***…***`; any text may follow it on that line), and its second line
starts with emphasis whose text starts with the key, by the rules above; the key must start on
the second physical line. Only the first and the second line count: an emphasized key at the start of a third line, or on the second line after a
first line that is not a bold title (plain text, or `*italic*`), is a citation. A key at the start
of the first line wins; a paragraph defines at most one key.

A `sections` value that is not a section address (`decisions-log`, `decisions-log@ADR-1`,
`#adr-log`), a repeated or empty list, and an unknown, repeated or empty `forms` value are schema
errors (exit 3). A section address the corpus does not have is the validation finding
`numbering.unknown-section` (error, at `plumb.toml` line 1, once per numbering and address) with
the reason and a suggestion: no document has the ID (the closest document ID), the document is
not a register of the numbering (the closest register ID), or the register declares no such
anchor (its closest anchor). Because `plumb rename-id` never edits `plumb.toml`, it refuses
(exit 1, nothing changed, rule `numbering.unknown-section`) to rename a section address named in
`sections` or the ID of a document a `sections` address names: change the ID or anchor in the
document and in `plumb.toml` by hand, then run `plumb rename-id <old> <new>` to rewrite the
references.

**Compatibility.** A schema without `forms`, `sections` and `[mentions] path_roots` behaves exactly
as in 0.1.2, apart from the 0.1.3 entry fingerprint fix: a 0.1.2 lock of an affected table-row or
list-item layout needs a one-time `plumb ack` and `plumb lock` (see the 0.1.3 CHANGELOG). plumb 0.1.2 rejects a schema that uses any of the three keys (`unknown-key`, exit 3);
the lock and snapshot formats are unchanged.

**Citations.** Keys are found in the same text as other mentions (never in code, markers,
frontmatter, link destinations or plumb's managed block), as whole tokens: `ADR-7a` is no
citation, and `ADR-123` is its own citation when only `ADR-12` is defined. A citation of key K in
file F resolves as follows:

1. F is a register of the numbering and defines K: its own definition (nothing reported; a
   register cites its own keys even outside the numbering's scope);
2. otherwise the definitions of K in the registers of the numberings whose `scope` contains F:
   exactly one is a `key` mention of the innermost section (with an anchor) or file containing
   the definition; several are ambiguous for F (`ambiguous_keys`, once per key and set of
   definitions; no mention); with numberings that share a pattern (two `B` registers with
   disjoint scopes) each file sees only the registers in its scope;
3. none: an **undefined citation**.

An undefined citation is listed in `undefined` with its path, line, column, mentioning item,
numbering, key and text, and a `hint`: up to two defined keys of the numbering immediately before
K and up to two immediately after it, ordered by length, then byte by byte (`ADR-99` comes before
`ADR-100`). It is advisory like every mention, unless the numbering sets `undefined = "finding"`:
then it is also the validation finding `citation.undefined` (exit 1), with the fix "define the key
in a register or correct the citation".

An intentional citation of an undefined key of an advisory numbering (a reserved number) is
recorded with `plumb notlink <from> <numbering>:<key> --text <key> --reason <why>` and is then
dismissed; the record is unused once the key becomes defined. Undefined citations of a numbering
with `undefined = "finding"` cannot be dismissed: `plumb notlink` refuses them
(`notlink.strict-numbering`, exit 1), their `notlink_command` is `null`, and an existing record
for one is never applied and is listed as unused (validation never reads `plumb.notlinks`).
`key` mentions of any numbering are linked, marked and recorded as not a link like any mention.

**A document's own labels** (0.1.10, specification: `specs/012-ab-gaps/spec.md` User Story 3).
Short keys such as `B1` are also used by ordinary documents for their own items: plan steps
("- B1. Gather data"), log entries (`## B2 — Session two`), option tables (`| B3 | option C |`).
In a document that is a register of no numbering, a key K of a numbering whose `scope` contains
the document is the document's **own label** when one of its blocks of a defining shape starts
with K: a top-level table row that is not a header row, a top-level list item, or a heading of
level 2 to 6, by the definition rule above (emphasis and a code span around the key are fine; a
paragraph, a nested item, a header row and an emphasized line never define a label, whatever the
numbering's `forms` and `sections`, which only restrict registers). K is compared under the
numbering's `case`. Then no occurrence of K in that document, the defining ones included, is a
citation of that numbering: no `key` mention, no undefined citation, no ambiguous key, so no
`citation.undefined` or `citation.ambiguous` finding either; the text is consumed as a citation
would be (whole tokens: a label `B12` leaves `B1` a citation). Other keys and other documents are
unchanged, and a register (of any numbering) has no own labels.

`plumb mentions` lists each label that changes a result in `local_keys` (every listing mode,
narrowed by document, omitted when empty): `path`, `document`, `key` (as written at its first
defining block), `line` (that block's line), `numberings` (sorted) and `occurrences` (the
occurrences of the key in the document that are no citation, the defining ones included). The
text prints one line per label and then how to cite the register there instead:

```text
Local key `B1` in notes/plan.md:8 (note-plan's own label): 2 occurrences not read as citations of dec.
To cite a register's key in such a document, bind the document in the numbering's `binds`.
```

**`binds` wins.** Inside a region a matching numbering binds (see [Key bindings](#key-bindings)),
a key is read by the binding rule and never taken for a local label, and a defining block there
defines no label for the rest of the document either. That is the fix for the one
case the structural rule gets wrong: a trace matrix that cites the register row by row
(`| B1 | done |` in a status document) starts its rows with the keys exactly as a list of the
document's own labels does, so its keys become local labels and stop being citations. The
document is listed in `local_keys`; one entry, `binds = ["doc:<its id>"]` on the numbering,
restores every citation. The opposite error, every plan step and log entry reported as a citation
of the register, cost far more review: each had to be rejected one by one.

**Upgrade effect** (0.1.10): occurrences of a document's own labels that 0.1.9 reported as `key`
mentions, undefined citations or ambiguous keys are no longer reported (and no longer pair the
document with the register in `plumb related`); a not-a-link record written for one becomes
unused. The same rule holds in validation, `status`, the hooks, `impact` and `requirements`,
`related` and `view`.

### Key bindings

(0.1.7, specification: `specs/008-resolution/spec.md` User Story 3 and
`specs/008-resolution/contracts/schema-toml.md`.) Short keys such as `E4` or `B7` are often
reused: several registers number their items the same way, and an ordinary document numbers its
own steps `E1`, `E2`, … A numbering's `scope` says which files cite its keys, but not "in this
document (or section), `E`-keys mean that numbering". `binds` says it:

```toml
[numberings.exc]
description = "Exceptions, defined in the exceptions register. Cite one by its key, for example E4."
pattern = "E[1-9][0-9]*"
registers = ["exceptions-register"]
binds = ["doc:procedure-intake#external-references"]

[numberings.intake-steps]
description = "The steps E1–E6 of the intake procedure; inside that procedure, E-keys mean its own steps."
pattern = "E[1-9][0-9]*"
registers = ["procedure-intake"]
forms = ["list-item"]
scope = ["procedures/intake.md"]
binds = ["doc:procedure-intake", "policies/escalation.md"]
```

`binds` is a non-empty list of distinct entries, each naming a **region**: a corpus path glob
(`[corpus]` syntax) or `type:<doc_type>` (the matching corpus files), `doc:<doc-id>` (that
document) or `doc:<doc-id>#<anchor>` (that section: its heading up to the next heading of the
same or higher level). One rule decides which numberings are read at a key token:

- if a numbering whose pattern matches the token binds a region containing it, only the
  numberings whose containing region is **innermost** are read there: a region is inner to
  another when it is a strict part of it (a section inside its document, a document inside a
  glob's files); two regions that overlap without one containing the other, or that are equal,
  are a tie and both numberings are read;
- those numberings resolve the key as above (a register's own definition first, then the
  definitions of their registers: one is a `key` mention, several are ambiguous, none is an
  undefined citation of the binding numbering), also in files outside their `scope`;
- elsewhere nothing changes: a schema without `binds` resolves keys exactly as 0.1.6, and a key
  of another pattern (`K1` in a region bound by an `E` numbering) is unaffected;
- the token that defines a key in a register is a definition, never a citation, whatever the
  bindings.

With the schema above: `E4` in a policy is a `key` mention of `exceptions-register`; `E4` in
`procedure-intake` is its own step (nothing reported) and `E9` there, which its list does not
define, is an undefined citation of `intake-steps`, not a mention of the exceptions register's
`E9`; `E4` inside `procedure-intake#external-references` is a mention of
`exceptions-register` (the section is inner to the document); `E2` in `policies/escalation.md`,
outside `intake-steps`' scope but bound by it, is a mention of the intake's step `E2`.

A key with several definitions for the citing file stays listed in `ambiguous_keys` (no mention).
With `ambiguous = "finding"` on a numbering, each such citation with a definition of that
numbering is also the validation finding `citation.ambiguous` (error, at the citation, value the
key as written), with the fix "write the entry or section address, or bind the region to one
numbering with `binds`"; `undefined = "finding"` does not imply it.

An empty list, a repeated entry, a value that is not a string, a malformed glob and a `doc:`
value that is not `<doc-id>` or `<doc-id>#<anchor>` are schema errors (`invalid-value`, exit 3);
an undeclared type is `unknown-doc-type`, and an `ambiguous` value other than `"advisory"` or
`"finding"` is `invalid-value`. An entry whose region is empty is the validation finding
`numbering.unknown-bind` (error, at `plumb.toml` line 1, value the entry) with the reason: no
document has the ID (suggestion: the closest document ID), the ID is not a unique document ID,
the document declares no such anchor or declares it twice (suggestion: its closest anchor), or no
corpus file matches the glob or type. Because `plumb rename-id` never edits `plumb.toml`, it
refuses (exit 1, nothing changed, rule `numbering.unknown-bind`) to rename an ID or section
address a `doc:` entry names; change it in the document and in `binds` by hand, then run
`plumb rename-id <old> <new>`. The guide adds a `- Binds:` line to each numbering that declares
`binds`, and a line on strict ambiguity to each numbering with `ambiguous = "finding"`.
plumb 0.1.6 rejects a schema with either key (`unknown-key`, exit 3).

### Entries

With `entries = true` (only for a pattern of ASCII letters, digits, `-`, `_` and `.`), every
table-row and list-item definition of the numbering is an **entry**: a graph node with the
address `<doc-id>@<key>` (`register-decisions@ADR-12`), its own fingerprint (the row, or the item
up to its next sibling) and a `Contains` edge from its section. Entry addresses work wherever an
address does: `link`, `impact`, `requirements`, `stale`, `ack`, `escalate`, `rename-id`,
`coverage`, `graph`, `view` and references in frontmatter or markers. A change to one row makes
only that entry's dependents stale, and `requirements` shows the row's text, not the register's.
A citation of the key is a `key` mention of the entry, and `<doc-id>@<key>` in text is one
address mention. A reference marker may stand inside an entry (`| ADR-12 <!-- plumb:requires
reg-data-act#article-5 --> | … |`; elsewhere inline it stays `marker.misplaced`), and `plumb
link register-decisions@ADR-12 requires …` writes it at the end of the row's first cell or the
item's first line. A heading definition is never an entry: `<doc-id>@<key>` for it is an unknown
target with a suggestion naming the address that contains it. Entries add lines to `plumb.lock`
that plumb older than 006 cannot read ([lock-format.md](lock-format.md)).

An `emphasis-line` definition of a numbering with `entries = true` is an entry too. Its text
and fingerprint run from its paragraph (a bold title line included) to the start of the next
heading (any level), the next block that defines a key of any numbering of that register (the
start of that paragraph, so not the next entry's title line), or the end of the document; further
paragraphs, tables whose rows define nothing, lists, code blocks and thematic breaks in between
belong to it. An inline reference marker anywhere in that text is the entry's marker, and `plumb
link billing-decisions@RFC-12 requires …` writes it at the end of the emphasized line, which is
the second line under a bold title, as in `*RFC-12 · accepted* <!-- plumb:requires … -->`, and
before the `\` of a line that ends in a backslash hard break. A marker on a line of its own
inside the entry stays `marker.misplaced`; in such a register its fix names emphasized-line
entries.

## Review and apply

To decide many suggestions at once (onboarding an existing knowledge base), write them as a
review file, decide each line, and apply the file in one command:

```sh
plumb mentions --review > review.jsonl      # one line per suggestion, "decision": null
# edit review.jsonl: decide the lines you want to decide now
plumb mentions --apply review.jsonl          # or: … | plumb mentions --apply -
plumb validate && plumb lock
```

```jsonl
{"plumb_review":1}
{"from":"agent-claude#layout","to":"def-glossary","text":"definitions/glossary.md","kind":"path","suggested_type":"see-also","locations":[{"path":"CLAUDE.md","line":13,"column":4}],"decision":"accept","type":"see-also"}
{"from":"policies-retention#scope","to":"def-glossary","text":"Glossary","kind":"name","suggested_type":"see-also","locations":[{"path":"policies/retention.md","line":11,"column":5}],"decision":"reject","reason":"the word, not the document"}
```

`--review` writes one line per suggestion key (`from`, `to`, `text`; every occurrence with that
key is decided together), sorted by key, with the context to decide (`kind`, `suggested_type`,
every location) and `"decision": null`; it takes the narrowing of `plumb mentions` (targets,
`--touched`) and writes no file. With `--format json` the lines are in `result.lines`.

Open undefined citations of advisory numberings get lines too (`"kind": "undefined"`, `to` is
`<numbering>:<key>`, no `suggested_type`); they can only be rejected (an accept is
`review.accept-undefined`), which records them as intentional. Undefined citations of a numbering
with `undefined = "finding"` get no line, and a line naming one is `review.strict-numbering`.
Open unresolved paths likewise (0.1.7): `"kind": "unresolved"`, `to` is `path:`, reject-only (an
accept is `review.accept-unresolved`); under `unresolved_paths = "finding"` they get no line, and
a line naming one is `review.strict-paths`.

`--apply` reads the edited file (`-` is stdin). A line decides with `"decision": "accept"` and a
`"type"` (a reference type of `plumb.toml`; `suggested_type` is never taken implicitly), or
`"decision": "reject"` and a non-empty `"reason"`; other fields are ignored, so the review line
can be edited in place. A line left out stays undecided (`undecided` counts them). Each accept is
written exactly as `plumb link <from> <type> <to>` writes it, in key order, and each reject
exactly as `plumb notlink`; nothing is linked without an accept.

Every line is checked first; when any line is bad, nothing is written (exit 1) and
`result.refused.lines` lists every bad line once, sorted, with one code: `review.header`,
`review.malformed`, `review.strict-numbering`, `review.strict-paths`, `review.unknown-key` (the
text changed since the review), `review.undecided` (`"decision": null`), `review.conflict` (one
key decided twice differently), `review.accept-undefined`, `review.accept-unresolved`,
`review.missing-type`, `review.missing-reason`,
`review.link-refused` (what `plumb link` would refuse, with its rule: an unknown type, a self
reference, a `forbid` constraint, …; a `max` constraint exceeded by several accepts together
refuses each of them), and `notlinks.conflict` when `plumb.notlinks` has conflicting records and
the file rejects something. A key that is already linked or dismissed is counted
(`already_linked`, `already_dismissed`) and written nothing for, so applying the same file again
changes nothing. The MCP tools are `mentions` with `review: true` and `mentions_apply`, whose
input schema never allows a missing or null decision.

## `[mentions]` in `plumb.toml`

```toml
[mentions]
addresses = "see-also"     # suggested type for address, name, key and path mentions (optional)
terms = "uses-term"        # enables term mentions; suggested type (optional; needs [terms])
names = ["code", { headings = true }]  # frontmatter fields whose values name their document
                           # (optional); `{ headings = true }`: section titles too (optional; 0.1.7)
path_roots = [             # sub-project directories for path resolution (optional; 0.1.3)
  { dir = "services/billing", description = "Billing service sub-project." },
]
unresolved_paths = "finding"  # unresolved and ambiguous paths are errors (optional; 0.1.7;
                              # default "advisory")
code_spans = true          # a code span holding exactly an ID, key, name or term is a mention
                           # (optional; 0.1.7)
quiet_terms = ["Ledger"]   # declared terms whose mentions are not reported (optional; 0.1.9;
                           # needs `terms`)
quiet_names = ["Layout"]   # names whose mentions are not reported (optional; 0.1.10; needs
                           # `names`)
```

Without the table only address mentions are reported, with no suggested type. An unknown
reference type or field, `terms` without `[terms]`, a duplicate or the terms field in `names`,
or an unknown key is a schema error (exit 3). `quiet_terms` is described under
[Common terms](#common-terms), `quiet_names` under [Common names](#common-names). `path_roots` is described under
[Path roots](#path-roots-sub-projects), `unresolved_paths` (any value other than `"advisory"` or
`"finding"` is `invalid-value`) under [Missing files](#missing-files), `{ headings = true }` and
`code_spans` under [Section titles and code spans](#section-titles-and-code-spans).

An entry of `names` may also be a table (006) that limits where its values are matched and how:

```toml
names = [
  "code",                                                          # whole corpus, exact
  { field = "label", scope = ["policies/**", "type:rule"], case = "ignore" },
]
```

- `scope`: path globs (as in `[corpus]`) and `type:<doc_type>` entries naming the **mentioning**
  files in which the names are matched; omitted: the whole corpus. An empty list, an unknown
  type or a bad glob is a schema error.
- `case`: `exact` (default, byte for byte) or `ignore` (each character lowercased, whitespace
  runs as one space; the mention's `text` stays as written).

A value is resolved per mentioning file among the documents that carry it through a name field
whose scope contains the file: one is a `name` mention; several are ambiguous for that file only
(`ambiguous_names` lists each value once per set of candidates) and never matched. So one label
used by two documents with disjoint scopes is matched in each scope and is not ambiguous.

## Common terms

A declared term is **common** when more than √N of the N scanned documents (the documents with a
usable ID) hold an open (unlinked) mention of it: D² > N, with D those documents. Such a term asks
for one decision per document in a fixed share of the corpus, at every corpus size, so `plumb
mentions` reports it instead of leaving it to be reviewed one occurrence at a time. The report is
advisory: it is never a finding and changes no status, count or exit code, and plumb never quiets
a term on its own.

In JSON, `result.common_terms` lists each common term with `term` (its declared spelling: the
spelling of its first declaration in (path, line) order), `defined_in` (the declaring document's
ID), `documents` (D), `scanned` (N) and `mentions` (its open mentions), sorted by `documents`
descending, then `term`; omitted when empty. D, N and the mention count are counted over the whole
corpus in every mode; a narrowed run (`plumb mentions <target>`, `--touched`) lists only the common
terms with an open mention in its scope. The text output prints, after the counts, one line per
common term, then the setting that would quiet them all, valid TOML to paste into `[mentions]`:

```text
Common term `Batch` (defined in def-batch): open mentions in 4 of 9 documents (5 mentions); too common to review one by one.
Common term `Ledger` (defined in def-ledger): open mentions in 4 of 9 documents (6 mentions); too common to review one by one.
To stop reporting their mentions, set in plumb.toml under [mentions]:
quiet_terms = ["Batch", "Ledger"]
```

The printed setting holds the existing `quiet_terms` entries first (as written, in their order),
then the common terms, so pasting it replaces the setting without losing an entry.

**The fix: `[mentions] quiet_terms`.** A listed term, matched as declared terms are (case and
whitespace runs ignored), produces no term mention in any status: it is in no list and no count of
any command (`mentions`, `--review`, `status`, the hooks, `view`, `related`). It stays a declared
term for every other rule: `term.duplicate`, `uses-term` references and the vocabulary of `plumb
related`, which counts its declaration (and none of its occurrences). The scanner still matches a
quiet term, so a shorter declared term inside it is not reported either (with `quiet_terms =
["batch job"]`, the `batch` inside `batch job` is no mention; `batch` elsewhere still is), and a
mention marker that covered only quiet occurrences covers nothing (an unused marker). Quieting acts
on the terms the scanner indexes (every declaration in exactly one file, whose document has a
usable, unambiguous ID); an entry whose term the index drops, such as a term declared in two
files, changes no scan. `plumb guide` names the quiet terms when the list is set.

| Problem | Kind | Code or rule |
|---|---|---|
| not a list of strings, or an entry empty after whitespace normalization | schema error, exit 3 | `mentions.quiet_terms` `invalid-value` |
| the key without `[mentions] terms` | schema error, exit 3 | `mentions.quiet_terms` `quiet-terms-without-terms` |
| two entries equal after normalization | schema error, exit 3 | `mentions.quiet_terms` `duplicate-quiet-term` |
| an entry that no document declares | finding (error), exit 1 | `quiet-term.unknown` at `plumb.toml`, on the line of the `quiet_terms` key, with the closest declared term (in its declared spelling) as suggestion |

## Common names

The same rule holds for names (0.1.10): a name, a field value of `[mentions] names` or a section
title, is **common** when D² > N, with D the documents holding an open `name` mention of it and N
the scanned documents, counted per mentioned item, carried value and name source. In JSON,
`result.common_names` lists each with `name` (the value as carried: for a case-`ignore` source
its smallest spelling as written), `field` (the field, or `#heading` for a title), `names` (the
mentioned item), `documents` (D), `scanned` (N) and `mentions`, sorted by `documents`
descending, then `name`, then `names`; omitted when empty; corpus-wide counts and narrowing as
for common terms. The text output prints one line per common name after the common terms, then
the setting:

```text
Common name `Layout` (#heading of note-a#layout): open mentions in 4 of 9 documents (5 mentions); too common to review one by one.
To stop reporting their mentions, set in plumb.toml under [mentions]:
quiet_names = ["Layout"]
```

The printed setting holds the existing `quiet_names` entries first, then each common name once.

**The fix: `[mentions] quiet_names`.** An entry equal to a carried value under that value's
source's `case` (`exact`: byte for byte; `ignore`: folded as names are) quiets it: the value
produces no `name` mention in any status and is never common. It stays a name for every other
rule (`ambiguous_names`, the resolution rules below), and the scanner still matches it: where at
least one of its carriers is in scope for the mentioning file, it competes as a name match of its
length and, when it wins, consumes its text and is reported nowhere, whether its carriers would
make it a mention or ambiguous. So no shorter name, term or key inside it is reported (with
`quiet_names = ["Night fares"]`, the title `Fares` inside "Night fares" is no mention), and a
mention marker that covered only quiet occurrences covers nothing. `plumb anchor` reports, with
`{ headings = true }`, whether the title it anchors is a name and whether it is common
(`title_name`); when it is, the same setting line follows. `plumb guide` names the quiet names
when the list is set.

| Problem | Kind | Code or rule |
|---|---|---|
| not a list of strings, or an entry empty after whitespace collapsing | schema error, exit 3 | `mentions.quiet_names` `invalid-value` |
| the key without a `names` entry | schema error, exit 3 | `mentions.quiet_names` `quiet-names-without-names` |
| two byte-equal entries | schema error, exit 3 | `mentions.quiet_names` `duplicate-quiet-name` |
| an entry that no item carries under any source's case rule | finding (error), exit 1 | `quiet-name.unknown` at `plumb.toml`, on the line of the `quiet_names` key, with the closest carried value as suggestion |

## Section titles and code spans

Specification: `specs/008-resolution/` (spec.md FR-030–FR-033, contracts/syntax.md "US4"). Both
are opt-in (0.1.7); a schema without them behaves as before.

**Section titles.** An entry `{ headings = true }` in `[mentions] names` (with `scope` and
`case` as for a field entry; at most one) lets an anchored section carry its heading title as a
name when no other heading of the corpus has that title (0.1.10):

```toml
[mentions]
names = ["code", { headings = true, case = "ignore" }]
```

The title is the heading's text as rendered (emphasis joined, code spans and link text as text,
markers removed), whitespace runs as one space, trimmed. When the heading defines a key of a
numbering with the `heading` form, the key and the characters after it that are not letters or
digits are removed: `## 8.2 Storage limits` is titled "Storage limits", `## ADR-12: Use one
database` "Use one database", and `## ADR-12` carries no name. A heading without an anchor, or
whose anchor is declared twice, carries none.

**A title is a name only when it is unique.** Every top-level heading of level 2–6 (anchored or
not) of every document with a usable, unambiguous ID counts, its title computed as above and
compared under the entry's `case`; a title two or more headings have is no name of any of them:
no mention and no `ambiguous_names` entry. So anchoring one of many `## Requirements` chapters
never turns every "Requirements" in the corpus into a mention, and whether a title is a name
does not depend on which of the headings happen to be anchored. Level-1 headings, headings
nested in a blockquote or list, and files without a usable ID are not counted. (0.1.7–0.1.9 let
every anchored section carry its title, so two anchored sections with one title were
ambiguous.) A title is matched in text, where code spans are
not read: a title holding inline code (``## The `retry` limit``) is matched only where it is
written without backticks ("the retry limit").

A title is matched like any name (same boundaries, the entry's `case`) and resolved among every
item that carries the text in scope of the mentioning file, documents through name fields and
sections through their titles:

1. an item enclosing another item drops (a document whose `names` value equals its own
   section's title counts once, as that section; so does a section enclosing a subsection of
   the same title);
2. if sections of the mentioning document carry it, only they count: one is the document's own
   section (nothing reported; a heading is never a mention of its own title), several are
   ambiguous;
3. otherwise one item is a `name` mention of that section (or document), several are ambiguous.

An ambiguous value is listed in `ambiguous_names` once per source and set of candidates; the
heading source's entry has `field` `#heading`, `documents` `[]` and `sections`, the sections
whose title it is. Since a title is unique among headings, such an entry pairs it with a
document carrying the same value through a name field:

```json
{ "name": "Month-end close", "field": "#heading", "documents": [],
  "sections": ["policy-ledger#close"] }
```

At equal length an address still wins over a title (a title equal to a document ID is an
address mention). Title mentions are advisory text evidence like every mention: they create no
edge.

**Section numbers** need no new key: they are keys of a numbering whose `forms` include
`heading`, with the specs as registers, for example `pattern = "[1-9][0-9]*\\.[1-9][0-9]*"`,
`register_types = ["spec"]`, `forms = ["heading"]`. "§8.2" in the specification that defines
`8.2` cites its own definition; "section 8.2" elsewhere, with three specifications defining it,
is an ambiguous key (see [Numberings](#numberings); 008's `binds` narrows where a numbering's
keys are meant).

**Code spans.** With `[mentions] code_spans = true`, a code span whose content (spaces around it
removed) does not name a corpus file as a path (a path mention, the file itself, an ambiguous
path, or a corpus file without a usable ID such as `CHANGES.md`) is matched for addresses, keys,
names, section titles and terms as one text; a match counts only when it covers the whole
content, positioned at the content's start, with the usual tie order (address, key, name, term).
So `` `rule-payment-terms` ``, `` ` ADR-12 ` `` and `` `Billing API` `` are mentions;
`` `see ADR-12` `` and `` `ADR-12a` `` are not; `` `docs/decisions.md` `` stays a path mention; a
mention marker written inside a code span is content, not a marker. A key in a code span is a
citation in every sense: undefined, it is listed in `undefined` and, with
`undefined = "finding"`, it is the finding `citation.undefined` and `plumb lock` refuses;
`` `8.2` `` that names no file is a key citation, never a missing path. A code span that names
no file and is matched this way is never listed in `unresolved_paths` (nor, with
`unresolved_paths = "finding"`, the error `path.unresolved`); one that is not matched stays an
unresolved path.

A schema that sets `headings` to anything but `true`, combines it with `field`, lists it twice,
or sets `code_spans` to a non-boolean is a schema error (`invalid-value`, exit 3); an unknown key
in the entry is `unknown-key`. plumb 0.1.6 rejects either key (`unknown-key`).

## Where mentions are shown

| Where | What |
|-------|------|
| `plumb mentions [<target>…] [--touched] [--all]` | Unlinked mentions of the corpus, of mentioning items in the given files, IDs or sections (subsections included), or in files changed since the lock; with `--all` also linked, marked and dismissed ones, unused markers and unused not-a-link records. Open undefined citations in `undefined` (with `--all` also dismissed ones). Counts per status (`undefined`, `undefined_dismissed` among them), ambiguous names and keys, `notlinks_problems`; ambiguous paths in `ambiguous_paths` and `counts.ambiguous_paths`, unresolved paths in `unresolved_paths`, `counts.unresolved_paths` and `counts.unresolved_dismissed` (0.1.7; omitted when there are none). Exit 0; 1 for a refused target; 5 for a malformed `plumb.notlinks` line (result still printed). |
| Post-edit hook | After the dependents and requirements: the unlinked mentions in the edited file and the unlinked mentions, in other documents, of its changed items; then the open undefined citations, the open unresolved paths and the ambiguous paths in the edited file only (never ones in other files). Cut first under the output cap. |
| `plumb impact` | `mentions`: unlinked mentions, in other documents, of the queried items and of every listed dependent (a what-if question about a regulation reaches the rule text that names its dependent). |
| `plumb requirements` | `mentions`: unlinked mentions in the queried item's own text. |
| `plumb status` | `Unlinked mentions: <t> in touched files, <c> in the corpus`; the next step `link-mentions` only when nothing else is open, a lock exists and a touched file has an unlinked mention (before `plumb lock`); without a lock only the counts. Open undefined citations: `mentions.undefined` counts and, when there are any, their own advisory line; they never select the next step. Unresolved and ambiguous paths (0.1.7): `mentions.unresolved_paths` and `mentions.ambiguous_paths` counts and the line `Paths: <u> unresolved and <a> ambiguous in touched files, <U> and <A> in the corpus`, only when there are any; never the next step. |
| MCP | the `mentions` and `notlink` tools; `mentions` in the `impact`, `requirements` and `status` results. |
