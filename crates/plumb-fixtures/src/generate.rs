//! Clean corpus generation. Distribution (R13): ~10% regulations with articles, 30% rules
//! whose sections `requires` 1–2 regulation articles, 40% procedures whose steps `requires`
//! rule sections (at least 2 per procedure), 20% definitions declaring terms; ~60% of the
//! other documents `uses-term` a definition, half in frontmatter `refs`, half as a marker.
//! References only point "down" (procedure → rule → regulation, → definition), so there are no
//! cycles; every reference resolves and every schema constraint holds.

use std::collections::BTreeMap;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Regulation,
    Rule,
    Procedure,
    Definition,
}

impl Kind {
    pub fn type_name(self) -> &'static str {
        match self {
            Kind::Regulation => "regulation",
            Kind::Rule => "rule",
            Kind::Procedure => "procedure",
            Kind::Definition => "definition",
        }
    }
    fn prefix(self) -> &'static str {
        match self {
            Kind::Regulation => "reg",
            Kind::Rule => "rule",
            Kind::Procedure => "proc",
            Kind::Definition => "def",
        }
    }
    fn dir(self) -> &'static str {
        match self {
            Kind::Regulation => "regulations",
            Kind::Rule => "rules",
            Kind::Procedure => "procedures",
            Kind::Definition => "definitions",
        }
    }
}

/// A generated reference: `source_anchor` is `None` for frontmatter (file-level) references.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenRef {
    pub source_anchor: Option<String>,
    pub ref_type: String,
    pub target: String,
}

/// The structure of a generated document (for mutations and expectations).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenDoc {
    pub id: String,
    pub kind: Kind,
    pub path: String,
    pub title: String,
    /// Section anchors in order.
    pub sections: Vec<String>,
    pub refs: Vec<GenRef>,
    pub terms: Vec<String>,
}

/// A generated corpus.
#[derive(Clone, Debug)]
pub struct Generated {
    /// Corpus-relative path → content.
    pub files: BTreeMap<String, String>,
    /// `plumb.toml` text.
    pub schema: String,
    /// `plumb.lock` text, exactly as `plumb lock` writes it for these files (real
    /// fingerprints and source hashes, from `plumb_core::lockfile::render`).
    pub lock: String,
    /// `plumb.snapshot` text, exactly as `plumb lock` writes it with the lock (002 US2).
    pub snapshot: String,
    pub docs: Vec<GenDoc>,
}

const WORDS: [&str; 32] = [
    "payment",
    "invoice",
    "approval",
    "travel",
    "expense",
    "contract",
    "vendor",
    "risk",
    "audit",
    "access",
    "privacy",
    "retention",
    "incident",
    "budget",
    "purchase",
    "asset",
    "training",
    "safety",
    "quality",
    "review",
    "export",
    "customer",
    "supplier",
    "tax",
    "reporting",
    "security",
    "backup",
    "change",
    "release",
    "payroll",
    "leave",
    "conduct",
];
const FILLER: [&str; 24] = [
    "the",
    "team",
    "must",
    "record",
    "each",
    "request",
    "within",
    "days",
    "and",
    "confirm",
    "that",
    "every",
    "document",
    "is",
    "signed",
    "before",
    "it",
    "is",
    "filed",
    "by",
    "an",
    "authorized",
    "person",
    "promptly",
];

struct Rand(ChaCha8Rng);

impl Rand {
    fn below(&mut self, n: usize) -> usize {
        (self.0.next_u64() % n as u64) as usize
    }
    fn range(&mut self, lo: usize, hi_inclusive: usize) -> usize {
        lo + self.below(hi_inclusive - lo + 1)
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    fn word(&mut self) -> &'static str {
        WORDS[self.below(WORDS.len())]
    }
    fn sentence(&mut self) -> String {
        let n = self.range(6, 14);
        let words: Vec<&str> = (0..n).map(|_| FILLER[self.below(FILLER.len())]).collect();
        let mut s = words.join(" ");
        if let Some(c) = s.get_mut(0..1) {
            c.make_ascii_uppercase();
        }
        s.push('.');
        s
    }
    fn paragraph(&mut self) -> String {
        let n = self.range(2, 4);
        (0..n)
            .map(|_| self.sentence())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
        .unwrap_or_default()
}

/// Generate a clean corpus of `n_files` files (at least 10) from `seed`.
pub fn generate(seed: u64, n_files: usize) -> Generated {
    assert!(n_files >= 10, "generate at least 10 files");
    let mut r = Rand(ChaCha8Rng::seed_from_u64(seed));
    let n_reg = n_files / 10;
    let n_rule = n_files * 3 / 10;
    let n_proc = n_files * 4 / 10;
    let n_def = n_files - n_reg - n_rule - n_proc;

    let mut docs: Vec<GenDoc> = Vec::new();
    let mk = |r: &mut Rand, kind: Kind, i: usize| {
        let (a, b) = (r.word(), r.word());
        let slug = format!("{a}-{b}-{i:04}");
        GenDoc {
            id: format!("{}-{slug}", kind.prefix()),
            kind,
            path: format!("{}/{slug}.md", kind.dir()),
            title: format!("{} {b} {i}", capitalize(a)),
            sections: Vec::new(),
            refs: Vec::new(),
            terms: Vec::new(),
        }
    };
    let mut i = 0;
    for (kind, n) in [
        (Kind::Regulation, n_reg),
        (Kind::Rule, n_rule),
        (Kind::Procedure, n_proc),
        (Kind::Definition, n_def),
    ] {
        for _ in 0..n {
            i += 1;
            docs.push(mk(&mut r, kind, i));
        }
    }

    // Sections.
    for d in &mut docs {
        d.sections = match d.kind {
            Kind::Regulation => (1..=r.range(3, 6))
                .map(|k| format!("article-{k}"))
                .collect(),
            Kind::Rule => (1..=r.range(2, 4)).map(|k| format!("s-{k}")).collect(),
            Kind::Procedure => (1..=r.range(2, 5)).map(|k| format!("step-{k}")).collect(),
            Kind::Definition => vec!["definition".to_string()],
        };
        if d.kind == Kind::Definition {
            d.terms = vec![d.title.to_lowercase()];
        }
    }

    let targets = |docs: &[GenDoc], kind: Kind| -> Vec<String> {
        docs.iter()
            .filter(|d| d.kind == kind)
            .flat_map(|d| d.sections.iter().map(move |s| format!("{}#{s}", d.id)))
            .collect()
    };
    let reg_articles = targets(&docs, Kind::Regulation);
    let rule_sections = targets(&docs, Kind::Rule);
    let defs: Vec<String> = docs
        .iter()
        .filter(|d| d.kind == Kind::Definition)
        .map(|d| d.id.clone())
        .collect();

    let pick = |r: &mut Rand, pool: &[String], n: usize| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        while out.len() < n.min(pool.len()) {
            let t = pool[r.below(pool.len())].clone();
            if !out.contains(&t) {
                out.push(t);
            }
        }
        out
    };

    for d in &mut docs {
        let (pool, lo, hi) = match d.kind {
            Kind::Rule => (&reg_articles, 1, 2),
            Kind::Procedure => (&rule_sections, 1, 3),
            _ => (&reg_articles, 0, 0),
        };
        if hi > 0 {
            for s in d.sections.clone() {
                let n = r.range(lo, hi);
                for t in pick(&mut r, pool, n) {
                    d.refs.push(GenRef {
                        source_anchor: Some(s.clone()),
                        ref_type: "requires".into(),
                        target: t,
                    });
                }
            }
        }
        if d.kind != Kind::Definition && r.chance(60) {
            let t = defs[r.below(defs.len())].clone();
            let anchor = if r.chance(50) {
                None
            } else {
                Some(d.sections[0].clone())
            };
            d.refs.push(GenRef {
                source_anchor: anchor,
                ref_type: "uses-term".into(),
                target: t,
            });
        }
    }

    let mut files = BTreeMap::new();
    for d in &docs {
        files.insert(d.path.clone(), render(&mut r, d));
    }
    let (lock, snapshot) = render_lock(&files);
    Generated {
        files,
        schema: crate::EXAMPLE_SCHEMA.to_string(),
        lock,
        snapshot,
        docs,
    }
}

fn render(r: &mut Rand, d: &GenDoc) -> String {
    let mut s = format!(
        "---\nid: {}\ntype: {}\ntitle: {}\n",
        d.id,
        d.kind.type_name(),
        d.title
    );
    if !d.terms.is_empty() {
        s.push_str("defines:\n");
        for t in &d.terms {
            s.push_str(&format!("  - {t}\n"));
        }
    }
    let file_refs: Vec<&GenRef> = d
        .refs
        .iter()
        .filter(|x| x.source_anchor.is_none())
        .collect();
    if !file_refs.is_empty() {
        s.push_str("refs:\n");
        let mut by_type: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for x in file_refs {
            by_type.entry(&x.ref_type).or_default().push(&x.target);
        }
        for (t, targets) in by_type {
            s.push_str(&format!("  {t}:\n"));
            for target in targets {
                s.push_str(&format!("    - {target}\n"));
            }
        }
    }
    s.push_str(&format!("---\n# {}\n\n{}\n", d.title, r.paragraph()));
    for (k, anchor) in d.sections.iter().enumerate() {
        let heading = match d.kind {
            Kind::Regulation => format!("Article {}", k + 1),
            Kind::Procedure => format!("Step {}", k + 1),
            Kind::Definition => "Definition".to_string(),
            Kind::Rule => format!("{} {}", capitalize(r.word()), r.word()),
        };
        s.push_str(&format!("\n## {heading}\n<!-- plumb:anchor {anchor} -->\n"));
        for x in d
            .refs
            .iter()
            .filter(|x| x.source_anchor.as_deref() == Some(anchor.as_str()))
        {
            s.push_str(&format!("<!-- plumb:{} {} -->\n", x.ref_type, x.target));
        }
        s.push_str(&format!("\n{}\n", r.paragraph()));
        match r.below(6) {
            0 => {
                s.push('\n');
                for _ in 0..r.range(2, 4) {
                    s.push_str(&format!("- {}\n", r.sentence()));
                }
            }
            1 => {
                s.push_str("\n| Item | Limit |\n|------|-------|\n");
                for _ in 0..r.range(1, 3) {
                    s.push_str(&format!("| {} | {} |\n", r.word(), r.range(1, 999)));
                }
            }
            _ => {}
        }
    }
    s
}

/// A cycle-heavy variant of [`generate`] for cycle-detection benchmarks and tests (T115,
/// SC-015: many overlapping cycles). Every rule gets an extra anchored section `#ring` that
/// `requires` the next rule in its ring of 10 rules; rings are grouped in threes, and the first
/// rule of each ring in a group also `requires` the sixth rule of the next ring in the group
/// (cyclically). Each group is one strongly connected component of 30 rules in which many
/// cycles share nodes (rings sharing their linking rules), so there are
/// [`cycle_heavy_components`] cycle components. Deterministic: a pure function of
/// `generate(seed, n_files)`; the lock is rendered for the changed files.
pub fn cycle_heavy(seed: u64, n_files: usize) -> Generated {
    let mut g = generate(seed, n_files);
    let rules: Vec<(String, String)> = g
        .docs
        .iter()
        .filter(|d| d.kind == Kind::Rule)
        .map(|d| (d.id.clone(), d.path.clone()))
        .collect();
    let rings = rings(rules.len());
    for group in rings.chunks(3) {
        for (k, ring) in group.iter().enumerate() {
            for (j, &i) in ring.iter().enumerate() {
                let mut targets = vec![&rules[ring[(j + 1) % ring.len()]].0];
                if j == 0 && group.len() > 1 {
                    let other = &group[(k + 1) % group.len()];
                    targets.push(&rules[other[5.min(other.len() - 1)]].0);
                }
                let markers: String = targets
                    .iter()
                    .map(|t| format!("<!-- plumb:requires {t} -->\n"))
                    .collect();
                let text = g.files.get_mut(&rules[i].1).expect("generated rule file");
                text.push_str(&format!(
                    "\n## Ring\n<!-- plumb:anchor ring -->\n{markers}\nThis rule depends on the next one in its ring.\n"
                ));
            }
        }
    }
    (g.lock, g.snapshot) = render_lock(&g.files);
    g
}

/// The rings of [`cycle_heavy`]: consecutive rule indices in chunks of 10; a last chunk with
/// fewer than 2 rules forms no ring.
fn rings(n_rules: usize) -> Vec<Vec<usize>> {
    (0..n_rules)
        .collect::<Vec<_>>()
        .chunks(10)
        .filter(|c| c.len() >= 2)
        .map(<[usize]>::to_vec)
        .collect()
}

/// The number of cycle components in `cycle_heavy(_, n_files)`: one per group of up to three
/// rings (the base corpus of [`generate`] is acyclic).
pub fn cycle_heavy_components(n_rules: usize) -> usize {
    rings(n_rules).len().div_ceil(3)
}

/// The lock and snapshot `plumb lock` would write for `files` under the example schema. The
/// generator stays deterministic: both are pure functions of the generated files.
fn render_lock(files: &BTreeMap<String, String>) -> (String, String) {
    let schema = plumb_core::schema::parse_schema(crate::EXAMPLE_SCHEMA)
        .expect("the example schema is valid");
    let mut corpus = plumb_core::Corpus::new(schema);
    for (p, c) in files {
        corpus.insert_file(
            plumb_core::model::RelPath::new(p).expect("generated paths are valid"),
            c,
        );
    }
    let parsed = corpus.parse();
    (
        plumb_core::lockfile::render(&corpus),
        plumb_core::snapshot::render_corpus(&corpus, &parsed),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seed 1, 100 files, real lock hashes (US3).
    const GOLDEN: u64 = 11_678_075_283_400_926_441;

    #[test]
    fn deterministic_and_sized() {
        let a = generate(1, 100);
        let b = generate(1, 100);
        assert_eq!(a.files, b.files);
        assert_eq!(a.lock, b.lock);
        assert_eq!(a.snapshot, b.snapshot);
        assert!(a.snapshot.starts_with("plumb-snapshot 1\n@ "));
        assert_eq!(a.files.len(), 100);
        assert_ne!(generate(2, 100).files, a.files);
        let count = |k| a.docs.iter().filter(|d| d.kind == k).count();
        assert_eq!(
            (
                count(Kind::Regulation),
                count(Kind::Rule),
                count(Kind::Procedure),
                count(Kind::Definition)
            ),
            (10, 30, 40, 20)
        );
    }

    #[test]
    fn every_procedure_has_at_least_two_requires() {
        let g = generate(7, 200);
        for d in g.docs.iter().filter(|d| d.kind == Kind::Procedure) {
            assert!(
                d.refs.iter().filter(|r| r.ref_type == "requires").count() >= 2,
                "{}",
                d.id
            );
        }
    }

    /// FNV-1a over all paths and contents, in order.
    fn fingerprint(g: &Generated) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (p, c) in &g.files {
            for b in p.bytes().chain(c.bytes()).chain(g.lock.bytes()) {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }

    #[test]
    fn cycle_heavy_has_one_component_per_group_of_rings() {
        let schema = plumb_core::schema::parse_schema(crate::EXAMPLE_SCHEMA).unwrap();
        for files in [1000, 2000] {
            let g = cycle_heavy(1, files);
            assert_eq!(g.files.len(), files);
            let rules = g.docs.iter().filter(|d| d.kind == Kind::Rule).count();
            let mut c = plumb_core::Corpus::new(schema.clone());
            for (p, t) in &g.files {
                c.insert_file(plumb_core::model::RelPath::new(p).unwrap(), t);
            }
            let components = c.parse().graph.cycle_components(&schema);
            // Hand count: 300 rules (1,000 files) → 30 rings → 10 groups; 600 → 60 → 20.
            assert_eq!(rules, files * 3 / 10);
            assert_eq!(cycle_heavy_components(rules), files / 100);
            assert_eq!(components.len(), files / 100, "{files} files");
            // Overlapping: each component spans three rings (30 rule files and their #ring
            // sections), more than one ring.
            for comp in &components {
                let files_in = comp.members.iter().filter(|m| m.is_file()).count();
                assert_eq!(files_in, 30, "{:?}", comp.members);
            }
            assert_eq!(cycle_heavy(1, files).lock, g.lock);
        }
        // The base corpus is acyclic.
        let mut c = plumb_core::Corpus::new(schema.clone());
        for (p, t) in &generate(1, 1000).files {
            c.insert_file(plumb_core::model::RelPath::new(p).unwrap(), t);
        }
        assert!(c.parse().graph.cycle_components(&schema).is_empty());
    }

    #[test]
    fn seed_one_is_stable() {
        // Guards the pinning promise (docs/benchmarks.md): if this value changes, the generator
        // or the RNG stream changed and benchmark baselines are no longer comparable.
        assert_eq!(fingerprint(&generate(1, 100)), GOLDEN);
    }

    /// The value before US3, when `fp` and `src` were placeholder zeros.
    const GOLDEN_ZERO_HASHES: u64 = 13_858_019_087_113_268_675;

    /// Justifies the US3 change of [`GOLDEN`]: with every `fp`/`src` value replaced by zeros
    /// the seed-1 output is byte-identical to the pre-US3 generator, so files, nodes, paths and
    /// edges did not change; only the real hashes are new.
    #[test]
    fn only_the_lock_hashes_changed_in_us3() {
        let mut g = generate(1, 100);
        let mut zeroed = String::new();
        for line in g.lock.lines() {
            let mut l = line.to_string();
            for key in ["\"fp\":\"", "\"src\":\""] {
                if let Some(i) = l.find(key) {
                    let start = i + key.len();
                    l.replace_range(start..start + 32, &"0".repeat(32));
                }
            }
            zeroed.push_str(&l);
            zeroed.push('\n');
        }
        assert_ne!(zeroed, g.lock);
        g.lock = zeroed;
        assert_eq!(fingerprint(&g), GOLDEN_ZERO_HASHES);
    }
}
