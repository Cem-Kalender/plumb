# ack-prune fixture (T073)

`base/` and the versions `v2/`, `v3/` of `rules/payment-terms.md` (#limits: 30, 45, 60 days).
`plumb.acks.template` holds acknowledgements whose fingerprints are filled in by the test from
the lock of the named version (`{fp:<version>:<address>}`), since fingerprints are not written
by hand. Expected results in `expected.json` are hand-written, by reason text.
