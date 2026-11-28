//! 004 US1 (T018, SC-005): layout properties of `view::build` (FR-015–FR-017, research R2–R4).
//! On every view fixture and on generated corpora: every coordinate and radius finite, no two
//! group circles overlapping and every member inside its circle, both checked with the rounded
//! values the page receives. Plus the degenerate inputs, a source scan of the layout for the
//! forbidden operations (FR-016), and a snapshot of the rounded invoicing layout that detects
//! any drift across platforms (the CI matrix runs it on every OS) or refactorings.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::Corpus;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_core::view::layout::separate;
use plumb_core::view::{
    LayoutDoc, LayoutInput, LayoutLink, ViewData, ViewInput, build, group_links, layout,
};

fn data(corpus: &Corpus) -> ViewData {
    build(corpus, &ViewInput { text: true }).data
}

fn dist(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt()
}

/// FR-017 on the rounded output; returns the number of documents checked.
fn assert_layout_ok(d: &ViewData, what: &str) -> usize {
    for g in &d.groups {
        assert!(
            g.x.is_finite() && g.y.is_finite() && g.r.is_finite() && g.r > 0.0,
            "{what}: group {} not finite",
            g.name
        );
    }
    for x in &d.docs {
        assert!(
            x.x.is_finite() && x.y.is_finite() && x.r.is_finite() && x.r > 0.0,
            "{what}: {} not finite",
            x.id
        );
    }
    for (i, a) in d.groups.iter().enumerate() {
        for b in &d.groups[i + 1..] {
            let gap = dist(a.x - b.x, a.y - b.y) - (a.r + b.r);
            assert!(
                gap >= 0.0,
                "{what}: groups {} and {} overlap by {}",
                a.name,
                b.name,
                -gap
            );
        }
    }
    for x in &d.docs {
        let g = &d.groups[x.group as usize];
        let over = dist(x.x - g.x, x.y - g.y) + x.r - g.r;
        assert!(
            over <= 0.0,
            "{what}: {} is outside {} by {over}",
            x.id,
            g.name
        );
    }
    d.docs.len()
}

#[test]
fn fixtures_satisfy_the_layout_invariants() {
    // `view-nist`: 24 files, 5 hidden by `[view] exclude` (US5).
    for (name, docs) in [("invoicing", 20), ("view-nist", 19), ("view-edge", 52)] {
        let d = data(&load_fixture(name));
        assert_eq!(assert_layout_ok(&d, name), docs, "{name}");
        assert!(d.groups.len() > 1, "{name}");
    }
}

/// US5: every grouping, exclusion and hidden-type variant of `view-edge` lays out within the
/// invariants (document counts from the fixture README "Variants").
#[test]
fn view_edge_variants_satisfy_the_layout_invariants() {
    for (name, docs) in [
        ("type", 52),
        ("family", 52),
        ("family-dir", 52),
        ("exclude-ne", 3),
        ("list-field", 49),
        ("hide-ref-types", 52),
    ] {
        let mut files = common::layered_files("view-edge", None);
        let variant = files[&format!("variants/{name}.toml")].clone();
        files.insert("plumb.toml".to_string(), variant);
        let d = data(&common::corpus_from_files(&files));
        assert_eq!(assert_layout_ok(&d, name), docs, "{name}");
    }
}

fn generated(seed: u64, files: usize) -> Corpus {
    let g = plumb_fixtures::generate(seed, files);
    let mut corpus = Corpus::new(parse_schema(&g.schema).unwrap());
    for (p, content) in &g.files {
        corpus.insert_file(RelPath::new(p).unwrap(), content);
    }
    corpus
}

#[test]
fn generated_corpora_satisfy_the_layout_invariants() {
    for seed in 1..=5 {
        let d = data(&generated(seed, 200));
        assert!(assert_layout_ok(&d, &format!("seed {seed}")) >= 190);
    }
}

#[test]
fn generated_2000_satisfies_the_layout_invariants() {
    let d = data(&generated(1, 2000));
    assert_eq!(assert_layout_ok(&d, "2000"), 2000);
}

/// One group only: one circle that holds every document.
#[test]
fn one_group() {
    let schema = std::fs::read_to_string(fixture_dir("view-edge").join("plumb.toml")).unwrap();
    let mut corpus = Corpus::new(parse_schema(&schema).unwrap());
    for i in 0..12 {
        let refs = if i > 0 {
            format!("refs:\n  see-also:\n    - note-n{}\n", i - 1)
        } else {
            String::new()
        };
        corpus.insert_file(
            RelPath::new(&format!("only/n{i:02}.md")).unwrap(),
            &format!("---\nid: note-n{i}\ntype: note\ntitle: N{i}\n{refs}---\n\nText.\n"),
        );
    }
    let d = data(&corpus);
    assert_eq!(d.groups.len(), 1);
    assert_eq!(assert_layout_ok(&d, "one group"), 12);
}

/// Groups whose centres coincide are separated by the guarantee (R2 step 4), and many
/// one-document groups without links (they push apart only by collision) end up apart.
#[test]
fn coincident_group_centres_are_separated() {
    let mut centres = vec![(0.0, 0.0); 5];
    let radii = [20.0, 5.0, 12.5, 30.0, 1.0];
    separate(&mut centres, &radii);
    for i in 0..5 {
        assert!(centres[i].0.is_finite() && centres[i].1.is_finite());
        for j in i + 1..5 {
            let d = dist(centres[i].0 - centres[j].0, centres[i].1 - centres[j].1);
            assert!(d >= radii[i] + radii[j], "{i} {j}: {d}");
        }
    }

    let docs: Vec<LayoutDoc> = (0..40)
        .map(|i| LayoutDoc {
            group: i,
            incoming: 0,
        })
        .collect();
    let l = layout(&LayoutInput {
        groups: 40,
        docs: docs.clone(),
        links: vec![],
        group_links: vec![],
    });
    for (i, a) in l.groups.iter().enumerate() {
        for b in &l.groups[i + 1..] {
            assert!(dist(a.x - b.x, a.y - b.y) >= a.r + b.r);
        }
    }
    for (i, d) in l.docs.iter().enumerate() {
        let g = l.groups[docs[i].group as usize];
        assert!(dist(d.x - g.x, d.y - g.y) + d.r <= g.r);
    }
}

/// The empty corpus and the empty input lay out nothing.
#[test]
fn empty_corpus() {
    let schema = std::fs::read_to_string(fixture_dir("view-edge").join("plumb.toml")).unwrap();
    let d = data(&Corpus::new(parse_schema(&schema).unwrap()));
    assert!(d.groups.is_empty() && d.docs.is_empty());
    let l = layout(&LayoutInput::default());
    assert!(l.groups.is_empty() && l.docs.is_empty());
    // Links between groups feed the group phase; they do not change the invariants.
    let docs = [
        LayoutDoc {
            group: 0,
            incoming: 0,
        },
        LayoutDoc {
            group: 1,
            incoming: 1,
        },
    ];
    let links = [LayoutLink {
        s: 0,
        t: 1,
        hard: true,
    }];
    let l = layout(&LayoutInput {
        groups: 2,
        docs: docs.to_vec(),
        links: links.to_vec(),
        group_links: group_links(&docs, &links),
    });
    assert_eq!(l.groups.len(), 2);
}

/// FR-016: the layout source uses no trigonometry, exponentials, logarithms, powers, fused
/// multiply-add, the library's length function, randomness or single precision. Comments are
/// skipped; every identifier is compared exactly.
#[test]
fn layout_source_uses_only_the_allowed_operations() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/view/layout.rs"),
    )
    .unwrap();
    let forbidden = [
        "sin", "cos", "tan", "atan", "atan2", "exp", "ln", "log", "log10", "log2", "powf", "powi",
        "mul_add", "hypot", "rand", "f32", "sin_cos", "exp_m1", "ln_1p", "cbrt",
    ];
    let mut found = Vec::new();
    for (n, line) in src.lines().enumerate() {
        let code = line.split("//").next().unwrap_or("");
        for word in code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            if forbidden.contains(&word) {
                found.push(format!("line {}: {word}", n + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "forbidden operations in layout.rs: {found:?}"
    );
    // The scan works: the same check finds the words in a line that has them.
    let probe = "let a = x.sin() + y.mul_add(2.0, 1.0) as f32;";
    let hits = probe
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| forbidden.contains(w))
        .count();
    assert_eq!(hits, 3);
}

/// The rounded invoicing layout, one line per group and document. Reviewed by hand once (groups
/// apart, documents around their group, checked in the rendered page); any change in a digit
/// is drift.
#[test]
fn invoicing_layout_snapshot() {
    let d = data(&load_fixture("invoicing"));
    let mut s = String::new();
    for g in &d.groups {
        s.push_str(&format!("group {} {} {} {}\n", g.name, g.x, g.y, g.r));
    }
    for x in &d.docs {
        s.push_str(&format!("doc {} {} {} {}\n", x.id, x.x, x.y, x.r));
    }
    insta::assert_snapshot!("invoicing_layout", s);
}
