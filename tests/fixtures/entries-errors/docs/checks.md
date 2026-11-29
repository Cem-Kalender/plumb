---
id: register-checks
type: register
title: Operational checks
---
# Operational checks

## Daily
<!-- plumb:anchor daily -->

- CHK-1 Confirm the nightly backup finished.
- CHK-2 Compare the access log size with yesterday's. <!-- plumb:requires rule-logging -->
  - Investigate a drop of more than half.
  - Record the result in the operations log.
- CHK-3 Rotate the on-call phone.
