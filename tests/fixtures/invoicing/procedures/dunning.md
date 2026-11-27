---
id: proc-dunning
type: procedure
title: Chase unpaid invoices
refs:
  uses-term:
    - def-due-date
    - def-grace-period
    - def-reminder
---

# Dunning

Accounts receivable runs this procedure every working day for all open invoices. Days are counted
from the invoice date.

## Step 1 — First reminder
<!-- plumb:anchor step-1 -->
<!-- plumb:requires rule-reminders#first-reminder -->

On day 37 after the invoice date, send the first reminder for every invoice that is still unpaid,
using the reminder template in the billing system.

## Step 2 — Interest
<!-- plumb:anchor step-2 -->
<!-- plumb:requires rule-late-interest#rate -->
<!-- plumb:requires rule-payment-terms#grace-period -->

From day 45 after the invoice date (the term in rule-payment-terms#standard-term plus the grace
period), charge interest at 8% per year on the unpaid amount. See `rule-payment-terms` for the template.

## Step 3 — Escalation
<!-- plumb:anchor step-3 -->

If an invoice is still unpaid 21 days after the first reminder, hand it to the finance lead, who
decides on a final notice or collection.
