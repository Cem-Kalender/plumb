# names-scoped (006 US3)

Scoped and case-insensitive name fields (FR-027, FR-028). Expectations are hand-written in
`crates/plumb/tests/cli_mentions.rs` (`scoped_names`).

- `label` (definitions) is matched in `policies/**` only, `short` (registers) in files of type
  `rule` only, `word` everywhere, case-insensitively.
- `Ledger` is the `label` of `def-ledger` and the `short` of `register-ledger`: disjoint scopes, so
  `policies/payments.md` names `def-ledger`, `rules/payments.md` names `register-ledger`, neither is
  ambiguous, and `notes/payments.md` names neither. `ledger` (lower case) is no mention (exact).
- `Vault` is the `label` of `def-vault-a` and `def-vault-b` (ambiguous in `policies/**`, listed
  once, never matched there) and the `short` of `register-vault` (matched in `rules/payments.md`).
- `glossary` (`word` of `def-glossary`, case `ignore`): `glossary`, `Glossary` and `GLOSSARY` are
  all mentions.
