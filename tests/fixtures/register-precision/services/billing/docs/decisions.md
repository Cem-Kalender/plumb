---
id: billing-decisions
type: billing
title: Billing decisions
---
# Billing decisions

Every decision of the billing service, oldest first.

## Decision log
<!-- plumb:anchor rfc-log -->

*RFC-1 · accepted*
Invoices are numbered per calendar year.

*RFC-2 · accepted*
Every invoice carries the customer's tax number.

*RFC-3 · accepted*

Prices are stored in the smallest currency unit.

*RFC-4 · accepted*
Invoices are immutable once sent.

A corrected invoice is a new invoice that cancels the old one.

*RFC-5 · accepted*
Payment terms default to thirty days.

*RFC-6 · accepted*
Amounts are rounded once, per invoice line.

| Currency | Decimals |
|----------|----------|
| EUR | 2 |
| JPY | 0 |

**RFC-7** · superseded
Discounts are shown as separate lines.

*RFC-8 · accepted*
Credit notes reference the original invoice.

---

_RFC-9 · accepted_
Reminders are sent by email only.

*RFC-10 · accepted*
A reminder is sent at most once a week.

*RFC-11 · accepted*
Dunning stops while a dispute is open.

*RFC-12 · accepted*
Invoices are sent on the first working day of the month.

*RFC-13 · accepted*
Invoice templates are versioned.

*RFC-14 · accepted*
Each invoice has exactly one billing address.

***RFC-15 · accepted***
Refunds go back to the original payment method.

*RFC-16 · accepted*\
Partial refunds need a reason code.

*RFC-17 · accepted*
Refunds above a limit need a second approval.

*RFC-18 · accepted*
Exports run nightly.

*RFC-19 · accepted*
Exports are written as CSV with a header row.

*RFC-20 · accepted*
Tariff changes take effect on the first of a month.

### Rollout notes

Tariff changes are announced in the customer portal first.

*RFC-21 · accepted*
Old tariffs stay readable for seven years.

*RFC-22 · accepted*
Usage is metered per hour.

*RFC-23 · accepted*
Metering gaps are filled with zero usage.

*RFC-24 · superseded*
Late fees are a fixed amount.

*RFC-25 · accepted*
Late fees are not charged to public bodies.

*RFC-26 · accepted*
Customers can download every invoice as PDF.

*RFC-27 · accepted*
Invoice numbers are never reused.

*RFC-28 · accepted*
Cancelled invoices are kept with a cancelled status.

*RFC-29 · accepted*
Currency conversion uses the rate of the invoice date.

*RFC-30 · accepted*
Tax rates come from the tariff table.

*RFC-31 · accepted*
Invoices to other countries show both currencies.

The second currency is informational only.

*RFC-32 · accepted*
Payment reminders name the oldest open invoice first.

*RFC-33 · accepted*
Exports exclude test customers.

*RFC-34 · accepted*
Export files are kept for ninety days.

*RFC-35 · accepted*
A failed export is retried twice.

*RFC-36 · accepted*
Billing contacts are confirmed once a year.

*RFC-37 · accepted*
Credit balances are applied to the next invoice.

*RFC-38 · accepted*
Credit balances expire after three years.

*RFC-39 · accepted*
Customers are told of tariff changes a month ahead.

*RFC-40 · accepted*
Billing data is deleted after the retention period.
