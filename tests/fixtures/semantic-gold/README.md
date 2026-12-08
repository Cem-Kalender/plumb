# semantic-gold

010 US5 (spec FR-050, rows E1–E5): the gold corpus of the semantic evaluation
(`crates/plumb/tests/semantic_eval.rs`). An invented domain, the Corvane Skyfreight Guild
(airship freight); synthetic content only. 45 documents.

`expected/gold.json` is the truth set, written by hand from the class definitions of the spec
table before the harness existed (never from `plumb related` output): `planted` links
(subject, target address, class E1–E3) and `decoys` (subject, candidate, class E4–E5). No
planted link is declared: no reference and no not-a-link record joins its two ends. A target
that is a document ID is met by any segment of that document; a section address by that
section (and the unanchored sections inside it).

The class of each pair was checked by the spec's word rule (FR-032: words folded, a stop word
in more than half of the 69 segments, an identical segment in another document is
boilerplate): E1 pairs and E4 decoys share at least two indexed words; E2 pairs share at most
one (a function word); E3 pairs share none; E5 decoys share only their boilerplate segment
(plus at most one function word). `plumb mentions` finds no unlinked mention, so layer L0
(mentions) finds none of the planted links.

| Row | Subject → target | Where |
|---|---|---|
| E1 | proc-cell-refill → rule-veil-purity | veil, gas, cell, purity, gauge, ninety |
| E1 | note-mast-icing → proc-mast-deicing | rime, mast, mooring, collar, cone, glycol, nose, frost |
| E1 | bul-storm-cutoff → rule-lightning-grounding | earthing, strap, static, discharge, riggers |
| E1 | proc-crate-lashing → rule-lashing-strength#ratchets | webbing, ratchets, hums, plucked, lashing |
| E1 | note-galley-stores → rule-galley-rations | hardtack, ration, salted, sailor, cook |
| E1 | note-propeller-wobble → proc-propeller-balancing | propeller, blade, tip, hub |
| E2 | proc-acid-stowage → note-battery-leak | both cite key `HZ-3` (register `reg-hazards`, which both cite) |
| E2 | bul-flare-carriage → proc-firework-consignments | both cite key `HZ-5` |
| E2 | note-goat-escape → rule-livestock-pens | both cite key `HZ-6` |
| E2 | proc-tower-approach → rule-tower-curfew | both cite `note-harbour-charter`, which nothing else references (coupling) |
| E2 | proc-hull-varnish → rule-drying-sheds | `bul-winter-plan` refers to both and to nothing else (co-citation) |
| E3 | note-herder-complaints → rule-quiet-hours | night droning disturbs flocks / engines idle at night near villages |
| E3 | proc-ballast-release → rule-falling-objects | release water only over open sea / nothing may drop onto fields and roofs |
| E3 | note-sickbay-log → rule-altitude-ceiling | dizziness and blue lips at altitude / bottled supply above nine thousand feet |
| E3 | note-recruit-mentoring → rule-novice-supervision | fresh hands shadow a veteran / no beginner aloft unaccompanied |
| E4 | proc-cell-refill / note-battery-cells | `cell`, `gauge`: a battery cell, not a lift gas cell |
| E4 | note-mast-icing / note-chandler | `glycol`, `collar`, `cone`: soap, collar studs, candles |
| E4 | bul-storm-cutoff / note-crew-discharge | `discharge`, `static`, `envelope`: discharge from service, a static pay rate |
| E4 | proc-crate-lashing / note-crew-discipline | `lashing`, `slack`: flogging and idleness, not cargo |
| E5 | note-goat-escape / proc-hull-varnish | the same `## Hangar contact` segment, nothing else in common |
| E5 | bul-flare-carriage / bul-storm-cutoff | the same `## Disclaimer` segment |
| E5 | proc-crate-lashing / note-sickbay-log | the same `## Escalation` segment |
| E5 | note-propeller-wobble / note-harbour-charter | the same `## Forms` segment |

`## Revision log` / `Revised each season by the guild clerk.` is the same segment in 14
documents (boilerplate, as in a real knowledge base). The other documents (watches, passengers,
maps, dues, the assembly, the route ledger) carry declared links and no planted one.
