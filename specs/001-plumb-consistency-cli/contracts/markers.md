# Contract: Knowledge File Syntax

Covers FR-005–FR-008, FR-036. Authors are agents; humans read raw diffs.

## Frontmatter

A knowledge file starts with a YAML block delimited by `---` lines at byte 0.

```yaml
---
id: proc-invoice-approval
type: procedure
title: Invoice approval
defines:
  - approval threshold
refs:
  requires:
    - rule-payment-terms
    - rule-payment-terms#grace-period
  uses-term:
    - def-invoice
---
```

| Key | Rule |
|-----|------|
| `id` | Required. `<id_prefix>-<slug>`, slug `[a-z0-9]+(-[a-z0-9]+)*`. |
| `type` | Required. A doc type from the schema. |
| `refs` | Optional. Map: reference type → list of targets `<id>[#<anchor>]`. File-level references (FR-007a). |
| terms field | Name set by the schema (`defines` in the example). List of declared terms (FR-036). |
| other keys | Must be declared fields of the doc type. |

YAML subset (research R2): one document, no anchors/aliases, no tags, no duplicate keys, no
complex keys. Violations are `frontmatter.*` findings.

`refs` lists are kept in the order written; plumb sorts them only when it writes them (`link`,
`rename-id`), and then only the list it writes into. plumb rewrites `refs` only as a block map of
block lists (or one-line flow lists) without comments or blank lines inside; otherwise the command
is refused and nothing is written. Fingerprints ignore `id` and `refs` (FR-020d).

## Markers

Grammar (whitespace inside the comment is insignificant, FR-020a):

```text
marker        = "<!--" ws "plumb:" keyword ws1 argument ws "-->"
keyword       = "anchor" | ref-type-name
argument      = anchor-id                      ; when keyword = "anchor"
              | doc-id [ "#" anchor-id ]       ; otherwise
ref-type-name = [a-z0-9]+ ( "-" [a-z0-9]+ )*
```

Examples:

```markdown
## Grace period
<!-- plumb:anchor grace-period -->
<!-- plumb:requires reg-late-payment-act#article-4 -->
<!-- plumb:uses-term def-invoice -->

Invoices paid within 14 days of the due date incur no penalty.
```

### Placement (FR-007c)

- A marker block starts on the first non-blank line after a heading of level 2–6 and contains
  only marker lines and blank lines. It ends at the first other content.
- Only top-level headings form sections and marker blocks. A heading nested in a container
  (blockquote, list item, footnote, definition list, …) is content of the enclosing section:
  it neither starts nor ends a section, and any marker under or after it — including markers
  inside the container — is `marker.misplaced`.
- Each marker occupies its own line; the whole line, trimmed, must be exactly one marker.
- At most one `anchor` marker per heading. A heading with reference markers needs an anchor marker.
- Markers are recognized only in HTML blocks. Inline HTML comments, comments in code spans and
  comments in fenced or indented code blocks are not markers (FR-007e).
- Any HTML comment whose content starts with `plumb:` outside code must parse as a marker. The
  content is checked after trimming whitespace (including newlines) and the container prefixes
  (`>` and indentation) of continuation lines, so a multi-line `plumb:` comment inside a
  blockquote or list item is `marker.malformed`, never ignored.
- HTML comments that do not start with `plumb:` are ordinary content.

### Placement findings

| Situation | Rule code |
|-----------|-----------|
| Marker not in a heading's marker block | `marker.misplaced` |
| Marker under a level-1 heading | `marker.level1` (fix points to frontmatter `refs`) |
| Comment starting with `plumb:` that does not parse | `marker.malformed` |
| Second anchor under one heading | `anchor.multiple` |
| Reference markers without an anchor marker | `anchor.required` |
| Same anchor twice in one file | `anchor.duplicate` |
| Unknown reference type | `ref.unknown-type` |
