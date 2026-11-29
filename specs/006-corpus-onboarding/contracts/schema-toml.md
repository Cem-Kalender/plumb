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
entries = false                    # true: definitions are addressable entries (US6)
```

| Key | Required | Rule / error code |
|-----|----------|-------------------|
| `description` | yes | Principle II; `missing-description` |
| `pattern` | yes | regular expression in the subset below, matched as a whole token; `invalid-pattern` (with the parser's position), `pattern-matches-empty` |
| `registers`, `register_types` | at least one non-empty | IDs must exist in the corpus at validation time (`numbering.unknown-register` is a **finding**, not a schema error, because the schema is valid without the corpus); types must be declared (`unknown-doc-type`) |
| `scope` | no | scope list |
| `case` | no | `exact` / `ignore`; `ignore` folds ASCII letters only (keys are identifiers) |
| `undefined` | no | `advisory` (default) / `finding` |
| `entries` | no | `false` (default) / `true`; with `true`, a pattern that can match characters outside `[A-Za-z0-9._-]` is `entries-key-alphabet` |

The numbering name is `[a-z0-9]+(-[a-z0-9]+)*` (`invalid-name`). Two numberings may share
registers. A numbering name is also the prefix of `to` for undefined citations in
`plumb.notlinks` (`adr:ADR-100`).

### Pattern subset

Literals, `.`, character classes (`[A-Z]`, `[0-9]`, negated classes), the escapes `\d` and `\.`
(ASCII digits only), alternation `|`, groups `( )` (non-capturing semantics), and the
quantifiers `?`, `*`, `+`, `{m}`, `{m,n}`. No anchors (`^`, `$`, `\b`: matching is already whole
token), no backreferences, no lookaround, no Unicode classes, no flags. Matching is
leftmost-longest at token positions (003/FR-001 boundaries: neighbours are not ASCII letter,
digit, `-`, `_`). Implemented with a finite automaton (research R6); the same input always gives
the same matches.

### Definitions (FR-031)

In a register document, at top level (001's container rule: not inside a blockquote, list item
of another definition's nested content, or footnote):

| Form | Definition when | Key position |
|------|-----------------|--------------|
| table row (not the header row) | the first cell's text, trimmed, starts with a pattern match followed by a token boundary | the match |
| list item (top-level list) | the item's first paragraph text, trimmed, starts with a match followed by a token boundary | the match |
| heading (levels 1–6) | the heading text, trimmed, starts with a match followed by a token boundary | the match |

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
[doc_types.instructions.fields.title]
description = "What the instructions cover."
required = true
kind = "string"
```

`dir` is omitted for `instructions` (instruction files live in any directory). The example
corpus gains `CLAUDE.md` with frontmatter (`id: agent-claude`, `type: instructions`) whose text
points to documents by backticked path, so the example shows path mentions.
