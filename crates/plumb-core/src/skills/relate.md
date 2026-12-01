# plumb: relations

{{preamble}}

Use this skill to connect the documents of a knowledge base: when a document is new, when text
names another document without a reference, after importing material, and to find gaps. plumb
never infers a relation. Every reference is a decision you declare; plumb then keeps both sides
consistent.

## Hard or soft

Every reference has a reference type from `plumb.toml`, and every reference type is hard or soft
(the repository's own skill lists them and when to use each):

- hard: the source derives from the target (a number, a condition, a step order). When the
  target changes, `plumb stale` lists the source for review.
- soft: the source only points to the target. It never makes anything stale.

When you cannot rule out that a change in the target makes the source wrong, choose hard.

## Declaring a reference

`plumb link <source> <reference type> <target>` writes the reference into the source: its
frontmatter for a document, its marker block for a section. Source and target are IDs or section
addresses (`<id>#<anchor>`). A section has an address once an anchor marker follows its heading
(syntax in the repository's own skill). Reference a section when only that part matters: a change
elsewhere in the target document then makes nothing stale.

## Unlinked mentions

`plumb mentions` lists text that names a document, a section or a corpus file (an ID, a path in a
code span or link, or a name the schema configures) without a reference;
`plumb mentions <file or id>` narrows the list to one file or document. For each mention, choose
one:

- a reference, with `plumb link` as above, when the text depends on or refers to the item;
- a plain mention: write `<!-- plumb:mention <target> -->` after the text on the same line
  (never at the start of a line), when the text names the item without depending on it;
- not a link: `plumb notlink <from> <to> --text <text> --reason <why>`, with `from`, `to` and
  `text` as `plumb mentions` shows them, when the match is not a relation at all.

Never mark or reject a mention to silence a real dependency. Mentions are advisory: they never
block. For many mentions at once (onboarding, after an import), decide them in one file:

{{mention-review}}

Delete `review.jsonl` once it is applied; it is not part of the knowledge base.

## Finding gaps

- `plumb coverage --from <type> --to <type>` lists the documents of the first type whose hard
  references lead, directly or through other documents, to no document of the second type; with
  `--direction downstream`, the ones that no document of the second type depends on (for example
  rules that no procedure implements). Use it for questions about the whole knowledge base
  instead of many `plumb impact` calls.
- `plumb ref-profile` shows, per reference type, which (source type → target type) pairs occur,
  with counts and examples, and suggests constraints. Look for pairs that should not exist, and
  propose the suggested constraints to the user; plumb never adds them itself.

After linking, run `plumb validate`, then `plumb check` and `plumb lock`.

{{rules}}
