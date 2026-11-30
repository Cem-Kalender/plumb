# Data model: register precision (007)

Delta to 006's [data-model.md](../006-corpus-onboarding/data-model.md). Types are in
`plumb-core`; names follow the code.

## Schema (`schema/mod.rs`)

| Type / field | Change | Validation (contracts/schema-toml.md) |
|--------------|--------|----------------------------------------|
| `DefiningForm` | NEW enum: `TableRow`, `ListItem`, `Heading`, `EmphasisLine`; TOML names `table-row`, `list-item`, `heading`, `emphasis-line` | unknown name → `invalid-value` with suggestion |
| `Numbering.forms: BTreeSet<DefiningForm>` | NEW; default `{TableRow, ListItem, Heading}` when the key is absent | empty or repeated → `invalid-value` |
| `Numbering.sections: BTreeSet<Address>` | NEW; each a section address; default empty (no restriction) | not a section address, empty or repeated → `invalid-value` |
| `PathRoot { dir: String, description: String }` | NEW | `dir` → `invalid-path` / `missing-key`; description → `missing-description`; unknown key → `unknown-key` |
| `MentionsConfig.path_roots: Vec<PathRoot>` | NEW; sorted by `dir`; default empty | duplicate `dir` or empty list → `invalid-value` |

`forms_declared` is not stored: the guide renders forms only when `forms` differs from the
default set (so writing the default explicitly is the same as omitting it).

## Numbering compilation (`numbering.rs`)

| Type / field | Change |
|--------------|--------|
| `CompiledNumbering.forms` | NEW: copy of `Numbering.forms` as a bit set |
| `CompiledNumbering.sections: BTreeMap<String, BTreeSet<String>>` | NEW: register document ID → anchors |
| `defining_form(n, doc, block) -> Option<DefiningForm>` | CHANGED: form membership and section filter (research R1, R2) |
| `Definition.defining_form: DefiningForm` | NEW; `Definition.form` (the `BlockForm`) stays, so consumers that test `BlockForm::Heading` (`mentions.rs` `definition_item`, `parse/mod.rs` entries) are unchanged: an emphasis-line definition has `BlockForm::Paragraph` and is not a heading |

A block counts for N in document `d` when: `block.top_level`; its `DefiningForm` (from
`BlockForm` plus, for a `Paragraph`, `lead_emphasis.is_some()`) is in `N.forms`; and, when
`N.sections` has `d.id`, some section `s` of `d` with `s.anchor` in that set, declared once in
`d`, has `s.range.contains(block.range.start)`.

## Parsing (`parse/markdown.rs`, `parse/mod.rs`)

| Type / field | Change |
|--------------|--------|
| `TextBlock.lead_emphasis: Option<Range<u32>>` | NEW: block-text range of the paragraph's first inline element when it is emphasis or strong emphasis (outermost element); `None` for every other block (research R3) |
| `TextBlock.title_emphasis: Option<Range<u32>>` | NEW in 0.1.4 (FR-010 amendment): for a paragraph whose first inline element starts with strong emphasis (a title, no line break inside it) and whose first line break lies outside every inline element, with no line ending in the paragraph's source before that break (any inline construct whose source spans a line ending, such as a multi-line code span, HTML, comment or link destination, title or label, cancels it), the block-text range of the second line's first inline element when it is emphasis or strong emphasis; `None` otherwise. `defined_key` tries `lead_emphasis` first, then the match starting in `title_emphasis` and ending within it, whose source offset must lie before `title_line_end` (the key starts on the second physical line) |
| `TextBlock.title_line_end: usize` | NEW in 0.1.4: with `title_emphasis`, the source offset of the end of the paragraph's second physical line (its line ending, or the source end); 0 otherwise |
| `Entry.range` | for an emphasis-line definition: paragraph start to the next heading start, the next counting definition block start of any numbering of the document, or the document end (research R4) |
| `parse_document_with(path, content, schema, numberings)` | CHANGED: keeps the entries-only numbering list (entries, misplaced-marker condition) and also receives the other compiled numberings, whose definitions it computes only for a document that is a register of an `entries = true` numbering with `emphasis-line` in its forms (entry ends need every counting definition there; research R4) |

## Mentions (`mentions.rs`)

| Item | Change |
|------|--------|
| `resolve_path(index, roots, from, c)` | CHANGED: step 2 with the nearest containing root (research R6) |
| `MentionIndex.path_roots: Vec<String>` | NEW: `dir`s sorted by descending length |

## Validation (`validate/`)

| Rule code | Module | Location |
|-----------|--------|----------|
| `RuleCode::NumberingUnknownSection` → `numbering.unknown-section` | `validate/numbering.rs` | `plumb.toml`:1 |
| `RuleCode::PathRootUnknown` → `path-root.unknown` | `validate/path_roots.rs` (NEW) | `plumb.toml`:1 |

## State transitions

None. No new file, no lock or snapshot format change; entry lines for emphasis-line entries use
006's format.
