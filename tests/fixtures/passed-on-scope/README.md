# passed-on-scope fixture (002 T044, US3)

The intermediate is rule-i#inner (a `###` section inside rule-i#outer, file rule-i), which
requires the origin rule-o#s. proc-x references:

- a → rule-i#inner (the intermediate itself), b → rule-i#outer (its enclosing section),
  c → rule-i (its file): in scope (001/FR-015 scope, FR-020);
- d → rule-i#sibling (another section of the file), e → rule-i#deeper (a subsection of the
  intermediate): not in scope;
- f → rule-i#inner with the soft type `see-also`: not a hard dependent.

Overlays: `v2` changes rule-o#s (30 → 45). `file-also-changed` does the same and also changes
rule-i#sibling, so rule-i's file fingerprint changes: proc-x#c and proc-x#d are directly stale
and proc-x#c gets no passed-on pair (FR-023).
