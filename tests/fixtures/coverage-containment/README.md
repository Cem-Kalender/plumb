# coverage-containment (003 T040)

Hand-built corpus for `plumb coverage`. The schema extends the example schema (its types and
`see-also`/`uses-term` are unused here) by three document types: `need` (X in most queries), `mid`
and `src`, and the soft reference type `relates` with `allow_cycles = true`; `requires` is hard.

- `need-a#s1` requires `src-p#art-1`; `need-a#s1a` is nested under it (covered through its
  enclosing section's reference, upstream); `need-a#s3` requires its sibling `need-a#s1` (a
  witness in its own document never counts).
- `need-b` requires the file `src-p` in its frontmatter: covers `need-b#s1` upstream (the file
  contributes its references) and every section of `src-p` downstream (impact climbs to the file).
- `mid-m` requires the file `src-q`; `mid-m#x` and `mid-n#y` relate to each other (an allowed
  soft cycle) and `mid-n#y` relates to `src-r#art-1`, so `need-d#s1 -relates-> mid-m#x` reaches
  `src-r#art-1` at distance 3 when `relates` is selected.
- `need-c#s1` requires `mid-m#x`: upstream never climbs from a reached target to its file, so it
  does not reach `src-q`.

`expected/<query>.json`: the arguments after `plumb coverage`, the counts, the uncovered
addresses and, for each covered address, the witness, the distance and the path (each step
`<from> -<type>-> <to> (<path>:<line>)` or `<from> contains <to>`). Written by hand from the
files above.
