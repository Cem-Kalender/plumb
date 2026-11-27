# requirements fixture (002 T051)

Upstream view (FR-025, FR-026). Every `expected-requirements/*.json` is derived by hand from the
references below; texts are the normalized source of the file or of the section's byte range
(heading line up to the next heading of the same or a higher level, subsections included).

Hard references (`requires`, and `relates`, which allows cycles):

- `rule-terms` (file, frontmatter) requires `reg-base` (terms.md:7)
- `rule-terms#payment` requires `reg-act#article-1` (terms.md:15)
- `rule-terms#late` (in #payment) requires `rule-interest#rate` (terms.md:21)
- `rule-terms#detail` (in #late) requires `reg-act#article-2` (terms.md:28)
- `rule-terms#early` (in #payment, sibling of #late) requires `rule-early` (terms.md:34)
- `rule-terms#other` requires `rule-other` (terms.md:40)
- `reg-act#article-2` requires `reg-base#s1` (act.md:15)
- `rule-interest#rate` requires `reg-act#article-1` (interest.md:10) and relates `rule-pair#x`
  (interest.md:11); `rule-pair#x` relates `rule-interest#rate` (pair.md:10): an allowed cycle
- `rule-other` requires `reg-gone` (other.md:7), deleted since the lock (`ref.deleted-target`)

Soft references (`see-also`): `rule-terms` → `reg-act` (terms.md:9), `rule-terms#late` →
`reg-base#s2` (terms.md:22).

Cases:

- `late`: the items are `#late`, its subsection `#detail`, its enclosing `#payment` and the file;
  not the sibling `#early` or `#other`. Direct: the targets of those four. `reg-base#s1` is at
  distance 1 through containment (the file requirement `reg-base` contains it) and is listed
  because `reg-act#article-2` (also at distance 1) requires it; its `via` is the reference that
  reached `reg-base`. `rule-pair#x` is at distance 2 (no text). Upstream traversal never goes
  from a target to its enclosing file: `rule-interest` and `reg-act` are not reached. The cycle
  is reported.
- `late-soft`: the same plus the direct soft targets of the items, not followed; `reg-base#s2`
  is listed as soft because it is not a hard entry.
- `file`: a file target (given as a path): the file and all its sections.
- `early`: the sibling case; `reg-base#s1` is not listed, since nothing reached requires it.
- `rate`: the cycle seen from one of its members; `rule-pair#x` relates back to an item, which is
  never an entry.
- `other`: a reference to a deleted target is a finding, not a requirement.
- `deleted`, `unknown-anchor`: refused targets, as in impact.
