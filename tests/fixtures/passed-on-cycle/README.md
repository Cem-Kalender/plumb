# passed-on-cycle fixture (002 T044, US3)

rule-b#reminder requires rule-a#term; rule-b#reminder and rule-c#interest reference each other
with `relates` (hard, `allow_cycles = true`); rule-d#statement requires rule-c#interest.

Overlay `v2` changes rule-a#term (30 → 45). Acknowledging B on A passes review on to C;
acknowledging C passes it on to B (around the cycle) and to D; acknowledging B on C ends the
chain because (B, origin A) was already reached. Every pair is reported once.
