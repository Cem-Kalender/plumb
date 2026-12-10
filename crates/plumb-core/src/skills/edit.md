# plumb: editing

{{preamble}}

Use this skill whenever you create, change, move or delete a document in a repository that has a
`plumb.toml`. plumb tells you what a document must stay consistent with and what depends on it;
you keep them consistent. Every open item stays listed until it is updated, acknowledged or
escalated, and nothing is locked while one is open.

## Start of the session

Run `plumb status`. It lists what changed since the last lock (also changes others made, for
example after a pull), the dependents to review, the questions waiting on the user, and the next
step with its command. Finish what it lists before you start new work.

{{workflow}}

## After each edit

- Run `plumb impact --changed <file>` on the file you changed: every dependent of the parts that
  changed, direct and transitive. The hard ones come back as stale pairs in step 3.
- Every later change to a dependency, its frontmatter included, opens its pairs again, also the
  acknowledged ones: run `plumb stale` again after each round of edits.
- Run `plumb mentions --touched`: text in the files you changed that names a document, section
  or file without a reference, and paths that name no file or several. Declare the reference
  when the text depends on the named item, and correct a path that names no file; the
  `plumb-relate` skill (`plumb skill relate`) covers the other choices. Mentions never block,
  unless `plumb.toml` sets `unresolved_paths = "finding"`: then those paths are validation
  errors.
- When you write a path, check the mention's `other_candidates`: other files the same path can
  name. If one of them is meant, write the path from the root with `/` or from the file with
  `./`, or put the printed mention marker in the same block (a marker may name any file whose
  path ends with the written path). A `not-a-candidate` marker names no file its paths can name:
  fix the marker or the path.
- `ref.superseded`: a hard reference to an item another item replaces. Point the reference
  to the replacement it names (`superseded_by` in `impact` and `requirements`), or remove it.
- Never edit a generated file (`[corpus] generated`; the post-edit hook says so): a
  regeneration overwrites the edit. Change the source it is generated from, then regenerate.
- A new document: create it with `plumb new <type> --title "<title>"`, then link it to what it
  depends on.
- Moving a file keeps its ID, so references still resolve; text elsewhere that writes its old
  path does not: `plumb mentions` lists the old path as unresolved where a code span or link
  writes it. Search for the old path and update it.
- Before deleting a document, run `plumb impact <id or address>`. After deleting it,
  `plumb validate` reports every reference to it (`ref.deleted-target`): point each one
  elsewhere or remove it.

## Before finishing

Run `plumb check` (step 4 above) and act on its exit code. Tell the user every question you
escalated and every caveat you recorded; on exit 6 say that `plumb lock` waits for their
decision. Once the user has decided, update the dependent or acknowledge it (an acknowledgement
removes its escalation); after an update, `plumb escalate --prune` removes the escalations that
no longer apply.

{{rules}}
