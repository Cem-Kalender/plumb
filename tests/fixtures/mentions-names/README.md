# mentions-names (003 T018)

Name mentions (FR-001a) with `[mentions] names = ["code", "aliases"]`; expectations hand-written
in `crates/plumb-core/tests/mentions.rs`. All mentions are in `notes/text.md`.

- `WK-68` (`ctl-wk-68`) and `WK-68(3)` (`ctl-wk-68-3`): the longer name wins; `WK-689` and
  `wk-68` are no mention.
- `ctl-qx-1`: `code: QX-1` and the list field `aliases: [Q one, QX-ONE]`, each a name.
- `DUP-1` is the code of `ctl-dup-a` and `ctl-dup-b`: ambiguous, never matched, listed once.
- `title` is not a name field: `Account Management` is no mention.
- `ctl-wk-68` names its own code in its text: not a mention.
- `§ 4` (`ctl-sec`) and `(A)` (`ctl-paren`) start with a non-token character, which is its own
  boundary; `§ 4` ends with a token character, so `§ 45` is no mention.
