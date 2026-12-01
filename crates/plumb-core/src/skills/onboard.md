# plumb: onboarding

{{preamble}}

Use this skill to set up plumb in a repository that has markdown documents and no `plumb.toml`.
plumb drafts the starting point; you supply the judgment. Every spot that needs a decision stays
listed until it is decided, and `plumb status` names the next step at any point.

## 1. Survey

Look at the repository before running anything: which folders hold markdown, which frontmatter
the files already have, which instruction files exist (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`),
and which folders are generated, vendored or throw-away.

## 2. Draft the schema

Run `plumb init` in the repository root. It writes `plumb.toml`: one document type per folder
that holds markdown, `instructions` for the instruction files, fields from the frontmatter keys
in use, the reference types `requires` (hard) and `see-also` (soft), and exclusions for dot
folders, git-ignored paths and symbolic links. It lists the groups, the exclusions and the next
steps. When a `plumb.toml` already exists in a parent directory, `plumb init` refuses; run
`plumb init --root .` to start a separate corpus here.

- On exit 1 with `unparsed` files: their frontmatter cannot be parsed. Fix each file, then add
  its keys to the draft by hand, or delete `plumb.toml` and run `plumb init` again.
- On exit 5: a file could not be read or is not UTF-8. Fix or exclude it (the error names it),
  then edit the draft, or delete `plumb.toml` and run `plumb init` again.

At any point, run `plumb status`: it names the next step and the command for it.

## 3. Decide the draft

`plumb validate` lists every open decision as a `schema.draft` finding: the line in
`plumb.toml`, the table and the question. For each one, decide, edit the table, then delete its
`draft` line. Ask the user when only the user can decide.

- Document types: say what the documents are and when to use the type, in its `description`.
  Rename, merge or exclude folder types as the documents require. Decide each type's
  `id_prefix` now: every ID starts with it, so it must be final before any file gets an ID.
- Fields: say what each one records; keep or remove it; set `required` and `kind`.
- Reference types: keep, rename or replace `requires` and `see-also`. A reference type is hard
  only when a change to the target may require changing the source.
- `[corpus]`: confirm the scope. The question names the files whose frontmatter needs a fix
  first (for example a `type` key from another tool that differs from the folder's type).

Optional parts of the schema, written as the repository's own skill shows them (syntax there):
registers whose numbered keys documents cite (`[numberings]`), sub-projects whose files write
paths relative to their own folder (`[mentions] path_roots`), and defined terms (`[terms]`).

Keep `.claude/**` and `.agents/**` out of the corpus (in `exclude`): `plumb plugin` writes there
and refuses with `plugin-in-corpus` when those files are part of the knowledge base.

## 4. IDs for every file

`plumb validate` lists every file without frontmatter (`frontmatter.missing`) or without an ID
(`id.missing`). Add the frontmatter to each one as the finding's fix says: `id` (the type's
`id_prefix`, a hyphen and a slug of the file name), `type` (the document type) and `title`
(from the first heading). Start with the instruction files. A file that already has an `id`
from another tool keeps it only when it starts with the type's prefix; otherwise rename it.

## 5. Validate until clean

Run `plumb validate` and fix every finding until it reports none. Each finding names the file,
the line, the rule and a fix.

## 6. Link the documents

References come only from your decisions; plumb suggests candidates where the text names another
document, section or path:

{{mention-review}}

## 7. Lock

Run `plumb check`, then `plumb lock`. The lock records the reviewed state; later changes are
checked against it.

## 8. Connect the agent

Restart an MCP server for plumb that was started before `plumb init`: its instructions are fixed
when it starts. Then run `plumb plugin` to connect the agent host (`plumb plugin --host all` for
every host plumb knows); it writes the hooks, the MCP server and the repository's own skill,
generated from `plumb.toml`.

## 9. CI

Run `plumb check` and `plumb lock --check` in CI, so a change that leaves the knowledge base
inconsistent or the lock out of date fails the build.
