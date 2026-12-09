# Reference types

`[ref_types.<name>]` in `plumb.toml` declares the types of references documents may declare
(frontmatter `refs`, reference markers). The authoritative key list is
[the `plumb.toml` contract](../specs/001-plumb-consistency-cli/contracts/schema-toml.md); the
repository's own skill (`plumb guide`) describes each declared type for the agent.

- `class = "hard"`: a change in the target may require changing the source. Hard references are
  followed by `impact`, `requirements`, `stale` and the hooks.
- `class = "soft"`: related reading; never makes anything stale.
- `allow_cycles = true`: a dependency cycle through this (hard) type is no error.

## Superseded items (`replaces = true`)

A type with `replaces = true` (0.1.10) states that the source of each of its references replaces
the target:

```toml
[ref_types.supersedes]
description = "The source replaces the target; the target is no longer in force."
class = "soft"
replaces = true
```

```markdown
| B3 <!-- plumb:supersedes reg-dec@B1 --> | Ferries leave every half hour. |
```

- The target, and everything inside it (a document's sections, a section's entries), is
  **superseded**; its replacements are the sources of those references, sorted.
- A hard reference to a superseded item is the error `ref.superseded` at the reference, naming
  the replacements. Fix it by pointing the reference to a replacement (the finding suggests the
  first one that is not itself superseded and not in the referencing document) or by removing
  it. A reference whose own type has `replaces = true`, a reference from a superseded item, and
  a reference from a replacement or from inside one are no findings. Soft references to
  superseded items are never findings. No suggestion of any finding makes a reference
  `ref.superseded` (a `plumb rename-id` suggestion is checked for every reference it would
  rewrite).
- `impact`, `requirements` and `graph --format json` show the status as `superseded_by` (on the
  result for a superseded queried target, on each entry, on each graph node); text lines end with
  ` (superseded by <addresses>)`, also in the post-edit hook.
- Only declared references count: plumb reads no status from words ("replaced by",
  "withdrawn") or table columns. An item withdrawn without a successor is declared superseded by
  a `replaces` reference from the item that withdrew it.
- A reference that does not resolve (`ref.unknown-target`) or names its own source or a container
  of it (`ref.self`) supersedes nothing.
