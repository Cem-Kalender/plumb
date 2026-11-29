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
    /// The `code` field value (only in corpora generated with mentions, [`with_mentions`]).
    pub code: Option<String>,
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
            code: None,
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
    let (lock, snapshot) = render_lock(crate::EXAMPLE_SCHEMA, &files);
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
    (g.lock, g.snapshot) = render_lock(&g.schema, &g.files);
    g
}

/// Separates the mention RNG stream from [`generate`]'s, so the base corpus stays unchanged.
const MENTIONS_STREAM: u64 = 0x6d65_6e74_696f_6e73;

/// Percentage of sections that get a mention paragraph.
const MENTION_SHARE: usize = 30;

/// The schema of [`with_mentions`]: the example schema plus a required `code` field in every
/// doc type and `[mentions] names = ["code"]`, `terms = "uses-term"` (003 contracts/syntax.md).
pub fn mentions_schema() -> String {
    let mut s = crate::EXAMPLE_SCHEMA.to_string();
    for t in ["regulation", "rule", "procedure", "definition"] {
        s = s.replace(
            &format!("[doc_types.{t}.fields.title]"),
            &format!(
                "[doc_types.{t}.fields.code]\ndescription = \"Short code that names this document in text.\"\nrequired = true\nkind = \"string\"\n[doc_types.{t}.fields.title]"
            ),
        );
    }
    s.push_str("\n[mentions]\nnames = [\"code\"]\nterms = \"uses-term\"\n");
    s
}

fn code_prefix(kind: Kind) -> &'static str {
    match kind {
        Kind::Regulation => "RG",
        Kind::Rule => "RL",
        Kind::Procedure => "PR",
        Kind::Definition => "DF",
    }
}

/// `plumb-fixtures generate --mentions` (003 T001, research R13): [`generate`]'s corpus with a
/// `code` field in every document (`RG-1`, `RL-201`, …; unique) and, in a fixed seeded share of
/// sections ([`MENTION_SHARE`] %), a paragraph naming other items in text: document IDs, section
/// addresses, `code` values and declared terms; some in code spans (not mentions), some naming
/// a target the section already references (linked), most without a reference. Schema:
/// [`mentions_schema`]. Deterministic: a pure function of the seed and the file count; the mention
/// text comes from its own RNG stream, so [`generate`]'s output for the seed is untouched.
pub fn with_mentions(seed: u64, n_files: usize) -> Generated {
    let mut g = generate(seed, n_files);
    let mut r = Rand(ChaCha8Rng::seed_from_u64(seed ^ MENTIONS_STREAM));
    for (i, d) in g.docs.iter_mut().enumerate() {
        d.code = Some(format!("{}-{}", code_prefix(d.kind), i + 1));
    }
    let docs = g.docs.clone();
    let terms: Vec<&str> = docs
        .iter()
        .flat_map(|d| d.terms.iter().map(String::as_str))
        .collect();
    for d in &docs {
        let text = g.files.get_mut(&d.path).expect("generated file");
        // The code field, right after the title.
        let title = text.find("\ntitle: ").expect("title line");
        let eol = title + 1 + text[title + 1..].find('\n').expect("end of title line");
        text.insert_str(
            eol + 1,
            &format!("code: {}\n", d.code.as_deref().unwrap_or("")),
        );
        // Section chunks: each starts at "\n## "; append a paragraph to chosen ones.
        let mut starts: Vec<usize> = text.match_indices("\n## ").map(|(i, _)| i).collect();
        starts.push(text.len());
        let mut out = text[..starts[0]].to_string();
        for (k, w) in starts.windows(2).enumerate() {
            out.push_str(&text[w[0]..w[1]]);
            if r.chance(MENTION_SHARE) {
                let anchor = &d.sections[k];
                out.push('\n');
                out.push_str(&mention_paragraph(&mut r, d, anchor, &docs, &terms));
                out.push('\n');
            }
        }
        *text = out;
    }
    g.schema = mentions_schema();
    (g.lock, g.snapshot) = render_lock(&g.schema, &g.files);
    g
}

/// One or two sentences naming other items (see [`with_mentions`]).
fn mention_paragraph(
    r: &mut Rand,
    d: &GenDoc,
    anchor: &str,
    docs: &[GenDoc],
    terms: &[&str],
) -> String {
    let n = r.range(1, 2);
    let mut parts = Vec::new();
    for _ in 0..n {
        let other = &docs[r.below(docs.len())];
        let section = &other.sections[r.below(other.sections.len())];
        let sentence = match r.below(6) {
            0 => format!("Coordinate with {} before closing the request.", other.id),
            1 => format!("The limit follows {}#{section} as written.", other.id),
            2 => format!(
                "Code {} applies to every request.",
                other.code.as_deref().unwrap_or("")
            ),
            3 => format!(
                "Each {} is recorded by the team.",
                terms[r.below(terms.len())]
            ),
            4 => format!("Use `{}` as the template.", other.id),
            _ => match d
                .refs
                .iter()
                .find(|x| x.source_anchor.as_deref() == Some(anchor))
            {
                Some(x) => format!("This depends on {} as declared.", x.target),
                None => format!("See {} for the background.", other.id),
            },
        };
        parts.push(sentence);
    }
    format!("{} {}", parts.join(" "), r.sentence())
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

/// The lock and snapshot `plumb lock` would write for `files` under `schema`. The
/// generator stays deterministic: both are pure functions of the generated files.
fn render_lock(schema: &str, files: &BTreeMap<String, String>) -> (String, String) {
    let schema = plumb_core::schema::parse_schema(schema).expect("the generated schema is valid");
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

/// Separates the onboarding RNG stream (006 T001) from [`generate`]'s, so the base corpus of a
/// seed stays unchanged.
const ONBOARDING_STREAM: u64 = 0x6f6e_626f_6172_6431;

/// The `instructions` document type of the 006 example schema (spec FR-008, contracts/
/// schema-toml.md), placed after the last example document type.
const INSTRUCTIONS_TYPE: &str = "[doc_types.instructions]\ndescription = \"Agent instruction file (CLAUDE.md, AGENTS.md, GEMINI.md). Points agents to the documents they must read; plumb plugin may append its block at the end, below your text.\"\nid_prefix = \"agent\"\ndir = \".\"\n[doc_types.instructions.fields.title]\ndescription = \"What the instructions cover.\"\nrequired = true\nkind = \"string\"\n\n";

/// The 0.1.1 exclude list that kept instruction files out of the corpus, and its 006 form.
const EXCLUDE_0_1_1: &str =
    "exclude = [\"README.md\", \"AGENTS.md\", \"CLAUDE.md\", \"GEMINI.md\", ";
const EXCLUDE_006: &str = "exclude = [\"README.md\", ";

/// Types and settings the onboarding corpus adds to the example schema (appended at the end, so
/// every example line stays in order).
const ONBOARDING_ADDITIONS: &str = "
[doc_types.policy]
description = \"An organization policy. Cites decisions and controls by their keys.\"
id_prefix = \"policies\"
dir = \"policies\"
[doc_types.policy.fields.title]
description = \"Policy title.\"
required = true
kind = \"string\"

[doc_types.register]
description = \"A register of numbered items (decisions, controls): one table row or list item per key.\"
id_prefix = \"register\"
dir = \"docs\"
[doc_types.register.fields.title]
description = \"What the register lists.\"
required = true
kind = \"string\"

[doc_types.definition.fields.label]
description = \"A short label that names this definition in text.\"
kind = \"string\"

[mentions]
addresses = \"see-also\"
names = [\"label\"]

[numberings.adr]
description = \"Architecture decisions in the decision register. Cite a decision by its key, for example ADR-12.\"
pattern = \"ADR-[1-9][0-9]*\"
registers = [\"register-decisions\"]

[numberings.b-policies]
description = \"Policy checks, cited from policies by their key, for example B3.\"
pattern = \"B[1-9][0-9]*\"
registers = [\"register-policy-checks\"]
scope = [\"policies/**\"]

[numberings.b-procedures]
description = \"Procedure checks, cited from procedures by their key, for example B3.\"
pattern = \"B[1-9][0-9]*\"
registers = [\"register-procedure-checks\"]
scope = [\"procedures/**\"]
";

/// The schema of [`onboarding`]: `example` (the example schema) with instruction files in the
/// corpus and the `instructions` type, plus [`ONBOARDING_ADDITIONS`]. The instruction-file lines
/// are added only when `example` lacks them, so the output is the same for the 0.1.1 example
/// and for the 006 example (which already carries them, T022).
pub fn onboarding_schema(example: &str) -> String {
    let mut s = example.replace(EXCLUDE_0_1_1, EXCLUDE_006);
    if !s.contains("[doc_types.instructions]") {
        let at = s
            .find("[ref_types.")
            .expect("the example schema declares reference types");
        s.insert_str(at, INSTRUCTIONS_TYPE);
    }
    s.push_str(ONBOARDING_ADDITIONS);
    s
}

/// Sizes of [`onboarding_sized`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnboardingSize {
    /// Total number of files.
    pub files: usize,
    /// Keys `ADR-1` … `ADR-<n>` in `docs/decisions.md`.
    pub register_keys: usize,
    /// Exact line count of `docs/decisions.md`.
    pub register_lines: usize,
}

/// One planted occurrence in the onboarding corpus (006 T002's truth set is checked against the
/// corpus text with these, by hand).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Planted {
    /// What it is: `hub-path`, `hub-link`, `doc-path`, `doc-link`, `path-negative`,
    /// `name-genuine`, `name-false`, `citation`, `citation-undefined`, `citation-negative`.
    pub what: &'static str,
    pub path: String,
    pub line: u32,
    /// 1-based, in characters (all generated text is ASCII).
    pub column: u32,
    /// The mentioning item: `<id>` or `<id>#<anchor>`.
    pub from: String,
    /// The text as written (a path, a label, a key).
    pub text: String,
    /// The intended target: an address, `<numbering>:<key>` for an undefined citation, or the
    /// reason a negative is no mention.
    pub to: String,
}

/// The onboarding corpus with what was planted in it.
#[derive(Clone, Debug)]
pub struct Onboarding {
    pub generated: Generated,
    pub planted: Vec<Planted>,
}

/// Numbering names the US5 schema of the fixture will declare (quickstart section 4).
pub const ONBOARDING_NUMBERINGS: [(&str, &str); 3] = [
    ("adr", "register-decisions"),
    ("b-policies", "register-policy-checks"),
    ("b-procedures", "register-procedure-checks"),
];

/// `plumb-fixtures generate --onboarding` with the fixture sizes: `docs/decisions.md` with keys
/// `ADR-1` … `ADR-1999` on exactly 10,000 lines.
pub fn onboarding(seed: u64, n_files: usize) -> Onboarding {
    onboarding_sized(
        seed,
        OnboardingSize {
            files: n_files,
            register_keys: 1999,
            register_lines: 10_000,
        },
    )
}

/// Instruction files: (path, id, title).
const INSTRUCTION_FILES: [(&str, &str, &str); 6] = [
    ("AGENTS.md", "agent-agents", "Agent instructions"),
    ("CLAUDE.md", "agent-claude", "Claude instructions"),
    ("GEMINI.md", "agent-gemini", "Gemini instructions"),
    (
        "policies/GEMINI.md",
        "agent-policies-gemini",
        "Policy instructions",
    ),
    (
        "procedures/AGENTS.md",
        "agent-procedures-agents",
        "Procedure instructions",
    ),
    ("rules/CLAUDE.md", "agent-rules-claude", "Rule instructions"),
];

/// Keys of `docs/policy-checks.md` (list items `B1` … `B40`) and `docs/procedure-checks.md`
/// (table rows `B1` … `B30`).
const POLICY_CHECKS: usize = 40;
const PROCEDURE_CHECKS: usize = 30;

/// A document the onboarding text can point to by path.
#[derive(Clone, Debug)]
struct Target {
    path: String,
    id: String,
    anchors: Vec<String>,
}

/// Text under construction that records planted occurrences by byte offset.
struct Builder<'a> {
    out: String,
    path: &'a str,
    planted: Vec<(usize, Planted)>,
}

impl<'a> Builder<'a> {
    fn new(path: &'a str) -> Self {
        Builder {
            out: String::new(),
            path,
            planted: Vec::new(),
        }
    }
    fn push(&mut self, s: &str) {
        self.out.push_str(s);
    }
    /// Append `before`, then `text` (recorded), then `after`.
    fn plant(
        &mut self,
        before: &str,
        text: &str,
        after: &str,
        what: &'static str,
        from: &str,
        to: &str,
    ) {
        self.out.push_str(before);
        let at = self.out.len();
        self.out.push_str(text);
        self.out.push_str(after);
        self.planted.push((
            at,
            Planted {
                what,
                path: self.path.to_string(),
                line: 0,
                column: 0,
                from: from.to_string(),
                text: text.to_string(),
                to: to.to_string(),
            },
        ));
    }
    /// The finished text and its planted occurrences with lines and columns.
    fn finish(self) -> (String, Vec<Planted>) {
        let text = self.out;
        let planted = self
            .planted
            .into_iter()
            .map(|(at, mut p)| {
                let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
                p.line = text[..at].matches('\n').count() as u32 + 1;
                p.column = text[line_start..at].chars().count() as u32 + 1;
                p
            })
            .collect();
        (text, planted)
    }
}

/// The directory part of a corpus path (`""` at the root).
fn dir_of(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..i])
}

/// `target` written relative to the directory `from_dir` (`..` segments as needed).
fn relative(from_dir: &str, target: &str) -> String {
    let from: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let to: Vec<&str> = target.split('/').collect();
    let common = from
        .iter()
        .zip(&to)
        .take_while(|(a, b)| a == b)
        .count()
        .min(to.len() - 1);
    let mut parts: Vec<&str> = vec![".."; from.len() - common];
    parts.extend(&to[common..]);
    parts.join("/")
}

/// `plumb-fixtures generate --onboarding` (006 T001, research R15): an existing knowledge base
/// as an agent finds it, without declared references for anything below. On top of
/// [`generate`]'s corpus (fewer files, so the total is `size.files`):
/// - six instruction files (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md` at the root and nested) with
///   frontmatter of type `instructions`, pointing to documents by backticked paths (relative to
///   the file, from the root, with a leading `/`) and markdown links (with and without a
///   fragment), plus distractors: a glob, a `:line` suffix, a fenced block, a path outside the
///   root, a missing file, a trailing `/`, a case mismatch, a backslash, a sentence in a code
///   span, a URL and the file itself;
/// - regulation articles and definitions with a paragraph pointing to a rule, procedure or
///   policy by path or link (they declare no reference to those, so every one is unlinked);
/// - `docs/decisions.md`, a register table with keys `ADR-1` … `ADR-<n>` on exactly
///   `size.register_lines` lines; `docs/policy-checks.md` (list, `B1` … `B40`) and
///   `docs/procedure-checks.md` (table, `B1` … `B30`), two registers reusing the `B` keys;
/// - policies citing defined and undefined `ADR` keys, `ADR-7a` (no token boundary) and `B`
///   keys, procedures citing `B` keys; a glossary whose `label` is a common word, and planted
///   genuine and false name mentions of it and of a second label.
///
/// Schema: [`onboarding_schema`] of the example. Deterministic: a pure function of the seed and
/// the sizes; the additions come from their own RNG stream (`seed ^ ONBOARDING_STREAM`).
pub fn onboarding_sized(seed: u64, size: OnboardingSize) -> Onboarding {
    let n_policies = (size.files / 15).max(2);
    // Instruction files, three registers, the glossary and the policies.
    let extra = INSTRUCTION_FILES.len() + 3 + 1 + n_policies;
    assert!(
        size.files >= extra + 10,
        "onboarding needs at least {} files",
        extra + 10
    );
    let mut g = generate(seed, size.files - extra);
    let mut r = Rand(ChaCha8Rng::seed_from_u64(seed ^ ONBOARDING_STREAM));
    let mut planted: Vec<Planted> = Vec::new();

    // Policies: IDs and paths first, so every text can point to them.
    let policies: Vec<(String, String, String)> = (1..=n_policies)
        .map(|i| {
            let (a, b) = (r.word(), r.word());
            let slug = format!("{a}-{b}-{i:04}");
            (
                format!("policies-{slug}"),
                format!("policies/{slug}.md"),
                format!("{} policy {i}", capitalize(a)),
            )
        })
        .collect();

    // Path targets: rules, procedures and policies (no regulation or definition declares a
    // reference to them, so mentions of them stay unlinked).
    let mut targets: Vec<Target> = g
        .docs
        .iter()
        .filter(|d| matches!(d.kind, Kind::Rule | Kind::Procedure))
        .map(|d| Target {
            path: d.path.clone(),
            id: d.id.clone(),
            anchors: d.sections.clone(),
        })
        .collect();
    targets.extend(policies.iter().map(|(id, path, _)| Target {
        path: path.clone(),
        id: id.clone(),
        anchors: vec!["scope".into(), "controls".into()],
    }));
    let registers = [
        ("docs/decisions.md", "register-decisions"),
        ("docs/policy-checks.md", "register-policy-checks"),
        ("docs/procedure-checks.md", "register-procedure-checks"),
    ];
    // Hub targets: everything above plus the registers, the glossary and every definition.
    let mut hubs = targets.clone();
    hubs.extend(registers.iter().map(|(p, id)| Target {
        path: p.to_string(),
        id: id.to_string(),
        anchors: Vec::new(),
    }));
    hubs.push(Target {
        path: "definitions/glossary.md".into(),
        id: "def-glossary".into(),
        anchors: vec!["definition".into()],
    });
    hubs.extend(
        g.docs
            .iter()
            .filter(|d| d.kind == Kind::Definition)
            .map(|d| Target {
                path: d.path.clone(),
                id: d.id.clone(),
                anchors: d.sections.clone(),
            }),
    );

    // The second label: the first definition document is the "Ledger".
    let ledger = g
        .docs
        .iter()
        .find(|d| d.kind == Kind::Definition)
        .map(|d| (d.id.clone(), d.path.clone()))
        .expect("the base corpus has definitions");

    // Instruction files.
    for (path, id, title) in INSTRUCTION_FILES {
        let (text, p) = instruction_file(&mut r, path, id, title, &hubs);
        planted.extend(p);
        g.files.insert(path.to_string(), text);
    }

    // The ledger label.
    {
        let text = g.files.get_mut(&ledger.1).expect("ledger file");
        let title = text.find("\ntitle: ").expect("title line");
        let eol = title + 1 + text[title + 1..].find('\n').expect("end of title line");
        text.insert_str(eol + 1, "label: Ledger\n");
    }

    // Regulation articles and definitions point to rules, procedures and policies.
    let pointing: Vec<GenDoc> = g
        .docs
        .iter()
        .filter(|d| matches!(d.kind, Kind::Regulation | Kind::Definition))
        .cloned()
        .collect();
    for d in &pointing {
        let text = g.files[&d.path].clone();
        let mut starts: Vec<usize> = text.match_indices("\n## ").map(|(i, _)| i).collect();
        starts.push(text.len());
        let mut b = Builder::new(&d.path);
        b.push(&text[..starts[0]]);
        for (k, w) in starts.windows(2).enumerate() {
            b.push(&text[w[0]..w[1]]);
            if r.chance(75) {
                let from = format!("{}#{}", d.id, d.sections[k]);
                let t = &targets[r.below(targets.len())];
                if r.chance(60) {
                    b.plant(
                        "\nThe related text is in `",
                        &t.path,
                        "` for every request.\n",
                        "doc-path",
                        &from,
                        &t.id,
                    );
                } else {
                    let rel = relative(dir_of(&d.path), &t.path);
                    let (dest, to) = if r.chance(30) {
                        let a = &t.anchors[r.below(t.anchors.len())];
                        (format!("{rel}#{a}"), format!("{}#{a}", t.id))
                    } else {
                        (rel, t.id.clone())
                    };
                    b.plant(
                        "\nSee [the related document](",
                        &dest,
                        ") before filing.\n",
                        "doc-link",
                        &from,
                        &to,
                    );
                }
            }
        }
        let (text, p) = b.finish();
        planted.extend(p);
        g.files.insert(d.path.clone(), text);
    }

    // Registers and the glossary.
    g.files.insert(
        "docs/decisions.md".into(),
        decisions_register(&mut r, size.register_keys, size.register_lines),
    );
    g.files
        .insert("docs/policy-checks.md".into(), policy_checks(&mut r));
    g.files
        .insert("docs/procedure-checks.md".into(), procedure_checks(&mut r));
    g.files.insert(
        "definitions/glossary.md".into(),
        format!(
            "---\nid: def-glossary\ntype: definition\ntitle: Glossary\nlabel: Glossary\n---\n# Glossary\n\n{}\n\n## Definition\n<!-- plumb:anchor definition -->\n\n{}\n",
            r.paragraph(),
            r.paragraph()
        ),
    );

    // Policies.
    for (i, (id, path, title)) in policies.iter().enumerate() {
        let (text, p) = policy(&mut r, i, id, path, title, size.register_keys, &ledger.0);
        planted.extend(p);
        g.files.insert(path.clone(), text);
    }

    // Procedures cite `B` keys of their register in some steps.
    let procedures: Vec<GenDoc> = g
        .docs
        .iter()
        .filter(|d| d.kind == Kind::Procedure)
        .cloned()
        .collect();
    for (n, d) in procedures.iter().enumerate() {
        if !r.chance(25) {
            continue;
        }
        let text = g.files[&d.path].clone();
        let mut starts: Vec<usize> = text.match_indices("\n## ").map(|(i, _)| i).collect();
        starts.push(text.len());
        let k = r.below(d.sections.len());
        let mut b = Builder::new(&d.path);
        b.push(&text[..starts[k + 1]]);
        let from = format!("{}#{}", d.id, d.sections[k]);
        // Every tenth citing procedure cites a key the register lacks.
        let key = if n % 10 == 0 {
            PROCEDURE_CHECKS + 1 + r.below(20)
        } else {
            1 + r.below(PROCEDURE_CHECKS)
        };
        let (what, to) = if key > PROCEDURE_CHECKS {
            ("citation-undefined", format!("b-procedures:B{key}"))
        } else {
            ("citation", "register-procedure-checks".to_string())
        };
        b.plant(
            "\nRun check ",
            &format!("B{key}"),
            " before the step closes.\n",
            what,
            &from,
            &to,
        );
        b.push(&text[starts[k + 1]..]);
        let (text, p) = b.finish();
        planted.extend(p);
        g.files.insert(d.path.clone(), text);
    }

    g.schema = onboarding_schema(crate::EXAMPLE_SCHEMA);
    (g.lock, g.snapshot) = render_lock(&g.schema, &g.files);
    planted.sort_by(|a, b| (&a.path, a.line, a.column).cmp(&(&b.path, b.line, b.column)));
    Onboarding {
        generated: g,
        planted,
    }
}

/// One instruction file: frontmatter, a `layout` section of backticked paths and links, a
/// `workflow` section with distractors (see [`onboarding_sized`]).
fn instruction_file(
    r: &mut Rand,
    path: &str,
    id: &str,
    title: &str,
    hubs: &[Target],
) -> (String, Vec<Planted>) {
    let dir = dir_of(path);
    let mut b = Builder::new(path);
    b.push(&format!(
        "---\nid: {id}\ntype: instructions\ntitle: {title}\n---\n# {title}\n\n{}\n\n## Layout\n<!-- plumb:anchor layout -->\n\n",
        r.paragraph()
    ));
    let layout = format!("{id}#layout");
    let n = r.range(7, 10);
    // Every instruction file points to the decision register first.
    let mut chosen: Vec<&Target> = hubs
        .iter()
        .filter(|t| t.path == "docs/decisions.md")
        .collect();
    while chosen.len() < n {
        let t = &hubs[r.below(hubs.len())];
        if !chosen.iter().any(|c| c.path == t.path) {
            chosen.push(t);
        }
    }
    for (k, t) in chosen.iter().enumerate() {
        // Written relative to the file when it is in the file's directory tree, else from
        // the root; every fourth one from the root with a leading `/`; every fifth as a link.
        let written = if !dir.is_empty() && t.path.starts_with(&format!("{dir}/")) {
            t.path[dir.len() + 1..].to_string()
        } else if k % 4 == 3 {
            format!("/{}", t.path)
        } else {
            t.path.clone()
        };
        if k % 5 == 4 {
            // A fragment naming an anchor means that section; any other fragment the file.
            let (dest, to) = match t.anchors.first() {
                Some(a) if k % 2 == 0 => (format!("{written}#{a}"), format!("{}#{a}", t.id)),
                _ => (format!("{written}#overview"), t.id.clone()),
            };
            b.plant(
                "- Read [this document](",
                &dest,
                ") first.\n",
                "hub-link",
                &layout,
                &to,
            );
        } else {
            b.plant(
                "- `",
                &written,
                "` describes this area.\n",
                "hub-path",
                &layout,
                &t.id,
            );
        }
    }
    let workflow = format!("{id}#workflow");
    let some = &hubs[r.below(hubs.len())].path;
    b.push(&format!(
        "\n{}\n\n## Workflow\n<!-- plumb:anchor workflow -->\n\n",
        r.sentence()
    ));
    let neg = |b: &mut Builder, before: &str, text: &str, after: &str, why: &str| {
        b.plant(before, text, after, "path-negative", &workflow, why);
    };
    neg(
        &mut b,
        "Never edit files matching `",
        "rules/*.md",
        "` in bulk.\n",
        "glob",
    );
    neg(
        &mut b,
        "The check reports `",
        &format!("{some}:12"),
        "` on failure.\n",
        "line suffix",
    );
    let depth = dir.split('/').filter(|s| !s.is_empty()).count();
    let outside = format!("{}outside/notes.md", "../".repeat(depth + 1));
    neg(
        &mut b,
        "Old notes were in `",
        &outside,
        "` once.\n",
        "outside the root",
    );
    neg(
        &mut b,
        "Drafts go to `",
        "drafts/plan.md",
        "` first.\n",
        "no such corpus file",
    );
    neg(
        &mut b,
        "Everything under `",
        "docs/",
        "` is shared.\n",
        "trailing slash",
    );
    neg(
        &mut b,
        "Do not write `",
        "Docs/Decisions.md",
        "` with capitals.\n",
        "case mismatch",
    );
    neg(
        &mut b,
        "Windows tools print `",
        "docs\\decisions.md",
        "` instead.\n",
        "backslash",
    );
    neg(
        &mut b,
        "Write `",
        "see docs/decisions.md",
        "` in reviews.\n",
        "not a path",
    );
    neg(
        &mut b,
        "Mirror: [site](",
        "https://example.com/docs/decisions.md",
        ").\n",
        "URL",
    );
    let me = path.rsplit('/').next().unwrap_or(path);
    neg(&mut b, "This file is `", me, "` itself.\n", "self mention");
    b.push("\n```text\n");
    neg(&mut b, "", some, "\n", "fenced code block");
    b.push("```\n");
    b.finish()
}

/// `docs/decisions.md`: a table of keys `ADR-1` … `ADR-<keys>` in blocks of ten rows, each
/// block followed by one two-line rationale paragraph per row, padded to exactly `lines` lines.
/// Rows 12 and 40 cite another key (a citation inside the register).
fn decisions_register(r: &mut Rand, keys: usize, lines: usize) -> String {
    let mut s = format!(
        "---\nid: register-decisions\ntype: register\ntitle: Decision register\n---\n# Decision register\n\n{}\n",
        r.paragraph()
    );
    for (g, chunk) in (1..=keys).collect::<Vec<_>>().chunks(10).enumerate() {
        s.push_str(&format!(
            "\n## Block {}\n\n| Key | Decision | Status |\n|-----|----------|--------|\n",
            g + 1
        ));
        for &k in chunk {
            let decision = match k {
                12 => "Replaces ADR-9 for retention".to_string(),
                40 => "Extends ADR-12 to archives".to_string(),
                _ => format!("{} {} {}", capitalize(r.word()), r.word(), r.word()),
            };
            let status = ["accepted", "proposed", "superseded"][r.below(3)];
            s.push_str(&format!("| ADR-{k} | {decision} | {status} |\n"));
        }
        for _ in chunk {
            s.push_str(&format!("\n{}\n{}\n", r.sentence(), r.sentence()));
        }
    }
    // An `Archive` section of one paragraph, one sentence per line, up to `lines` lines.
    let n = s.lines().count();
    assert!(n + 4 <= lines, "{keys} keys need more than {lines} lines");
    s.push_str("\n## Archive\n\n");
    for _ in n + 3..lines {
        s.push_str(&r.sentence());
        s.push('\n');
    }
    s
}

/// `docs/policy-checks.md`: a top-level list of keys `B1` … `B40`.
fn policy_checks(r: &mut Rand) -> String {
    let mut s = format!(
        "---\nid: register-policy-checks\ntype: register\ntitle: Policy checks\n---\n# Policy checks\n\n{}\n\n## Checks\n\n",
        r.paragraph()
    );
    for k in 1..=POLICY_CHECKS {
        s.push_str(&format!(
            "- B{k} {} {} is confirmed\n",
            capitalize(r.word()),
            r.word()
        ));
    }
    s
}

/// `docs/procedure-checks.md`: a table of keys `B1` … `B30`.
fn procedure_checks(r: &mut Rand) -> String {
    let mut s = format!(
        "---\nid: register-procedure-checks\ntype: register\ntitle: Procedure checks\n---\n# Procedure checks\n\n{}\n\n## Checks\n\n| Key | Check |\n|-----|-------|\n",
        r.paragraph()
    );
    for k in 1..=PROCEDURE_CHECKS {
        s.push_str(&format!(
            "| B{k} | {} {} is recorded |\n",
            capitalize(r.word()),
            r.word()
        ));
    }
    s
}

/// One policy: a `scope` section citing `ADR` keys (some undefined) and naming a label, and a
/// `controls` section citing `B` keys of the policy register.
fn policy(
    r: &mut Rand,
    i: usize,
    id: &str,
    path: &str,
    title: &str,
    adr_keys: usize,
    ledger: &str,
) -> (String, Vec<Planted>) {
    let mut b = Builder::new(path);
    b.push(&format!(
        "---\nid: {id}\ntype: policy\ntitle: {title}\n---\n# {title}\n\n{}\n\n## Scope\n<!-- plumb:anchor scope -->\n\n{}\n",
        r.paragraph(),
        r.sentence()
    ));
    let scope = format!("{id}#scope");
    let n_keys = r.range(1, 3);
    let mut keys: Vec<usize> = Vec::new();
    while keys.len() < n_keys {
        let k = 1 + r.below(adr_keys);
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    for k in keys {
        b.plant(
            "This policy follows ",
            &format!("ADR-{k}"),
            " for every request.\n",
            "citation",
            &scope,
            "register-decisions",
        );
    }
    if i % 4 == 1 {
        let k = adr_keys + 1 + r.below(1000);
        b.plant(
            "The exception waits for ",
            &format!("ADR-{k}"),
            ", not yet decided.\n",
            "citation-undefined",
            &scope,
            &format!("adr:ADR-{k}"),
        );
    }
    if i == 0 {
        b.plant(
            "Draft ",
            "ADR-7a",
            " was withdrawn.\n",
            "citation-negative",
            &scope,
            "no token boundary after the key",
        );
    }
    match i % 5 {
        0 => b.plant(
            "Read the ",
            "Glossary",
            " before adding terms.\n",
            "name-genuine",
            &scope,
            "def-glossary",
        ),
        1 => b.plant(
            "",
            "Glossary",
            " notes in this policy are kept local.\n",
            "name-false",
            &scope,
            "def-glossary",
        ),
        2 => b.plant(
            "The ",
            "Ledger",
            " definition governs these totals.\n",
            "name-genuine",
            &scope,
            ledger,
        ),
        3 => b.plant(
            "",
            "Ledger",
            " totals are reconciled monthly.\n",
            "name-false",
            &scope,
            ledger,
        ),
        _ => {}
    }
    b.push(&format!(
        "\n## Controls\n<!-- plumb:anchor controls -->\n\n{}\n",
        r.sentence()
    ));
    let controls = format!("{id}#controls");
    let k = 1 + r.below(POLICY_CHECKS);
    b.plant(
        "Control ",
        &format!("B{k}"),
        " applies to this policy.\n",
        "citation",
        &controls,
        "register-policy-checks",
    );
    if i % 6 == 2 {
        let k = POLICY_CHECKS + 1 + r.below(20);
        b.plant(
            "Control ",
            &format!("B{k}"),
            " is planned.\n",
            "citation-undefined",
            &controls,
            &format!("b-policies:B{k}"),
        );
    }
    b.finish()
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

    /// T001: `--mentions` output is byte-identical for the same seed, leaves [`generate`]'s
    /// stream alone, validates clean under its schema, and names items in a share of sections.
    #[test]
    fn with_mentions_is_deterministic() {
        let a = with_mentions(1, 100);
        let b = with_mentions(1, 100);
        assert_eq!(a.files, b.files);
        assert_eq!(a.schema, b.schema);
        assert_eq!(a.lock, b.lock);
        assert_eq!(a.snapshot, b.snapshot);
        assert_ne!(with_mentions(2, 100).files, a.files);
        // The base corpus of the seed is untouched (its pinned fingerprint still holds).
        assert_eq!(fingerprint(&generate(1, 100)), GOLDEN);
        assert_eq!(a.files.len(), 100);
        let schema = plumb_core::schema::parse_schema(&a.schema).unwrap();
        assert!(schema.mentions.name_fields().eq(["code"]));
        assert_eq!(schema.mentions.terms.as_deref(), Some("uses-term"));
        let mut c = plumb_core::Corpus::new(schema);
        for (p, t) in &a.files {
            c.insert_file(plumb_core::model::RelPath::new(p).unwrap(), t);
        }
        let v = plumb_core::validate::validate(&c);
        assert!(v.result.findings.is_empty(), "{:?}", v.result.findings);
        for d in &a.docs {
            let code = d.code.as_deref().unwrap();
            assert!(
                a.files[&d.path].contains(&format!("\ncode: {code}\n")),
                "{}",
                d.id
            );
        }
        // Every kind of mention text occurs; about 30% of sections carry a paragraph.
        let all: String = a.files.values().map(String::as_str).collect();
        for needle in [
            "Coordinate with ",
            "The limit follows ",
            "Code ",
            "Each ",
            "Use `",
            "This depends on ",
        ] {
            assert!(all.contains(needle), "{needle}");
        }
        let base = generate(1, 100);
        let sections: usize = a.docs.iter().map(|d| d.sections.len()).sum();
        let with: usize = a
            .files
            .iter()
            .flat_map(|(p, t)| {
                t.split("\n## ")
                    .skip(1)
                    .zip(base.files[p].split("\n## ").skip(1))
            })
            .filter(|(new, old)| new != old)
            .count();
        assert!(
            with * 100 >= sections * 20 && with * 100 <= sections * 40,
            "{with} of {sections}"
        );
    }

    /// 006 T001: `--onboarding` output is byte-identical per seed, leaves [`generate`]'s stream
    /// alone, validates clean under its schema, and every planted occurrence is in the text at
    /// its line and column.
    #[test]
    fn onboarding_is_deterministic_and_planted() {
        let size = OnboardingSize {
            files: 200,
            register_keys: 120,
            register_lines: 700,
        };
        let a = onboarding_sized(3, size);
        let b = onboarding_sized(3, size);
        assert_eq!(a.generated.files, b.generated.files);
        assert_eq!(a.generated.schema, b.generated.schema);
        assert_eq!(a.generated.lock, b.generated.lock);
        assert_eq!(a.generated.snapshot, b.generated.snapshot);
        assert_eq!(a.planted, b.planted);
        assert_ne!(onboarding_sized(4, size).generated.files, a.generated.files);
        assert_eq!(fingerprint(&generate(1, 100)), GOLDEN);
        let g = &a.generated;
        assert_eq!(g.files.len(), 200);
        assert_eq!(g.files["docs/decisions.md"].lines().count(), 700);
        for k in [1, 120] {
            assert!(g.files["docs/decisions.md"].contains(&format!("\n| ADR-{k} | ")));
        }
        assert!(!g.files["docs/decisions.md"].contains("| ADR-121 | "));
        for (path, _, _) in INSTRUCTION_FILES {
            assert!(g.files[path].contains("\ntype: instructions\n"), "{path}");
        }
        let schema = plumb_core::schema::parse_schema(&g.schema).unwrap();
        let mut c = plumb_core::Corpus::new(schema);
        for (p, t) in &g.files {
            c.insert_file(plumb_core::model::RelPath::new(p).unwrap(), t);
        }
        let v = plumb_core::validate::validate(&c);
        assert!(v.result.findings.is_empty(), "{:?}", v.result.findings);
        for p in &a.planted {
            let line = g.files[&p.path].lines().nth(p.line as usize - 1).unwrap();
            let at: String = line.chars().skip(p.column as usize - 1).collect();
            assert!(at.starts_with(&p.text), "{p:?}: {line:?}");
        }
        let count = |w: &str| a.planted.iter().filter(|p| p.what == w).count();
        for w in [
            "hub-path",
            "hub-link",
            "doc-path",
            "doc-link",
            "path-negative",
            "name-genuine",
            "name-false",
            "citation",
            "citation-undefined",
            "citation-negative",
        ] {
            assert!(count(w) > 0, "{w}");
        }
    }

    /// 006 T001: the onboarding schema is the same for the 0.1.1 example (instruction files
    /// excluded, no `instructions` type) and the 006 example (which carries both), with exactly
    /// one `[doc_types.instructions]` table.
    #[test]
    fn onboarding_schema_before_and_after_t022() {
        let base = crate::EXAMPLE_SCHEMA.replace(INSTRUCTIONS_TYPE, "");
        let old = if base.contains(EXCLUDE_0_1_1) {
            base
        } else {
            base.replacen(EXCLUDE_006, EXCLUDE_0_1_1, 1)
        };
        let mut new = old.replace(EXCLUDE_0_1_1, EXCLUDE_006);
        let at = new.find("[ref_types.").unwrap();
        new.insert_str(at, INSTRUCTIONS_TYPE);
        assert_ne!(old, new);
        let (a, b) = (onboarding_schema(&old), onboarding_schema(&new));
        assert_eq!(a, b);
        assert_eq!(a.matches("[doc_types.instructions]\n").count(), 1);
        assert!(!a.contains("\"CLAUDE.md\""));
        let schema = plumb_core::schema::parse_schema(&a).unwrap();
        assert!(schema.doc_types.contains_key("instructions"));
        assert_eq!(onboarding_schema(crate::EXAMPLE_SCHEMA), a);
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
