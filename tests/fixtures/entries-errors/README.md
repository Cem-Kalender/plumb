# Entries error fixture (006 US6, T060)

The `entries` fixture's schema, registers, rule and retention policy, plus:

- `docs/decisions.md`: a row `reserved` that defines no key, with a reference marker →
  `marker.misplaced` (only an entry's row may hold one).
- `policies/archive.md`: entry addresses that name no entry node → `ref.unknown-target` with the
  address that contains the key as suggestion: `register-decisions@ADR-7` (frontmatter; heading
  key, section `retired`), `register-standards@STD-1` (marker; anchored heading `std-1`),
  `register-standards@STD-2` (unanchored heading: the file), `register-decisions@ADR-99`
  (undefined key: no suggestion); a reference marker under an unanchored heading →
  `anchor.required` (001, unchanged). Its prose cites `ADR-7`, `STD-1`, `STD-2` and names
  `register-decisions@ADR-7`, which is no entry address mention.
