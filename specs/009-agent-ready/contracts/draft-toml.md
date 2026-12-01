# Contract: the draft `plumb.toml` (009)

Layout (FR-005, FR-006, FR-010); values are TOML basic strings. Example for a synthetic
repository with `docs/decisions/` (frontmatter `status`, `date`), `docs/guides/`,
`services/billing/docs/`, `README.md`, `CLAUDE.md`, `AGENTS.md`, `.github/`, and a git-ignored
`build/`:

```toml
# Draft written by `plumb init`. Decide every `draft` entry, edit the table, then delete the
# `draft` line. `plumb validate` lists the open ones; `plumb skill onboard` has the steps.
schema_version = 1

[corpus]
include = ["**/*.md"]
exclude = ["**/.*/**", "**/.*", "build/**"]
draft = "Confirm the scope: exclude generated, vendored and throw-away files; keep the knowledge to keep consistent."

[doc_types.billing]
description = "Markdown files in `services/billing` and below (3 files)."
draft = "Say what these documents are and when to use this type; rename, merge with another type, or exclude the folder."
id_prefix = "billing"
dir = "services/billing"
[doc_types.billing.fields.title]
description = "Title; `plumb adopt` takes it from the first heading."
required = true
kind = "string"

[doc_types.decisions]
…
[doc_types.decisions.fields.date]
description = "Frontmatter key found in 4 of 4 files."
draft = "Say what this field records."
required = false
kind = "date"
…

[doc_types.doc]          # the root group
[doc_types.guides]
[doc_types.instructions]  # dir = "."

[ref_types.requires]
description = "The source depends on the target."
draft = "Keep, rename or replace; hard means a change in the target may require changing the source."
class = "hard"

[ref_types.see-also]
description = "Related reading."
draft = "Keep, rename or replace; soft references never make anything stale."
class = "soft"
```

The `[corpus]` question ends with one sentence per non-empty list (paths comma-separated, in
byte order): "Files whose frontmatter type differs from their group: <paths>." and "Files that
use refs, which plumb reads as references: <paths>."

Ordering follows spec FR-010: `schema_version`, `[corpus]`, `[doc_types.*]` with their fields,
`[ref_types.*]`; within a table the key order shown. With no
group except `instructions` (spec Edge Cases), a `doc` type with `dir = "docs"` and the draft of the spec's edge
case is added.
