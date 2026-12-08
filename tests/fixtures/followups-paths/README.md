# followups-paths

011 US2 (spec FR-010–FR-013): the suffix hint for unresolved paths. Synthetic content only.
Every path is written in `notes/index.md` (`doc-index`), one per line, in a code span; no
reading of any of them names a corpus file, so each is an unresolved path.

| Row | Line | Written path | Corpus files it could mean | Expected |
|-----|------|--------------|----------------------------|----------|
| P1 | 7 | `Glas.md` | `docs/concepts/Glas.md` only | `hint` `docs/concepts/Glas.md` (the one suffix match) |
| P3 | 8 | `Eis.md` | `a/Eis.md`, `b/Eis.md` | `matches` both; `hint` `a/Eis.md` (0.1.8's edit-distance hint) |
| P3b | 9 | `Kalk.md` | `a/Kalk.md` … `d/Kalk.md` (four) | no `matches`; `hint` `a/Kalk.md` (edit distance) |
| P9 | 10 | `Moors.md` | `Moor.md` at the corpus root | no suffix match; `hint` `Moor.md` (edit distance 1) |
| P11 | 11 | `Torf.md` | `docs/Torf.md` | dismissed by `plumb.notlinks`; listed with `--all` only, `hint` `docs/Torf.md` |

`expected/mentions.json` is the `result` of `plumb --format json mentions`, written by hand.
