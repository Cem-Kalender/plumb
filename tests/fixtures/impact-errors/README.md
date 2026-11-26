# impact-errors fixture (T048)

Targets that impact must refuse with an error (spec edge case "Impact on an ID or anchor that
does not exist: an error with a suggestion, not an empty list"), and one valid target in a
corpus that has validation findings. Expectations in `expected-impact/` are hand-written.

- `rule-paymnet-terms`: unknown ID → `ref.unknown-target`, suggestion `rule-payment-terms`.
- `rule-payment-terms#limitz`: unknown anchor → `ref.unknown-anchor`, suggestion `#limits`.
- `rule-dup#twice`: anchor declared twice (`anchor.duplicate`) → `ref.ambiguous-target`.
- `rule-twin`, `rules/twin-a.md`: ID declared by two files (`id.duplicate`) → ambiguous.
- `rules/nope.md`, `../impact-graph/rules/payment-terms.md`: not a corpus file → unknown target.
- `procedures/no-id.md`: corpus file without an ID → `id.missing`.
- `Rule_Bad`: neither a path nor an address → `ref.malformed`.
- `rule-gone`: absent now but in `plumb.lock` → `ref.deleted-target` with its last path.
- `rule-payment-terms#limits`: valid; the result counts the 5 validation findings.
