---
id: proc-invoice-approval
type: procedure
title: Approve an invoice
---
# Approve an invoice

Plumb markers look like this in documentation, and that is not a reference:

```markdown
<!-- plumb:requires rule-payment-terms -->
```

## Step 1 — Check the due date
<!-- plumb:anchor step-1 -->
<!-- plumb:requires rule-payment-terms#grace-period -->
<!-- plumb:uses-term def-invoice -->

Open the invoice and compare its date with the grace period.

### Step 1a
<!-- plumb:anchor step-1a -->
<!-- plumb:requires rule-payment-terms#exceptions -->

Mark disputed invoices.

## Step 2 — Approve
<!-- plumb:anchor step-2 -->
<!-- plumb:requires rule-payment-terms -->

Approve and forward. See the [payment terms](../rules/payment-terms.md).
