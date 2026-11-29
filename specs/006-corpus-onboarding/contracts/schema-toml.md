# Contract: `plumb.toml` additions (names table form, numberings, example schema)

Covers FR-008, FR-027, FR-028, FR-030, FR-034, FR-050. Delta to 001's
[schema-toml.md](../../001-plumb-consistency-cli/contracts/schema-toml.md) and 003's
[syntax.md](../../003-agent-knowledge-access/contracts/syntax.md); everything else is unchanged.
Schema errors exit 3 with `errors[].code` and, where a close name exists, a suggestion.

## Scope lists (shared by names and numberings)

A scope is a list of strings; each is either a corpus-relative path glob (001's `[corpus]` glob
syntax, matched against the mentioning file's corpus path) or `type:<doc_type>` (the mentioning
file's document type). A file is in scope when any element matches. An empty list is a schema
error (`empty-scope`); omit the key for "whole corpus".

## `[mentions] names`: table form (FR-027)

```toml
[mentions]
addresses = "see-also"
names = [
  "code",                                                    # 003 form: whole corpus, exact
  { field = "label", scope = ["policies/**", "type:rule"], case = "ignore" },
]
```

| Key | Required | Meaning |
|-----|----------|---------|
| `field` | yes | as 003: a declared field, not the terms field |
| `scope` | no | where the names are matched (mentioning files); default whole corpus |
| `case` | no | `exact` (default; byte-exact) or `ignore` (001 term normalization on both sides: Unicode default lowercase, whitespace runs as one space) |

A field may appear once (string or table): `duplicate-name-field`. Unknown keys: `unknown-key`;
bad `case`: `invalid-value`; unknown `type:`: `unknown-doc-type`.

Resolution (FR-028): for an occurrence in file F, the candidates are the documents carrying the
value through a name source whose scope contains F. One → `name` mention; more → ambiguous for
this scope set (listed once per (value, sorted candidate set)); none → no match.

## `[numberings.<name>]` (FR-030, FR-034, FR-050)

```toml
[numberings.adr]
description = "Architecture decisions. Cite a decision by its key, for example ADR-12."
pattern = "ADR-[1-9][0-9]*"
registers = ["decisions"]          # document IDs that define keys
register_types = []                # and/or document types whose documents define keys
scope = ["policies/**", "type:procedure", "CLAUDE.md"]   # citing files; default whole corpus
case = "exact"                     # or "ignore" (ASCII case folding of the key)
undefined = "advisory"             # or "finding"
entries = false                    # true: table-row and list-item definitions are entries (US6)
```

| Key | Required | Rule / error code |
|-----|----------|-------------------|
| `description` | yes | Principle II; `missing-description` |
| `pattern` | yes | regular expression in the subset below, matched as a whole token; `invalid-pattern` (with the parser's position), `pattern-matches-empty` |
| `registers`, `register_types` | at least one non-empty | an ID that names no document is the validation **finding** `numbering.unknown-register` (error; the schema is valid without the corpus); a type that is not declared is a schema error (`unknown-doc-type`, exit 3) |
| `scope` | no | scope list |
| `case` | no | `exact` / `ignore`; `ignore` folds ASCII letters only (keys are identifiers) |
| `undefined` | no | `advisory` (default) / `finding` |
| `entries` | no | `false` (default) / `true`; with `true`, a pattern that can match characters outside `[A-Za-z0-9._-]` is `entries-key-alphabet` |

The numbering name is `[a-z0-9]+(-[a-z0-9]+)*` (`invalid-name`). Two numberings may share
registers. A numbering name is also the prefix of `to` for undefined citations in
`plumb.notlinks` (`adr:ADR-100`).

### Pattern subset

Grammar (parsed by plumb's own subset parser, research R6):

```text
pattern     = branch *("|" branch)
branch      = 1*piece
piece       = atom [quantifier]
quantifier  = "?" | "*" | "+" | "{" m "}" | "{" m "," n "}"      ; m <= n <= 64, greedy only
atom        = literal | "." | class | "\d" | escaped | "(" pattern ")"
literal     = printable ASCII except  . [ ] ( ) { } | ? * + \ ^ $  and space
escaped     = "\" one of  . [ ] ( ) { } | ? * + \ - ^ $
class       = "[" ["^"] 1*(char | char "-" char | "\d") "]"
char        = printable ASCII except space, "]", "\" and "-"
            | "\" one of  ] \ - ^ [            ; escaped inside a class
            ; "^" is literal except as the first character; a range needs lo <= hi
```

`.` is any printable ASCII character except space; `\d` is `[0-9]`; a negated class is its
complement within printable ASCII except space. Everything else (`^`, `$`, `\b`, `\w`, `\s`,
`\D`, `\p`, other escapes, `(?…)` flags or groups, lazy quantifiers, `{m,}`, non-ASCII
characters) is `invalid-pattern` with the 1-based character position. A pattern that can match
the empty string is `pattern-matches-empty`. Keys are at most 64 characters long.

With `case = "ignore"`, every ASCII letter in literals and classes matches both cases;
non-ASCII characters never match, so look-alikes such as U+212A KELVIN SIGN do not match `k`.
For a class, plumb first takes its member set as written (ranges expanded), adds the other case
of every letter in it (non-letters unchanged), and only then complements a negated class within
printable ASCII except space. Examples: `[^a-z]` with `ignore` matches neither `b` nor `B`;
`[Z-a]` (`Z`, the six punctuation characters between, and `a`) with `ignore` matches `Z`, `z`,
`a`, `A` and that punctuation, but not `b` or `B`.

Matching is **leftmost-longest at each position**: at each token start (003/FR-001 boundaries:
neighbours are not ASCII letter, digit, `-`, `_`), every candidate end that is a token boundary
within 64 characters is tested with the whole pattern, longest first; the first full match is the
key there, and scanning continues after it. (So with `ADR-1|ADR-12`, `ADR-12` matches `ADR-12`.)
Accepted patterns are compiled to an anchored `regex` with ASCII-only classes; the same input
always gives the same matches.

`entries-key-alphabet` (with `entries = true`): the set of characters the pattern can match,
computed from the parsed pattern, must be within `[A-Za-z0-9._-]`.

### Definitions (FR-031)

In a register document, at top level (001's container rule: not inside a blockquote, list item
of another definition's nested content, or footnote):

| Form | Definition when | Key position |
|------|-----------------|--------------|
| table row (not the header row) | the first cell's text, trimmed, starts with a pattern match followed by a token boundary | the match |
| list item (top-level list) | the item's first paragraph text, trimmed, starts with a match followed by a token boundary | the match |
| heading (levels 2–6 only; a level-1 heading is the document title) | the heading text, trimmed, starts with a match followed by a token boundary | the match; never an entry node or an address, also with `entries = true`; a citation of it resolves to the innermost addressable item containing the heading (contracts/syntax.md) |

Emphasis, code spans and links around the key are allowed (`**ADR-12**`, `[ADR-12](#x)`): the
text is the rendered inline text. A key defined twice in one register: `numbering.duplicate` at
both lines. A key in a register at any other position is a citation.

## Example schema (FR-008)

`examples/schema/plumb.toml`:

```toml
[corpus]
include = ["**/*.md"]
exclude = ["README.md", "drafts/**", "**/.*/**"]

[doc_types.instructions]
description = "Agent instruction file (CLAUDE.md, AGENTS.md, GEMINI.md). Points agents to the documents they must read; plumb plugin may append its block at the end, below your text."
id_prefix = "agent"
dir = "."
[doc_types.instructions.fields.title]
description = "What the instructions cover."
required = true
kind = "string"
```

`dir = "."` means the corpus root (instruction files live at the root or in the directory they
govern; `dir` is only where `plumb new` writes and what the guide shows). `plumb new` is fixed so
that `dir = "."` writes `<slug>.md` at the corpus root instead of failing (research R16). The TOML
block above replaces the example in 001's contracts/schema-toml.md byte for byte (the test
`example_schema_matches_contract`), and every fixture schema follows it (T022a). There is no
example corpus in `examples/`; instruction-file examples are in `tests/fixtures/instruction-files/`
and `tests/fixtures/onboarding/`.
