# Contract: `plumb.snapshot`, `plumb.escalations`, `plumb.acks` v2

Covers FR-005, FR-014–FR-018, FR-022, FR-039, FR-053. All three live at the corpus root next to
`plumb.lock` and are committed. Common rules of 001's
[lock-format.md](../../001-plumb-consistency-cli/contracts/lock-format.md) apply (UTF-8, `\n`,
final newline, no timestamps, user names, absolute paths or host data; written atomically, never
through a symbolic link).

## `plumb.snapshot`

```text
plumb-snapshot 1
@ rule-payment-terms#grace-period 5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d
| ## Grace period
| <!-- plumb:anchor grace-period -->
|
| Customers have 14 days after the due date before interest applies.
@ rule-payment-terms#standard-term c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1
| ## Standard term
| <!-- plumb:anchor standard-term -->
| <!-- plumb:requires reg-late-payment-act#article-3 -->
|
| Invoices are payable within 30 days of the invoice date.
```

| Element | Rule |
|---------|------|
| Header | Exactly `plumb-snapshot 1` on line 1. |
| Entry header | `@ <address> <fp>`: one space each; `fp` as in the lock (32 hex). |
| Text lines | Each line of the normalized source text (001: `\r\n` → `\n`, BOM removed), prefixed `| `; an empty line is `|`. Trailing empty lines of a section are kept as they are in the source. |
| Order | Entries sorted by address, byte order. |
| Content | Every address that is the target of a hard reference in the locked graph; section text = 001 `Section.range` (heading through subsections); file text = whole file. |
| Writers | `plumb lock`, `plumb rename-id` (re-keys entries). `lock --check` regenerates and compares bytes after normalization. |
| Errors | A malformed snapshot (bad header, line without prefix, duplicate address, bad fp) makes every old text `Unavailable { malformed }`. Only `plumb stale` reports it as an input error (in `errors`, exit 5); every other command (`check`, `status`, hooks, MCP) keeps its exit code; `lock` is not refused and overwrites it. A snapshot that cannot be read at all is an input error like `plumb.acks`. |
| Merge | Never by hand: take either side, run `plumb lock` (as the lock). |

Size on the seed-1, 2,000-file generated corpus: 1,038,826 bytes, 2,547 entries (measured in
T097, docs/benchmarks.md; the research R2 estimate was ≈1.1 MB).

## `plumb.escalations`

```jsonl
{"plumb_escalations":1}
{"dependent":"proc-archiving#step-1","dependency":"rule-retention#period","fp":"0b44e1d2c3a5f6e7d8c9b0a1f2e3d4c5","question":"rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?"}
{"finding":{"path":"procedures/disputes.md","rule":"constraint.min","value":"0"},"question":"Which rule does the disputed-invoice procedure carry out? None exists yet."}
```

| Kind | Keys (in order) | Sort |
|------|-----------------|------|
| header | `plumb_escalations` | first |
| pair | `dependent`, `dependency`, `fp`, `origin`?, `origin_fp`?, `question` | first group, by (dependent, dependency, fp, origin, origin_fp); absent origin sorts first |
| finding | `finding` (`path`, `rule`, `value`), `question` | second group, by (path, rule, value) |

Canonical form, union merge, `--normalize`, conflicts and malformed lines behave exactly as
`plumb.acks` (001), with these rule codes (added to 001's findings contract):

| Code | Trigger |
|------|---------|
| `escalations.not-canonical` | Unsorted, duplicate lines, misplaced header. Suggestion `plumb escalate --normalize`. |
| `escalations.conflict` | Two entries with the same key and different questions. |
| `escalations.malformed` | Invalid JSON, wrong keys, `origin` without `origin_fp`, empty question, bad fp; entry ignored, exit 5. |

## `plumb.acks` version 2

Version 1 is unchanged. New optional keys, in this position:
`dependent`, `dependency`, `fp`, `origin`?, `origin_fp`?, `reason`, `caveat`?.

```jsonl
{"plumb_acks":2}
{"dependent":"proc-dunning#step-1","dependency":"rule-reminders#first-reminder","fp":"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b","origin":"rule-payment-terms#standard-term","origin_fp":"1f2e3d4c5b6a79880716253443526170","reason":"Step 1 says \"send the first reminder as the reminder rule defines\" and states no day number."}
{"dependent":"rule-reminders#first-reminder","dependency":"rule-payment-terms#standard-term","fp":"1f2e3d4c5b6a79880716253443526170","reason":"Reminder is relative to the due date; unaffected.","caveat":"The 7-day reminder is shorter than reg-late-payment-act#article-5 suggests; worth a review."}
```

- Header `2` exactly when any entry has `origin`, `origin_fp` or `caveat`; otherwise `1`.
- Key for sorting, deduplication and conflicts: (dependent, dependency, fp, origin, origin_fp).
- `origin` and `origin_fp` both or neither; `caveat` non-empty when present. Violations are
  `acks.malformed`.
