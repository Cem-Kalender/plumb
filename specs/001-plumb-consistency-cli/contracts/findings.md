# Contract: Finding Rule Codes

Rule codes are part of the output contract (Principle IV): codes are only added, never renamed or
reused. Every finding has `path`, `line`, `rule`, `value`, `message` and `fix`; `suggestion` is
present when a deterministic hint exists (research R14). All findings are errors.

| Code | Trigger | Suggestion |
|------|---------|------------|
| `file.encoding` | File or path is not valid UTF-8. | — |
| `frontmatter.missing` | Corpus file without a frontmatter block. | — |
| `frontmatter.malformed` | YAML does not parse. | — |
| `frontmatter.unsupported` | Anchors, aliases, tags, complex keys, multiple documents. | — |
| `frontmatter.duplicate-key` | Same key twice. | — |
| `field.missing` | Required field absent. | — |
| `field.invalid` | Value does not match the field kind. | closest enum value |
| `field.unknown` | Key not declared for the doc type. | closest field name |
| `id.missing` | No `id`. | — |
| `id.format` | `id` does not match `<prefix>-<slug>` for its type. | corrected ID |
| `id.duplicate` | Same ID in more than one file (one finding per file; `related` lists the others). | — |
| `type.missing` / `type.unknown` | No `type` / unknown doc type. | closest type |
| `ref.unknown-target` | Target ID never in the lock and not in the corpus. | closest ID |
| `ref.ambiguous-target` | Target is an ID declared by more than one file, or an anchor declared more than once in its file; the reference is not used. | — |
| `ref.deleted-target` | Target absent now but present in the committed lock (FR-009a). Message includes the last path. | `plumb rename-id …` when the anchor exists in exactly one other file |
| `ref.unknown-anchor` | Target file exists, anchor does not (and not in lock). | closest anchor in that file |
| `ref.unknown-type` | Reference type not in schema. | closest type |
| `ref.malformed` | Target not `<id>[#<anchor>]`; `refs` not a map of lists. | — |
| `ref.self` | Source equals target, or a section targets its own file or enclosing section. | — |
| `marker.malformed` | `plumb:` comment that does not parse. | — |
| `marker.misplaced` | Marker outside a heading's marker block. | — |
| `marker.level1` | Marker under a `#` heading. | move to frontmatter `refs` |
| `anchor.format` | Anchor does not match the anchor format. | corrected anchor |
| `anchor.multiple` | Two anchor markers under one heading. | — |
| `anchor.required` | Reference markers without an anchor marker. | — |
| `anchor.duplicate` | Same anchor twice in one file. | — |
| `constraint.min` / `constraint.max` | Cardinality constraint violated (FR-013a). `value` is the actual count. | — |
| `constraint.forbid` | Direction constraint violated. Reported at the reference. | — |
| `cycle` | Disallowed cycle component (FR-018a). One finding per component at its smallest member; `related` holds the example cycle. | — |
| `term.duplicate` | Same normalized term (see data-model.md `TermsDef`) declared in more than one file. One finding per term, at its first declaration in (`path`, `line`) order, `value` as written there; `related` lists every other declaration (including a second one in the same file). A term declared more than once in a single file only is not a finding (FR-036: "in different files"). | — |
| `acks.not-canonical` | `plumb.acks` unsorted, with duplicate lines, or with a misplaced header (for example after a union merge). | `plumb ack --normalize` |
| `acks.conflict` | Two `plumb.acks` entries with the same (dependent, dependency, fp) but different content. | — |
| `acks.malformed` | A `plumb.acks` line that is not a valid entry. | — |

Suggestions follow the local rule (research R14): a suggestion must (a) make the reported finding go away when applied, and (b) not cause a new finding at the same spot: same reference (incl. its constraint.forbid, ref.self, ambiguity, unknown target/anchor), same frontmatter key or field (incl. duplicate key and the field's value kind/enum/date), same anchor or ID (incl. duplicates), and (c) for an id.format or anchor change on an address that other documents reference, suggest the `plumb rename-id <old> <new>` command instead of a hand edit (or no suggestion if rename-id cannot apply). Cascades elsewhere (e.g. a repaired type exposing field checks, constraint.min/max of a now-checkable document, newly checkable unsourced refs) are allowed and must be documented in R14.

Findings are sorted by (`path`, `line`, `rule`, `value`).
