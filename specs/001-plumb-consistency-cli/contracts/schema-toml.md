# Contract: `plumb.toml`

Covers FR-001–FR-004, FR-013a, FR-018a, FR-036, FR-043. The schema is the single source of truth
(Principle II). Unknown keys, missing descriptions and inconsistent definitions are schema errors:
every command exits with code 3 before reading the corpus.

## Example schema (policy knowledge base)

```toml
schema_version = 1

[corpus]
include = ["**/*.md"]
exclude = ["README.md", "drafts/**", "**/.*/**"]

[id]
slug_max_len = 60

[anchor]
max_len = 40

[terms]
field = "defines"
description = "Terms this document is the single authoritative definition of."

[doc_types.regulation]
description = "External law or regulation, quoted or summarized. Use for text the organization does not control."
id_prefix = "reg"
dir = "regulations"
[doc_types.regulation.fields.title]
description = "Official short title."
required = true
kind = "string"

[doc_types.rule]
description = "An internal rule that implements one or more regulations."
id_prefix = "rule"
dir = "rules"
[doc_types.rule.fields.title]
description = "Short imperative title."
required = true
kind = "string"

[doc_types.procedure]
description = "Step-by-step instructions that carry out rules."
id_prefix = "proc"
dir = "procedures"
[doc_types.procedure.fields.title]
description = "Task-oriented title."
required = true
kind = "string"

[doc_types.definition]
description = "The single authoritative definition of one or more terms."
id_prefix = "def"
dir = "definitions"
[doc_types.definition.fields.title]
description = "The primary term."
required = true
kind = "string"

[doc_types.instructions]
description = "Agent instruction file (CLAUDE.md, AGENTS.md, GEMINI.md). Points agents to the documents they must read; plumb plugin may append its block at the end, below your text."
id_prefix = "agent"
dir = "."
[doc_types.instructions.fields.title]
description = "What the instructions cover."
required = true
kind = "string"

[ref_types.requires]
description = "The source is only correct if the target stays as it is. Use when a change in the target may require changing the source."
class = "hard"

[ref_types.uses-term]
description = "The source uses a term defined by the target. Informational."
class = "soft"

[ref_types.see-also]
description = "Related reading. Informational."
class = "soft"

[[constraints]]
description = "Every procedure carries out at least one rule."
from = "procedure"
to = "rule"
selector = "requires"
min = 1

[[constraints]]
description = "Regulations never depend on internal procedures."
from = "regulation"
to = "procedure"
selector = "class:hard"
forbid = true

# Optional: report text that names a document or a defined term without a declared reference
# (`plumb mentions`). Uncomment to enable; see docs/mentions.md.
# [mentions]
# addresses = "see-also"   # suggested type for address, name, key and path mentions
# terms = "uses-term"      # term mentions (needs [terms]); suggested type
# quiet_terms = ["Batch"]  # declared terms whose mentions are not reported (needs terms)
# names = ["code", { headings = true }]  # field values and section titles that name their item;
#                          # a title is a name only when no other heading has it
# quiet_names = ["Layout"] # names whose mentions are not reported (needs names)

# Optional: files another tool generates (read like every corpus file, never written by plumb;
# 0.1.10). Uncomment under [corpus] above; see docs/onboarding.md.
# generated = ["api/**"]

# Optional: a reference type that states replacement (`replaces = true`, default false). A
# reference of this type states that its source replaces its target; the target, and everything
# inside it, is superseded: a hard reference to it is the error `ref.superseded` naming the
# replacement, and `impact`, `requirements` and `graph` show `superseded_by`. Keep it soft, so
# the replaced item stays readable without making anything stale. plumb never infers the status
# from words ("replaced by", "withdrawn") or table columns. Uncomment to enable.
# [ref_types.supersedes]
# description = "The source replaces the target; the target is no longer in force."
# class = "soft"
# replaces = true
```

## Keys

| Key | Required | Meaning |
|-----|----------|---------|
| `schema_version` | yes | Format version of this file. Currently `1`. |
| `corpus.include` / `corpus.exclude` | no | Glob patterns relative to the corpus root (`*` does not cross `/`; `**` does). Default include: `**/*.md`, default exclude: none. Discovery has **no built-in exclusions**: hidden directories such as `.git` and `.claude`, build output and vendored files are part of the corpus unless the schema excludes them (the example excludes hidden directories with `**/.*/**`). A directory is skipped without being read only when an exclude pattern `P/**` covers it. |
| `id.slug_max_len` | no | Default 60. |
| `anchor.max_len` | no | Default 40. |
| `terms.field`, `terms.description` | no | Enables duplicate-definition checks (FR-036). |
| `doc_types.<name>` | ≥1 | `description`, `id_prefix` (unique; must match `[a-z0-9]+(-[a-z0-9]+)*`, because IDs are `<id_prefix>-<slug>` and must be valid addresses), `dir` (where `plumb new` puts files; a relative path with `/` separators that stays inside the corpus: not empty, no leading `/`, no drive letter or `\`, no `..` segment), `fields`. Doc-type names have no grammar rule. |
| `doc_types.<name>.fields.<field>` | no | `description`, `required` (default false), `kind` (required): `string`, `string-list`, `date` (`YYYY-MM-DD`), `enum` with `values`. Field names have no grammar rule beyond the reserved keys. |
| `ref_types.<name>` | ≥1 | `description`, `class` (`hard`/`soft`), `allow_cycles` (default `false`), `replaces` (default `false`; 012 FR-050: a reference of this type states that its source replaces its target; the target and everything inside it are superseded, a hard reference to them is `ref.superseded`, and `impact`, `requirements` and `graph` show `superseded_by`; any value but a boolean is `invalid-value`). Names must match the marker keyword grammar `[a-z0-9]+(-[a-z0-9]+)*`; `anchor` is reserved. |
| `[[constraints]]` | no | `description`, `from`, `to`, `selector` (`<ref-type>` or `class:hard`/`class:soft`), and exactly one of `min`, `max` or `forbid = true`. |

Reserved frontmatter keys: `id`, `type`, `refs`, and the terms field.

## Derived uses

| Consumer | What it reads |
|----------|---------------|
| Validation | Everything. |
| `plumb new` | `doc_types` (`id_prefix`, `dir`, required fields). |
| `plumb link` | `ref_types`. |
| Graph and impact | `ref_types.*.class`. |
| Cycle check | `ref_types.*.allow_cycles`. |
| `ref.superseded`, `superseded_by` (012) | `ref_types.*.replaces`. |
| `plumb guide` | Every `description`, plus the marker and frontmatter syntax. |
