# ack-expiry fixture (T073)

`base/` is locked (the baseline). `v2/` changes `rule-payment-terms#limits` (30 → 45 days), so
`proc-approval#step-1` is stale. The test then follows Story 4 step by step; `expected.json`
(hand-written) gives each step's outcome:

1. stale on v2: step-1 is unresolved (exit 1);
2. ack without a reason, or with only whitespace: refused (scenario 2, FR-026);
3. ack of a pair that is not stale (step-2 on #scope; step-2 on #limits, which it does not
   reference): refused (scenario 5, FR-028);
4. ack step-1 on #limits with a reason: one entry added; `plumb.acks` is the header plus one
   line with dependent, dependency, the dependency's current fingerprint and the reason
   (scenario 4);
5. the same ack again: refused (already acknowledged);
6. stale on v2: step-1 is acknowledged (exit 0) (scenario 1);
7. lock: written, and `plumb.acks` is unchanged (scenario 7, FR-030);
8. `v3/` changes #limits again (→ 60 days): step-1 is unresolved again, the acknowledgement no
   longer applies (scenario 3, FR-027).
