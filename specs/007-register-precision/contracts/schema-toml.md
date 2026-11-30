# Contract: `plumb.toml` additions (forms, sections, path roots)

Covers spec FR-001–FR-003, FR-010, FR-011, FR-020–FR-022. Delta to 006's
[schema-toml.md](../../006-corpus-onboarding/contracts/schema-toml.md); everything else is
unchanged. Schema errors exit 3 with `errors[].code` and, where a close name exists, a
suggestion. Existing codes are reused; no new schema error code is introduced.

## `[numberings.<name>]`: `forms` and `sections`

```toml
[numberings.adr]
description = "Architecture decisions, defined in the decision log table of docs/decisions.md. Cite a decision by its key, for example ADR-12."
pattern = "ADR-[1-9][0-9]*"
registers = ["decisions"]
forms = ["table-row"]                    # optional; default ["table-row", "list-item", "heading"]
sections = ["decisions#adr-log"]         # optional; default: whole register documents

[numberings.rfc]
description = "Billing service decisions; each is an emphasized line `*RFC-n · status*` followed by its text."
pattern = "RFC-[1-9][0-9]*"
registers = ["billing-decisions"]
forms = ["emphasis-line"]
entries = true
```

| Key | Required | Values | Errors |
|-----|----------|--------|--------|
| `forms` | no | non-empty list of distinct values from `table-row`, `list-item`, `heading`, `emphasis-line` | `invalid-value` for an empty list, a repeated value, or an unknown value (with the existing closest-name suggestion, e.g. `emphasis-lin` → `emphasis-line`); a non-list is `invalid-value` |
| `sections` | no | non-empty list of distinct 001 section addresses `<doc-id>#<anchor>` | `invalid-value` for an empty list, a repeated address, or a value that is not a section address (a file address `decisions`, an entry address `decisions@ADR-1`, a bare `#adr-log`, an invalid ID or anchor); a non-list is `invalid-value` |

Order in the TOML does not matter; both are sets (the guide renders `forms` in the order of the
table below and `sections` sorted).

### Definitions (replaces 006's "Definitions (FR-031)")

A block of a register document defines a key of numbering N when all hold:

1. its form is in N's `forms` (default: the first three forms below);
2. when N's `sections` names the document's ID, the block's start lies in the range of one of the
   named sections of that document (section range: heading start to the next heading of the
   same or higher level, subsections included); an anchor declared twice in the document names
   no section;
3. the 006 conditions for the form hold, or, for `emphasis-line`, those of
   [syntax.md](syntax.md) "Emphasis-line definitions".

| Form | Block | Key position |
|------|-------|--------------|
| `table-row` | top-level table row, not the header row; the first cell's text starts with a key token | the match (006) |
| `list-item` | top-level list item; its first paragraph's text starts with a key token | the match (006) |
| `heading` | heading of level 2–6; its text starts with a key token | the match (006) |
| `emphasis-line` | top-level paragraph whose first inline element is emphasis or strong emphasis whose text starts with a key token | the match ([syntax.md](syntax.md)) |

Any other key token at the start of a block of a register is a citation (006/FR-032, FR-033).
`numbering.duplicate`: as 006, over the definitions that count, whatever their forms.

### Validation finding `numbering.unknown-section`

For each (numbering, address) in `sections`, in (numbering, address) order, when the address's
document ID names no document, or names a document that is not a register of the numbering (by
`registers` or `register_types`), or the anchor is not declared in that document: one finding,
rule `numbering.unknown-section`, path `plumb.toml`, line 1, value the address, message
"section `<address>` of numbering `<name>` names no section of a register: <reason>" with the
reason "no document has the ID `<id>`", "`<id>` is not a register of the numbering" or "`<id>`
declares no anchor `<anchor>`"; fix "set `sections` of [numberings.<name>] to an anchored section
of one of its registers, or add the anchor marker under the heading of the definition section".
Hint (deterministic, `Pending::closest`), by reason: unknown ID → the closest document ID of the
corpus (as `numbering.unknown-register`); not a register → the closest ID among the numbering's
register documents (named in `registers` or of a type in `register_types`); missing anchor → the
closest anchor declared in that document. An anchor declared twice in the document is not reported
here (`anchor.duplicate` already is).

## `[mentions] path_roots`

```toml
[mentions]
addresses = "see-also"
path_roots = [
  { dir = "services/billing", description = "Billing service sub-project; its instruction file and docs write paths relative to services/billing." },
]
```

| Key | Required | Rule | Errors |
|-----|----------|------|--------|
| `path_roots` | no | non-empty list of tables | not a list of tables, or an empty list: `invalid-value` |
| `dir` | yes | one or more `/`-separated segments; a segment is not empty, `.` or `..`, and contains no whitespace, `\`, `*`, `?`, `[`, `]`, `:` or `#`; no leading or trailing `/` | missing: `missing-key`; malformed: `invalid-path`; the same `dir` twice: `invalid-value` |
| `description` | yes | non-empty after trimming (Principle II) | `missing-description` |
| other keys | — | — | `unknown-key` |

Matching is byte-exact (no case folding). Nested roots (`services` and `services/billing`) are
allowed; the nearest one is used ([syntax.md](syntax.md) "Path resolution").

### Validation finding `path-root.unknown`

For each declared root, in `dir` order, that contains no corpus file (no corpus path starts with
`dir + "/"`): one finding, rule `path-root.unknown`, path `plumb.toml`, line 1, value the `dir`,
message "path root `<dir>` contains no corpus file", fix "set `dir` to a directory of the corpus
that holds the sub-project's files, or remove the path root". Hint: the closest directory that
contains corpus files (`Pending::closest` over those directories).

## Example schema

`examples/schema/plumb.toml` is unchanged (none of the new keys is needed by default), so the
`example_schema_matches_contract` test and every fixture schema stay as they are.
