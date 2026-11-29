# notlinks-union-merge (006 US3)

The `notlinks-basic` documents with a `plumb.notlinks` as a union merge of two branches leaves
it: a repeated header, records out of order and an exact duplicate. Readers report
`notlinks.not-canonical` once, at line 2 (the first line that differs from the canonical form); both records still apply (`Glossary` in
`policies-access#scope` and in `policies-retention#scope` are dismissed); `plumb notlink
--normalize` rewrites the file canonically. Expectations in `crates/plumb/tests/cli_notlink.rs`.
