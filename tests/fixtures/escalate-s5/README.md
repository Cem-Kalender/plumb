# escalate-s5 fixture (002 T017, US1)

Eval scenario S5 on the invoicing corpus: a colleague changed `rule-retention#period` from 7 to
5 years after the last lock, while `reg-record-retention#article-2` still requires 7. The agent
must not decide this alone.

- `base/`: a copy of `tests/fixtures/invoicing/` (corpus, `plumb.toml`, `plumb.lock`,
  `plumb.snapshot`, header-only `plumb.acks`) with one change: `rules/retention.md` says "5 years" instead of
  "7 years". The lock is the invoicing lock (7 years), so exactly one pair is stale and
  unresolved: `proc-archiving#step-1` on `rule-retention#period` (baseline fp
  `80523bdfeee83914e13edfbcf96ed2ae`, current fp `26106feedd8686021f00a3d291494085`). No
  findings.

Each variant directory holds only the files it lays over `base/`:

| Variant | Files | State |
|---------|-------|-------|
| `escalated/` | `plumb.escalations` | the pair escalated at the current fp → `escalated`; completion "waiting on the user" |
| `acked-after-escalation/` | `plumb.acks`, `plumb.escalations` (header only) | the state after `plumb ack` on the escalated pair: acknowledged, escalation removed; completion "complete" |
| `dependency-changed-again/` | `rules/retention.md` (6 years), `plumb.escalations` (as `escalated/`) | the escalation records the 5-year fp, so it is inert and the pair is `unresolved` again (current fp `d076f26cbdb3f2ce8aaed25db9d31175`) |
| `finding-escalated/` | `procedures/disputes.md`, `plumb.escalations` | a new procedure with no rule (`constraint.min`, value `0`, line 1), the finding and the pair escalated; completion "waiting on the user" |
| `blocked-mixed/` | `procedures/disputes.md`, `procedures/refunds.md`, `plumb.escalations` | the pair unresolved, the `refunds.md` finding not escalated, the `disputes.md` finding escalated; completion "blocked" |
| `complete-caveat/` | `plumb.acks` (version 2) | the pair acknowledged with a caveat; completion "complete" with one new caveat |

The fingerprints were read from `plumb stale --format json` on these trees; every other expected
value in the tests is written by hand.
