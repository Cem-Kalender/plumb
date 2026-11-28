# mentions-markers (003 T006)

Mention markers (contracts/syntax.md "Mention marker grammar") in every allowed and disallowed
position. Expected findings are hand-written in `expected-errors.json`.

- `rules/alpha.md`: valid inline mention markers in a paragraph (line 9), a heading (line 11), a
  tight list item (line 15) and a table row (line 20); a marker block with only a mention line
  and no anchor marker (line 23, under `## Background`), which needs no anchor. The only
  declared reference is `rule-alpha#terms` requires `rule-beta#limits` (line 13): the graph has
  that one edge, the mention markers add none.
- `rules/beta.md`: the mentioned document, sections `#scope` and `#limits`.
- `rules/gamma.md`: a mention marker in the marker block of a level-1 heading (line 8,
  `marker.level1`), a standalone mention marker outside a marker block (line 12,
  `marker.misplaced`), a mention marker without an argument (line 16, `marker.malformed`), and on
  line 18 an inline `plumb:requires` comment (still `marker.misplaced`) next to an inline mention
  marker whose target is not an address (`marker.malformed`).

003 T020 extends the corpus for the linked/marked rule (expectations hand-written in
`crates/plumb-core/tests/mentions.rs`):

- `rules/delta.md`: `#outer` has a soft reference to `rule-beta#scope` (links `#outer`'s and the
  subsection `#inner`'s mentions of `rule-beta#limits`, inside the target, and of the file
  `rule-beta`, which contains it); `#sibling` requires `rule-epsilon#one` and names its sibling
  `rule-epsilon#two` (unlinked).
- `rules/epsilon.md`: the file refers to `rule-gamma` (links a mention of `rule-gamma#details`);
  a marker-block line naming `rule-alpha` covers `#one` and its subsection `#one-sub`; an inline
  marker covers only its own paragraph; unused markers: unknown (`rule-zeta`), ambiguous
  (`rule-dup`), covering nothing (`rule-beta`). `rules/alpha.md`'s inline markers next to linked
  mentions are redundant.
- `rules/dup-1.md`, `rules/dup-2.md`: the ID `rule-dup` declared twice (`id.duplicate`).
