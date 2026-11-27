# passed-on-origins fixture (002 T044, US3)

rule-i#s requires both rule-o1#s and rule-o2#s; proc-x#step-1 requires rule-i#s. Overlay `v2`
changes both origins. After rule-i#s is acknowledged on each of them, proc-x#step-1 has two
passed-on pairs on rule-i#s, one per origin; `ack` without `--origin` is refused with
`ambiguous-origin`.
