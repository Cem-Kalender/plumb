---
id: proc-invoice-approval
type: procedure
title: Approve an invoice before sending
refs:
  uses-term:
    - def-invoice
---

# Invoice approval

Every invoice above 1,000 EUR is approved by a second person before it is sent.

## Step 1 — Check the terms
<!-- plumb:anchor step-1 -->
<!-- plumb:requires rule-payment-terms#standard-term -->

Check that the invoice states 30-day payment terms, or the term recorded on the customer's account
if an exception was agreed.

## Step 2 — Approve
<!-- plumb:anchor step-2 -->
<!-- plumb:requires rule-payment-terms#standard-term -->

If the invoice is correct, approve it in the billing system; it is then sent automatically. If an
invoice shows a term other than the standard term and no exception is recorded, reject it and
return it to the author.
