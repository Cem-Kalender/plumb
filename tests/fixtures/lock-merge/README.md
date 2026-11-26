# lock-merge fixture (T060)

`base/` plus two branches: `ours/` edits `procedures/approval.md` (step-2 text, a new step-3
with a soft reference) and `theirs/` adds `rules/discounts.md`. Neither change has hard
dependents. Tests lock `base/+ours/` and `base/+theirs/` (the two sides of a lock conflict),
then lock the merged corpus `base/+ours/+theirs/` with each side as the committed lock: both
must write the same bytes, list the nodes and edges in `expected.json` (hand-written), and pass
`lock --check` afterwards (FR-025c).
