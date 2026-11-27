# snapshot-basic fixture (002 T032)

`base/` is a locked corpus: `plumb.lock` as plumb writes it and `plumb.snapshot` written by hand
per contracts/files.md (one entry: `rule-late-interest#rate`, the only hard-reference target,
with the lock's fingerprint and the section's text from its heading through the empty line
before `## Waivers`).

Overlays (`changes/<name>/files/` replaces files at the same paths):

- `rate-10`: the rate changes from 8% to 10%; `proc-dunning#step-2` is stale, with old text
  "8%" and new text "10%".
- `new-ref`: a new step 3 requires `rule-late-interest#waivers`, which also changes (25 → 50
  EUR). The waivers section had no hard dependents at the lock, so the snapshot has no entry
  for it: old text `no-entry`.
