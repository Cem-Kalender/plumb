# snapshot-baseline fixture (002 T032)

CI with an explicit baseline (FR-017). `pr/` is the pull request: the rate changed from 8% to
10% and the PR committed its own lock and snapshot (both say 10%). The target branch's lock and
snapshot are:

- `baseline/plumb.lock` with `baseline/plumb.snapshot` next to it (the default);
- `locks/target.lock` with no snapshot next to it, and the same snapshot at
  `snapshots/target.snapshot` (given with `--baseline-snapshot`).

Against either, `proc-dunning#step-2` is unresolved with old text "8%" (from the target
branch's snapshot) and new text "10%".
