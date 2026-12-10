# plumb: maintenance

{{preamble}}

Use this skill for work on the knowledge base as a whole: catching staleness that came in from
elsewhere, changing `plumb.toml`, renaming IDs, keeping the lock and the record files in order,
upgrading plumb, CI, and showing the knowledge base to people.

## Catching staleness

A document is stale when a hard dependency changed after the last lock and nobody has reviewed
the document since. plumb finds every such pair along declared hard references:

- At the start of every session, and after pulling changes made by others, run `plumb status`.
  It lists what changed since the lock, the dependents to review, and the next step. Review the
  pairs as the `plumb-edit` skill (`plumb skill edit`) describes.
- `plumb stale` lists every stale pair with the old and new text of the dependency.
- A relation nobody declared is never checked. It shows up only as an unlinked mention
  (`plumb mentions`); declaring it (the `plumb-relate` skill, `plumb skill relate`) is what lets
  plumb catch the next change.
- Lock only when `plumb check` exits 0, and never acknowledge to get past it.

## Changing the schema

After every change to `plumb.toml` (a document type, field, reference type, description or
constraint):

1. Run `plumb validate`. Exit 3 is an error in `plumb.toml` itself and names the key; fix it
   first, then the findings the change causes in documents.
2. Give the existing files of a new document type their frontmatter with
   `plumb adopt <type> <pattern>`; create new files with `plumb new <type> --title "<title>"`.
3. Regenerate the repository's own skill, which is generated from `plumb.toml`: run
   `plumb plugin` again with the options it was first run with (for example `--project`), or
   `plumb guide` where the repository uses that instead. `plumb plugin --check` and
   `plumb guide --check` exit 1 while the generated files are out of date.
4. Run `plumb check`, then `plumb lock`.

## Names too common to review

`plumb mentions` lists a common term or name (open mentions in more than √N of the N
documents) with the setting that quiets it: `quiet_terms` or `quiet_names` under `[mentions]`.
Paste the printed line when the text names the item as a word rather than as a reference;
existing entries come first, so nothing is lost. Then run `plumb validate`: `quiet-name.unknown`
(or `quiet-term.unknown`) means an entry no item carries; take its suggestion or remove it.

## A document's own key labels

A key that starts a table row, top-level list item or heading of a document that is no register
is that document's own label (a plan step, a log entry): none of its occurrences there cites the
register, and `plumb mentions` lists it under `local_keys`. Read each listed document: when it
cites the register row by row (a trace matrix with one row per decision), add
`binds = ["doc:<its id>"]` to that numbering in `plumb.toml`, so its keys are citations again;
leave real labels alone.

## Generated files

Files another tool writes are listed as globs in `[corpus] generated`. plumb reads them and
never writes into them: on a `generated.file` refusal, change the generator's source and
regenerate (run `rename-id` after regenerating). `generated.marker` is a plumb marker in such a
file; `generated.unknown` is a glob that matches no corpus file.

## Superseded items

A reference type with `replaces = true` in `plumb.toml` states that its source replaces its
target; plumb reads the status from nothing else. Declare it from the new item to the old one
(and from the item that withdrew an item without a successor). Every hard reference to the old
item, or to anything inside it, is then `ref.superseded`: point it to the replacement the
finding suggests, or remove it.

## Renaming

`plumb rename-id <old> <new>` renames an ID or a section address in every reference and record
file at once. Never rename an ID by hand. Run `plumb validate` afterwards.

## Lock and record files

- `plumb.lock` and `plumb.snapshot` hold the reviewed state. Write them only with `plumb lock`,
  after `plumb check` exits 0. On a merge conflict in either, take either side and run
  `plumb lock`.
- `plumb.acks`, `plumb.escalations` and `plumb.notlinks` hold one record per line. Add
  `plumb.acks merge=union`, `plumb.escalations merge=union` and `plumb.notlinks merge=union` to
  `.gitattributes`; after a union merge, run `plumb ack --normalize`, `plumb escalate --normalize`
  and `plumb notlink --normalize`.
- Clean up with `plumb ack --prune` on the main branch after `plumb lock` (it removes the
  acknowledgements of dependencies that changed since, and ends their caveats),
  `plumb escalate --prune` (escalations that no longer apply) and `plumb notlink --prune`
  (not-a-link records whose mention is gone).

## Upgrading plumb

After installing a new plumb version:

1. Run `plumb skill --install`, so the installed skills match the binary.
2. Run `plumb plugin` again with its options, then `plumb plugin --check`: the generated hooks
   and MCP server carry the version, and the repository's own skill may change too. Where the
   repository uses `plumb guide` instead, run `plumb guide` again, then `plumb guide --check`.
3. Wherever the output of `plumb skill edit` was pasted into an instruction file (a host that
   `plumb plugin` does not connect), replace it with the new output.
4. Run `plumb check`, then `plumb lock` when it asks for one.

## CI

Run these in CI, with the plumb version the integration was generated for:

- `plumb validate`: every finding fails the build, also in files nobody touched;
- `plumb check`: nothing is open (exit 6 while questions wait on the user);
- on pull requests, `plumb stale --baseline <lock file>`, with the target branch's `plumb.lock`
  saved to that file and its `plumb.snapshot` next to it, so a pull request cannot hide stale
  dependents by committing a new lock;
- `plumb lock --check`: the committed lock is what `plumb lock` writes;
- `plumb plugin --check`, with the options the integration was generated with, or
  `plumb guide --check` where the repository commits the skill `plumb guide` writes.

## Showing the knowledge base

`plumb view` writes one self-contained HTML file (`plumb-view.html`, or `--out <path>`) that
shows the knowledge base as a graph for the people who own it. It is not for answering
questions: use `plumb requirements`, `plumb impact`, `plumb coverage` and
`plumb graph --format json` for those.
