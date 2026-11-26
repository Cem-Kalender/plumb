# impact-via fixture (review round 1)

`via` must list exactly the references on the entry's shortest paths, also when the entry is
reached through one of its own sections (containment costs 0, FR-015/FR-017).

Hard references: x→t (x.md:7), y→t (y.md:7), f→x (f.md:7), f#s→t (f.md:13), g→f (g.md:7),
h→t (h.md:7), h#a→t (h.md:13), k→x (k.md:7), k→y (k.md:8).

- impact `rule-t`: rule-f is at distance 1 through its section #s, so its `via` is f.md:13, not
  its own f.md:7 (which reaches it only at 2). rule-h is at 1 both by its own reference
  (h.md:7) and through #a (h.md:13): two `via`. rule-k is at 2 through x and y: two `via`.
- impact `rule-x`: #s is not affected, so rule-f is at 1 via f.md:7.
