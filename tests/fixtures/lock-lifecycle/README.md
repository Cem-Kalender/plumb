# lock-lifecycle fixture (T061)

`base/` is the corpus at the last lock. It has one pre-existing finding: `rules/legacy.md`
declares a field the schema does not know (`field.unknown`, line 5). The committed lock is
derived in the test by rendering the lock of `base/` directly (as if the finding arose after
that lock, e.g. through a schema change), not through `plumb lock`, which would refuse it.

Each `changes/<name>/` is applied to `base/` (`files/` replaces or adds files, `delete` lists
paths to remove); then `plumb lock` runs with the base lock committed. `expected.json`
(hand-written) gives the exit code, whether the lock is written, its nodes as
`[address, path]`, the findings that refuse it and the untouched findings it lists.

`move-file-with-finding` moves `rules/legacy.md` (with its pre-existing finding) to
`rules/archive/legacy.md`: matched to the lock by its ID with an unchanged `src`, it is
untouched, so the lock is written and the finding is listed at its new path.

`crlf-bom.json`: the test copies `base/` into a temporary directory with CRLF line endings and
a UTF-8 BOM on every markdown file (never committed, so git's eol rules cannot interfere); it
counts as untouched and `plumb lock` writes the same bytes as the base lock.
