# Quickstart: validating 0.1.10

Run on temporary copies of the fixtures (`cp -r tests/fixtures/ab012-<name> "$TMP"/`), with the
0.1.10 binary. Expected outcomes are the spec's table rows; the hand-written tests are the
authority.

## US1: anchoring keeps decisions

```sh
cd "$TMP/ab012-anchor"
plumb notlink note-ferry note-quay --text note-quay --reason "the quay, not the note"
plumb anchor note-ferry Crossing --dry-run --format json   # mention_changes, nothing written
plumb anchor note-ferry Crossing
plumb mentions --all --format json                          # the occurrence: note-ferry#crossing, dismissed
plumb notlink --prune                                       # prunes nothing
```

## US2: heading titles

```sh
cd "$TMP/ab012-titles"
plumb anchor note-a Requirements      # "Title `Requirements` is no name: 2 headings have it."
plumb mentions                        # Common name `Layout` … and the quiet_names line
```

## US3: local keys

```sh
cd "$TMP/ab012-keys"
plumb mentions --all                  # Local key `B1` in notes/plan.md:… ; no B1 mention there in any status
```

## US4: paths

```sh
cd "$TMP/ab012-paths"
plumb mentions svc/guide.md           # `CLAUDE.md`: mention of agent-svc; another reading names CLAUDE.md (agent-root)
plumb mentions docs/ops.md --all      # README.md row: marked mention of dep-readme (marked ones are listed only with --all)
plumb validate                        # marker after a row's last cell: marker.misplaced
plumb mentions svc/guide.md --format json | jq '.result.entries[].other_candidates'
```

## US5: generated files

```sh
cd "$TMP/ab012-generated"
plumb link api-orders see-also note-ferry; echo $?   # generated.file, 1
plumb guide --out api/orders.md; echo $?             # generated.file, 1
cd "$TMP/ab012-generated-errors/markers"
plumb validate; echo $?                               # G9, G10: generated.marker, 1
cd "$TMP/ab012-generated-errors/unknown-glob"
plumb validate; echo $?                               # G11: generated.unknown, 1
for c in not-a-list empty-entry bad-glob duplicate; do
  cd "$TMP/ab012-generated-errors/$c"
  plumb validate; echo $?                             # G12: invalid-value (3 cases) / duplicate-generated, 3
done
```

## US6: superseded items

```sh
cd "$TMP/ab012-superseded"
plumb validate                        # ref.superseded … suggestion reg-dec@B3
plumb requirements note-ferry         # … (superseded by reg-dec@B3)
plumb graph --format json | jq '.result.nodes[] | select(.superseded_by)'
```

## Budgets

```sh
# The anchor_2000* cases were dropped with the slim merge gate (PR #14); the gate's case is `anchor`.
cargo bench -p plumb-core --bench instructions -- '*::anchor::*'   # files_200, |A| = 5 (Linux, Valgrind)
cargo bench -p plumb-core --bench wallclock            # docs/benchmarks.md 012 section
```
