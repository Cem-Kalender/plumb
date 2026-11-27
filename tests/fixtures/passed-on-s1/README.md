# passed-on-s1 fixture (002 T044, US3 scenario 1, eval S1)

The base is `tests/fixtures/invoicing` with its committed lock. Overlay `standard-term-45`
changes rule-payment-terms#standard-term from 30 to 45 days (nothing else). After
rule-reminders#first-reminder is acknowledged on it, proc-dunning#step-1 must be reported as
stale on rule-reminders#first-reminder, passed on from rule-payment-terms#standard-term.

Directly stale on rule-payment-terms#standard-term (hand-checked from the corpus's markers):
proc-customer-onboarding#terms, proc-invoice-approval#step-1, proc-invoice-approval#step-2
and rule-reminders#first-reminder.

`expected-stale.json` and `expected-stale.txt` are the hand-written `plumb stale` outputs after
that acknowledgement (before US2: `change` is `null` and the text says the origin's old text is
unavailable). Fingerprints are named, not spelled: `<fp <address> base>` is the committed
lock's, `<fp <address> now>` a fresh lock's of the changed files.
