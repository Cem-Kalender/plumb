# Expected view data: `tests/fixtures/invoicing` (T012)

`view-invoicing.json` is the hand-written expectation of the view data (FR-007..FR-014) of
`tests/fixtures/invoicing/`. The fixture is unchanged; its `plumb.toml` has no `[view]` table, so
the defaults apply: title `Knowledge graph`, `group_by = ["dir"]`, no `exclude`, no
`hide_ref_types` (`hidden` empty, 0 documents), and the corpus validates clean (`not_shown` 0/0).

Every value below was derived by reading the fixture files; `plumb graph --format json` was used
only afterwards as a cross-check (same 38 links, same incoming counts).

## Format of `expected/*.json`

- `groups` in group order (by name, then key, byte order); `docs` in path order; `links` as
  `[source id, target id, type, hard]` sorted by (source path, target path, type);
  `group_links` as `[[key, name], [key, name], weight]` with the first group earlier in group
  order than the second, sorted by (first group's position, second group's position).
- `hidden` = `{documents, by: [{field, op, value, documents}], ref_types}` with `op` `"="` for
  `eq` and `"!="` for `ne`; `not_shown` = `{documents, references}`.
- Each doc: `path`, `id`, `label`, `type` (declared doc type or null), `group` `[key, name]`,
  `incoming`. Each group: `key`, `name`, `explicit`, `members` (paths), `top` (id or null).
- No coordinates, fields or bodies (tested elsewhere). Pretty-printed, 2-space indentation.

## Documents (20, path order)

Every file has a non-empty `title` frontmatter string, so the label is always the title (FR-009,
first rule), even where the first heading differs (e.g. `procedures/dunning.md` heading "Dunning",
label "Chase unpaid invoices"). Every `type:` is a doc type declared in `plumb.toml`. Grouping is
by folder (`dir` always applies), so the group is `["dir", <folder>]`.

| # | path | id | label (= `title`) | type | group | incoming | distinct sources |
|---|---|---|---|---|---|---|---|
| 1 | definitions/credit-note.md | def-credit-note | Credit note | definition | definitions | 2 | proc-credit-note, rule-credit-notes |
| 2 | definitions/due-date.md | def-due-date | Due date | definition | definitions | 5 | def-grace-period, def-reminder, proc-dunning, rule-payment-terms, rule-reminders |
| 3 | definitions/grace-period.md | def-grace-period | Grace period | definition | definitions | 3 | proc-dunning, rule-late-interest, rule-payment-terms |
| 4 | definitions/invoice.md | def-invoice | Invoice | definition | definitions | 8 | def-credit-note, def-due-date, proc-customer-onboarding, proc-invoice-approval, proc-invoice-issuing, rule-credit-notes, rule-invoice-content, rule-payment-terms |
| 5 | definitions/reminder.md | def-reminder | Payment reminder | definition | definitions | 2 | proc-dunning, rule-reminders |
| 6 | procedures/archiving.md | proc-archiving | Archive invoice records | procedure | procedures | 0 | — |
| 7 | procedures/credit-note.md | proc-credit-note | Issue a credit note | procedure | procedures | 0 | — |
| 8 | procedures/customer-onboarding.md | proc-customer-onboarding | Onboard a new business customer | procedure | procedures | 0 | — |
| 9 | procedures/dunning.md | proc-dunning | Chase unpaid invoices | procedure | procedures | 0 | — |
| 10 | procedures/invoice-approval.md | proc-invoice-approval | Approve an invoice before sending | procedure | procedures | 0 | — |
| 11 | procedures/invoice-issuing.md | proc-invoice-issuing | Issue an invoice | procedure | procedures | 0 | — |
| 12 | regulations/late-payment-act.md | reg-late-payment-act | Late Payment in Commercial Transactions Act | regulation | regulations | 3 | rule-late-interest, rule-payment-terms, rule-reminders |
| 13 | regulations/record-retention.md | reg-record-retention | Bookkeeping Records Retention Decree | regulation | regulations | 1 | rule-retention |
| 14 | regulations/vat-invoicing.md | reg-vat-invoicing | VAT Invoicing Regulation | regulation | regulations | 2 | rule-credit-notes, rule-invoice-content |
| 15 | rules/credit-notes.md | rule-credit-notes | Correct invoices with credit notes | rule | rules | 1 | proc-credit-note |
| 16 | rules/invoice-content.md | rule-invoice-content | Include the required invoice content | rule | rules | 2 | proc-customer-onboarding, proc-invoice-issuing |
| 17 | rules/late-interest.md | rule-late-interest | Charge interest on late payments | rule | rules | 2 | proc-customer-onboarding, proc-dunning |
| 18 | rules/payment-terms.md | rule-payment-terms | Apply our standard payment terms | rule | rules | 5 | proc-customer-onboarding, proc-dunning, proc-invoice-approval, rule-late-interest, rule-reminders |
| 19 | rules/reminders.md | rule-reminders | Send payment reminders | rule | rules | 1 | proc-dunning |
| 20 | rules/retention.md | rule-retention | Keep invoice records | rule | rules | 1 | proc-archiving |

Nothing references a procedure, so all six procedures have incoming 0.

## Links (38 = 18 `requires` [hard] + 20 `uses-term` [soft]; no `see-also`)

Sources: frontmatter `refs.uses-term` list entries (FM, with line) and section markers
`<!-- plumb:<type> <target> -->` (line). Section targets (`x#anchor`) count for their document.
Several references for the same (source doc, target doc, type) collapse to one link. No reference
in this corpus points inside its own document. The prose mention `rule-payment-terms#standard-term`
in `procedures/dunning.md` line 29 and `` `rule-payment-terms` `` line 30 are not references.

| # | source | target | type | from |
|---|---|---|---|---|
| 1 | def-credit-note | def-invoice | uses-term | definitions/credit-note.md FM line 9 |
| 2 | def-due-date | def-invoice | uses-term | definitions/due-date.md FM line 9 |
| 3 | def-grace-period | def-due-date | uses-term | definitions/grace-period.md FM line 9 |
| 4 | def-reminder | def-due-date | uses-term | definitions/reminder.md FM line 9 |
| 5 | proc-archiving | rule-retention | requires | procedures/archiving.md line 11 (`#period`) and line 18 (`#storage`) → one link |
| 6 | proc-credit-note | def-credit-note | uses-term | procedures/credit-note.md FM line 7 |
| 7 | proc-credit-note | rule-credit-notes | requires | procedures/credit-note.md line 14 (`#corrections`) |
| 8 | proc-customer-onboarding | def-invoice | uses-term | procedures/customer-onboarding.md FM line 7 |
| 9 | proc-customer-onboarding | rule-invoice-content | requires | line 14 (`#required-fields`) |
| 10 | proc-customer-onboarding | rule-late-interest | requires | line 28 (`#rate`) |
| 11 | proc-customer-onboarding | rule-payment-terms | requires | line 21 (`#standard-term`) |
| 12 | proc-dunning | def-due-date | uses-term | procedures/dunning.md FM line 7 |
| 13 | proc-dunning | def-grace-period | uses-term | FM line 8 |
| 14 | proc-dunning | def-reminder | uses-term | FM line 9 |
| 15 | proc-dunning | rule-late-interest | requires | line 26 (`#rate`) |
| 16 | proc-dunning | rule-payment-terms | requires | line 27 (`#grace-period`) |
| 17 | proc-dunning | rule-reminders | requires | line 19 (`#first-reminder`) |
| 18 | proc-invoice-approval | def-invoice | uses-term | procedures/invoice-approval.md FM line 7 |
| 19 | proc-invoice-approval | rule-payment-terms | requires | line 16 and line 23 (both `#standard-term`) → one link |
| 20 | proc-invoice-issuing | def-invoice | uses-term | procedures/invoice-issuing.md FM line 7 |
| 21 | proc-invoice-issuing | rule-invoice-content | requires | line 14 (`#required-fields`) and line 21 (`#language`) → one link |
| 22 | rule-credit-notes | def-credit-note | uses-term | rules/credit-notes.md FM line 7 |
| 23 | rule-credit-notes | def-invoice | uses-term | FM line 8 |
| 24 | rule-credit-notes | reg-vat-invoicing | requires | line 15 (`#article-2`) |
| 25 | rule-invoice-content | def-invoice | uses-term | rules/invoice-content.md FM line 7 |
| 26 | rule-invoice-content | reg-vat-invoicing | requires | line 14 (`#article-1`) |
| 27 | rule-late-interest | def-grace-period | uses-term | rules/late-interest.md FM line 7 |
| 28 | rule-late-interest | reg-late-payment-act | requires | line 14 (`#article-4`) |
| 29 | rule-late-interest | rule-payment-terms | requires | line 15 (`#grace-period`) |
| 30 | rule-payment-terms | def-due-date | uses-term | rules/payment-terms.md FM line 7 |
| 31 | rule-payment-terms | def-grace-period | uses-term | section marker line 24 (from section `#grace-period`) |
| 32 | rule-payment-terms | def-invoice | uses-term | FM line 8 |
| 33 | rule-payment-terms | reg-late-payment-act | requires | line 17 (`#article-3`) |
| 34 | rule-reminders | def-due-date | uses-term | rules/reminders.md FM line 7 |
| 35 | rule-reminders | def-reminder | uses-term | FM line 8 |
| 36 | rule-reminders | reg-late-payment-act | requires | line 16 (`#article-5`) |
| 37 | rule-reminders | rule-payment-terms | requires | line 15 (`#standard-term`) |
| 38 | rule-retention | reg-record-retention | requires | rules/retention.md line 11 (`#article-2`) and line 18 (`#article-3`) → one link |

Count by type: `requires` = links 5, 7, 9–11, 15–17, 19, 21, 24, 26, 28, 29, 33, 36–38 = 18;
`uses-term` = the other 20. The regulations have no outgoing references at all.

## Groups (4, order by name)

| group | members | top | why |
|---|---|---|---|
| dir `definitions` | 5 (rows 1–5) | def-invoice | incoming 8 is the maximum |
| dir `procedures` | 6 (rows 6–11) | null | every member has incoming 0 |
| dir `regulations` | 3 (rows 12–14) | reg-late-payment-act | incoming 3 is the maximum |
| dir `rules` | 6 (rows 15–20) | rule-payment-terms | incoming 5 is the maximum |

None is explicit (`dir` always applies).

## Group links (unordered pairs, both directions summed)

| pair | links | weight |
|---|---|---|
| definitions – procedures | 6, 8, 12, 13, 14, 18, 20 (all procedure → definition `uses-term`) | 7 |
| definitions – rules | 22, 23, 25, 27, 30, 31, 32, 34, 35 (all rule → definition `uses-term`) | 9 |
| procedures – rules | 5, 7, 9, 10, 11, 15, 16, 17, 19, 21 (all procedure → rule `requires`) | 10 |
| regulations – rules | 24, 26, 28, 33, 36, 38 (all rule → regulation `requires`) | 6 |

Within a group (not group links): definitions 1–4 (4), rules 29 and 37 (2). Check:
7 + 9 + 10 + 6 + 4 + 2 = 38. No link between procedures and regulations.
