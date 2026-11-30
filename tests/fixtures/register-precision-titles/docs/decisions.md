---
id: decisions-log
type: register
title: Platform decisions
---
# Platform decisions

## Log
<!-- plumb:anchor log -->

**Invoices are numbered without gaps.**
*RFC-1 · accepted · 2026-03-01*

Every invoice number follows the previous one.

**Retention rules** (who may delete what)
*RFC-2 · accepted*\
Records may be deleted by their owner only.

**Exports run monthly.**  
_RFC-3 · accepted · 2026-04-12_
Exports cover the previous calendar month.

***Refunds need a reason.***
**RFC-4** · accepted

A refund without a reason code is rejected.

**Three-line notes**
Plain second line.
*RFC-5 · on the third line*

Plain first line.
*RFC-6 · after a plain first line*

*RFC-7 · accepted*
A decision without a title, as in 0.1.3.

**Credit notes** (see the archive policy)
*`RFC-8` · superseded*
Credit notes reference the original invoice.
