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

## Outcome (T035, 2026-12-07)

Run against the release binary of `008-int4` (version 0.1.7) on scratch copies of the fixtures,
each JSON output checked row by row against `expected/outcomes.json` (139 checks): **pass**.

1. US1: every P row has its outcome (target, source, status; P6, P10, P11 self; P23 nothing);
   `ambiguous_paths` holds exactly P7, P8 and P12 with their candidates and link commands. With
   `/` added to P7 it is a path mention of `agent-root` and no longer ambiguous.
   `register-precision` keeps its targets (`guard_008`, strict).
2. US2: `unresolved_paths` holds exactly U1, U5, U6, U8, U9 (twice) and U10 with their hints;
   U2–U4, U7, U11, U12 report nothing. `plumb notlink doc-missing#retired path: --text
   docs/retired.md --reason "removed on purpose"` exits 0 and U1 is then `dismissed`. With
   `variants/strict.toml`: `validate` exits 1 and its ten `path.unresolved` findings equal
   `expected/findings-strict.json` (rule, path, line, value, suggestion); `lock` refuses (exit 1);
   `notlink` refuses with `notlink.strict-paths`.
3. US3: K1–K6, K8 and K12 have their `plumb.toml` and their `variants/none.toml` (0.1.6)
   outcomes; with `variants/strict.toml` `validate` exits 1 with `citation.ambiguous` (K7);
   `resolution-keys-errors`: `numbering.unknown-bind` for `doc:procedure-intak` (suggestion
   `procedure-intake`, K13) and `archive/**` (K14).
4. US4: H1–H14 and S1–S5, S7, S8 have their outcomes with `plumb.toml`, `variants/no-spans.toml`
   and `variants/none.toml` (no title or code-span mention with `none`).
5. `cargo test -p plumb --test guard_008`: 2 passed, with `STRICT = true` (T030).
