# ab012-superseded

012 US6 (spec FR-050–FR-055, rows S1–S22): a reference type with `replaces = true`
(`supersedes`, soft) states that its source replaces its target. The target, and everything
inside it, is superseded; a hard reference to it is the finding `ref.superseded` naming the
replacements; `impact`, `requirements` and `graph` show `superseded_by`. Synthetic content only.
This file is excluded by `plumb.toml`. The base validates with exit 1 (S1's finding only).

## Files and IDs

| File | ID | Notes |
|------|----|-------|
| `regs/decisions.md` | `reg-dec` | register of the numbering `dec` (`entries = true`): table rows `B1`–`B5` (lines 10–14); B3's row (line 12) holds `<!-- plumb:supersedes reg-dec@B1 -->` |
| `notes/ferry.md` | `note-ferry` | frontmatter `requires: reg-dec@B1` (line 7) |
| `notes/quay.md` | `note-quay` | frontmatter `see-also: reg-dec@B1` (line 7) |
| `notes/old.md` | `note-old` | anchored `## Scope` (`note-old#scope`, line 8) |
| `notes/new.md` | `note-new` | anchored `## Plan` (`note-new#plan`, line 8) |

`expected/` holds the hand-written `result` of `validate`, `impact reg-dec@B1`,
`requirements note-ferry` and `graph` (JSON).

## Variants (built in memory by the row tests)

- **S5 variant**: `note-new`'s frontmatter declares `refs: {supersedes: [note-old]}`, so
  `note-old` and `note-old#scope` are superseded by `note-new`. S5 adds `requires: note-old#scope`
  to `note-ferry`; S8 adds `refs: {requires: [reg-dec@B1]}` to `note-old`; S18 adds
  `<!-- plumb:requires note-old -->` under `note-new`'s `## Plan`.
- **S6**: `note-ferry` requires `reg-dec` instead of `reg-dec@B1`.
- **S7 hard**: `[ref_types.supersedes] class = "hard"`.
- **S9**: B3's row also holds `<!-- plumb:requires reg-dec@B1 -->`.
- **S10**: B4's row holds `<!-- plumb:supersedes reg-dec@B3 -->`.
- **S11**: B4's and B5's rows hold `<!-- plumb:supersedes reg-dec@B2 -->`; `note-ferry` also
  requires `reg-dec@B2`.
- **S13**: `replaces = true` removed from `plumb.toml`.
- **S16**: B1's row holds `<!-- plumb:supersedes reg-dec@B3 -->`.
- **S21**: no document-level `supersedes`; under `note-new`'s `## Plan`
  `<!-- plumb:supersedes note-old#scope -->`; `note-new`'s frontmatter `requires: note-old#scope`.
- **S22**: S5 variant; a `notes/mid.md` (`note-mid`, anchored `## Scope`) required as
  `note-mid#scope` by `note-ferry` (line 8) and under `note-new`'s `## Plan` (line 13); locked,
  then deleted.
- **S19**: B3's marker removed; B1's row holds `<!-- plumb:supersedes reg-dec@B1 -->`.

## Rows

| Row | Where | Expected |
|-----|-------|----------|
| S1 | base, `notes/ferry.md:7` | `ref.superseded`, value `reg-dec@B1`, message names `reg-dec@B3`, suggestion `reg-dec@B3`; exit 1 (`expected/validate.json`) |
| S2 | base, `notes/quay.md:7` | no finding; `requirements note-quay --soft`: `reg-dec@B1` with `superseded_by` [`reg-dec@B3`] |
| S3 | `plumb impact reg-dec@B1` | `superseded_by` [`reg-dec@B3`] on the result (`expected/impact.json`) |
| S4 | `plumb requirements note-ferry` | `reg-dec@B1` with `superseded_by` [`reg-dec@B3`] (`expected/requirements.json`); text "(superseded by reg-dec@B3)" |
| S5 | S5 variant | `ref.superseded` for `note-old#scope` |
| S6 | S6 | no finding |
| S7 | base and S7 hard | no finding for the `supersedes` reference |
| S8 | S5 variant + S8 | no finding (source superseded) |
| S9 | S9 | no finding (source is a replacement) |
| S10 | S10 | S1's finding names `reg-dec@B3` only |
| S11 | S11 | `reg-dec@B2` `superseded_by` [`reg-dec@B4`, `reg-dec@B5`]; suggestion `reg-dec@B4` |
| S12 | `../ab012-superseded-errors/not-a-bool/` | schema error `invalid-value`, exit 3 |
| S13 | S13 | no `superseded_by` member, no `ref.superseded` |
| S14 | `plumb graph --format json` | `reg-dec@B1` has `superseded_by` [`reg-dec@B3`] (`expected/graph.json`) |
| S15 | `../ab012-superseded-errors/unknown-target/` | `ref.unknown-target`; nothing superseded |
| S16 | S16 | no `cycle`; both superseded; no `ref.superseded` for the `supersedes` references |
| S17 | post-edit hook for `notes/ferry.md` | requirements line for `reg-dec@B1` ends "(superseded by reg-dec@B3)" |
| S18 | S5 variant + S18 | no finding at `notes/new.md` (the source is inside the replacement `note-new`) |
| S19 | S19 | `ref.self` at `regs/decisions.md:10`; nothing superseded, no `ref.superseded` |
| S21 | S21 | `ref.superseded` at `notes/new.md:7` naming `note-new#plan`, no suggestion (inside the source's own document) |
| S22 | S22 | `ref.deleted-target` at `notes/ferry.md:8` and `notes/new.md:13`, neither with a suggestion |
