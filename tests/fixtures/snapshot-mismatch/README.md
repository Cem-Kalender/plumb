# snapshot-mismatch fixture (002 T032)

`snapshot-basic` whose `plumb.snapshot` belongs to another lock: the rate entry's fingerprint
(`0123…cdef`) differs from the lock's and its text says 7%. That text must never be shown: with
`changes/rate-10` the old text is `fingerprint-mismatch`.
