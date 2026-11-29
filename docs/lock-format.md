# Corpus files: `plumb.lock`, `plumb.snapshot`, `plumb.acks`, `plumb.escalations`, `plumb.notlinks`

All five files live at the corpus root and are committed. This page is the user-facing copy of
the file-format contracts, which are authoritative: 001's
`specs/001-plumb-consistency-cli/contracts/lock-format.md` (`plumb.lock`, `plumb.acks` version 1)
and 002's `specs/002-agent-context/contracts/files.md` (`plumb.snapshot`, `plumb.escalations`,
`plumb.acks` version 2) and 006's `specs/006-corpus-onboarding/contracts/files.md` and
`contracts/syntax.md` (`plumb.notlinks`, entry lines). Fingerprints are defined in [canonicalization.md](canonicalization.md).

Covers 001 FR-019, FR-025–FR-030 and 002 FR-005, FR-014–FR-018, FR-022, FR-039, FR-053.

## Common rules

- UTF-8, `\n` line endings, final newline.
- JSON Lines: line 1 is a header object; every following line is one entry.
- Each object is written with a fixed key order and no insignificant whitespace.
- Entries are sorted; unchanged entries produce byte-identical lines, so a diff shows only real
  changes.
- No timestamps, user names, absolute paths or host data.
- Readers accept entries in any order and duplicates (after a union merge) and normalize on the
  next write.

## `plumb.lock`

```jsonl
{"plumb_lock":1}
{"node":"proc-invoice-approval","path":"procedures/invoice-approval.md","fp":"8f1c0a7e3b9d4c2a61f0e5d7b8a93c41","src":"77aa01bc5e9f30d2c4b6a8e0f1d3c5b7"}
{"node":"proc-invoice-approval#step-2","path":"procedures/invoice-approval.md","fp":"0b44e1d2c3a5f6e7d8c9b0a1f2e3d4c5"}
{"node":"rule-payment-terms","path":"rules/payment-terms.md","fp":"c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1","src":"3e5c7a9b1d0f2e4a6c8b0d2f4a6e8c01"}
{"node":"rule-payment-terms#grace-period","path":"rules/payment-terms.md","fp":"5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d"}
{"edge":"proc-invoice-approval#step-2","type":"requires","to":"rule-payment-terms#grace-period"}
```

| Entry | Keys (in order) | Sort |
|-------|-----------------|------|
| header | `plumb_lock` | first |
| node | `node` (address), `path`, `fp`, and for file nodes only `src` (source hash) | by address, byte order |
| edge | `edge` (source address), `type`, `to` | after all nodes; by (source, type, target) |

006: with a numbering that sets `entries = true`, each table-row or list-item definition of a
key is an entry node with the address `<doc-id>@<key>`, written as a node line without `src`:
`{"node":"register-decisions@ADR-12","path":"docs/decisions.md","fp":"…"}`; its fingerprint
covers the row, or the item up to its next sibling. In `plumb.snapshot` an entry that is a
hard-reference target is a record `@ register-decisions@ADR-12 <fp>` with the entry's text.
**Forward compatibility:** only such schemas produce entry lines, and plumb older than 006
rejects a lock with them (as it rejects the schema); corpora without entries keep a lock that
every earlier plumb reads.

Nodes are written for every file and anchored section that is a graph node: addresses that are
ambiguous (an ID declared by two files, an anchor declared twice in its file) and files without
a valid ID have no node. Edges are the graph's reference edges, hard and soft: references whose
target resolves to a node (references with findings such as an unknown target are not written).
Strings are JSON-escaped; nothing else varies, so the same corpus always gives the same bytes.

- `src` is the 128-bit BLAKE3 hash (32 hex chars) of the file's normalized content: `\r\n`
  replaced by `\n` and a leading UTF-8 byte order mark removed, exactly the content the parser sees.
  It is never computed over raw disk bytes, so a CRLF checkout of an LF corpus is untouched. Unlike
  `fp`, it includes markers and frontmatter; it decides which files are "touched" (FR-024).
- Written only by `plumb lock` and `plumb rename-id`. `rename-id` updates `src` only for files it
  rewrites that were untouched before the rename (FR-005a).
- `plumb lock --check` regenerates in memory and fails (exit 1) unless the result is byte-identical
  to the committed file after the same normalization as corpus files (`\r\n` → `\n`, a leading
  BOM removed), so a CRLF checkout of the lock still matches.
- Merge conflicts: take either side, run `plumb lock` (FR-025c).

## `plumb.snapshot`

The text of every hard-reference target as of the last lock (002 FR-014–FR-019; contract:
`specs/002-agent-context/contracts/files.md`). plumb shows it as the old text of each stale
pair, next to the current text, so an agent sees what changed without git.

```text
plumb-snapshot 1
@ rule-late-interest#rate 999c83c85581c7833157c72429cfea21
| ## Rate
| <!-- plumb:anchor rate -->
|
| Overdue amounts bear interest at 8% per year.
| Interest is calculated daily.
|
```

| Element | Rule |
|---------|------|
| Header | Exactly `plumb-snapshot 1` on line 1. |
| Entry header | `@ <address> <fp>`, one space each; `fp` is the lock's fingerprint for the address. |
| Text lines | Every line of the text, prefixed `| `; an empty line is `|`. |
| Order | Entries sorted by address, byte order. |
| Content | One entry per address that is the target of at least one hard reference: a section's text runs from its heading to the end of the section (subsections included); a file target holds the whole file. |

- The text is the normalized source (`\r\n` → `\n`, a leading BOM removed), markers included,
  with a final `\n` added when the file has none. Nested targets and file targets overlap; that
  is accepted.
- Written by `plumb lock` together with `plumb.lock` (and by the stop hook when it locks), and
  re-keyed by `plumb rename-id`. Both files are written to temporary files first; the snapshot
  is renamed into place before the lock, so a failure in between leaves a snapshot whose entries
  no longer match the lock (shown as unavailable), never wrong text. Never written through a
  symbolic link.
- `plumb lock --check` also regenerates the snapshot and fails unless it is byte-identical to the
  committed one (missing counts as different).
- Old text is shown only when the entry's fingerprint equals the baseline lock's fingerprint for
  that address. Otherwise it is reported as unavailable with the reason and the fix:
  `no-snapshot` (no file, e.g. a corpus locked before snapshots existed), `no-entry` (the
  address had no hard dependents at the lock, e.g. a reference added since), `fingerprint-mismatch`
  (the snapshot belongs to another lock) or `malformed`. None of these changes a staleness
  result or an exit code, except that a malformed snapshot is an input error for `stale`
  (exit 5). `plumb lock` is never refused by a malformed snapshot; it rewrites it.
- With `--baseline <lock>`, the snapshot is `--baseline-snapshot <file>` if given, else the
  `plumb.snapshot` next to the baseline lock, else the committed one ([ci.md](ci.md)).
- Merge conflicts: take either side, run `plumb lock` (like the lock). No `merge=union`.
- Size: on the generated 2,000-file corpus (seed 1), 1,038,826 bytes with 2,547 entries, about
  40% of the corpus's 2,623,644 bytes of markdown ([benchmarks.md](benchmarks.md)).

## `plumb.acks`

```jsonl
{"plumb_acks":1}
{"dependent":"proc-invoice-approval#step-2","dependency":"rule-payment-terms#grace-period","fp":"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b","reason":"Grace period extended; step 2 already refers to 'the grace period' without a number."}
```

| Keys (in order) | Sort |
|-----------------|------|
| `dependent`, `dependency`, `fp`, `origin`?, `origin_fp`?, `reason`, `caveat`? (absent keys omitted) | by (dependent, dependency, fp, origin, origin_fp); an absent origin first |

- **Header version (002 FR-053):** the header is `{"plumb_acks":2}` exactly when at least one
  entry has `origin`, `origin_fp` or `caveat`, otherwise `{"plumb_acks":1}`. A file with only
  001-style entries stays byte-identical to 001's format; plumb reads both versions.
- `origin` and `origin_fp` (002 FR-022) mark the acknowledgement of a passed-on pair: the address
  whose change started the review chain and its fingerprint when acknowledged (both present or
  both absent; written by `plumb ack … --origin <origin>`). Such an entry applies to passed-on
  pairs only, while `fp` and `origin_fp` are both current.
- `caveat` (002 FR-039, `plumb ack … --caveat <text>`): a doubt shown to the user by `plumb
  status` until the acknowledgement is pruned; it never changes a status.

- `reason` is a JSON string; newlines are escaped, so each acknowledgement stays on one line.
- Recommended `.gitattributes`: `plumb.acks merge=union`. Because each entry is one line, concurrent
  additions merge without conflicts (FR-029). The setup docs include this line.
- Written by `plumb ack`, `plumb ack --prune`, `plumb ack --normalize` and `plumb rename-id`. Never
  by `plumb lock`. Every write produces the canonical form.

### Canonical form and union merges

A union merge can leave lines unsorted, duplicated, or produce two entries for the same key
(`dependent`, `dependency`, `fp`) with different reasons.

| State | Reported by `validate` as | Effect on staleness | Repair |
|-------|---------------------------|---------------------|--------|
| Lines out of order, or exact duplicates | `acks.not-canonical` (error) | None; entries are read normally | `plumb ack --normalize` |
| Two entries with the same key and different content | `acks.conflict` (error, one per key, both lines listed) | The entries still count as an acknowledgement | Delete one line by hand, then `plumb ack --normalize` |
| Line that is not valid JSON, misses or adds a key, has an `fp` that is not 32 hex characters or an empty `reason` | `acks.malformed` (error) | Entry ignored; `complete: false`, exit 5 | Fix by hand |

The header line must be first and appear once; anything else is `acks.not-canonical`.
`acks.not-canonical` is reported once, at the first line that differs from the canonical form
(malformed lines left out of the comparison; entries with the same key compared by key only);
`acks.conflict` once per key, at its first line, with the other lines in `related`. An
acknowledgement applies while the dependency's current fingerprint equals its `fp` and the
dependent has not changed since the baseline (a changed dependent is `updated`). Fixtures
simulate union-merged files for each row.

## Day-to-day rules

- Never edit `plumb.lock` or `plumb.snapshot` by hand. Both are written by `plumb lock` (and by
  the Claude Code stop hook when the completion check passes) and rewritten by
  `plumb rename-id`. Commit `plumb.snapshot` together with `plumb.lock`.
- After a merge conflict in `plumb.lock`, take either side and run `plumb lock`; CI's
  `plumb lock --check` confirms the result.
- `plumb.acks` is written by `plumb ack` (and `--prune`, `--normalize`) and `plumb rename-id`.
  Add `plumb.acks merge=union` to `.gitattributes`; after a union merge, run
  `plumb ack --normalize`.
- `plumb ack --prune` belongs on the main branch after `plumb lock`: pull requests need their
  acknowledgements for CI's comparison with the target branch's lock.

## `plumb.notlinks`

Not-a-link records (006, written by `plumb notlink`, `--prune`, `--normalize` and
`plumb rename-id`) live in `plumb.notlinks` next to `plumb.acks`: one JSON line per record
(`from`, `to`, `text`, `reason`) after the header `{"plumb_notlinks":1}`, sorted by
(`from`, `to`, `text`), deduplicated, never written through a symbolic link. The format and its
problems (`notlinks.not-canonical`, `notlinks.conflict`, `notlinks.malformed`, defined as the
`acks.*` cases) are specified in
[`specs/006-corpus-onboarding/contracts/files.md`](../specs/006-corpus-onboarding/contracts/files.md);
`docs/mentions.md` ("Not a link") explains their use. Unlike `plumb.acks`, the file is read only
by the mention commands (`mentions`, `notlink`, `status`), the advisory mention lists of
`impact`, `requirements` and the post-edit hook, and `rename-id`; `validate`, `lock`, `stale`,
`check` and the stop hook never read it, and its problems are never validation findings. Add
`plumb.notlinks merge=union` to `.gitattributes` and run `plumb notlink --normalize` after a
union merge.

## `plumb.escalations`

Escalations (questions that wait on the user, written by `plumb escalate`) live in
`plumb.escalations` next to `plumb.lock` and `plumb.acks`. The format, its canonical form and the
`escalations.*` rules are specified in the 002 contract
[`specs/002-agent-context/contracts/files.md`](../specs/002-agent-context/contracts/files.md)
(section "`plumb.escalations`"); it follows the rules of `plumb.acks` above (one JSON line per
entry, sorted, union-mergeable, never written through a symbolic link).

```jsonl
{"plumb_escalations":1}
{"dependent":"proc-archiving#step-1","dependency":"rule-retention#period","fp":"0b44e1d2c3a5f6e7d8c9b0a1f2e3d4c5","question":"rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?"}
{"finding":{"path":"procedures/disputes.md","rule":"constraint.min","value":"0"},"question":"Which rule does the disputed-invoice procedure carry out? None exists yet."}
```

| Kind | Keys (in order) | Sort |
|------|-----------------|------|
| pair | `dependent`, `dependency`, `fp`, `origin`?, `origin_fp`?, `question` | first, by (dependent, dependency, fp, origin, origin_fp) |
| finding | `finding` (`path`, `rule`, `value`), `question` | after the pairs, by (path, rule, value) |

An escalated pair or finding does not block the agent's stop hook (the agent finishes "waiting on
the user", exit 6 from `check` and `stale`), but `plumb lock` refuses and CI keeps failing until
the user decides. A finding escalation applies only to a finding in a file changed since the
last lock. The file is written by `plumb escalate` (`--prune`, `--normalize`), `plumb ack`
(acknowledging an escalated pair removes its escalation in the same write) and
`plumb rename-id` (re-keys entries); never by `plumb lock`. Add
`plumb.escalations merge=union` to `.gitattributes` and run `plumb escalate --normalize` after a
union merge. Acknowledging an escalated pair removes its escalation in the same write;
`plumb escalate --prune` removes escalations that no longer apply.
