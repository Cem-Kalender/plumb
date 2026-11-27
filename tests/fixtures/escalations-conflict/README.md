# escalations-conflict fixture (002 T008)

`conflict.escalations`: lines 2 and 3 escalate the same pair key (dependent, dependency, fp, no
origin) with different questions, and lines 4 and 5 the same finding key (path, rule, value)
with different questions. Expected: `escalations.conflict` at line 2 (related: line 3) and at
line 4 (related: line 5); no `escalations.not-canonical` (entries with the same key are compared
by key only); normalizing is refused with code `conflict`. Written by hand in
`crates/plumb-core/tests/escalations_file.rs`.
