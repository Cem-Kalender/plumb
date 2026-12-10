//! Requirements, the upstream view (002 US4, FR-025–FR-028; data-model.md `RequirementEntry`).
//!
//! The mirror of [`crate::impact`]: a 0-1 BFS over the *outgoing* propagation edges.
//!
//! - **Items** (FR-025): the target, its subsections, its enclosing sections and its file (for a
//!   file target: the file and all its sections). They are at distance 0 and are never entries.
//! - **Distances**: a hard reference costs 1. Containment costs 0 and is followed downwards only
//!   (a requirement on a section is a requirement on its subsections' text, like a change to a
//!   subsection is a change to the section in impact). The enclosing sections and the file of
//!   the target contribute their own references but are not expanded downwards, so the target's
//!   siblings are not items. A target reached through a reference is expanded downwards too
//!   (its subsections' references are its requirements) but never upwards.
//! - **Entries**: every reached address, other than an item, that is the target of a hard
//!   reference from a reached address at the same or a smaller distance. Its distance is the
//!   number of hard references on the shortest path from the items. `via` lists every
//!   reference on a shortest path to it: the references to it from an address one closer, and,
//!   through containment, those that reached an enclosing section at the same distance.
//!   Because an entry depends only on addresses at most as far away as itself, the direct
//!   entries are the same whether or not the walk is stopped at distance 1 (stale entries and
//!   the post-edit hook stop there, which keeps them linear).
//! - **Text** (FR-026): the current normalized source of the file, or of the section's byte
//!   range (subsections included), for distance-1 entries only.
//! - **Soft** (FR-026): on request, the direct soft targets of the items that are neither items
//!   nor hard entries; distance 1, with text, never followed.
//! - **Cycles**: every cycle component (001 FR-018b form) that contains a reached address.
//!
//! Every step is linear in the size of the graph (up to the logarithmic factor of sorted
//! neighbour lists and ordered maps).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::Range;

use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::graph::{CycleComponent, EdgeKind, Graph, RefFilter};
use crate::impact::TargetError;
use crate::model::{Address, RelPath};
use crate::output::{RefSite, RequirementEntry};
use crate::parse::Document;
use crate::schema::RefClass;
use crate::stale::StaleEntry;
use crate::{Corpus, InputError, Parsed};

/// What to compute requirements for.
pub struct RequirementsRequest<'a> {
    /// A corpus-relative path, a document ID or `<id>#<anchor>`.
    pub target: &'a str,
    /// Include the direct soft targets of the items (FR-026).
    pub soft: bool,
}

/// The `result` object of `requirements` (002 contracts/output-json.md).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RequirementsResult {
    /// The target as given.
    pub target: String,
    /// The target, its subsections, its enclosing sections and its file (for a file target:
    /// the file and all its sections), in byte order.
    pub items: Vec<Address>,
    /// Requirements at distance 1, sorted by address, with their current text.
    pub direct: Vec<RequirementEntry>,
    /// Requirements at distance ≥ 2, sorted by (distance, address), without text.
    pub transitive: Vec<RequirementEntry>,
    /// Direct soft targets of the items (only with `--soft`), sorted by address.
    pub soft: Vec<RequirementEntry>,
    /// Cycle components containing a reached address, sorted by smallest member.
    pub cycles: Vec<CycleComponent>,
    /// Whether soft targets were requested (an empty `soft` list is then meaningful).
    pub soft_requested: bool,
    /// Set when the target was refused; the lists are then empty.
    pub refused: Option<TargetError>,
    /// 003 (additive, FR-011): unlinked mentions in the target's own text (a file: the whole
    /// file; a section: the section and its subsections), sorted by (path, line, column,
    /// target). Advisory: computed after the result is final, never part of the requirements.
    pub mentions: Vec<crate::mentions::Mention>,
    /// 003 (additive, FR-026): always `declared`: only declared references are followed;
    /// text that names an item without a reference is in `mentions`, never a requirement.
    pub covers: &'static str,
    /// 006 (additive, FR-025 (b)): the problems of `plumb.notlinks` (absent when none). A
    /// malformed line sets `complete: false`; the exit code is unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notlinks_problems: Vec<crate::notlinks::NotlinksProblem>,
    /// 012 FR-053 (additive): the replacements of the queried target when it is superseded,
    /// sorted; omitted when empty or refused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub superseded_by: Vec<Address>,
}

/// A requirements run: the result, whether all input was processed, and the input errors.
#[derive(Clone, Debug)]
pub struct Requirements {
    pub result: RequirementsResult,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// The requirements of `req.target` (FR-025, FR-026).
pub fn requirements(corpus: &Corpus, req: &RequirementsRequest<'_>) -> Requirements {
    let parsed = corpus.parse();
    let mut result = RequirementsResult {
        target: req.target.to_string(),
        items: Vec::new(),
        direct: Vec::new(),
        transitive: Vec::new(),
        soft: Vec::new(),
        cycles: Vec::new(),
        soft_requested: req.soft,
        refused: None,
        mentions: Vec::new(),
        covers: "declared",
        notlinks_problems: Vec::new(),
        superseded_by: Vec::new(),
    };
    let mut queried: Option<Address> = None;
    match crate::impact::resolve(corpus, &parsed, req.target) {
        Err(mut e) => {
            e.fix = e.fix.replace("run impact again", "run requirements again");
            result.refused = Some(e);
        }
        Ok(nodes) => {
            queried = nodes.first().map(|n| parsed.graph.address(*n).clone());
            if let Some(n) = nodes.first() {
                result.superseded_by = parsed.superseded.of_node(&parsed.graph, *n);
            }
            let ctx = Ctx::new(corpus, &parsed);
            let addrs: Vec<&Address> = nodes.iter().map(|n| parsed.graph.address(*n)).collect();
            let walk = ctx.walk(&addrs, None);
            result.items = walk.items(&parsed.graph);
            let (direct, transitive) = ctx.entries(&walk);
            result.direct = direct;
            result.transitive = transitive;
            if req.soft {
                result.soft = ctx.soft(&walk, &result.direct, &result.transitive);
            }
            let cycles = parsed.graph.cycle_components(&corpus.schema);
            let reached: BTreeSet<&Address> =
                walk.min.keys().map(|n| parsed.graph.address(*n)).collect();
            result.cycles = cycles
                .into_iter()
                .filter(|c| {
                    c.members.iter().any(|m| {
                        crate::work::lookup(reached.len());
                        reached.contains(m)
                    })
                })
                .collect();
        }
    }
    // 003: advisory, after the result is final (Principle V).
    if let Some(item) = &queried {
        result.mentions = crate::mentions::unlinked_in(corpus, &parsed, item);
    }
    let (problems, notlinks_ok) = crate::notlinks::advisory_state(corpus);
    result.notlinks_problems = problems;
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    Requirements {
        result,
        complete: corpus.input_errors.is_empty()
            && parsed.documents.iter().all(|d| d.complete)
            && notlinks_ok,
        errors,
    }
}

/// FR-027: set `requirements` of every stale entry to the direct requirements of its changed
/// address (the origin for a passed-on pair, else the dependency), with text. A deleted address
/// has none. Computed once per distinct address.
pub fn fill_stale(corpus: &Corpus, parsed: &Parsed, entries: &mut [StaleEntry]) {
    if entries.is_empty() {
        return;
    }
    let ctx = Ctx::new(corpus, parsed);
    let mut memo: BTreeMap<Address, Vec<RequirementEntry>> = BTreeMap::new();
    for e in entries {
        let changed = e
            .passed_on
            .as_ref()
            .map_or(&e.dependency, |p| &p.origin)
            .clone();
        crate::work::lookup(memo.len());
        let reqs = memo
            .entry(changed)
            .or_insert_with_key(|a| ctx.direct(&[a]))
            .clone();
        e.requirements = reqs;
    }
}

/// FR-028: the direct requirements of what an edit changed. `changed` is closed under
/// containers (impact FR-015); the requirements are those of its innermost items (the changed
/// addresses that contain no other changed address), so an edit to one section does not list
/// the requirements of its unchanged siblings through the file.
pub fn of_changed(corpus: &Corpus, parsed: &Parsed, changed: &[Address]) -> Vec<RequirementEntry> {
    if changed.is_empty() {
        return Vec::new();
    }
    let ctx = Ctx::new(corpus, parsed);
    let set: BTreeSet<&Address> = changed.iter().collect();
    // Every changed address that encloses another changed address.
    let mut outer: BTreeSet<Address> = BTreeSet::new();
    for a in changed {
        crate::work::step(1);
        if a.is_entry() {
            if let Some(doc) = ctx.docs.get(a.doc_id()) {
                outer.extend(doc.containers(a));
            }
            continue;
        }
        let Some(anchor) = a.anchor() else { continue };
        let file = Address::parse(a.doc_id()).expect("the ID part of an address is an address");
        outer.insert(file);
        if let Some(doc) = ctx.docs.get(a.doc_id()) {
            crate::work::lookup(doc.ancestors.len());
            for up in doc.ancestors.get(anchor).into_iter().flatten() {
                crate::work::step(1);
                if let Some(u) = Address::parse(&format!("{}#{up}", a.doc_id())) {
                    outer.insert(u);
                }
            }
        }
    }
    let inner: Vec<&Address> = set.into_iter().filter(|a| !outer.contains(*a)).collect();
    ctx.direct(&inner)
}

/// Shared lookups: documents by ID and the source span of every file and section address.
struct Ctx<'a> {
    corpus: &'a Corpus,
    graph: &'a Graph,
    docs: BTreeMap<&'a str, &'a Document>,
    spans: BTreeMap<Address, (&'a RelPath, Option<Range<usize>>)>,
    /// Every node's children and its own references (hard and soft), in [`Graph::outgoing`]
    /// order, built once per call (linear in the edges). The walks of many changed addresses
    /// reuse them, and a node visited for its references only (the file or an enclosing section
    /// of a changed section) costs its own references, not its whole adjacency: otherwise n
    /// changed sections of one file would each scan all n sections of the file.
    adj: BTreeMap<NodeIndex, Adj<'a>>,
    /// The references the walk follows besides containment (003 research R6): `class:hard`.
    filter: RefFilter,
    /// 012 FR-053: `superseded_by` of every entry.
    superseded: &'a crate::superseded::Superseded,
}

#[derive(Default)]
struct Adj<'a> {
    children: Vec<NodeIndex>,
    refs: Vec<(NodeIndex, &'a EdgeKind)>,
}

/// The result of the 0-1 BFS: the best distance of each node in full mode (expanded
/// downwards) and in references-only mode (enclosing sections and file of a target), the
/// overall minimum, and the parent of every child of a fully expanded node.
struct Walk {
    full: BTreeMap<NodeIndex, u32>,
    min: BTreeMap<NodeIndex, u32>,
    parent: BTreeMap<NodeIndex, NodeIndex>,
}

impl Walk {
    fn items(&self, g: &Graph) -> Vec<Address> {
        let mut v: Vec<Address> = self
            .min
            .iter()
            .filter(|(_, d)| **d == 0)
            .map(|(n, _)| g.address(*n).clone())
            .collect();
        v.sort();
        v
    }
}

fn site(from: &Address, ref_type: &str, loc: &crate::model::Location) -> RefSite {
    RefSite {
        from: from.clone(),
        ref_type: ref_type.to_string(),
        path: loc.path.clone(),
        line: loc.line,
    }
}

/// Sort by (path, line, from, type) and remove duplicates.
fn sort_sites(v: &mut Vec<RefSite>) {
    v.sort_by(|a, b| {
        (&a.path, a.line, &a.from, &a.ref_type).cmp(&(&b.path, b.line, &b.from, &b.ref_type))
    });
    v.dedup();
}

impl<'a> Ctx<'a> {
    fn new(corpus: &'a Corpus, parsed: &'a Parsed) -> Ctx<'a> {
        let mut docs: BTreeMap<&str, &Document> = BTreeMap::new();
        let mut spans = BTreeMap::new();
        for d in &parsed.documents {
            let Some(id) = &d.id else { continue };
            crate::work::lookup(docs.len());
            if docs.insert(id.as_str(), d).is_some() {
                continue; // an ambiguous ID: no node, never looked up
            }
            spans.insert(Address::file(id), (&d.path, None));
            for s in &d.sections {
                crate::work::step(1);
                spans.insert(
                    Address::section(id, &s.anchor),
                    (&d.path, Some(s.range.clone())),
                );
            }
            // 006 US6 (FR-054): an entry's text is its row or item, not the register's.
            for e in &d.entries {
                crate::work::step(1);
                spans.insert(Address::entry(id, &e.key), (&d.path, Some(e.range.clone())));
            }
        }
        let g = &parsed.graph;
        let mut adj: BTreeMap<NodeIndex, Adj<'a>> = BTreeMap::new();
        for a in g.addresses() {
            let Some(n) = g.node(a) else { continue };
            let mut x = Adj::default();
            for (to, kind) in g.outgoing(n) {
                crate::work::step(1);
                match kind {
                    EdgeKind::Contains => x.children.push(to),
                    _ => x.refs.push((to, kind)),
                }
            }
            crate::work::lookup(adj.len());
            adj.insert(n, x);
        }
        Ctx {
            corpus,
            graph: g,
            docs,
            spans,
            adj,
            filter: RefFilter::hard(&corpus.schema),
            superseded: &parsed.superseded,
        }
    }

    fn adj(&self, n: NodeIndex) -> Option<&Adj<'a>> {
        crate::work::lookup(self.adj.len());
        self.adj.get(&n)
    }

    /// The current normalized source text of a section address; for a file address, its body
    /// (see [`body`]): frontmatter keys and refs are not what a requirement says.
    fn text(&self, a: &Address) -> Option<String> {
        crate::work::lookup(self.spans.len());
        let (path, range) = self.spans.get(a)?;
        let content = self.corpus.files().get(*path)?;
        // 006 FR-002: plumb's managed block is never part of a requirement's text.
        let range = match range {
            None => content.len() - body(content).len()..content.len(),
            Some(r) => r.clone(),
        };
        content.get(range.clone())?;
        let managed = self
            .docs
            .get(a.doc_id())
            .filter(|d| d.path == **path)
            .and_then(|d| d.managed.as_ref());
        Some(crate::parse::text_outside(content, range, managed))
    }

    /// The 0-1 BFS from the item addresses `targets` (each with its subsections; a section
    /// also with its enclosing sections and file, references only), up to distance `cap`.
    fn walk(&self, targets: &[&Address], cap: Option<u32>) -> Walk {
        let g = self.graph;
        let mut full: BTreeMap<NodeIndex, u32> = BTreeMap::new();
        let mut refs_only: BTreeMap<NodeIndex, u32> = BTreeMap::new();
        let mut parent: BTreeMap<NodeIndex, NodeIndex> = BTreeMap::new();
        let mut queue: VecDeque<(NodeIndex, bool, u32)> = VecDeque::new();
        for a in targets {
            let Some(n) = g.node(a) else { continue };
            crate::work::lookup(full.len());
            if full.insert(n, 0).is_none() {
                queue.push_back((n, true, 0));
            }
            if a.is_entry() {
                // 006 US6: an entry's owner section, its enclosing sections and the file.
                let Some(doc) = self.docs.get(a.doc_id()) else {
                    continue;
                };
                for u in doc.containers(a) {
                    crate::work::step(1);
                    if let Some(un) = g.node(&u) {
                        crate::work::lookup(refs_only.len());
                        if refs_only.insert(un, 0).is_none() {
                            queue.push_back((un, false, 0));
                        }
                    }
                }
                continue;
            }
            let Some(anchor) = a.anchor() else { continue };
            let Some(doc) = self.docs.get(a.doc_id()) else {
                continue;
            };
            let file = Address::parse(a.doc_id()).expect("the ID part of an address is an address");
            crate::work::lookup(doc.ancestors.len());
            let ups = doc.ancestors.get(anchor).into_iter().flatten();
            let ups = ups.filter_map(|up| Address::parse(&format!("{}#{up}", a.doc_id())));
            for u in std::iter::once(file).chain(ups) {
                crate::work::step(1);
                if let Some(un) = g.node(&u) {
                    crate::work::lookup(refs_only.len());
                    if refs_only.insert(un, 0).is_none() {
                        queue.push_back((un, false, 0));
                    }
                }
            }
        }
        while let Some((n, is_full, d)) = queue.pop_front() {
            crate::work::lookup(full.len());
            let best = if is_full { &full } else { &refs_only };
            if best.get(&n) != Some(&d) || (!is_full && full.get(&n).is_some_and(|f| *f <= d)) {
                continue; // settled earlier, or dominated by the full state
            }
            let Some(x) = self.adj(n) else { continue };
            let children = x.children.iter().filter(|_| is_full).map(|c| (*c, true));
            let refs = x
                .refs
                .iter()
                .filter(|(_, k)| self.filter.selects(k).is_some())
                .map(|(t, _)| (*t, false));
            for (to, contains) in children.chain(refs) {
                crate::work::step(1);
                let nd = if contains {
                    crate::work::lookup(parent.len());
                    parent.insert(to, n);
                    d
                } else {
                    d + 1
                };
                if cap.is_some_and(|c| nd > c) {
                    continue;
                }
                crate::work::lookup(full.len());
                if full.get(&to).is_none_or(|&old| nd < old) {
                    full.insert(to, nd);
                    if nd == d {
                        queue.push_front((to, true, nd));
                    } else {
                        queue.push_back((to, true, nd));
                    }
                }
            }
        }
        let mut min = full.clone();
        for (n, d) in refs_only {
            crate::work::lookup(min.len());
            let e = min.entry(n).or_insert(d);
            *e = (*e).min(d);
        }
        Walk { full, min, parent }
    }

    /// The hard entries of a walk, split into direct (with text) and transitive.
    fn entries(&self, w: &Walk) -> (Vec<RequirementEntry>, Vec<RequirementEntry>) {
        let g = self.graph;
        // Hard reference sites into reached addresses, with the distance they reach them at.
        let mut sites: BTreeMap<NodeIndex, Vec<(u32, RefSite)>> = BTreeMap::new();
        let mut entry: BTreeSet<NodeIndex> = BTreeSet::new();
        for (&u, &du) in &w.min {
            let Some(x) = self.adj(u) else { continue };
            for &(t, kind) in &x.refs {
                crate::work::step(1);
                let Some((ref_type, loc)) = self.filter.selects(kind) else {
                    continue;
                };
                crate::work::lookup(w.min.len());
                let Some(&dt) = w.min.get(&t) else { continue };
                if dt >= 1 && du <= dt {
                    crate::work::lookup(entry.len());
                    entry.insert(t);
                }
                crate::work::lookup(sites.len());
                sites
                    .entry(t)
                    .or_default()
                    .push((du + 1, site(g.address(u), ref_type, loc)));
            }
        }
        let mut vias: BTreeMap<NodeIndex, Vec<RefSite>> = BTreeMap::new();
        let mut all: Vec<RequirementEntry> = entry
            .into_iter()
            .map(|t| {
                let d = w.min[&t];
                RequirementEntry {
                    address: g.address(t).clone(),
                    distance: d,
                    class: RefClass::Hard,
                    via: via(w, &sites, t, &mut vias).to_vec(),
                    text: if d == 1 {
                        self.text(g.address(t))
                    } else {
                        None
                    },
                    superseded_by: self.superseded.of_node(g, t),
                }
            })
            .collect();
        all.sort_by(|a, b| (a.distance, &a.address).cmp(&(b.distance, &b.address)));
        all.into_iter().partition(|e| e.distance == 1)
    }

    /// The direct soft targets of the items that are neither items nor hard entries.
    fn soft(
        &self,
        w: &Walk,
        direct: &[RequirementEntry],
        transitive: &[RequirementEntry],
    ) -> Vec<RequirementEntry> {
        let g = self.graph;
        let hard: BTreeSet<&Address> = direct
            .iter()
            .chain(transitive)
            .map(|e| &e.address)
            .collect();
        let mut targets: BTreeMap<Address, Vec<RefSite>> = BTreeMap::new();
        for (&u, _) in w.min.iter().filter(|(_, d)| **d == 0) {
            let Some(x) = self.adj(u) else { continue };
            for &(t, kind) in &x.refs {
                crate::work::step(1);
                let EdgeKind::Ref {
                    class: RefClass::Soft,
                    ref_type,
                    loc,
                } = kind
                else {
                    continue;
                };
                let addr = g.address(t);
                crate::work::lookup(w.min.len());
                if w.min.get(&t) == Some(&0) || hard.contains(addr) {
                    continue;
                }
                targets
                    .entry(addr.clone())
                    .or_default()
                    .push(site(g.address(u), ref_type, loc));
            }
        }
        targets
            .into_iter()
            .map(|(address, mut via)| {
                sort_sites(&mut via);
                RequirementEntry {
                    text: self.text(&address),
                    superseded_by: self.superseded.of(g, &address),
                    address,
                    distance: 1,
                    class: RefClass::Soft,
                    via,
                }
            })
            .collect()
    }

    /// The direct hard requirements of the item addresses `targets`, with text.
    fn direct(&self, targets: &[&Address]) -> Vec<RequirementEntry> {
        let w = self.walk(targets, Some(1));
        self.entries(&w).0
    }
}

/// A file's text after its frontmatter block (opened by a `---` first line, closed by a `---` or
/// `...` line), from its first non-blank line, as a section's text starts at its heading. A file
/// without a closed frontmatter block is returned whole. Scans the frontmatter and the blank
/// lines after it only.
fn body(content: &str) -> &str {
    let mut lines = content.split_inclusive('\n');
    let Some(first) = lines.next() else {
        return content;
    };
    if first.trim_end() != "---" {
        return content;
    }
    let mut at = first.len();
    let mut closed = false;
    for l in lines {
        at += l.len();
        if matches!(l.trim_end(), "---" | "...") {
            closed = true;
            break;
        }
    }
    if !closed {
        return content;
    }
    let rest = &content[at..];
    let mut start = 0;
    for l in rest.split_inclusive('\n') {
        if !l.trim().is_empty() {
            break;
        }
        start += l.len();
    }
    &rest[start..]
}

/// The references on the shortest paths to `n`, which is fully expanded at distance
/// `w.full[n]` ≥ 1: those reaching it from one closer, plus those of its parent when the parent
/// is fully expanded at the same distance (containment costs 0). Memoized; the recursion follows
/// containment upwards only, so its depth is the heading depth.
fn via<'v>(
    w: &Walk,
    sites: &BTreeMap<NodeIndex, Vec<(u32, RefSite)>>,
    n: NodeIndex,
    vias: &'v mut BTreeMap<NodeIndex, Vec<RefSite>>,
) -> &'v [RefSite] {
    crate::work::lookup(vias.len());
    if !vias.contains_key(&n) {
        let d = w.full[&n];
        let mut v: Vec<RefSite> = sites
            .get(&n)
            .into_iter()
            .flatten()
            .filter(|(k, _)| *k == d)
            .map(|(_, s)| s.clone())
            .collect();
        crate::work::step(v.len());
        if let Some(&p) = w.parent.get(&n)
            && w.full.get(&p) == Some(&d)
        {
            let up = via(w, sites, p, vias);
            crate::work::step(up.len());
            v.extend_from_slice(up);
        }
        sort_sites(&mut v);
        vias.insert(n, v);
    }
    &vias[&n]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::parse_schema;

    const SCHEMA: &str = include_str!("../../../examples/schema/plumb.toml");

    /// A file requirement's text is its body: after the frontmatter (`---` or `...` closing),
    /// from the first non-blank line; without a closed frontmatter block, the whole file.
    #[test]
    fn body_skips_the_frontmatter_and_blank_lines() {
        assert_eq!(body("---\nid: a\n---\n# A\n\nText.\n"), "# A\n\nText.\n");
        assert_eq!(body("---\nid: a\n...\n\n  \n# A\n"), "# A\n");
        assert_eq!(body("---\nid: a\nrefs:\n  requires:\n    - b\n---\n"), "");
        assert_eq!(body("---\nid: a\n# A\n"), "---\nid: a\n# A\n");
        assert_eq!(body("# A\n---\n"), "# A\n---\n");
        assert_eq!(body(""), "");
    }

    /// `n` rules in a chain: rule i's section requires rule i+1's section; the last has none.
    fn chain(n: usize) -> Corpus {
        let mut c = Corpus::new(parse_schema(SCHEMA).unwrap());
        for i in 0..n {
            let refs = if i + 1 == n {
                String::new()
            } else {
                format!("<!-- plumb:requires rule-c{:06}#s -->\n", i + 1)
            };
            c.insert_file(
                RelPath::new(&format!("rules/c{i:06}.md")).unwrap(),
                &format!(
                    "---\nid: rule-c{i:06}\ntype: rule\ntitle: C\n---\n# C\n\n## S\n<!-- plumb:anchor s -->\n{refs}\nText.\n"
                ),
            );
        }
        c
    }

    /// The walk and the entry pass are linear in the graph: 4× the input costs at most 6× the
    /// counted work (quadratic would be 16×).
    #[test]
    fn requirements_work_is_linear() {
        let measure = |n: usize| {
            let c = chain(n);
            let parsed = c.parse();
            let ctx = Ctx::new(&c, &parsed);
            let target = Address::parse("rule-c000000#s").unwrap();
            crate::work::take();
            let w = ctx.walk(&[&target], None);
            let (direct, transitive) = ctx.entries(&w);
            let work = crate::work::take();
            assert_eq!(direct.len() + transitive.len(), n - 1);
            work
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0);
        assert!(
            large <= small * 6,
            "requirements work {small} → {large} for 4× the input"
        );
    }

    /// Stale entries: n dependents each stale on a different dependency; the requirements of
    /// all of them cost linear work (each walk stops at distance 1; without that stop this
    /// test fails, measured at 6.0M → 120M).
    #[test]
    fn fill_stale_work_is_linear() {
        let measure = |n: usize| {
            let c = chain(n);
            let parsed = c.parse();
            let mut entries: Vec<StaleEntry> = (1..n)
                .map(|i| {
                    StaleEntry::new(
                        Address::parse(&format!("rule-c{:06}#s", i - 1)).unwrap(),
                        Address::parse(&format!("rule-c{i:06}#s")).unwrap(),
                        "a".into(),
                        "b".into(),
                        crate::stale::StaleStatus::Unresolved,
                    )
                })
                .collect();
            crate::work::take();
            fill_stale(&c, &parsed, &mut entries);
            let work = crate::work::take();
            // Every dependency but the last requires the next one.
            assert_eq!(
                entries.iter().filter(|e| e.requirements.len() == 1).count(),
                n - 2
            );
            work
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0 && large <= small * 6, "{small} → {large}");
    }

    /// One file with `n` sections, each requiring a regulation; every section is a changed
    /// dependency of its own stale entry. The requirements of all of them must cost linear work
    /// (review: walking the file node's full adjacency per changed section was n²; this test
    /// failed on that code, 520k → 8.1M).
    fn wide(n: usize) -> Corpus {
        let mut c = Corpus::new(parse_schema(SCHEMA).unwrap());
        let mut body = String::from("---\nid: rule-wide\ntype: rule\ntitle: W\n---\n# W\n");
        for i in 0..n {
            body.push_str(&format!(
                "\n## S{i}\n<!-- plumb:anchor s{i:06} -->\n<!-- plumb:requires reg-r#a -->\n\nText.\n"
            ));
        }
        c.insert_file(RelPath::new("rules/wide.md").unwrap(), &body);
        c.insert_file(
            RelPath::new("regulations/r.md").unwrap(),
            "---\nid: reg-r\ntype: regulation\ntitle: R\n---\n# R\n\n## A\n<!-- plumb:anchor a -->\n\nText.\n",
        );
        c
    }

    #[test]
    fn fill_stale_many_sections_of_one_file_is_linear() {
        let measure = |n: usize| {
            let c = wide(n);
            let parsed = c.parse();
            let mut entries: Vec<StaleEntry> = (0..n)
                .map(|i| {
                    StaleEntry::new(
                        Address::parse(&format!("proc-x{i:06}")).unwrap(),
                        Address::parse(&format!("rule-wide#s{i:06}")).unwrap(),
                        "a".into(),
                        "b".into(),
                        crate::stale::StaleStatus::Unresolved,
                    )
                })
                .collect();
            crate::work::take();
            fill_stale(&c, &parsed, &mut entries);
            let work = crate::work::take();
            assert!(entries.iter().all(|e| e.requirements.len() == 1));
            work
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0 && large <= small * 6, "{small} → {large}");
    }
}
