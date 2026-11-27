# passed-on-chain fixture (002 T044, US3)

`base/` is locked by the tests (the baseline). Hard references form a chain
rule-d#collect → rule-c#escalate → rule-b#reminder → rule-a#term ("→" = requires).

Overlays (`changes/<name>/files/` replaces files at the same paths):

- `v2`: rule-a#term 30 → 45 days. Only rule-b#reminder is directly stale.
- `v3`: rule-a#term → 60 days (the origin changes again).
- `c-updated`: as v2, and rule-c#escalate's own text changes (21 → 14 days).

The tests acknowledge step by step (B on A, then C on B and D on C as passed-on pairs with
origin rule-a#term) and compare with hand-written expectations in
`crates/plumb-core/tests/passed_on.rs`. Fingerprints are never written by hand.
