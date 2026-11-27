# Contract: mention markers and `plumb.toml` additions

Covers FR-001–FR-007, FR-038. Delta to 001's [markers.md](../../001-plumb-consistency-cli/contracts/markers.md)
and [schema-toml.md](../../001-plumb-consistency-cli/contracts/schema-toml.md); everything not
mentioned here is unchanged.

## `[mentions]` in `plumb.toml`

```toml
[terms]
field = "defines"
description = "Terms this document is the single authoritative definition of."

[mentions]
addresses = "see-also"     # suggested type for address and name mentions (optional)
terms = "uses-term"        # enables term mentions; suggested type (optional; needs [terms])
names = ["code"]           # frontmatter fields whose values name their document (optional)
```

| Key | Required | Meaning |
|-----|----------|---------|
| `mentions.addresses` | no | A reference type of the schema. Suggested type for address and name mentions. Without it the link command shows a placeholder naming the hard and soft types. |
| `mentions.terms` | no | A reference type. Enables term mentions (FR-002); requires `[terms]`. |
| `mentions.names` | no | List of field names, each declared for at least one document type, not the terms field, no duplicates. Each value of such a field (each item of a list field) names its document (FR-001a). Default `[]`. |

Without `[mentions]`, only address mentions are reported, with no suggested type.

Schema errors (exit 3; `errors[].code`): `unknown-ref-type` (with closest name), `unknown-field`
(with closest name), `terms-without-terms`, `duplicate-name-field`, `unknown-key`. `mention` joins
`anchor` as a reserved reference-type name: a `[ref_types.mention]` is `reserved-name`.

Derived uses (addition to 001's table):

| Consumer | What it reads |
|----------|---------------|
| Mentions (`mentions`, `impact`, `requirements`, `status`, post-edit hook) | `[mentions]`, `[terms]`, the name fields' values |
| `plumb guide`, MCP descriptions | `[mentions]` (configured types and name fields are named) |
| Coverage, reference profile | `doc_types`, `fields`, `ref_types`, `[[constraints]]` |

## What a mention is (FR-001–FR-004)

| Kind | Matches | Case | Boundary |
|------|---------|------|----------|
| `address` | an unambiguous document ID, or `<id>#<anchor>` of an unambiguous section (longest) | byte-exact | token: neighbours are not ASCII letter, digit, `-`, `_` |
| `name` | a value of a `[mentions].names` field carried by exactly one document | byte-exact | as `address`, at each outer end of the value whose own character there is a token character; a value that starts or ends with another character (`§ 4`, `(A)`) is its own boundary at that end (it is indexed and matched) |
| `term` | a term declared in exactly one file, 001 term normalization (Unicode default lowercase; whitespace runs = one space) | normalized | neighbours are not Unicode letters or digits |

Scanned: body text, heading text, list items, table cells (each cell on its own), link text,
and the text between inline HTML tags (ordinary markdown text). Not scanned: frontmatter, code
spans, fenced and indented code, HTML comments (all markers), raw HTML (the tags themselves and
HTML blocks), link and image destinations, image text, autolinks. Matches never overlap:
earliest start, then longest, then address > name > term. Not a mention: the mentioned item is the mentioning document (its file or one of its
sections), or a name or term of the mentioning document. Such an occurrence still consumes its
text (no shorter match inside it is reported). No fuzzy matching, stemming or plural forms.

Example (`procedures/dunning.md`):

```markdown
## Step 2 — Interest
<!-- plumb:anchor step-2 -->
<!-- plumb:requires rule-late-interest#rate -->
<!-- plumb:requires rule-payment-terms#grace-period -->

From day 45 (the term in rule-payment-terms#standard-term plus the grace period), charge
interest. See `rule-payment-terms` for the template.
```

→ one `address` mention of `rule-payment-terms#standard-term` (unlinked: the section's references
target `#grace-period`, which neither encloses nor lies inside `#standard-term`); the code span is
not scanned; "grace period" is a `term` mention of `def-grace-period` only when `terms` is
configured, and it is linked because the file declares `uses-term: def-grace-period`.

## Linked and marked (FR-005, FR-007)

A mention of T in mentioning item N is:

1. **linked** when N, an enclosing section of N, or N's file declares a reference of any type to T,
   to a node enclosing T, or to a node inside T;
2. else **marked** when a mention marker naming T or a node enclosing T applies to it;
3. else **unlinked**.

## Mention marker grammar

```text
mention-marker = "<!--" ws "plumb:mention" ws1 doc-id [ "#" anchor-id ] ws "-->"
```

`mention` is a reserved keyword (with `anchor`). Two forms:

| Form | Where | Scope |
|------|-------|-------|
| Inline | Inside a paragraph, heading, list item text or table row (inline HTML) | Mentions in that block |
| Marker block | A line of a heading's marker block (001 placement) | Mentions in the section and its subsections |

```markdown
## Step 3 — Escalation
<!-- plumb:anchor step-3 -->
<!-- plumb:mention rule-reminders -->

If an invoice is still unpaid 21 days after the first reminder (rule-reminders), hand it to the
finance lead.

The weekly report lists proc-archiving<!-- plumb:mention proc-archiving --> runs as well.
```

- A marker block that contains only mention markers needs no anchor marker; a heading with reference
  markers still needs one (001).
- A `plumb:mention` HTML block outside a marker block, or one under a level-1 heading, is
  `marker.misplaced` / `marker.level1`; a `plumb:mention` comment that does not parse is
  `marker.malformed` (001 codes, unchanged).
- Any other inline `plumb:` comment stays `marker.misplaced`.
- A mention marker is not a reference: no edge, no constraint count, no `refs` entry.
- A marker whose target is unknown or ambiguous, that covers no mention, or whose mentions are all
  linked is **unused**: listed by `plumb mentions --all`, never a finding.
- `plumb rename-id` rewrites the address in both forms in the same step as reference markers.

## `[[constraints]]` suggestions (FR-023)

`plumb ref-profile` prints suggestions in exactly the existing constraint syntax, to copy:

```toml
[[constraints]]
description = "No document of type control has a reference of type enhances to a document of type control (observed by plumb ref-profile)."
from = "control"
to = "control"
selector = "enhances"
forbid = true
```

Key order: `description`, `from`, `to`, `selector`, then `min`, `max` or `forbid`. Strings are TOML
basic strings with 001's escaping. The schema-toml grammar for constraints is unchanged.
