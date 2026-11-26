---
id: rule-payment-terms
type: rule
title: Pay invoices on time
refs:
  uses-term:
    - def-invoice
---
# Pay invoices on time

## Grace period
<!-- plumb:anchor grace-period -->
<!-- plumb:requires reg-late-payment#article-1 -->

Invoices paid within **14 days** of the due date incur no penalty.

| Amount | Grace (days) |
|--------|--------------|
| < 1000 | 14 |
| ≥ 1000 | 7 |

### Exceptions
<!-- plumb:anchor exceptions -->

- Disputed invoices
- Invoices without a purchase order

## Interest
<!-- plumb:anchor interest -->

<!-- plumb:requires reg-late-payment#article-2 -->

Interest is charged *after* the grace period ends.
