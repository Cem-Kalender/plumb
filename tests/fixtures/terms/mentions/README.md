# terms/mentions (003 T019)

An overlay of `terms/clean` for term mentions: its `plumb.toml` is `terms/clean`'s plus
`[mentions] terms = "uses-term"`. Laid over `terms/clean` (the core harness's
`layered_files`), it adds:

- `definitions/late-fee-waiver.md`: the term `late fee waiver`, longer than `late fee`
  (`terms/clean/definitions/late-fee.md`); its own text uses its own term (not a mention);
- `definitions/invoice-copy.md`: declares `invoice` again, so `invoice` is never matched;
- `rules/terms-text.md`: case and whitespace runs, a term with a final sigma (`ΝΌΜΟΣ`,
  lowercased as `normalize_term` does: `νόμος`) written as declared and in lowercase, a term across a line break, a plural, word
  boundaries, the longer term, a term split by emphasis, the duplicated term;
- `rules/sigma-dot.md`: `ΝΌΜΟΣ.Α`, the term followed by a case-ignorable character and a
  letter. Lowercased as a whole line, its sigma is not final (`νόμοσ.α`); lowercased as a
  word, it is (`νόμος`, a match). The only occurrence in its file, so the inbound prefilter
  (impact, requirements, the post-edit hook) must find it as the full scan does.

Expectations are hand-written in `crates/plumb-core/tests/mentions.rs`; with `terms/clean`'s
own `plumb.toml` (no `[mentions]`) the same files have no term mention.
