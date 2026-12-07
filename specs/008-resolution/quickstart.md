# Quickstart (008)

Each fixture is copied to a scratch directory; commands run with `--root <copy>`; expected values
are in its `expected/outcomes.json`.

1. **US1** (`resolution-paths`): `plumb mentions --all --format json`: every P row has its outcome;
   `ambiguous_paths` holds exactly P7, P8 and P12. Add `/` to the P7 path: it names the root
   `CLAUDE.md`. `tests/fixtures/register-precision/` keeps its 0.1.4 targets.
2. **US2** (same fixture): `unresolved_paths` holds exactly U1, U5, U6, U8, U9 (twice), U10;
   `plumb notlink <from> path: --text docs/retired.md --reason "removed on purpose"` dismisses U1.
   With `variants/strict.toml`: `validate` exits 1 with `expected/findings-strict.json`, `lock`
   refuses, `notlink` refuses with `notlink.strict-paths`.
3. **US3** (`resolution-keys`): K1–K6, K8 and K12 have their outcomes, K7 with `variants/strict.toml`;
   with `variants/none.toml`, 0.1.4's;
   `resolution-keys-errors`: `numbering.unknown-bind` for K13 (hint `procedure-intake`) and K14.
4. **US4** (`resolution-titles`): H1–H14, S1–S5, S7 and S8 have their outcomes; with `variants/none.toml`
   no title or code-span mention.
5. **No regression**: `cargo test -p plumb --test guard_008`.
