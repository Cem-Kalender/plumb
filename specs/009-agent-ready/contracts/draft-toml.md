# Contract: the draft `plumb.toml` (009)

This is the layout and wording of the draft (spec FR-003 to FR-006 and FR-010). Values are TOML
basic strings. `<n>`, `<m>`, `<dir>` and `<paths>` are filled in as named. Lists of paths are
comma-separated and in byte order. Glob entries are escaped as FR-009 describes.

## Fixed texts

| Where | `description` | `draft` |
|-------|---------------|---------|
| header comment (first lines) | `# Draft written by \`plumb init\`. Decide every \`draft\` entry, edit the table, then delete the` / `# \`draft\` line. \`plumb validate\` lists the open ones; \`plumb skill onboard\` has the steps.` | — |
| `[corpus]` | (none) | `Confirm the scope: exclude vendored and throw-away files; list files another tool generates in [corpus] generated (read, never written by plumb); keep the knowledge to keep consistent.` (012 FR-046; 0.1.9 and earlier: `Confirm the scope: exclude generated, vendored and throw-away files; keep the knowledge to keep consistent.`), followed by the sentences below |
| folder type, not cut | `Markdown files in \`<dir>\` (<n> files).` | `Say what these documents are and when to use this type; rename, merge with another type, or exclude the folder.` |
| folder type, cut at `--depth` | `Markdown files in \`<dir>\` and below (<n> files).` | as above |
| root type `doc` | `Markdown files in the repository root (<n> files).` | as above |
| fallback `doc` (no other group) | `Documents of this repository; plumb new creates them in \`docs\`.` | `No markdown documents yet: say which kinds of documents this repository will hold, and add one type per kind.` |
| `instructions` | `Agent instruction files (CLAUDE.md, AGENTS.md, GEMINI.md) in any folder (<n> files).` | `Confirm: instruction files point agents to the documents they must read.` |
| field `title` (US1) | `Title of the document, from its first heading.` | — |
| field `title` (from US2) | `Title; \`plumb adopt\` takes it from the first heading.` | — |
| inferred field | `Frontmatter key found in <m> of <n> files.` | `Say what this field records.`, followed by ` Kinds found: <kinds>.` only in FR-004's last ("otherwise") case; a date plus other scalars is not mixed |
| `[ref_types.requires]` | `The source depends on the target.` | `Keep, rename or replace; hard means a change in the target may require changing the source.` |
| `[ref_types.see-also]` | `Related reading.` | `Keep, rename or replace; soft references never make anything stale.` |

`<kinds>` lists the kinds found, comma-separated, in the order date, string-list, scalar, other.

Counts agree with their noun: `(<n> files)` and `of <n> files` are written `(1 file)` and
`of 1 file` when `<n>` is 1 (decided while building US1; the same rule as every count in plumb's
text output).

The `[corpus]` question ends with one sentence for each list that is not empty:

- "Files whose frontmatter type differs from their group: <paths>."
- "Files that use refs, which plumb reads as references: <paths>."
- "Folders that cannot be a type directory (they contain : or \\) and are excluded: <paths>."
- "Files that already have an id from another tool (adopt skips them; an id without the type's prefix is an id.format finding): <paths>." (from US2; in US1 the sentence ends after "another tool" with ": <paths>.")
- In each of these sentences `<paths>` lists at most 10 paths in byte order; with more, the first 10 are followed by ", and <n> more".

## Example

The example repository has `docs/decisions/` (frontmatter `status`, `date`), `docs/guides/`,
`services/billing/docs/`, `README.md`, `CLAUDE.md`, `AGENTS.md`, `.github/` and a git-ignored
`build/`:

```toml
# Draft written by `plumb init`. Decide every `draft` entry, edit the table, then delete the
# `draft` line. `plumb validate` lists the open ones; `plumb skill onboard` has the steps.
schema_version = 1

[corpus]
include = ["**/*.md"]
exclude = ["**/.*/**", "**/.*", "build/**"]
draft = "Confirm the scope: …"

[doc_types.billing]
description = "Markdown files in `services/billing` and below (3 files)."
draft = "Say what these documents are …"
id_prefix = "billing"
dir = "services/billing"
[doc_types.billing.fields.title]
description = "Title of the document, from its first heading."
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
```

The ordering follows spec FR-010:

- `schema_version`;
- `[corpus]`;
- `[doc_types.*]`, each with its fields;
- `[ref_types.*]`.

Within a table, the keys come in the order shown: `description`, `draft`, then the others. The
exception is `[corpus]`, which has `include`, `exclude`, then `draft`. A field name that is not a
bare TOML key is written as a quoted key (`[doc_types.decisions.fields."Last Updated"]`), and
the `schema.draft` value spells it the same way.
