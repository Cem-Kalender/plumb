# hooks-broken fixture (T084)

`base/` is the `stale-basic` corpus, locked (`plumb.lock` committed and checked like `hooks/`).
`changes/edit-with-findings/` edits `rules/payment-terms.md`: #limits changes (30 → 45 days, so
`proc-approval#step-1` and `proc-archive` become unresolved) and #limits gets a reference marker
with an unknown target (`ref.unknown-target` at line 13, in a touched file). The post-edit hook
shows the finding before the impact list; the stop hook blocks on both the unresolved dependents
and the finding.
