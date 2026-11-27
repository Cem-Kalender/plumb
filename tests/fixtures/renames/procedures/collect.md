---
id: proc-collect
type: procedure
title: Collect
refs:
  requires:
    - rule-payment-terms#grace-period
---
# Collect

## Step 1
<!-- plumb:anchor step-1 -->
<!-- plumb:requires rule-late-fees#fees -->
<!-- plumb:see-also rule-payment-terms -->
<!-- plumb:mention rule-payment-terms#grace-period -->

Collect the payment.

After the grace period of rule-payment-terms<!-- plumb:mention rule-payment-terms --> the fees of rule-late-fees<!-- plumb:mention rule-late-fees --> apply.
