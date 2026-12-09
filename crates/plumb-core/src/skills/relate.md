# plumb: relations

{{preamble}}

Use this skill to connect documents: a new document, text naming another without a reference,
an import, or to find gaps. plumb never infers a relation. Every reference is a decision you
declare; plumb keeps both sides consistent. For relations the text does not state, follow
`plumb skill discover`.

## Hard or soft

Every reference has a reference type from `plumb.toml`; each type is hard or soft (the
repository's own skill lists them and when to use each):

- hard: the source derives from the target (a number, a condition, a step order). When the
  target changes, `plumb stale` lists the source for review.
- soft: the source only points to the target and never makes anything stale.

When you cannot rule out that a change in the target makes the source wrong, choose hard.

## Declaring a reference

`plumb link <source> <reference type> <target>` writes the reference into the source: its
frontmatter for a document, its marker block for a section. Source and target are IDs or section
addresses (`<id>#<anchor>`). A section has an address once an anchor marker follows its heading
(syntax in the repository's own skill). Reference a section when only that part matters: a change
elsewhere in the target document then makes nothing stale.

## Unlinked mentions

`plumb mentions` lists text that names a document, a section or a corpus file (an ID, a path in a
code span or link, and what the next section configures) without a reference;
`plumb mentions <file or id>` narrows it to one file or document. For each mention, choose one:

- a reference, with `plumb link` as above, when the text depends on or refers to the item;
- a plain mention: write `<!-- plumb:mention <target> -->` after the text on the same line
  (never at the start of a line), when the text names the item without depending on it;
- not a link: `plumb notlink <from> <to> --text <text> --reason <why>`, with `from`, `to` and
  `text` as `plumb mentions` shows them, when the match is not a relation at all.

`plumb mentions` also lists a path's `other_candidates` (other files it can name), ambiguous
paths (this file first, another further out) and unresolved ones (no file). For the meant file,
write the path from the root (`/`) or the file (`./`), or mark it in the same block (any file
ending with the path); else correct it or
`plumb notlink <from> path: --text <text> --reason <why>`.

Never mark or reject a mention to silence a real dependency. Mentions are advisory: they never
block, unless `unresolved_paths = "finding"` (below). For many mentions at once (onboarding,
after an import), decide them in one file:

{{mention-review}}

A line of kind `unresolved` or `undefined` can only be rejected; correct a wrong path or key in
the document instead.

Delete `review.jsonl` once it is applied; it is not part of the knowledge base.

## Make plumb find more relations

Without configuration, plumb finds IDs, section addresses and corpus file paths in code spans
and links. Where documents cite each other by name, by a section title, by a defined term or by
a numbered key, add what applies to `plumb.toml` (one `[mentions]` table holds all its keys),
then run `plumb validate` (exit 3 names a wrong key), `plumb mentions`, and `plumb plugin` or
`plumb guide` again, so the repository's own skill describes them.

```toml
[mentions]
addresses = "see-also"   # reference type suggested for ID, name, key and path mentions
names = ["code"]         # fields whose values name their document
terms = "see-also"       # find defined terms; the suggested reference type
path_roots = [
  { dir = "services/payments", description = "Payments sub-project." },
]

[terms]
field = "defines"
description = "Terms this document is the single authoritative definition of."

[numberings.rule]
description = "Numbered rules, defined in the rule register. Cite a rule by its key, for example R-12."
pattern = "R-[1-9][0-9]*"
registers = ["docs-rules"]
```

- `names`: text cites a document by a name or code ("per the Single File Rule"). Declare each
  field (`string` or `string-list`) on the types that carry it; a value two documents carry is
  never matched.
- `terms` with `[terms]`: a document lists the terms it defines in that frontmatter field
  (`defines: [late fee]`); the term elsewhere, in any case, mentions that document.
- `[numberings.<name>]`: a register defines numbered keys that other files cite. `pattern` is
  the key, `registers` the IDs of the documents that define keys: a table row, list item or
  heading that starts with the key. A cited key no register defines is listed as undefined. In
  a non-register document, a key starting such a row, item or heading is its own label, no
  citation (`local_keys`); `binds` makes it one.
- `binds` in `[numberings.<name>]`: where several numberings match a key, the regions (globs,
  `type:<doc_type>`, `doc:<id>`, `doc:<id>#<anchor>`) in which this numbering's keys are meant
  (`binds = ["doc:procedure-intake"]`); the nearest binding wins. `ambiguous = "finding"` makes
  a citation with several definitions a validation error.
- `{ headings = true }` as an entry of `names`: an anchored section's heading title names that
  section when no other heading has that title. A section number is a key of a numbering whose
  `forms` include `heading`.
- `code_spans = true`: a code span that holds exactly an ID, a key, a name or a term is a
  mention of it.
- `path_roots`: files below `dir` write paths relative to it (`docs/api.md` for
  `services/payments/docs/api.md`).
- `unresolved_paths = "finding"`: unresolved and ambiguous paths are validation errors
  (`path.unresolved`, `path.ambiguous`), never recorded as not a link; the default is
  `"advisory"`.

## Finding gaps

- `plumb coverage --from <type> --to <type>` lists the documents of the first type whose hard
  references lead, directly or through other documents, to no document of the second type; with
  `--direction downstream`, the ones that no document of the second type depends on (for example
  rules that no procedure implements). It replaces many `plumb impact` calls.
- `plumb ref-profile` shows, per reference type, which (source type → target type) pairs occur,
  with counts and examples, and suggests constraints. Look for pairs that should not exist and
  propose the suggested constraints to the user; plumb never adds them.

After linking, run `plumb validate`, then `plumb check` and `plumb lock`.

{{rules}}
