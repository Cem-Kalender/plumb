//! US1 validation against fixture corpora (T034, SC-001, SC-014). Expected findings are
//! hand-written in each fixture's `expected-errors.json`; generated corpora carry a manifest.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::Corpus;
use plumb_core::lockfile::read_lock;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_core::validate::validate;
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Clone)]
struct Exp {
    rule: String,
    path: String,
    line: u32,
    value: String,
    suggestion: Option<String>,
}

fn got(corpus: &Corpus) -> Vec<Exp> {
    let v = validate(corpus);
    v.result
        .findings
        .iter()
        .map(|f| Exp {
            rule: f.rule.as_str().to_string(),
            path: f.path.to_string(),
            line: f.line,
            value: f.value.clone(),
            suggestion: f.suggestion.clone(),
        })
        .collect()
}

/// Multiset difference: what `a` has more often than `b` (duplicates count).
fn excess(a: &[Exp], b: &[Exp]) -> Vec<Exp> {
    let mut rest: Vec<Exp> = b.to_vec();
    let mut out = Vec::new();
    for x in a {
        match rest.iter().position(|y| y == x) {
            Some(i) => {
                rest.remove(i);
            }
            None => out.push(x.clone()),
        }
    }
    out
}

/// Exact comparison as multisets: same findings, same number of times.
fn assert_same(name: &str, mut want: Vec<Exp>, mut have: Vec<Exp>) {
    want.sort();
    have.sort();
    assert!(
        want == have,
        "{name}:\nmissing: {:#?}\nunexpected: {:#?}",
        excess(&want, &have),
        excess(&have, &want)
    );
}

fn check_fixture(name: &str) {
    let corpus = load_fixture(name);
    let text = std::fs::read_to_string(fixture_dir(name).join("expected-errors.json")).unwrap();
    let want: Vec<Exp> = serde_json::from_str(&text).unwrap();
    assert_same(name, want, got(&corpus));
}

/// Every US1 fixture: each directory under `tests/fixtures` with an `expected-errors.json`,
/// sorted. Derived from disk so a new fixture cannot be left out of a test.
fn us1_fixtures() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(fixture_dir(""))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("expected-errors.json").is_file())
        .map(|p| p.file_name().unwrap().to_str().unwrap().to_string())
        .collect();
    v.sort();
    assert!(v.len() >= 10, "{v:?}");
    v
}

#[test]
fn every_us1_fixture_matches_its_expectations() {
    for name in us1_fixtures() {
        check_fixture(&name);
    }
}

#[test]
fn validate_clean() {
    check_fixture("validate-clean");
    assert!(validate(&load_fixture("validate-clean")).complete);
}

#[test]
fn validate_broken() {
    check_fixture("validate-broken");
    // Malformed and unsupported frontmatter leave references unprocessed.
    assert!(!validate(&load_fixture("validate-broken")).complete);
}

#[test]
fn markers_in_code() {
    check_fixture("markers-in-code");
}

#[test]
fn heading_levels() {
    check_fixture("heading-levels");
}

#[test]
fn ordinary_links() {
    check_fixture("ordinary-links");
    // No markdown link ever becomes a reference (FR-008).
    let parsed = load_fixture("ordinary-links").parse();
    let doc = parsed
        .documents
        .iter()
        .find(|d| d.path.as_str() == "procedures/links.md")
        .unwrap();
    assert_eq!(doc.references().count(), 0);
}

#[test]
fn moved_files() {
    check_fixture("moved-files");
}

#[test]
fn constraints() {
    check_fixture("constraints");
}

#[test]
fn cycles() {
    check_fixture("cycles");
    let v = validate(&load_fixture("cycles"));
    let comps: Vec<(Vec<String>, bool)> = v
        .result
        .cycles
        .iter()
        .map(|c| (c.members.iter().map(|m| m.to_string()).collect(), c.allowed))
        .collect();
    assert_eq!(
        comps,
        [
            (
                vec!["rule-a".into(), "rule-a#x".into(), "rule-b".into()],
                false
            ),
            (
                vec!["rule-m1".into(), "rule-m2".into(), "rule-m3".into()],
                false
            ),
            (
                vec!["rule-p".into(), "rule-q".into(), "rule-r".into()],
                false
            ),
            (vec!["rule-s".into(), "rule-t".into()], true),
            (vec!["rule-u".into(), "rule-v".into()], false),
        ]
    );
    // The example of the first component, with the containment step marked.
    let ex: Vec<(String, String, &str)> = v.result.cycles[0]
        .example
        .iter()
        .map(|s| (s.from.to_string(), s.to.to_string(), s.kind))
        .collect();
    assert_eq!(
        ex,
        [
            ("rule-a".into(), "rule-a#x".into(), "contains"),
            ("rule-a#x".into(), "rule-b".into(), "ref"),
            ("rule-b".into(), "rule-a".into(), "ref"),
        ]
    );
}

/// The fix names the disallowed types of the whole component, even when the example cycle only
/// uses an allow_cycles type (review round 1, fix 2).
#[test]
fn cycle_fix_names_disallowed_types_of_the_component() {
    let v = validate(&load_fixture("cycles"));
    let f = v
        .result
        .findings
        .iter()
        .find(|f| f.path.as_str() == "rules/m1.md")
        .unwrap();
    assert_eq!(f.value, "rule-m1 -> rule-m2 -> rule-m1");
    assert!(f.fix.contains("`requires`"), "{}", f.fix);
    assert!(f.message.contains("`requires`"), "{}", f.message);
    assert!(!f.fix.contains("for  in"), "{}", f.fix);
    for f in &v.result.findings {
        assert!(!f.fix.contains("for  in"), "{}", f.fix);
    }
}

/// References of documents without a valid ID, and of headings without a valid anchor, are
/// still checked for type, syntax and resolution (review round 1, fix 1 and the gap).
#[test]
fn orphan_refs() {
    check_fixture("orphan-refs");
}

#[test]
fn deleted_target() {
    check_fixture("deleted-target");
    let v = validate(&load_fixture("deleted-target"));
    let f = v
        .result
        .findings
        .iter()
        .find(|f| f.value == "reg-old")
        .unwrap();
    assert!(f.message.contains("regulations/old.md"), "{}", f.message);
}

#[test]
fn every_finding_has_a_fix() {
    for name in us1_fixtures() {
        for f in validate(&load_fixture(&name)).result.findings {
            assert!(!f.fix.is_empty(), "{name}: {f:?}");
            assert!(!f.message.is_empty(), "{name}: {f:?}");
        }
    }
}

fn corpus_from(g: &plumb_fixtures::Generated) -> Corpus {
    let mut c = Corpus::new(parse_schema(&g.schema).unwrap());
    for (p, content) in &g.files {
        c.insert_file(RelPath::new(p).unwrap(), content);
    }
    let (lock, errors) = read_lock(&g.lock);
    assert!(errors.is_empty());
    c.lock = Some(lock);
    c
}

/// SC-001 / SC-014: generated corpora of 1,000 and 2,000 files, seeds 1–3: zero findings on
/// the clean version, exactly the manifest on the broken one.
#[test]
fn generated_corpora_match_manifests() {
    for seed in 1..=3 {
        for n in [1000, 2000] {
            let clean = corpus_from(&plumb_fixtures::generate(seed, n));
            let findings = got(&clean);
            assert!(
                findings.is_empty(),
                "seed {seed} n {n}: clean corpus has findings: {:#?}",
                &findings[..findings.len().min(10)]
            );
            let b = plumb_fixtures::broken(seed, n);
            let have = got(&corpus_from(&b.generated));
            let want: Vec<Exp> = b
                .manifest
                .iter()
                .map(|e| Exp {
                    rule: e.rule.clone(),
                    path: e.path.clone(),
                    line: e.line,
                    value: e.value.clone(),
                    suggestion: e.suggestion.clone(),
                })
                .collect();
            assert_same(&format!("seed {seed} n {n}"), want, have);
        }
    }
}

/// A file-level reference to the file's own section is accepted: contracts/findings.md defines
/// `ref.self` only for a section targeting itself, its file or an enclosing section, and the
/// edge cannot form a cycle (both the reference and the containment run file → section). This
/// test documents the current behavior; the spec does not yet say whether it should be a
/// finding.
#[test]
fn file_reference_to_own_section_is_accepted() {
    let schema = parse_schema(plumb_fixtures::EXAMPLE_SCHEMA).unwrap();
    let mut c = Corpus::new(schema);
    c.insert_file(
        RelPath::new("rules/own.md").unwrap(),
        "---\nid: rule-own\ntype: rule\ntitle: Own\nrefs:\n  requires:\n    - rule-own#s\n---\n# Own\n\n## S\n<!-- plumb:anchor s -->\n",
    );
    let v = validate(&c);
    assert!(v.result.findings.is_empty(), "{:#?}", v.result.findings);
    assert!(v.result.cycles.is_empty());
    let parsed = c.parse();
    let own = parsed
        .graph
        .node(&plumb_core::model::Address::parse("rule-own").unwrap())
        .unwrap();
    // Both edges run file → section: the reference and the containment.
    let mut edges: Vec<(String, &str)> = parsed
        .graph
        .outgoing(own)
        .iter()
        .map(|(t, k)| {
            let kind = match k {
                plumb_core::graph::EdgeKind::Contains => "contains",
                plumb_core::graph::EdgeKind::Ref { .. } => "ref",
            };
            (parsed.graph.address(*t).to_string(), kind)
        })
        .collect();
    edges.sort();
    assert_eq!(
        edges,
        [
            ("rule-own#s".to_string(), "contains"),
            ("rule-own#s".to_string(), "ref")
        ]
    );
}

/// One cyclic component: `n` rules in a ring, each `requires` the next five.
fn ring_corpus(n: usize) -> Corpus {
    let schema = std::fs::read_to_string(fixture_dir("cycles").join("plumb.toml")).unwrap();
    let mut c = Corpus::new(parse_schema(&schema).unwrap());
    for i in 0..n {
        let mut s = format!("---\nid: rule-r{i:06}\ntype: rule\ntitle: R\nrefs:\n  requires:\n");
        for k in 1..=5 {
            s.push_str(&format!("    - rule-r{:06}\n", (i + k) % n));
        }
        s.push_str("---\n# R\n");
        c.insert_file(RelPath::new(&format!("rules/r{i:06}.md")).unwrap(), &s);
    }
    c
}

fn best_of_3(n: usize) -> std::time::Duration {
    let corpus = ring_corpus(n);
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let v = validate(&corpus);
            let d = t.elapsed();
            assert_eq!(v.result.findings.len(), 1, "one cycle finding");
            assert_eq!(v.result.findings[0].related.len(), 5 * n);
            d
        })
        .min()
        .unwrap()
}

/// FR-018b (review round 2, fix 1): the cycle path is near-linear. Four times the corpus may
/// cost at most ~8× (linear is 4×, quadratic 16×); a ring of 5 `requires` per file puts every
/// reference in one component, which made the old `related` dedup quadratic.
#[test]
fn cycle_reporting_scales_linearly() {
    let small = best_of_3(1500);
    let large = best_of_3(6000);
    let ratio = large.as_secs_f64() / small.as_secs_f64();
    eprintln!("1500: {small:?}, 6000: {large:?}, ratio {ratio:.1}");
    assert!(
        ratio < 8.0,
        "1500: {small:?}, 6000: {large:?}, ratio {ratio:.1}"
    );
}

fn example_corpus(files: &[(&str, &str)]) -> Corpus {
    let mut c = Corpus::new(parse_schema(plumb_fixtures::EXAMPLE_SCHEMA).unwrap());
    for (p, s) in files {
        c.insert_file(RelPath::new(p).unwrap(), s);
    }
    c
}

fn rule(id: &str, body: &str) -> String {
    format!("---\nid: {id}\ntype: rule\ntitle: T\n---\n# T\n{body}")
}

/// Review round 2: a hint never suggests a value that is itself an error.
#[test]
fn hints_never_suggest_an_error() {
    let c = example_corpus(&[
        // Unknown target closest only to the source's own ID (would be ref.self).
        (
            "rules/abcd.md",
            &rule(
                "rule-abcd",
                "\n## S\n<!-- plumb:anchor s -->\n<!-- plumb:requires rule-abce -->\n",
            ),
        ),
        // Unknown target closest only to an ID declared twice (would be ambiguous).
        ("rules/dup1.md", &rule("rule-dup", "")),
        ("rules/dup2.md", &rule("rule-dup", "")),
        (
            "rules/user.md",
            &rule(
                "rule-user",
                "\n## A\n<!-- plumb:anchor step-1 -->\n<!-- plumb:requires rule-dupp -->\n\n## B\n<!-- plumb:anchor zz -->\n<!-- plumb:requires rule-user#step-2 -->\n",
            ),
        ),
        // id.format whose slug form is already declared by another file.
        ("rules/base.md", &rule("rule-base", "")),
        (
            "rules/base2.md",
            "---\nid: rule_base\ntype: rule\ntitle: T\n---\n# T\n",
        ),
    ]);
    let v = validate(&c);
    let find = |rule: &str, value: &str| {
        v.result
            .findings
            .iter()
            .find(|f| f.rule.as_str() == rule && f.value == value)
            .unwrap_or_else(|| panic!("{rule} {value}: {:#?}", v.result.findings))
    };
    assert_eq!(find("ref.unknown-target", "rule-abce").suggestion, None);
    assert_eq!(find("ref.unknown-target", "rule-dupp").suggestion, None);
    // Section `rule-user#zz` → `rule-user#step-2`: `step-1` is fine (another section)...
    assert_eq!(
        find("ref.unknown-anchor", "rule-user#step-2")
            .suggestion
            .as_deref(),
        Some("rule-user#step-1")
    );
    assert_eq!(find("id.format", "rule_base").suggestion, None);
}

/// ...but a section is never pointed at itself.
#[test]
fn unknown_anchor_hint_skips_the_source_section() {
    let c = example_corpus(&[(
        "rules/own.md",
        &rule(
            "rule-own",
            "\n## A\n<!-- plumb:anchor step-1 -->\n<!-- plumb:requires rule-own#step-2 -->\n",
        ),
    )]);
    let v = validate(&c);
    let f = &v.result.findings[0];
    assert_eq!(
        (f.rule.as_str(), f.suggestion.as_deref()),
        ("ref.unknown-anchor", None)
    );
}

/// Review round 2 nits: message grammar, rename-id only for addressable anchors, cycle
/// containment marking and an explained `related` list.
#[test]
fn finding_texts_are_accurate() {
    let v = validate(&load_fixture("validate-broken"));
    let by = |rule: &str| {
        v.result
            .findings
            .iter()
            .find(|f| f.rule.as_str() == rule)
            .unwrap()
    };
    let min = by("constraint.min");
    assert!(
        min.message
            .contains("needs at least 1 `requires` reference to a rule"),
        "{}",
        min.message
    );
    let rejected = by("anchor.format");
    assert_eq!(rejected.value, "Bad_Anchor");
    assert!(!rejected.fix.contains("rename-id"), "{}", rejected.fix);
    let cycle = by("cycle");
    assert!(
        cycle.value.contains("rule-cyc =contains=> rule-cyc#r1"),
        "{}",
        cycle.value
    );
    assert!(
        cycle
            .message
            .contains("related: the 2 reference(s) of this example cycle first, then 0 other"),
        "{}",
        cycle.message
    );
}
