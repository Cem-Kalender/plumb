# impact-graph fixture (T047)

A clean corpus with a documented dependency graph. Expected impact results in
`expected-impact/*.json` are derived by hand from this graph (spec FR-014–FR-018, research R7),
not copied from plumb's output. Excluded from the corpus by the schema (`README.md`).

## Hard references (dependency direction: source → target)

| # | Source | Target | Location |
|---|--------|--------|----------|
| R1 | rule-payment-terms#limits | reg-late-payment#article-4 | rules/payment-terms.md:10 |
| R2 | rule-discounts | rule-payment-terms (whole file) | rules/discounts.md:7 |
| R3 | rule-late-fees#fees | rule-payment-terms#grace-period | rules/late-fees.md:10 |
| R4 | proc-invoice-approval#step-1 | rule-payment-terms#limits | procedures/invoice-approval.md:10 |
| R5 | proc-invoice-approval#step-2 | rule-late-fees#fees | procedures/invoice-approval.md:16 |
| R6 | proc-collections | rule-discounts | procedures/collections.md:7 |
| R7 | proc-refunds#step-1 | rule-discounts | procedures/refunds.md:13 |

## Soft references

| Source | Target | Location |
|--------|--------|----------|
| rule-discounts | def-invoice | rules/discounts.md:9 |
| rule-late-fees#fees | def-invoice#meaning | rules/late-fees.md:11 |
| proc-collections | def-invoice | procedures/collections.md:9 |
| proc-refunds | rule-late-fees | procedures/refunds.md:7 |
| proc-refunds#step-1 | rule-payment-terms#grace-period | procedures/refunds.md:14 |
| def-invoice#meaning | rule-payment-terms#grace-period | definitions/invoice.md:12 |

## Containment

`rule-payment-terms` contains `#limits` and `#scope`; `#limits` contains `#grace-period`
(level-3 heading under the level-2 Limits). Every other section is contained by its file.

## Derivations

- A change to a section is a change to it, its enclosing sections and its file (FR-015); those
  are the `changed` items, never dependents. A change to a whole file (ID or path) is a change
  to the file and all its sections.
- `rule-payment-terms#limits`: changed = {file, #limits}. R4 and R2 reach step-1 and
  rule-discounts at distance 1; R6 and R7 reach proc-collections and proc-refunds#step-1 at 2.
- `rule-payment-terms#grace-period`: changed = {file, #limits, #grace-period}; adds R3
  (rule-late-fees#fees, 1) and R5 (proc-invoice-approval#step-2, 2). With `--soft`, only
  def-invoice#meaning is a soft entry: proc-refunds#step-1 is already a hard dependent, and
  proc-refunds' soft reference targets rule-late-fees, which is a dependent, not a changed item.
- `def-invoice#meaning`: no hard dependents (scenario 2); with `--soft` its referrers and the
  file's referrers are listed (scenario 3).
- `reg-late-payment#article-4`: R1 at 1; #limits' change reaches the file rule-payment-terms
  through containment (cost 0), so R2 puts rule-discounts at 2 and R6/R7 at 3.
