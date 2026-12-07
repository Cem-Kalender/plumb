# Contract: `plumb.toml` additions

Delta to 006's and 007's schema-toml contracts. Schema errors exit 3 with `errors[].code` and, where
a close name exists, a suggestion; existing codes only. Each key belongs to one story.

## US2: `[mentions] unresolved_paths`

| Value | Meaning | Errors |
|-------|---------|--------|
| `"advisory"` (default) | unresolved and ambiguous paths are listed only | other value or type: `invalid-value` |
| `"finding"` | `path.unresolved`, `path.ambiguous` are validation errors (spec FR-014) | |

## US3: `[numberings.<name>] binds` and `ambiguous`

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
binds = ["doc:procedure-intake"]
ambiguous = "finding"
```

| Key | Values | Errors |
|-----|--------|--------|
| `binds` | non-empty list of distinct entries: a glob (`[corpus]` syntax), `type:<doc_type>`, `doc:<doc-id>`, `doc:<doc-id>#<anchor>` | not a list, empty, repeated entry, malformed glob, `doc:` value not a file or section address: `invalid-value`; undeclared type: `unknown-doc-type` |
| `ambiguous` | `"advisory"` (default), `"finding"` | other value: `invalid-value` |

Regions: glob or type → the matching corpus files; `doc:<id>` → that document; `doc:<id>#<anchor>`
→ that section's range (heading to the next heading of the same or higher level). A is inner to B
at a position when both contain it and A ⊊ B on the corpus (document sets as sets; a section range
is a strict part of its document; ranges of one document by containment). Spec FR-022 gives the
numberings read at a key token.

**`numbering.unknown-bind`**: one per (numbering, entry) with an empty region, sorted with every
other finding (`sort_findings`: path, line, rule, value, message); path `plumb.toml`, line 1,
value the entry; message "`binds` entry `<entry>` of numbering `<name>` names no part of the
corpus: <reason>" (reasons: "no document has the ID `<id>`", "`<id>` declares no anchor
`<anchor>` (or declares it twice)", "`<id>` is not a unique document ID", "no corpus file matches
it"); fix "set `binds` of [numberings.<name>] to a document, section, glob or type of the corpus, or remove the
entry"; hint the closest document ID or anchor (`null` for glob and type entries).

**`citation.ambiguous`**: per ambiguous key occurrence with a candidate of a numbering with
`ambiguous = "finding"`; the occurrence, value the key as written; message "`<key>` has several
definitions for this file: <addresses, sorted>"; fix "write the entry or section address, or bind
the region to one numbering with `binds`".

**`rename-id`**: refuses (exit 1, nothing changed, rule `numbering.unknown-bind`, value the old
address) to rename an ID or section address named in `binds`, after 006's `registers` and 007's
`sections` guards, with 007's wording ("… is named in `binds` of [numberings.<name>] …").

## US4: `[mentions] names` heading entry and `code_spans`

| Key | Values | Errors |
|-----|--------|--------|
| `names` entry `{ headings = true, scope?, case? }` | `scope`, `case` as 006 | `headings` not `true`, `headings` with `field`, a second `headings` entry: `invalid-value`; unknown key: `unknown-key` |
| `code_spans` | boolean, default `false` | non-boolean: `invalid-value` |

## Unchanged

`path_roots` keeps 007's keys and errors (its meaning: spec FR-006). `examples/schema/plumb.toml`
and every pre-008 fixture schema are unchanged.
