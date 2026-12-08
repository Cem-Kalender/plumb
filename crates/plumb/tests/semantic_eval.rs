//! 010 T027 (spec US5, FR-050, FR-051, SC-005, rows E1–E5; research R10): the semantic
//! evaluation on the gold corpus `tests/fixtures/semantic-gold/`, whose truth set
//! `expected/gold.json` was written by hand and committed before this harness.
//!
//! **Layers.** For a subject (a document ID of the truth set):
//! - **L0** (mentions): the items the subject's open (`unlinked`) mentions join it with, as
//!   `plumb mentions` lists them (the target of a mention in the subject, the mentioning item of
//!   a mention of the subject), in mention order. 0.1.8 took the entries of `plumb related` with
//!   `mention` evidence; since 0.1.9 (011 FR-001–FR-003) `related` leaves every such pair to
//!   `mentions` and has no `mention` family;
//! - **L1** (L0 ∪ `related`): L0's top k together with `related`'s top k;
//! - **L2** (L1 ∪ the export recipe), only when `PLUMB_EVAL_EMBEDDINGS=<file>` names a JSON list
//!   of `{"subject", "address"}` hits, ranked per subject in file order (docs/semantic-linking.md).
//!
//! **Hits.** A listed item meets a planted target when its node (its address, else its
//! `within`) is the target, or, for a target that is a document ID, when it is a segment of that
//! document. **recall@k** of a class: planted links of the class met in the subject's top k ÷
//! planted links of the class. **precision@k** of a class: over the subjects with a planted link
//! of the class, items in the top k that meet any planted target of their subject ÷ items listed
//! in the top k (a listed decoy, or any other unplanted item, is a miss); recorded, not
//! asserted (owner, 2026-12-08). Decoys report how many are listed in the top k; E5 also
//! whether its candidate has a `lexical` rank ≤ 10. The **rank** of a planted target is the
//! position (from 1) of the first item of `related`'s whole list for the subject that meets
//! it; its reciprocal rank is 1 / rank, 0 when not listed.
//!
//! **Floors** (SC-005, owner 2026-12-08): L1 recall@10 ≥ 90% for E1, ≥ 80% for E2; over the E1
//! and E2 planted links, mean reciprocal rank ≥ 0.8, and every planted target ranked above every
//! E4 decoy listed for its subject; no E5 decoy in a `lexical` top 10. E3 is recorded, not
//! asserted (row E3: L0/L1 miss it).
//!
//! **Agent judgments** (FR-052): when `PLUMB_EVAL_JUDGMENTS=<file>` names a JSON object
//! `{"links": [{"subject", "target"}], "rejections": [{"subject", "candidate"}]}` from an
//! owner-run agent loop, its links and rejections are scored against the truth set.
//!
//! Run `cargo test -p plumb --test semantic_eval -- --nocapture` to see the table.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use common::fixture_dir;
use plumb_core::Corpus;
use plumb_core::graph::EdgeKind;
use plumb_core::mentions::MentionStatus;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_related::rank::RelatedEntry;
use plumb_related::related;
use serde_json::Value;

const KS: [usize; 2] = [5, 10];
const FLOOR_E1_RECALL_10: f64 = 0.90;
const FLOOR_E2_RECALL_10: f64 = 0.80;
const FLOOR_MRR: f64 = 0.80;

#[derive(Clone, Debug)]
struct Planted {
    subject: String,
    target: String,
    class: String,
}

#[derive(Clone, Debug)]
struct Decoy {
    subject: String,
    candidate: String,
    class: String,
}

struct Gold {
    planted: Vec<Planted>,
    decoys: Vec<Decoy>,
}

fn gold() -> Gold {
    let text =
        std::fs::read_to_string(fixture_dir("semantic-gold").join("expected/gold.json")).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    let s = |x: &Value, k: &str| x[k].as_str().unwrap().to_string();
    Gold {
        planted: v["planted"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Planted {
                subject: s(p, "subject"),
                target: s(p, "target"),
                class: s(p, "class"),
            })
            .collect(),
        decoys: v["decoys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| Decoy {
                subject: s(d, "subject"),
                candidate: s(d, "candidate"),
                class: s(d, "class"),
            })
            .collect(),
    }
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            walk(&p, root, out);
        } else {
            out.push(
                p.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
}

/// The gold corpus in memory (its `.md` files but README.md and `expected/`), without the files
/// `drop` names.
fn corpus_without(drop: &BTreeSet<String>) -> Corpus {
    let root = fixture_dir("semantic-gold");
    let schema = parse_schema(&std::fs::read_to_string(root.join("plumb.toml")).unwrap()).unwrap();
    let mut c = Corpus::new(schema);
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    for rel in files {
        if rel.ends_with(".md")
            && rel != "README.md"
            && !rel.starts_with("expected/")
            && !drop.contains(&rel)
        {
            let text = std::fs::read_to_string(root.join(&rel)).unwrap();
            c.insert_file(RelPath::new(&rel).unwrap(), &text);
        }
    }
    c
}

/// One listed item: the document ID, the node (address, else `within`) and a key that tells
/// two segments apart.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Item {
    doc: String,
    node: String,
    key: String,
}

impl Item {
    fn of(e: &RelatedEntry) -> Item {
        let c = &e.candidate;
        let node = c
            .address
            .clone()
            .or_else(|| c.within.clone())
            .unwrap_or_default();
        Item {
            doc: c.id.clone(),
            node,
            key: format!("{}:{}", c.path.as_str(), c.lines[0]),
        }
    }

    fn of_address(a: &str) -> Item {
        Item {
            doc: a.split(['#', '@']).next().unwrap_or(a).to_string(),
            node: a.to_string(),
            key: a.to_string(),
        }
    }

    fn meets(&self, target: &str) -> bool {
        self.node == target || (!target.contains('#') && self.doc == target)
    }
}

/// A subject's ranked lists.
struct Lists {
    /// `related`'s full list, best first.
    related: Vec<RelatedEntry>,
    /// L0: the items the subject's open mentions join it with, in mention order.
    l0: Vec<Item>,
    /// The export recipe's hits (L2), in file order.
    recipe: Vec<Item>,
}

impl Lists {
    fn top(&self, layer: Layer, k: usize) -> Vec<Item> {
        let mut out: Vec<Item> = self.l0.iter().take(k).cloned().collect();
        if layer >= Layer::L1 {
            for e in self.related.iter().take(k) {
                let i = Item::of(e);
                if !out.iter().any(|o| o.key == i.key) {
                    out.push(i);
                }
            }
        }
        if layer >= Layer::L2 {
            for i in self.recipe.iter().take(k) {
                if !out.iter().any(|o| o.node == i.node) {
                    out.push(i.clone());
                }
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    L0,
    L1,
    L2,
}

impl Layer {
    fn name(self) -> &'static str {
        match self {
            Layer::L0 => "L0",
            Layer::L1 => "L1",
            Layer::L2 => "L2",
        }
    }
}

fn recipe_hits() -> Option<Vec<(String, String)>> {
    let file = std::env::var_os("PLUMB_EVAL_EMBEDDINGS")?;
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| {
        panic!(
            "PLUMB_EVAL_EMBEDDINGS {}: {e}",
            PathBuf::from(&file).display()
        )
    });
    let v: Value = serde_json::from_str(&text).unwrap();
    Some(
        v.as_array()
            .expect("PLUMB_EVAL_EMBEDDINGS: a JSON list of {subject, address}")
            .iter()
            .map(|h| {
                (
                    h["subject"].as_str().unwrap().to_string(),
                    h["address"].as_str().unwrap().to_string(),
                )
            })
            .collect(),
    )
}

fn lists_for(corpus: &Corpus, subject: &str, recipe: &[(String, String)]) -> Lists {
    let run = related(corpus, subject, Some(usize::MAX));
    let r = run.result;
    assert!(r.refused.is_none(), "{subject}: {:?}", r.refused);
    let parsed = corpus.parse();
    let mut l0: Vec<Item> = Vec::new();
    for m in plumb_core::mentions::all(corpus, &parsed).0 {
        if m.status != MentionStatus::Unlinked {
            continue;
        }
        let other = if m.source.doc_id() == subject {
            &m.target
        } else if m.target.doc_id() == subject {
            &m.source
        } else {
            continue;
        };
        let i = Item::of_address(other.as_str());
        if !l0.iter().any(|o| o.node == i.node) {
            l0.push(i);
        }
    }
    Lists {
        l0,
        recipe: recipe
            .iter()
            .filter(|(s, _)| s == subject)
            .map(|(_, a)| Item::of_address(a))
            .collect(),
        related: r.entries,
    }
}

/// A ratio with its parts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ratio {
    num: usize,
    den: usize,
}

impl Ratio {
    fn value(self) -> f64 {
        if self.den == 0 {
            0.0
        } else {
            self.num as f64 / self.den as f64
        }
    }

    fn show(self) -> String {
        if self.den == 0 {
            "–".to_string()
        } else {
            format!("{:.0}% ({}/{})", 100.0 * self.value(), self.num, self.den)
        }
    }

    fn add(self, o: Ratio) -> Ratio {
        Ratio {
            num: self.num + o.num,
            den: self.den + o.den,
        }
    }
}

/// Every number of the table, by (layer, k).
#[derive(Clone, Debug, Default)]
struct Metrics {
    /// class → recall.
    recall: BTreeMap<(Layer, usize, String), Ratio>,
    /// class → precision over that class's subjects (`E1+E2` pooled).
    precision: BTreeMap<(Layer, usize, String), Ratio>,
    /// decoy class → decoys listed.
    listed: BTreeMap<(Layer, usize, String), Ratio>,
    /// E5 decoys whose candidate has a `lexical` rank ≤ 10.
    e5_lexical_top10: Vec<String>,
    /// Misses of the L1 top 10 (planted links not found), for the report.
    misses: Vec<String>,
    /// E1 and E2 planted links: (`subject -> target`, the target's L1 rank).
    ranks: Vec<(String, Option<usize>)>,
    /// E4 decoys listed above (or without) a planted target of their subject.
    decoys_above: Vec<String>,
    layers: Vec<Layer>,
}

impl Metrics {
    fn recall(&self, l: Layer, k: usize, c: &str) -> f64 {
        self.recall[&(l, k, c.to_string())].value()
    }

    /// Mean reciprocal rank of the E1 and E2 planted targets.
    fn mrr(&self) -> f64 {
        if self.ranks.is_empty() {
            return 0.0;
        }
        let sum: f64 = self
            .ranks
            .iter()
            .map(|(_, r)| r.map_or(0.0, |r| 1.0 / r as f64))
            .sum();
        sum / self.ranks.len() as f64
    }
}

/// The position (from 1) of the first entry of `list` that meets `target`.
fn rank_in(list: &[RelatedEntry], target: &str) -> Option<usize> {
    list.iter()
        .position(|e| Item::of(e).meets(target))
        .map(|i| i + 1)
}

const PLANTED: [&str; 3] = ["E1", "E2", "E3"];
const DECOYS: [&str; 2] = ["E4", "E5"];
const POOLED: &str = "E1+E2";

fn evaluate(corpus: &Corpus, gold: &Gold, recipe: Option<&[(String, String)]>) -> Metrics {
    let mut subjects: BTreeSet<&str> = gold.planted.iter().map(|p| p.subject.as_str()).collect();
    subjects.extend(gold.decoys.iter().map(|d| d.subject.as_str()));
    let lists: BTreeMap<&str, Lists> = subjects
        .iter()
        .map(|s| (*s, lists_for(corpus, s, recipe.unwrap_or(&[]))))
        .collect();
    let mut layers = vec![Layer::L0, Layer::L1];
    if recipe.is_some() {
        layers.push(Layer::L2);
    }
    let mut m = Metrics {
        layers: layers.clone(),
        ..Metrics::default()
    };
    let targets_of = |s: &str| -> Vec<&str> {
        gold.planted
            .iter()
            .filter(|p| p.subject == s)
            .map(|p| p.target.as_str())
            .collect()
    };
    for &l in &layers {
        for k in KS {
            for c in PLANTED {
                let mut r = Ratio::default();
                for p in gold.planted.iter().filter(|p| p.class == c) {
                    r.den += 1;
                    if lists[p.subject.as_str()]
                        .top(l, k)
                        .iter()
                        .any(|i| i.meets(&p.target))
                    {
                        r.num += 1;
                    } else if l == Layer::L1 && k == 10 {
                        m.misses.push(format!("{c} {} -> {}", p.subject, p.target));
                    }
                }
                m.recall.insert((l, k, c.to_string()), r);
            }
            let precision_over = |classes: &[&str]| -> Ratio {
                let subs: BTreeSet<&str> = gold
                    .planted
                    .iter()
                    .filter(|p| classes.contains(&p.class.as_str()))
                    .map(|p| p.subject.as_str())
                    .collect();
                let mut r = Ratio::default();
                for s in subs {
                    let targets = targets_of(s);
                    for i in lists[s].top(l, k) {
                        r.den += 1;
                        if targets.iter().any(|t| i.meets(t)) {
                            r.num += 1;
                        }
                    }
                }
                r
            };
            for c in PLANTED {
                m.precision
                    .insert((l, k, c.to_string()), precision_over(&[c]));
            }
            m.precision
                .insert((l, k, POOLED.to_string()), precision_over(&["E1", "E2"]));
            for c in DECOYS {
                let mut r = Ratio::default();
                for d in gold.decoys.iter().filter(|d| d.class == c) {
                    r.den += 1;
                    if lists[d.subject.as_str()]
                        .top(l, k)
                        .iter()
                        .any(|i| i.meets(&d.candidate))
                    {
                        r.num += 1;
                    }
                }
                m.listed.insert((l, k, c.to_string()), r);
            }
        }
    }
    for p in gold
        .planted
        .iter()
        .filter(|p| p.class == "E1" || p.class == "E2")
    {
        let list = &lists[p.subject.as_str()].related;
        let rank = rank_in(list, &p.target);
        m.ranks
            .push((format!("{} -> {}", p.subject, p.target), rank));
        for d in gold
            .decoys
            .iter()
            .filter(|d| d.class == "E4" && d.subject == p.subject)
        {
            if let Some(dr) = rank_in(list, &d.candidate)
                && rank.is_none_or(|r| r > dr)
            {
                m.decoys_above.push(format!(
                    "{} (rank {dr}) above {} (rank {rank:?}) for {}",
                    d.candidate, p.target, p.subject
                ));
            }
        }
    }
    for d in gold.decoys.iter().filter(|d| d.class == "E5") {
        let hit = lists[d.subject.as_str()].related.iter().any(|e| {
            Item::of(e).meets(&d.candidate)
                && e.families.lexical.as_ref().is_some_and(|f| f.rank <= 10)
        });
        if hit {
            m.e5_lexical_top10
                .push(format!("{} / {}", d.subject, d.candidate));
        }
    }
    m
}

/// The markdown table of docs/semantic-linking.md.
fn table(m: &Metrics) -> String {
    let mut out = String::new();
    out += "| Layer | Measure | E1 | E2 | E3 | E1+E2 | E4 listed | E5 listed |\n";
    out += "|---|---|---|---|---|---|---|---|\n";
    for &l in &m.layers {
        for k in KS {
            let rk = |c: &str| m.recall[&(l, k, c.to_string())].show();
            out += &format!(
                "| {} | recall@{k} | {} | {} | {} | {} | {} | {} |\n",
                l.name(),
                rk("E1"),
                rk("E2"),
                rk("E3"),
                m.recall[&(l, k, "E1".to_string())]
                    .add(m.recall[&(l, k, "E2".to_string())])
                    .show(),
                m.listed[&(l, k, "E4".to_string())].show(),
                m.listed[&(l, k, "E5".to_string())].show(),
            );
            let pk = |c: &str| m.precision[&(l, k, c.to_string())].show();
            out += &format!(
                "| {} | precision@{k} | {} | {} | {} | {} | | |\n",
                l.name(),
                pk("E1"),
                pk("E2"),
                pk("E3"),
                pk(POOLED),
            );
        }
    }
    out += &format!(
        "\nL1 over the E1 and E2 planted links: MRR {:.3}; ranks {:?}; E4 decoys above a planted \
         target: {}\n",
        m.mrr(),
        m.ranks
            .iter()
            .map(|(_, r)| r.map_or("-".to_string(), |r| r.to_string()))
            .collect::<Vec<_>>(),
        m.decoys_above.len()
    );
    out
}

/// SC-005: the floors, each failure named.
fn floors(m: &Metrics) -> Result<(), Vec<String>> {
    let mut fail = Vec::new();
    let e1 = m.recall(Layer::L1, 10, "E1");
    if e1 < FLOOR_E1_RECALL_10 {
        fail.push(format!("L1 recall@10 E1 {e1:.3} < {FLOOR_E1_RECALL_10}"));
    }
    let e2 = m.recall(Layer::L1, 10, "E2");
    if e2 < FLOOR_E2_RECALL_10 {
        fail.push(format!("L1 recall@10 E2 {e2:.3} < {FLOOR_E2_RECALL_10}"));
    }
    let mrr = m.mrr();
    if mrr < FLOOR_MRR {
        fail.push(format!("L1 MRR E1+E2 {mrr:.3} < {FLOOR_MRR}"));
    }
    if !m.decoys_above.is_empty() {
        fail.push(format!(
            "E4 decoys above a planted target: {:?}",
            m.decoys_above
        ));
    }
    if !m.e5_lexical_top10.is_empty() {
        fail.push(format!("E5 in a lexical top-10: {:?}", m.e5_lexical_top10));
    }
    if fail.is_empty() { Ok(()) } else { Err(fail) }
}

/// The measured metrics on the gold corpus, computed once and printed with the misses.
fn measured() -> &'static Metrics {
    static M: OnceLock<Metrics> = OnceLock::new();
    M.get_or_init(|| {
        let recipe = recipe_hits();
        let m = evaluate(
            &corpus_without(&BTreeSet::new()),
            &gold(),
            recipe.as_deref(),
        );
        println!(
            "semantic-gold, plumb {}:\n{}",
            env!("CARGO_PKG_VERSION"),
            table(&m)
        );
        println!("L1 misses at 10: {:?}", m.misses);
        m
    })
}

/// Prints one subject's L1 top 10 with families (for the report of a floor miss).
fn print_top(subject: &str) {
    let lists = lists_for(&corpus_without(&BTreeSet::new()), subject, &[]);
    println!("{subject}:");
    for e in lists.related.iter().take(10) {
        let fams: Vec<String> = e
            .families
            .iter()
            .map(|(n, f)| format!("{n}#{} {:?}", f.rank, f.reasons))
            .collect();
        println!("  {} {} {}", e.score, Item::of(e).node, fams.join("  "));
    }
}

// ---- FR-050: the truth set ----

#[test]
fn gold_truth_is_well_formed() {
    let g = gold();
    let corpus = corpus_without(&BTreeSet::new());
    let parsed = corpus.parse();
    assert!(parsed.documents.len() >= 40, "{}", parsed.documents.len());
    for c in PLANTED {
        let n = g.planted.iter().filter(|p| p.class == c).count();
        assert!(n >= 3, "{c}: {n} planted");
    }
    for c in DECOYS {
        let n = g.decoys.iter().filter(|d| d.class == c).count();
        assert!(n >= 3, "{c}: {n} decoys");
    }
    let nodes: BTreeSet<String> = parsed
        .graph
        .addresses()
        .map(|a| a.as_str().to_string())
        .collect();
    let ends = g
        .planted
        .iter()
        .map(|p| (&p.subject, &p.target))
        .chain(g.decoys.iter().map(|d| (&d.subject, &d.candidate)));
    for (s, t) in ends {
        assert!(nodes.contains(s), "unknown subject {s}");
        assert!(nodes.contains(t), "unknown target {t}");
    }
    // No planted link is declared: no reference between any node of the two documents.
    let doc = |a: &str| a.split(['#', '@']).next().unwrap().to_string();
    for (from, to, kind) in parsed.graph.edges() {
        if !matches!(kind, EdgeKind::Ref { .. }) {
            continue;
        }
        let pair = (doc(from.as_str()), doc(to.as_str()));
        for p in &g.planted {
            let want = (doc(&p.subject), doc(&p.target));
            assert!(
                pair != want && (pair.1.clone(), pair.0.clone()) != want,
                "planted {} -> {} is declared ({from} -> {to})",
                p.subject,
                p.target
            );
        }
    }
    // A decoy is never a planted target of the same subject.
    for d in &g.decoys {
        assert!(
            !g.planted
                .iter()
                .any(|p| p.subject == d.subject && Item::of_address(&d.candidate).meets(&p.target)),
            "{d:?}"
        );
    }
}

// ---- rows E1–E5 ----

#[test]
fn e1_rare_shared_words_found_by_l1() {
    let m = measured();
    let r = m.recall(Layer::L1, 10, "E1");
    if r < FLOOR_E1_RECALL_10 {
        for p in gold().planted.iter().filter(|p| p.class == "E1") {
            print_top(&p.subject);
        }
    }
    assert!(
        r >= FLOOR_E1_RECALL_10,
        "L1 recall@10 E1 = {r:.3}; misses {:?}",
        m.misses
    );
}

#[test]
fn e2_structure_only_found_by_l1() {
    let m = measured();
    let r = m.recall(Layer::L1, 10, "E2");
    if r < FLOOR_E2_RECALL_10 {
        for p in gold().planted.iter().filter(|p| p.class == "E2") {
            print_top(&p.subject);
        }
    }
    assert!(
        r >= FLOOR_E2_RECALL_10,
        "L1 recall@10 E2 = {r:.3}; misses {:?}",
        m.misses
    );
}

/// Row E3: L0 and L1 are expected to miss meaning-only links; the numbers are recorded (and
/// L2's, when the recipe output is supplied), never asserted.
#[test]
fn e3_meaning_only_recorded() {
    let m = measured();
    for &l in &m.layers {
        println!(
            "E3 {}: recall@10 {}",
            l.name(),
            m.recall[&(l, 10, "E3".to_string())].show()
        );
    }
}

/// Row E4: a same-words decoy may be listed (the agent rejects it), but never above the planted
/// target of its subject (SC-005, owner 2026-12-08).
#[test]
fn e4_same_words_decoys_recorded() {
    let m = measured();
    for &l in &m.layers {
        println!(
            "E4 {}: listed in top 5 {}",
            l.name(),
            m.listed[&(l, 5, "E4".to_string())].show()
        );
    }
    assert!(m.decoys_above.is_empty(), "{:?}", m.decoys_above);
}

/// Row E5 ("never listed by `lexical`"; SC-005 floors the `lexical` top 10): no entry of a
/// boilerplate decoy's subject that meets the decoy carries a `lexical` family at all.
#[test]
fn e5_boilerplate_never_listed_by_lexical() {
    let m = measured();
    assert!(m.e5_lexical_top10.is_empty(), "{:?}", m.e5_lexical_top10);
    let c = corpus_without(&BTreeSet::new());
    let g = gold();
    let e5: Vec<_> = g.decoys.iter().filter(|d| d.class == "E5").collect();
    assert!(e5.len() >= 3);
    for d in e5 {
        let list = related(&c, &d.subject, Some(usize::MAX)).result.entries;
        let lexical: Vec<_> = list
            .iter()
            .filter(|e| Item::of(e).meets(&d.candidate) && e.families.lexical.is_some())
            .map(|e| &e.candidate.address)
            .collect();
        assert!(
            lexical.is_empty(),
            "{} / {}: {lexical:?}",
            d.subject,
            d.candidate
        );
    }
}

// ---- SC-005 ----

/// SC-005 (owner 2026-12-08): the planted targets of the E1 and E2 subjects lead their lists.
#[test]
fn sc005_mean_reciprocal_rank() {
    let m = measured();
    let mrr = m.mrr();
    if mrr < FLOOR_MRR {
        let subs: BTreeSet<String> = gold()
            .planted
            .iter()
            .filter(|p| p.class == "E1" || p.class == "E2")
            .map(|p| p.subject.clone())
            .collect();
        for s in subs {
            print_top(&s);
        }
    }
    assert!(
        mrr >= FLOOR_MRR,
        "L1 MRR over E1+E2 = {mrr:.3}; {:?}",
        m.ranks
    );
}

#[test]
fn sc005_floors_hold() {
    if let Err(f) = floors(measured()) {
        panic!("{f:?}");
    }
}

/// US5 scenario 3 (must fail): a drop of any floored number below its floor, or an E4 decoy
/// above a planted target, fails the floors.
#[test]
fn sc005_a_floor_drop_fails() {
    let base = measured().clone();
    let drop = |c: &str, floor: f64| {
        let mut m = base.clone();
        let r = m.recall.get_mut(&(Layer::L1, 10, c.to_string())).unwrap();
        // One hit fewer than the floor allows: num/den just under the floor.
        r.num = ((floor * r.den as f64).ceil() as usize).saturating_sub(1);
        m
    };
    assert!(floors(&drop("E1", FLOOR_E1_RECALL_10)).is_err());
    assert!(floors(&drop("E2", FLOOR_E2_RECALL_10)).is_err());
    // Every planted target one place lower than the floor allows: rank 2 gives MRR 0.5.
    let mut low = base.clone();
    for (_, r) in &mut low.ranks {
        *r = Some(2);
    }
    assert!(low.mrr() < FLOOR_MRR);
    assert!(floors(&low).is_err());
    let mut decoy = base.clone();
    decoy
        .decoys_above
        .push("x (rank 1) above y (rank Some(2)) for z".to_string());
    assert!(floors(&decoy).is_err());
    let mut e5 = base.clone();
    e5.e5_lexical_top10.push("x / y".to_string());
    assert!(floors(&e5).is_err());
}

/// US5 scenario 3 on a changed corpus (must fail): without the E1 targets' documents, L1 finds
/// no E1 link and the floors fail.
#[test]
fn sc005_a_corpus_change_that_loses_the_e1_targets_fails() {
    let g = gold();
    let root = fixture_dir("semantic-gold");
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    let e1_docs: BTreeSet<String> = g
        .planted
        .iter()
        .filter(|p| p.class == "E1")
        .map(|p| p.target.split('#').next().unwrap().to_string())
        .collect();
    let drop: BTreeSet<String> = files
        .into_iter()
        .filter(|f| {
            f.ends_with(".md")
                && std::fs::read_to_string(root.join(f))
                    .unwrap()
                    .lines()
                    .any(|l| e1_docs.iter().any(|d| l == format!("id: {d}")))
        })
        .collect();
    assert_eq!(drop.len(), e1_docs.len(), "{drop:?}");
    let m = evaluate(&corpus_without(&drop), &g, None);
    assert_eq!(m.recall(Layer::L1, 10, "E1"), 0.0);
    assert!(floors(&m).is_err());
}

// ---- FR-052: an agent run's judgments ----

/// A judged pair (`a`, `b`, in either order) joins the truth pair (`subject`, `target`): an
/// agent links in whichever direction the schema asks.
fn joins(a: &str, b: &str, subject: &str, target: &str) -> bool {
    let m = |u: &str, v: &str| Item::of_address(u).meets(v);
    (m(a, subject) && m(b, target)) || (m(b, subject) && m(a, target))
}

/// Scores `PLUMB_EVAL_JUDGMENTS` (owner-run, outside CI) when set; otherwise nothing to do. A
/// link or rejection names its two ends in either order (docs/semantic-linking.md).
#[test]
fn agent_judgments_scored_when_present() {
    let Some(file) = std::env::var_os("PLUMB_EVAL_JUDGMENTS") else {
        return;
    };
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let g = gold();
    let pairs = |key: &str, other: &str| -> Vec<(String, String)> {
        v[key]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| {
                        (
                            x["subject"].as_str().unwrap().to_string(),
                            x[other].as_str().unwrap().to_string(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let links = pairs("links", "target");
    let rejections = pairs("rejections", "candidate");
    let planted_hit = |s: &str, t: &str| {
        g.planted
            .iter()
            .find(|p| joins(s, t, &p.subject, &p.target))
    };
    let correct = links
        .iter()
        .filter(|(s, t)| planted_hit(s, t).is_some())
        .count();
    println!(
        "agent links: {} correct of {} ({})",
        correct,
        links.len(),
        Ratio {
            num: correct,
            den: links.len()
        }
        .show()
    );
    for c in PLANTED {
        let all: Vec<&Planted> = g.planted.iter().filter(|p| p.class == c).collect();
        let found = all
            .iter()
            .filter(|p| {
                links
                    .iter()
                    .any(|(s, t)| joins(s, t, &p.subject, &p.target))
            })
            .count();
        println!(
            "agent recall {c}: {}",
            Ratio {
                num: found,
                den: all.len()
            }
            .show()
        );
    }
    for c in DECOYS {
        let all: Vec<&Decoy> = g.decoys.iter().filter(|d| d.class == c).collect();
        let linked = all
            .iter()
            .filter(|d| {
                links
                    .iter()
                    .any(|(s, t)| joins(s, t, &d.subject, &d.candidate))
            })
            .count();
        let rejected = all
            .iter()
            .filter(|d| {
                rejections
                    .iter()
                    .any(|(s, t)| joins(s, t, &d.subject, &d.candidate))
            })
            .count();
        println!(
            "agent decoys {c}: linked {linked}, rejected {rejected} of {}",
            all.len()
        );
    }
    let wrong_rejections = rejections
        .iter()
        .filter(|(s, t)| planted_hit(s, t).is_some())
        .count();
    println!("agent rejections of planted links: {wrong_rejections}");
}
