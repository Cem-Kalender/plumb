# Onboarding an existing repository

This walkthrough takes a repository that already has markdown files and no plumb setup. It ends
with a validated, locked corpus and a connected agent. It is written for an agent doing the work,
and a person can follow it the same way. Every step uses commands plumb already has. Once a
`plumb.toml` exists, `plumb guide --out /tmp/plumb-guide.md` writes the full syntax for that
schema to a file you can read. Give it a path outside the repository: without `--out` it
writes `.claude/skills/plumb/SKILL.md` into the repository. Only `plumb plugin --layout
project` overwrites that file; the default plugin layout of step 6 writes its own skill
elsewhere and leaves this one behind. Delete it if it was written by accident.

What gets added to the files:

- **Frontmatter**: a YAML block at the very top of each document, with its `id`, `type`,
  required fields and typed references (`refs`). It is the only required change to a file.
- **Markers**: HTML comments such as `<!-- plumb:anchor rate-limits -->` under a heading. They
  give a section its own address and hold section-level references. Markdown renderers do not
  show them. Markers are optional: add them only where a section, not the whole file, is
  referenced.

The order is: survey → schema → IDs → links → lock → connect.

## 1. Survey the repository (read only)

1. List the markdown files and the folders they cluster in. Each cluster with its own purpose
   (design notes, decisions, runbooks, API docs, instruction files) is a candidate document type.
2. Decide the scope. Include the knowledge the agent must keep consistent. Exclude generated,
   vendored and throw-away files (changelogs, build output, `node_modules`, drafts). Dot-folders
   (`.github/`, `.claude/`) usually stay out (`"**/.*/**"` in `exclude`). If you include some,
   still exclude `.claude/**` and `.agents/**`: `plumb plugin` writes its skills there, and it
   refuses (`plugin-in-corpus`) while those paths are part of the corpus. Agent instruction files (`CLAUDE.md`, `AGENTS.md`,
   `GEMINI.md`) belong in: they point to other documents, so they are hubs in the graph.
3. Note any files that already have frontmatter from another tool (`layout`, `tags`, `date`).
   plumb reports every frontmatter key its schema does not declare, so declare those keys as
   fields in step 2. Do not delete them.
4. Note **registers**: documents that define numbered keys which other files cite, such as a
   decision log with `ADR-12` rows. Also note **sub-projects** whose files write paths relative
   to their own directory. Both get schema entries in step 2.

## 2. Write `plumb.toml`

Start from [examples/schema/plumb.toml](../examples/schema/plumb.toml). Every entry needs a
`description`, because agents read them.

- `[corpus]`: `include` and `exclude` globs from step 1.2.
- `[doc_types.<name>]`, one per cluster:
  - `id_prefix`: IDs are `<id_prefix>-<slug>`.
  - `dir`: where `plumb new` creates files of this type.
  - `fields`: `title` and any existing frontmatter keys from step 1.3. Kinds are `string`,
    `string-list`, `date` (`YYYY-MM-DD`) and `enum` with `values`.
- `[ref_types.<name>]`: start small.
  - One `hard` type (for example `requires`) for "if the target changes, the source may need
    changing". Only hard edges make dependents stale.
  - One `soft` type (for example `see-also`) for related reading.
- Optional parts:
  - `[terms]`: the field that lists the terms a document defines (see the example schema);
  - `[mentions]` ([mentions.md](mentions.md)): a suggested type, `names` fields, and `path_roots` for the sub-projects from
    step 1.4;
  - `[numberings.<name>]` for the registers from step 1.4 ([mentions.md](mentions.md),
    "Numberings").

Run `plumb validate`. A schema error exits 3 and names the key. Fix it before going on. At this
point every included file without frontmatter is reported as `frontmatter.missing`, and a file
whose frontmatter came from another tool as `id.missing` and `type.missing`. Together they are
your work list. `field.unknown` for that file's other keys appears once its `type` is set.

## 3. Give every document an ID

`plumb new` only creates new files. For existing files, add the frontmatter yourself, starting
at the first byte of the file:

```markdown
---
id: doc-auth-design
type: doc
title: Auth design
---
# Auth design
…
```

- For more than a handful of files, write a small script rather than editing by hand:
  - Derive the type from the folder.
  - Derive the slug from the file name: lowercase letters, digits and single hyphens, at most
    `[id] slug_max_len` characters (default 60).
  - Take the title from the first heading.
  - Merge into an existing frontmatter block instead of adding a second one.
- If scripts cannot run, convert in small batches and run `plumb validate` after each batch.
- Run `plumb validate` and fix every finding. Each finding comes with its fix: `id.format`
  suggests the corrected ID, `field.unknown` names the field to declare, and duplicates name both
  files.
- Rename an ID later with `plumb rename-id <old> <new>`. It rewrites every reference, ack and
  lock entry in one step.

## 4. Find and declare the links

plumb never guesses relationships. `plumb mentions` lists text that names another document
without a declared reference: an ID or section address, a configured name or term, a defined
key, or a path in a code span or link (`` `docs/api/login.md` ``). You decide each one.

One at a time:

```sh
plumb mentions                                # every unlinked mention, with its resolutions
plumb link <source> <ref-type> <target>       # it is a real dependency or related reading
plumb notlink <from> <to> --text '<text>' --reason '<why>'   # it is not a link
```

Besides `link` and `notlink`, a mention can be resolved with an inline
`<!-- plumb:mention <target> -->` after the text. It records that the text names the target
without depending on it.

In bulk:

```sh
plumb mentions --review > /tmp/review.jsonl   # one line per suggestion or undefined citation,
                                              # "decision": null
# edit each line: "decision":"accept" with "type":"<ref type>",
#                 or "decision":"reject" with "reason":"<why>"
# delete the lines you do not decide now (keep the first, header line)
plumb mentions --apply /tmp/review.jsonl      # all or nothing; refused lines are listed
```

- Accept a link only after reading both ends.
- A line still at `"decision": null` makes `--apply` refuse the whole file
  (`review.undecided`). Delete it instead: a deleted line stays an open suggestion for a later
  round.
- A line of `"kind":"undefined"` (a cited key no register defines) can only be rejected, which
  records the citation as intentional. Otherwise fix the citation or define the key in the
  register.
- Write the review file outside the repository, or do not commit it.
- Section-level references go in a heading's marker block. The exact syntax is in
  the guide (see the top of this page).

Then check the shape of the graph:

- `plumb ref-profile` lists which (source type → target type) pairs occur per reference type and
  suggests constraints. Add the ones that hold to `[[constraints]]` yourself; plumb never adds
  them.
- `plumb coverage --from <type> --to <type>` finds documents of the first type with no path to
  any document of the second, for example procedures that carry out no rule
  (`plumb coverage --help` lists the other selectors).

## 5. Lock

```sh
plumb validate       # must report no findings
plumb check          # the completion check the stop hook runs
plumb lock           # writes plumb.lock and plumb.snapshot
```

Commit `plumb.toml`, `plumb.lock`, `plumb.snapshot`, and `plumb.acks` and `plumb.notlinks` if
they exist, together with the edited files. From now on `plumb stale`, `plumb status` and
`plumb impact --changed <file>` compare against this reviewed state.

## 6. Connect the agent and CI

- Claude Code: `plumb plugin --project` writes the plugin (a hook after each edit, a stop hook,
  the MCP server and the guide as a skill) and the repository settings that enable it for
  everyone. Plain `plumb plugin` writes only the plugin directory, which Claude Code does not
  load by itself. Details and the `--layout project` alternative: [claude-code.md](claude-code.md).
- Other hosts: `plumb plugin --host codex`, `gemini`, `copilot`, `cursor` or `all`;
  [hosts.md](hosts.md) lists what each host can and cannot do.
- Commit the generated files.
- Add the CI checks from [ci.md](ci.md).
- `plumb view --out <path>` writes the graph as one HTML file for people ([view.md](view.md)).
  Without `--out` it writes `plumb-view.html` in the working directory; don't commit it.

## Checklist

- [ ] Scope decided: included, excluded and why; instruction files included
- [ ] `plumb.toml` with types, fields (including existing frontmatter keys) and reference types;
      `plumb validate` exits 0 or 1, not 3
- [ ] Every included file has an ID; `plumb validate` reports no findings
- [ ] `plumb mentions` reviewed: each suggestion linked, marked or recorded as not a link, or
      left open on purpose
- [ ] `plumb ref-profile` reviewed; the constraints that hold are added
- [ ] `plumb lock` written and committed with the files
- [ ] `plumb plugin --project` (or `--host …`) run for the agent host; CI checks added
