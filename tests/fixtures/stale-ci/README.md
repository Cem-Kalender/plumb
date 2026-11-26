# stale-ci fixture (T060)

`base/` is the target branch, `pr/` the pull request: `rule-payment-terms#limits` changes from 30
to 45 days and nothing else. Tests derive the target branch's lock by locking `base/` and the
PR's own lock by locking `pr/` (the lock a PR would commit to hide the change). Expected
results in `expected.json` are hand-written:

- stale on `pr/` against the target branch's lock: step-1 is unresolved (exit 1);
- stale on `pr/` against its own lock: nothing (the change is hidden), which is why CI must use
  the target branch's lock (FR-025b);
- `lock --check` on `pr/` with the target branch's lock committed: mismatch (scenario 8); with
  the PR's own lock: match.
