# stale-basic fixture (T059)

A clean corpus in `base/`. Tests lock it (the baseline), apply one overlay from `changes/<name>/`
(`files/` replaces files at the same paths; `delete` lists paths to remove) and compare
`plumb stale` with the hand-written `changes/<name>/expected.json`. Fingerprints are not
written by hand: entries are compared by dependent, dependency, status and whether the
dependency was deleted.

Hard references: rule-payment-terms → reg-late-payment#article-4 (file level);
proc-approval#step-1 → rule-payment-terms#limits; proc-approval#step-2 →
rule-payment-terms#scope; proc-archive → rule-payment-terms (file level); rule-audit →
proc-approval#step-2.

A change to a section changes its file's fingerprint too, so proc-archive (which depends on the
whole file) is stale whenever any section of rule-payment-terms changes.
