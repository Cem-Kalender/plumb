//! SC-008 (T042): `coverage` equals the per-item brute-force definition of FR-016 on every
//! fixture corpus and on generated corpora, for seeded random selectors, `via` sets, directions
//! and depths.
//!
//! The brute force here is independent of `plumb_core::coverage`: node types and fields come from
//! the graph export, and for every X node it runs its own traversal — the `requirements` walk
//! (upstream: the node and its subsections fully expanded, its enclosing sections and file by
//! their own references only) or the `impact` walk (downstream: containers at cost 0, referrers
//! over a selected reference at cost 1; a file starts from all its nodes) — with the reference
//! filter and the depth limit, then takes the reached Y node outside the X node's document with
//! the smallest (distance, address). The covered/uncovered split, every witness and every
//! distance must be equal; every witness path must be a walk the traversal can take, over real
//! edges of selected types, from the X node to the witness, with `distance` references.

mod common;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use common::{fixture_dir, walk};
use plumb_core::Corpus;
use plumb_core::coverage::{
    Condition, CoverageRequest, CoverageResult, Direction, NodeKind, Op, Selector, coverage,
};
use plumb_core::export::{FieldValue, export};
use plumb_core::graph::{EdgeKind, Graph};
use plumb_core::model::{Address, RelPath};
use plumb_core::schema::{RefClass, Schema, parse_schema};

/// Seeded xorshift.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn chance(&mut self, num: u64, den: u64) -> bool {
        self.next() % den < num
    }
}

/// A node as the export describes it.
struct Node {
    is_file: bool,
    /// 006 US6.
    is_entry: bool,
    doc_type: Option<String>,
    fields: BTreeMap<String, FieldValue>,
}

/// Node descriptions by address, from the export (sections take their file's fields).
fn nodes(corpus: &Corpus) -> BTreeMap<Address, Node> {
    let e = export(corpus).result;
    let mut fields: BTreeMap<String, BTreeMap<String, FieldValue>> = BTreeMap::new();
    for n in &e.nodes {
        if let Some(f) = &n.fields {
            fields.insert(n.address.doc_id().to_string(), f.clone());
        }
    }
    e.nodes
        .iter()
        .map(|n| {
            (
                n.address.clone(),
                Node {
                    is_file: n.kind == "file",
                    is_entry: n.kind == "entry",
                    doc_type: n.doc_type.clone(),
                    fields: fields.get(n.address.doc_id()).cloned().unwrap_or_default(),
                },
            )
        })
        .collect()
}

fn selected(s: &Selector, n: &Node) -> bool {
    let kind_ok = match s.kind {
        NodeKind::Any => true,
        NodeKind::File => n.is_file,
        NodeKind::Section => !n.is_file && !n.is_entry,
        NodeKind::Entry => n.is_entry,
    };
    let type_ok =
        s.doc_types.is_empty() || n.doc_type.as_ref().is_some_and(|t| s.doc_types.contains(t));
    let where_ok = s.where_.iter().all(|c| {
        let has = match n.fields.get(&c.field) {
            None => false,
            Some(FieldValue::One(v)) => v == &c.value,
            Some(FieldValue::Many(v)) => v.contains(&c.value),
        };
        (c.op == Op::Eq) == has
    });
    kind_ok && type_ok && where_ok
}

fn types_of(schema: &Schema, via: &[String]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for v in via {
        match v.as_str() {
            "class:hard" | "class:soft" => {
                let class = if v == "class:hard" {
                    RefClass::Hard
                } else {
                    RefClass::Soft
                };
                out.extend(
                    schema
                        .ref_types
                        .values()
                        .filter(|t| t.class == class)
                        .map(|t| t.name.clone()),
                );
            }
            t => {
                out.insert(t.to_string());
            }
        }
    }
    out
}

fn ref_type(k: &EdgeKind) -> Option<&str> {
    match k {
        EdgeKind::Ref { ref_type, .. } => Some(ref_type),
        EdgeKind::Contains => None,
    }
}

/// The enclosing nodes of `a` (its enclosing sections and file), nearest first.
fn containers(g: &Graph, a: &Address) -> Vec<Address> {
    let mut out = Vec::new();
    let mut cur = g.node(a).unwrap();
    loop {
        let up = g
            .incoming(cur)
            .into_iter()
            .find(|(_, k)| matches!(k, EdgeKind::Contains));
        match up {
            Some((p, _)) => {
                out.push(g.address(p).clone());
                cur = p;
            }
            None => return out,
        }
    }
}

/// The brute-force answer for one X node: `(distance, witness)` or `None`.
fn per_item(
    g: &Graph,
    x: &Address,
    y: &BTreeSet<Address>,
    via: &BTreeSet<String>,
    direction: Direction,
    cap: Option<u32>,
) -> Option<(u32, Address)> {
    let sel = |k: &EdgeKind| ref_type(k).is_some_and(|t| via.contains(t));
    // 0-1 BFS over (node, full) states (downstream: `full` is always true).
    let mut dist: BTreeMap<(Address, bool), u32> = BTreeMap::new();
    let mut queue: VecDeque<(Address, bool, u32)> = VecDeque::new();
    let mut seed = |a: Address, full: bool, q: &mut VecDeque<(Address, bool, u32)>| {
        if dist.insert((a.clone(), full), 0).is_none() {
            q.push_back((a, full, 0));
        }
    };
    match direction {
        Direction::Upstream => {
            seed(x.clone(), true, &mut queue);
            for c in containers(g, x) {
                seed(c, false, &mut queue);
            }
        }
        Direction::Downstream => {
            seed(x.clone(), true, &mut queue);
            if x.is_file() {
                for a in g.addresses().filter(|a| a.doc_id() == x.doc_id()) {
                    seed(a.clone(), true, &mut queue);
                }
            }
        }
    }
    while let Some((a, full, d)) = queue.pop_front() {
        if dist.get(&(a.clone(), full)) != Some(&d) {
            continue;
        }
        let n = g.node(&a).unwrap();
        let mut next: Vec<(Address, bool, u32)> = Vec::new();
        match direction {
            Direction::Upstream => {
                for (t, k) in g.outgoing(n) {
                    match k {
                        EdgeKind::Contains if full => next.push((g.address(t).clone(), true, d)),
                        _ if sel(k) => next.push((g.address(t).clone(), true, d + 1)),
                        _ => {}
                    }
                }
            }
            Direction::Downstream => {
                for (s, k) in g.incoming(n) {
                    match k {
                        EdgeKind::Contains => next.push((g.address(s).clone(), true, d)),
                        _ if sel(k) => next.push((g.address(s).clone(), true, d + 1)),
                        _ => {}
                    }
                }
            }
        }
        for (b, f, nd) in next {
            if cap.is_some_and(|c| nd > c) {
                continue;
            }
            let key = (b.clone(), f);
            if dist.get(&key).is_none_or(|old| nd < *old) {
                dist.insert(key, nd);
                if nd == d {
                    queue.push_front((b, f, nd));
                } else {
                    queue.push_back((b, f, nd));
                }
            }
        }
    }
    dist.into_iter()
        .filter(|((a, _), _)| y.contains(a) && a.doc_id() != x.doc_id())
        .map(|((a, _), d)| (d, a))
        .min()
}

/// (from, to, type, path, line) of an edge.
type EdgeKey = (String, String, Option<String>, Option<String>, Option<u32>);

/// The witness path must be a walk of the per-item traversal over real, selected edges.
fn check_path(
    g: &Graph,
    e: &plumb_core::coverage::CoveredEntry,
    via: &BTreeSet<String>,
    direction: Direction,
) {
    let edges: BTreeSet<EdgeKey> = g
        .edges()
        .into_iter()
        .map(|(a, b, k)| {
            let (t, p, l) = match k {
                EdgeKind::Ref { ref_type, loc, .. } => (
                    Some(ref_type.clone()),
                    Some(loc.path.to_string()),
                    Some(loc.line),
                ),
                EdgeKind::Contains => (None, None, None),
            };
            (a.to_string(), b.to_string(), t, p, l)
        })
        .collect();
    let mut cur = e.address.to_string();
    let mut refs = 0;
    let mut phase_one = true; // upstream: climbing to a container; downstream: into a file
    for s in &e.witness_path {
        let key = (
            s.from.to_string(),
            s.to.to_string(),
            s.ref_type.clone(),
            s.path.as_ref().map(RelPath::to_string),
            s.line,
        );
        assert!(edges.contains(&key), "{}: no edge {key:?}", e.address);
        let contains = s.kind == "contains";
        assert_eq!(contains, s.ref_type.is_none());
        if !contains {
            assert!(via.contains(s.ref_type.as_ref().unwrap()), "{}", e.address);
            refs += 1;
        }
        let forward = s.from.as_str() == cur;
        let backward = s.to.as_str() == cur;
        assert!(
            forward || backward,
            "{}: step {key:?} does not continue at {cur}",
            e.address
        );
        match direction {
            Direction::Upstream => {
                if backward && !forward {
                    // Climbing from X to an enclosing node: containment only, before any
                    // reference.
                    assert!(contains && phase_one, "{}: {key:?}", e.address);
                    cur = s.from.to_string();
                } else {
                    phase_one = false;
                    cur = s.to.to_string();
                }
            }
            Direction::Downstream => {
                if forward && !backward {
                    // Entering a section of the X file: containment only, at the start.
                    assert!(
                        contains && phase_one && e.address.is_file(),
                        "{}: {key:?}",
                        e.address
                    );
                    cur = s.to.to_string();
                } else {
                    phase_one = false;
                    cur = s.from.to_string();
                }
            }
        }
    }
    assert_eq!(
        cur,
        e.witness.to_string(),
        "{}: the path ends elsewhere",
        e.address
    );
    assert_eq!(refs, e.distance, "{}", e.address);
}

/// Compare `coverage` with the brute force for one request.
fn compare(corpus: &Corpus, info: &BTreeMap<Address, Node>, req: &CoverageRequest, what: &str) {
    let r: CoverageResult = coverage(corpus, req).result;
    assert!(r.refused.is_none(), "{what}: {:?} {req:?}", r.refused);
    let parsed = corpus.parse();
    let g = &parsed.graph;
    let via = types_of(&corpus.schema, &req.via);
    let x: Vec<&Address> = info
        .iter()
        .filter(|(_, n)| selected(&req.from, n))
        .map(|(a, _)| a)
        .collect();
    let y: BTreeSet<Address> = info
        .iter()
        .filter(|(_, n)| selected(&req.to, n))
        .map(|(a, _)| a.clone())
        .collect();
    assert_eq!(
        (r.from_count, r.to_count),
        (x.len(), y.len()),
        "{what} {req:?}"
    );
    let mut want_uncovered = Vec::new();
    let mut want_covered = Vec::new();
    for a in x {
        match per_item(g, a, &y, &via, req.direction, req.max_depth) {
            None => want_uncovered.push(a.to_string()),
            Some((d, w)) => want_covered.push((a.to_string(), w.to_string(), d)),
        }
    }
    let got_uncovered: Vec<String> = r.uncovered.iter().map(|e| e.address.to_string()).collect();
    assert_eq!(got_uncovered, want_uncovered, "{what} {req:?}");
    let covered = r.covered.as_ref().unwrap();
    let got_covered: Vec<(String, String, u32)> = covered
        .iter()
        .map(|e| (e.address.to_string(), e.witness.to_string(), e.distance))
        .collect();
    assert_eq!(got_covered, want_covered, "{what} {req:?}");
    for e in covered {
        check_path(g, e, &via, req.direction);
    }
}

/// A random selector over the corpus's types and field values.
fn selector(rng: &mut Rng, schema: &Schema, info: &BTreeMap<Address, Node>) -> Selector {
    let types: Vec<&String> = schema.doc_types.keys().collect();
    let mut doc_types = Vec::new();
    if !types.is_empty() && rng.chance(3, 4) {
        for _ in 0..=rng.below(2) {
            doc_types.push(types[rng.below(types.len())].clone());
        }
        doc_types.sort();
        doc_types.dedup();
    }
    let kind = [
        NodeKind::Any,
        NodeKind::File,
        NodeKind::Section,
        NodeKind::Entry,
    ][rng.below(4)];
    let mut where_ = Vec::new();
    if rng.chance(1, 3) {
        // A field value of a random node whose type is selected (or any node).
        let candidates: Vec<(&String, String)> = info
            .values()
            .filter(|n| {
                doc_types.is_empty() || n.doc_type.as_ref().is_some_and(|t| doc_types.contains(t))
            })
            .flat_map(|n| {
                n.fields.iter().flat_map(|(f, v)| match v {
                    FieldValue::One(s) => vec![(f, s.clone())],
                    FieldValue::Many(l) => l.iter().map(|s| (f, s.clone())).collect(),
                })
            })
            .collect();
        if !candidates.is_empty() {
            let (field, value) = candidates[rng.below(candidates.len())].clone();
            where_.push(Condition {
                field: field.clone(),
                op: if rng.chance(1, 2) { Op::Eq } else { Op::Ne },
                value,
            });
        }
    }
    Selector {
        doc_types,
        kind,
        where_,
    }
}

fn random_request(
    rng: &mut Rng,
    schema: &Schema,
    info: &BTreeMap<Address, Node>,
) -> CoverageRequest {
    let mut names: Vec<String> = schema.ref_types.keys().cloned().collect();
    names.extend(["class:hard".to_string(), "class:soft".to_string()]);
    let mut via = Vec::new();
    for _ in 0..=rng.below(3) {
        via.push(names[rng.below(names.len())].clone());
    }
    CoverageRequest {
        from: selector(rng, schema, info),
        to: selector(rng, schema, info),
        via,
        direction: if rng.chance(1, 2) {
            Direction::Upstream
        } else {
            Direction::Downstream
        },
        max_depth: [None, None, Some(1), Some(2), Some(3)][rng.below(5)],
        covered: true,
        ..CoverageRequest::default()
    }
}

/// A fixture corpus: its `plumb.toml` and `.md` files (no lock: coverage does not read it).
/// `None` when the schema does not parse.
fn load(dir: &Path) -> Option<Corpus> {
    let schema = parse_schema(&std::fs::read_to_string(dir.join("plumb.toml")).ok()?).ok()?;
    let mut c = Corpus::new(schema);
    let mut files = Vec::new();
    walk(dir, dir, &mut files);
    files.sort();
    for rel in files {
        if !rel.ends_with(".md") || rel == "README.md" || rel.starts_with("drafts/") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(dir.join(&rel)) else {
            continue;
        };
        if let Ok(p) = RelPath::new(&rel) {
            c.insert_file(p, &text);
        }
    }
    Some(c)
}

#[test]
fn equals_brute_force_on_every_fixture() {
    // Every directory under tests/fixtures with a plumb.toml (story fixtures keep variants in
    // subdirectories).
    fn find(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        if dir.join("plumb.toml").is_file() {
            out.push(dir.to_path_buf());
        }
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                find(&p, out);
            }
        }
    }
    let mut dirs = Vec::new();
    find(&fixture_dir(""), &mut dirs);
    dirs.sort();
    let mut corpora = 0;
    for (i, dir) in dirs.iter().enumerate() {
        let Some(corpus) = load(dir) else { continue };
        corpora += 1;
        let info = nodes(&corpus);
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15 ^ (i as u64 + 1));
        let name = dir
            .strip_prefix(fixture_dir(""))
            .unwrap()
            .to_string_lossy()
            .to_string();
        // Every direction × default and soft-including filters × depths, all nodes to all
        // nodes, then random queries.
        for direction in [Direction::Upstream, Direction::Downstream] {
            for via in [vec!["class:hard"], vec!["class:hard", "class:soft"]] {
                for max_depth in [None, Some(1), Some(2)] {
                    let req = CoverageRequest {
                        via: via.iter().map(|s| s.to_string()).collect(),
                        direction,
                        max_depth,
                        covered: true,
                        ..CoverageRequest::default()
                    };
                    compare(&corpus, &info, &req, &name);
                }
            }
        }
        for _ in 0..40 {
            let req = random_request(&mut rng, &corpus.schema, &info);
            compare(&corpus, &info, &req, &name);
        }
    }
    assert!(corpora >= 55, "only {corpora} fixture corpora");
}

fn generated(g: &plumb_fixtures::Generated) -> Corpus {
    let mut c = Corpus::new(parse_schema(&g.schema).unwrap());
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    c
}

#[test]
fn equals_brute_force_on_generated_corpora() {
    for seed in 1..=5u64 {
        let mut corpora = vec![
            ("generate", generated(&plumb_fixtures::generate(seed, 200))),
            (
                "cycle_heavy",
                generated(&plumb_fixtures::cycle_heavy(seed, 200)),
            ),
        ];
        if seed == 1 {
            corpora.push((
                "with_mentions",
                generated(&plumb_fixtures::with_mentions(seed, 200)),
            ));
        }
        for (what, corpus) in corpora {
            let info = nodes(&corpus);
            let mut rng = Rng(seed.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1);
            for _ in 0..12 {
                let req = random_request(&mut rng, &corpus.schema, &info);
                compare(&corpus, &info, &req, &format!("{what} seed {seed}"));
            }
            // The L3 and Q4 shapes, sections to all nodes of a type.
            for (from, to, direction) in [
                ("regulation", "procedure", Direction::Downstream),
                ("procedure", "regulation", Direction::Upstream),
                ("rule", "rule", Direction::Upstream),
                ("rule", "rule", Direction::Downstream),
            ] {
                let req = CoverageRequest {
                    from: Selector {
                        doc_types: vec![from.into()],
                        kind: NodeKind::Section,
                        where_: vec![],
                    },
                    to: Selector {
                        doc_types: vec![to.into()],
                        ..Selector::default()
                    },
                    direction,
                    covered: true,
                    ..CoverageRequest::default()
                };
                compare(&corpus, &info, &req, &format!("{what} seed {seed}"));
            }
        }
    }
}
