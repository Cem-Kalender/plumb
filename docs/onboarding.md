# plumb: onboarding

This skill covers plumb's workflow. If the repository has plumb's own skill (a skill named `plumb`, written by `plumb guide` or `plumb plugin`), it is the authority on document types, fields, reference types and syntax; if not, `plumb guide --out <file outside the repository>` writes it once `plumb.toml` exists. If you read this from an installed skill file, run `plumb skill --install --check` once per session; on exit 1 run `plumb skill --install` (on exit 5, tell the user the file it names) and read the skill again.

Use this skill to set up plumb in a repository that has markdown documents and no `plumb.toml`.
plumb drafts the starting point; you supply the judgment. Every spot that needs a decision stays
listed until it is decided, and `plumb status` names the next step at any point.

## 1. Survey

Look at the repository before running anything: which folders hold markdown, which frontmatter
the files already have, which instruction files exist (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`),
and which folders are generated, vendored or throw-away.

## 2. Draft the schema

Run `plumb init` in the repository root. It writes `plumb.toml`: one document type per folder
with markdown, `instructions` for the instruction files, fields from the frontmatter keys in use,
the reference types `requires` (hard) and `see-also` (soft), and exclusions for dot folders,
git-ignored paths and symbolic links. It lists the groups (each with the
`plumb adopt <type> <pattern>` command that gives its files an ID), the exclusions and the next
steps. When a `plumb.toml` already exists in a parent directory, `plumb init` refuses: work in
that corpus instead, or run `plumb init --root .` to start a separate corpus here and add this
folder (`"<folder>/**"`) to the `exclude` list of the parent's `[corpus]`, so the parent's
`plumb validate` and `plumb check` do not report its files.

- On exit 1 with `unparsed` files: their frontmatter cannot be parsed. Fix each file, then add
  its keys to the draft by hand, or delete `plumb.toml` and run `plumb init` again.
- On exit 5: a file could not be read or is not UTF-8. Fix or exclude it (the error names it),
  then edit the draft, or delete `plumb.toml` and run `plumb init` again.

At any point, run `plumb status`: it names the next step and its command.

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

Optional parts let plumb find more relations; `plumb skill relate` ("Make plumb find more
relations") has their syntax: names and codes documents are cited by (`[mentions] names`,
`{ headings = true }` for section titles, `code_spans`), registers whose numbered keys documents
cite (`[numberings]`, `binds`, `ambiguous`), sub-projects whose files write paths relative to
their own folder (`[mentions] path_roots`), defined terms (`[terms]`), and strict paths
(`unresolved_paths`).

Keep `.claude/**` and `.agents/**` out of the corpus (in `exclude`): `plumb plugin` writes there
and refuses with `plugin-in-corpus` when they are in the corpus.

## 4. IDs for every file

`plumb adopt <type> <pattern>` gives the files of one document type their frontmatter: `id` (the
type's `id_prefix`, a hyphen and a slug of the file name), `type` and `title` (from the first
heading). It skips files that already have an `id`, and writes nothing when it refuses a file.
Run the commands `plumb init` listed, once the draft is decided, the instruction files first:

- Use the decided type names: skip the groups whose folder you excluded, and run the command of
  a merged group with the type it was merged into.
- When unsure of a command, rebuild its patterns, relative to the repository root and in single
  quotes: `'*.md'` for the root, `'<dir>/**/*.md'` for a folder that `plumb init` cut at
  `--depth`, `'<dir>/*.md'` for any other folder, and `'**/<name>'` for each instruction file
  name. In a folder name, write each of `*?[]{}\` as a one-character class (`[*]`), and a `'`
  as `'\''`.
- An instruction file (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`) is adopted only by a pattern that
  ends with its name; `'*.md'` skips it.
- On `adopt.slug-empty` or `adopt.collision`: rename the file, or write its `id` by hand, then
  run the command again (it skips files that have an `id`).
- On `adopt.type-conflict`: the file has a `type` key from another tool (the `[corpus]` draft
  entry lists these files). Rename or remove that key, then run the command again.
- Files that already have an `id` from another tool are listed in the `[corpus]` draft entry.
  Adopt skips them, so write their `type` (and `title`) by hand. An `id` without the type's
  prefix is then an `id.format` finding: give it a new ID with `plumb rename-id <old> <new>`,
  which also updates the references to it.

`plumb status` names `adopt` as the next step, with the folders that still have files without an
ID, until every file has one.

## 5. Validate until clean

Run `plumb validate` and fix every finding until none is left; each names the file, the line,
the rule and a fix.

## 6. Link the documents

References come only from your decisions; plumb suggests candidates where the text names another
document, section or path:

- Run `plumb mentions --review > review.jsonl` (MCP: `mentions` with `review: true`): one line per suggestion, with `"decision": null`.
- Decide every line: `"decision": "accept"` with a `"type"` (a reference type) when the text depends on or refers to the named item, hard or soft by decision rule 5; otherwise `"decision": "reject"` with a `"reason"`. Never reject to silence a real dependency. A line you leave out stays undecided.
- Run `plumb mentions --apply review.jsonl` (MCP: `mentions_apply` with the decisions). When any line is refused nothing is written: fix the listed lines and apply again. Applying the same file again changes nothing. A `plumb.notlinks` record left unused by a reject and a later accept of the same mention is removed by `plumb notlink --prune`.

A line of kind `unresolved` or `undefined` can only be rejected. Resolve an ambiguous path with
`/`, `./` or a mention marker in the same block.

Delete `review.jsonl` once it is applied; it is not part of the knowledge base. For relations the
text does not state, follow `plumb skill discover`.

## 7. Lock

Run `plumb check`, then `plumb lock`. The lock records the reviewed state; later changes are
checked against it.

## 8. Connect the agent

Restart a plumb MCP server started before `plumb init`: its instructions are fixed at startup.
Then run `plumb plugin --project`. For Claude Code it writes a plugin (hooks after each edit and
at the end of a turn, the MCP server, and the repository's own skill, generated from
`plumb.toml`) and the repository settings that enable it for everyone; plain `plumb plugin`
writes only the plugin folder, which Claude Code does not load by itself. Run
`plumb plugin --project --host all` instead to connect every host plumb knows.

For an agent host that `plumb plugin --host` does not know (an unknown value lists the known
ones), copy the output of `plumb skill edit` into the instruction file that host reads at every
session start. Without hooks nothing stops that agent from finishing with open items, so CI
(step 9) is the backstop.

## 9. CI

Commit `plumb.toml`, `plumb.lock`, `plumb.snapshot`, the `plumb.acks`, `plumb.escalations` and
`plumb.notlinks` files that exist, and what `plumb plugin` wrote. Then add the CI checks the
`plumb-maintain` skill lists (`plumb skill maintain`, section "CI"), so a change that leaves the
knowledge base inconsistent or the lock out of date fails the build.

## 10. Skills for every session

Run `plumb skill --install`. It writes plumb's skills (`plumb-onboard`, `plumb-relate`,
`plumb-discover`, `plumb-edit`, `plumb-maintain`) into the user-level skill folders of the agent
hosts plumb knows, so every session in every repository has them. From now on, follow
`plumb-edit` for every change to a document and `plumb-maintain` for schema changes, upgrades
and CI (without the installed skills: `plumb skill edit`, `plumb skill maintain`).
