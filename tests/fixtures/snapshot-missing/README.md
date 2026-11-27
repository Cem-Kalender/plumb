# snapshot-missing fixture (002 T032)

`snapshot-basic` locked by plumb 001: `base/` has `plumb.lock` but no `plumb.snapshot`. With
`changes/rate-10` the staleness result equals snapshot-basic's; the old text is unavailable
(`no-snapshot`) with the fix (`plumb lock` once the changes are resolved).
