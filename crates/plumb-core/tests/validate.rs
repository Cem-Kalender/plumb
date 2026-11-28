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

/// Every validate fixture: each directory under `tests/fixtures` (at any depth, e.g.
/// `terms/broken`) with an `expected-errors.json`, sorted. Derived from disk so a new fixture cannot be left out of a test.
fn us1_fixtures() -> Vec<String> {
    fn walk(dir: &std::path::Path, rel: &str, out: &mut Vec<String>) {
        if dir.join("expected-errors.json").is_file() {
            out.push(rel.to_string());
        }
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                let name = p.file_name().unwrap().to_str().unwrap();
                let rel = if rel.is_empty() {
                    name.to_string()
                } else {
                    format!("{rel}/{name}")
                };
                walk(&p, &rel, out);
            }
        }
    }
    let mut v = Vec::new();
    walk(&fixture_dir(""), "", &mut v);
    v.sort();
    assert!(
        v.len() >= 12 && v.contains(&"terms/broken".to_string()),
        "{v:?}"
    );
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

fn suggestion_of(c: &Corpus, rule: &str, value: &str) -> Option<String> {
    let v = validate(c);
    v.result
        .findings
        .iter()
        .find(|f| f.rule.as_str() == rule && f.value == value)
        .unwrap_or_else(|| panic!("{rule} {value}: {:#?}", v.result.findings))
        .suggestion
        .clone()
}

/// Review round 3, item A: the five repros of suggestions that were themselves errors.
#[test]
fn suggestion_repro_1_enclosing_section_is_self() {
    let c = example_corpus(&[(
        "rules/aaa.md",
        &rule(
            "rule-aaa",
            "\n## Parent\n<!-- plumb:anchor parent -->\n\n### Child\n<!-- plumb:anchor child -->\n<!-- plumb:requires rule-aaa#parnet -->\n",
        ),
    )]);
    // `rule-aaa#parent` encloses the source: ref.self.
    assert_eq!(
        suggestion_of(&c, "ref.unknown-anchor", "rule-aaa#parnet"),
        None
    );
}

#[test]
fn suggestion_repro_2_unknown_target_keeps_no_ambiguous_anchor() {
    let c = example_corpus(&[
        (
            "rules/bbb.md",
            &rule(
                "rule-bbb",
                "\n## X\n<!-- plumb:anchor x -->\n\n## X again\n<!-- plumb:anchor x -->\n",
            ),
        ),
        (
            "rules/user.md",
            &rule(
                "rule-user",
                "\n## U\n<!-- plumb:anchor u -->\n<!-- plumb:requires rule-bbx#x -->\n",
            ),
        ),
    ]);
    // `rule-bbb#x` is declared twice (ambiguous); the file itself is a valid target.
    assert_eq!(
        suggestion_of(&c, "ref.unknown-target", "rule-bbx#x").as_deref(),
        Some("rule-bbb")
    );
}

#[test]
fn suggestion_repro_3_rename_to_ambiguous_anchor() {
    let mut c = example_corpus(&[
        (
            "rules/new.md",
            &rule(
                "rule-new",
                "\n## M\n<!-- plumb:anchor moved -->\n\n## M2\n<!-- plumb:anchor moved -->\n",
            ),
        ),
        (
            "rules/user.md",
            &rule(
                "rule-user",
                "\n## U\n<!-- plumb:anchor u -->\n<!-- plumb:requires rule-old#moved -->\n",
            ),
        ),
    ]);
    let (lock, errors) = read_lock(
        "{\"plumb_lock\":1}\n{\"node\":\"rule-old\",\"path\":\"rules/old.md\",\"fp\":\"00000000000000000000000000000000\",\"src\":\"00000000000000000000000000000000\"}\n{\"node\":\"rule-old#moved\",\"path\":\"rules/old.md\",\"fp\":\"00000000000000000000000000000000\"}\n",
    );
    assert!(errors.is_empty(), "{errors:?}");
    c.lock = Some(lock);
    // The only holder of `moved` declares it twice: renaming to it would be ambiguous.
    assert_eq!(
        suggestion_of(&c, "ref.deleted-target", "rule-old#moved"),
        None
    );
}

#[test]
fn suggestion_repro_4_anchor_slug_collides() {
    let c = example_corpus(&[(
        "rules/ccc.md",
        &rule(
            "rule-ccc",
            "\n## A\n<!-- plumb:anchor bad-anchor -->\n\n## B\n<!-- plumb:anchor Bad_Anchor -->\n",
        ),
    )]);
    assert_eq!(suggestion_of(&c, "anchor.format", "Bad_Anchor"), None);
}

#[test]
fn suggestion_repro_5_field_already_present() {
    let c = example_corpus(&[(
        "rules/ddd.md",
        "---\nid: rule-ddd\ntype: rule\ntitle: T\ntittle: typo\n---\n# T\n",
    )]);
    assert_eq!(suggestion_of(&c, "field.unknown", "tittle"), None);
    // Without `title`, the same typo gets the hint.
    let c = example_corpus(&[(
        "rules/ddd.md",
        "---\nid: rule-ddd\ntype: rule\ntittle: typo\n---\n# T\n",
    )]);
    assert_eq!(
        suggestion_of(&c, "field.unknown", "tittle").as_deref(),
        Some("title")
    );
}

/// Review round 3 nits: no `rule-rule` from `rule-é`; the type hint must fit the ID prefix;
/// anchor.format says the markers' targets are still checked.
#[test]
fn suggestion_nits() {
    let c = example_corpus(&[
        (
            "rules/e.md",
            "---\nid: rule-é\ntype: rule\ntitle: T\n---\n# T\n",
        ),
        (
            "procedures/p.md",
            "---\nid: proc-x\ntype: rulle\ntitle: T\n---\n# T\n",
        ),
        (
            "rules/r.md",
            "---\nid: rule-x\ntype: rulle\ntitle: T\n---\n# T\n",
        ),
        (
            "rules/f.md",
            &rule(
                "rule-f",
                "\n## F\n<!-- plumb:anchor F_f -->\n<!-- plumb:requires rule-x -->\n",
            ),
        ),
    ]);
    assert_eq!(suggestion_of(&c, "id.format", "rule-é"), None);
    let v = validate(&c);
    let types: Vec<(&str, Option<&str>)> = v
        .result
        .findings
        .iter()
        .filter(|f| f.rule.as_str() == "type.unknown")
        .map(|f| (f.path.as_str(), f.suggestion.as_deref()))
        .collect();
    assert_eq!(
        types,
        [("procedures/p.md", None), ("rules/r.md", Some("rule"))]
    );
    let af = v
        .result
        .findings
        .iter()
        .find(|f| f.rule.as_str() == "anchor.format")
        .unwrap();
    assert!(!af.message.contains("are ignored"), "{}", af.message);
    assert!(af.message.contains("still checked"), "{}", af.message);
}

type Key = (String, String, u32, String);

fn key(f: &plumb_core::validate::finding::Finding) -> Key {
    (
        f.rule.as_str().to_string(),
        f.path.to_string(),
        f.line,
        f.value.clone(),
    )
}

/// Multiset difference `a − b`.
fn minus(a: &[Key], b: &[Key]) -> Vec<Key> {
    let mut rest = b.to_vec();
    a.iter()
        .filter(|k| match rest.iter().position(|r| r == *k) {
            Some(i) => {
                rest.remove(i);
                false
            }
            None => true,
        })
        .cloned()
        .collect()
}

fn is_slug_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'
}

/// Replace `old` as a whole token (not inside a longer ID; `old#…` counts when `with_anchor`).
fn replace_token(line: &str, old: &str, new: &str, with_anchor: bool) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(i) = rest.find(old) {
        let before = rest[..i].chars().last();
        let after = rest[i + old.len()..].chars().next();
        let bounded = before.is_none_or(|c| !is_slug_char(c) && c != '#')
            && after.is_none_or(|c| !is_slug_char(c) && (c != '#' || with_anchor));
        out.push_str(&rest[..i]);
        out.push_str(if bounded { new } else { old });
        rest = &rest[i + old.len()..];
    }
    out.push_str(rest);
    out
}

/// Apply `f`'s suggestion; returns the new corpus and the text written at the spot.
/// A plain suggestion replaces the value on the finding's line (or the nearest line above that
/// holds it: a frontmatter reference type sits above its targets). `plumb rename-id OLD NEW`
/// is simulated: the declaration (for id.format / anchor.format, on the finding's line) and
/// every reference to OLD in every file are rewritten.
fn apply(c: &Corpus, f: &plumb_core::validate::finding::Finding) -> (Corpus, String) {
    let s = f.suggestion.as_deref().unwrap();
    let mut out = c.clone();
    let edit_line = |c: &mut Corpus, path: &RelPath, line: u32, from: &str, to: &str| {
        let mut lines: Vec<String> = c.files()[path].split('\n').map(str::to_string).collect();
        let at = (0..line as usize)
            .rev()
            .find(|i| lines[*i].contains(from))
            .unwrap_or_else(|| panic!("`{from}` not found above {path}:{line}"));
        lines[at] = lines[at].replacen(from, to, 1);
        c.insert_file(path.clone(), &lines.join("\n"));
    };
    let Some(args) = s.strip_prefix("plumb rename-id ") else {
        edit_line(&mut out, &f.path, f.line, &f.value, s);
        return (out, s.to_string());
    };
    let (old, new) = args.split_once(' ').unwrap();
    match f.rule.as_str() {
        "id.format" => edit_line(&mut out, &f.path, f.line, &f.value, new),
        "anchor.format" => {
            let anchor = new.split_once('#').unwrap().1;
            edit_line(&mut out, &f.path, f.line, &f.value, anchor);
        }
        _ => {} // ref.deleted-target: the old address no longer exists
    }
    let id_rename = !old.contains('#');
    for (path, text) in out.files().clone() {
        let lines: Vec<String> = text
            .split('\n')
            .map(|l| replace_token(l, old, new, id_rename))
            .collect();
        out.insert_file(path, &lines.join("\n"));
    }
    (out, new.to_string())
}

/// New findings away from the spot that a repair may expose (research R14): a repaired type
/// exposes that type's field checks; a repaired ID or type makes the document subject to its
/// constraints and cycle detection and gives its unsourced references a source (so they can
/// now be self references or hit a `forbid`).
const CASCADES: [&str; 8] = [
    "field.missing",
    "field.invalid",
    "field.unknown",
    "constraint.min",
    "constraint.max",
    "constraint.forbid",
    "cycle",
    "ref.self",
];

/// The local rule (research R14), for every finding with a suggestion in `c`:
/// (a) after applying it, the finding (rule, path, line, value) is gone;
/// (b) no new finding is at the same spot — the same path and line (the same reference, key,
///     anchor marker or ID line), or the same file with the written text as value (a duplicate
///     key or anchor), or an id.duplicate of the written ID anywhere;
/// new findings elsewhere must be one of the documented [`CASCADES`]. Multisets throughout.
fn assert_local_rule(name: &str, c: &Corpus) -> usize {
    let before: Vec<Key> = validate(c).result.findings.iter().map(key).collect();
    let mut applied = 0;
    for f in validate(c)
        .result
        .findings
        .iter()
        .filter(|f| f.suggestion.is_some())
    {
        let (fixed, written) = apply(c, f);
        let after: Vec<Key> = validate(&fixed).result.findings.iter().map(key).collect();
        let k = key(f);
        let count = |v: &[Key]| v.iter().filter(|x| **x == k).count();
        assert!(
            count(&after) < count(&before),
            "{name}: applying {:?} does not remove {k:?}",
            f.suggestion
        );
        let new = minus(&after, &before);
        let at_spot = |g: &Key| {
            (g.1 == k.1 && g.2 == k.2) || (g.3 == written && (g.1 == k.1 || g.0 == "id.duplicate"))
        };
        let spot: Vec<&Key> = new.iter().filter(|g| at_spot(g)).collect();
        assert!(
            spot.is_empty(),
            "{name}: applying {:?} for {k:?} causes {spot:#?}",
            f.suggestion
        );
        let other: Vec<&Key> = new
            .iter()
            .filter(|g| !at_spot(g) && !CASCADES.contains(&g.0.as_str()))
            .collect();
        assert!(
            other.is_empty(),
            "{name}: applying {:?} for {k:?} causes undocumented {other:#?}",
            f.suggestion
        );
        applied += 1;
    }
    applied
}

#[test]
fn applied_suggestions_follow_the_local_rule() {
    let mut applied = 0;
    for name in us1_fixtures() {
        applied += assert_local_rule(&name, &load_fixture(&name));
    }
    for seed in 1..=3 {
        let b = plumb_fixtures::broken(seed, 1000);
        applied += assert_local_rule(&format!("broken seed {seed}"), &corpus_from(&b.generated));
    }
    for (name, c) in probe_corpora() {
        applied += assert_local_rule(name, &c);
    }
    eprintln!("{applied} suggestions applied");
    assert!(applied >= 30, "only {applied} suggestions applied");
}

/// A corpus on validate-broken's schema (it adds a `date` and an `enum` field).
fn broken_schema_corpus(files: &[(&str, &str)]) -> Corpus {
    let schema =
        std::fs::read_to_string(fixture_dir("validate-broken").join("plumb.toml")).unwrap();
    let mut c = Corpus::new(parse_schema(&schema).unwrap());
    for (p, s) in files {
        c.insert_file(RelPath::new(p).unwrap(), s);
    }
    c
}

const RULE_X: (&str, &str) = (
    "rules/x.md",
    "---\nid: rule-x\ntype: rule\ntitle: X\n---\n# X\n",
);

/// The reviewer's probe corpora (round 4), on validate-broken's schema.
fn probe_corpora() -> Vec<(&'static str, Corpus)> {
    vec![
        (
            "p1",
            broken_schema_corpus(&[
                RULE_X,
                (
                    "procedures/a.md",
                    "---\nid: proc-a\ntype: procedure\ntitle: A\nstatuss: published\nrefs:\n  requires:\n    - rule-x\n---\n# A\n",
                ),
                (
                    "rules/b.md",
                    "---\nid: rule-b\ntype: rule\ntitle: B\neffectiv: tomorrow\n---\n# B\n",
                ),
                (
                    "rules/c.md",
                    "---\nid: rule-c\ntype: rule\ntitl: [a, b]\n---\n# C\n",
                ),
                (
                    "rules/d.md",
                    "---\nid: rule-d\ntype: rule\ntitle: D\neffectiv: 2024-01-01\n---\n# D\n",
                ),
            ]),
        ),
        (
            "p3",
            broken_schema_corpus(&[
                RULE_X,
                (
                    "rules/px.md",
                    "---\nid: proc-x\ntype: rule\ntitle: X\n---\n# X\n",
                ),
                (
                    "rules/py.md",
                    "---\nid: proc-y\ntype: rule\ntitle: Y\n---\n# Y\n",
                ),
                (
                    "procedures/p.md",
                    "---\nid: proc-p\ntype: procedure\ntitle: P\nrefs:\n  requires:\n    - rule-x\n  see-also:\n    - proc-x\n---\n# P\n",
                ),
            ]),
        ),
        (
            "p7",
            broken_schema_corpus(&[
                RULE_X,
                (
                    "rules/y.md",
                    "---\nid: rule-y\ntype: rule\ntitle: Y\n---\n# Y\n",
                ),
                (
                    "rules/r.md",
                    "---\nid: rule-r\ntype: rule\ntitle: R\nrefs:\n  requires:\n    - rule-x\n  requirs:\n    - rule-y\n---\n# R\n\n## S\n<!-- plumb:anchor s -->\n<!-- plumb:requirs rule-y -->\n",
                ),
            ]),
        ),
        (
            "p8",
            broken_schema_corpus(&[
                RULE_X,
                (
                    "procedures/payment.md",
                    "---\nid: proc-payment\ntype: procedure\ntitle: P\nrefs:\n  requires:\n    - rule-x\n---\n# P\n",
                ),
                (
                    "regulations/g.md",
                    "---\nid: reg-g\ntype: regulation\ntitle: G\nrefs:\n  requires:\n    - proc-paymnt\n  see-also:\n    - proc-paymnt\n---\n# G\n",
                ),
            ]),
        ),
        (
            "p2-p5",
            broken_schema_corpus(&[
                RULE_X,
                ("rules/t.md", "---\nid: rule-t\ntype: rulle\n---\n# T\n"),
                (
                    "procedures/i.md",
                    "---\nid: proc_i\ntype: procedure\ntitle: I\n---\n# I\n",
                ),
            ]),
        ),
    ]
}

fn probe(name: &str) -> Corpus {
    probe_corpora()
        .into_iter()
        .find(|(n, _)| *n == name)
        .unwrap()
        .1
}

/// Probe p1 (review round 4, item 3): a suggested field must accept the value already written.
#[test]
fn probe_p1_suggested_field_must_accept_the_value() {
    let c = probe("p1");
    assert_eq!(suggestion_of(&c, "field.unknown", "statuss"), None);
    assert_eq!(suggestion_of(&c, "field.unknown", "effectiv"), None);
    assert_eq!(suggestion_of(&c, "field.unknown", "titl"), None);
    let v = validate(&c);
    let d = v
        .result
        .findings
        .iter()
        .find(|f| f.path.as_str() == "rules/d.md")
        .unwrap();
    assert_eq!(d.suggestion.as_deref(), Some("effective"));
}

/// Probe p3 (item 2, local rule c): an ID that other documents reference is changed with
/// `plumb rename-id`, not by hand; an unreferenced one by hand.
#[test]
fn probe_p3_referenced_id_is_renamed() {
    let c = probe("p3");
    assert_eq!(
        suggestion_of(&c, "id.format", "proc-x").as_deref(),
        Some("plumb rename-id proc-x rule-proc-x")
    );
    assert_eq!(
        suggestion_of(&c, "id.format", "proc-y").as_deref(),
        Some("rule-proc-y")
    );
}

/// Probe p7 (item 1): a reference type already used as a key of the same `refs` map would be
/// a duplicate key; in a marker it is fine.
#[test]
fn probe_p7_ref_type_already_a_refs_key() {
    let c = probe("p7");
    let v = validate(&c);
    let got: Vec<(u32, Option<&str>)> = v
        .result
        .findings
        .iter()
        .filter(|f| f.rule.as_str() == "ref.unknown-type")
        .map(|f| (f.line, f.suggestion.as_deref()))
        .collect();
    assert_eq!(
        got,
        [(9, None), (15, Some("requires"))],
        "{:#?}",
        v.result.findings
    );
}

/// Probe p8 (item 3): a suggested target must not violate a `forbid` constraint for this
/// reference (regulations never depend on procedures).
#[test]
fn probe_p8_target_must_not_be_forbidden() {
    let c = probe("p8");
    let v = validate(&c);
    let got: Vec<(u32, Option<&str>)> = v
        .result
        .findings
        .iter()
        .filter(|f| f.rule.as_str() == "ref.unknown-target")
        .map(|f| (f.line, f.suggestion.as_deref()))
        .collect();
    // `requires` is hard (forbidden); `see-also` is soft (allowed).
    assert_eq!(
        got,
        [(7, None), (9, Some("proc-payment"))],
        "{:#?}",
        v.result.findings
    );
}

/// Probes p2 and p5: documented cascades (research R14). Repairing a type exposes the field
/// checks of that type; repairing an ID makes the document subject to its constraints. Both
/// hints stay; the new findings are elsewhere (line 1), not at the repaired spot.
#[test]
fn probes_p2_p5_documented_cascades() {
    let c = probe("p2-p5");
    assert_eq!(
        suggestion_of(&c, "type.unknown", "rulle").as_deref(),
        Some("rule")
    );
    assert_eq!(
        suggestion_of(&c, "id.format", "proc_i").as_deref(),
        Some("proc-i")
    );
    let before = validate(&c).result.findings;
    assert!(!before.iter().any(|f| f.rule.as_str() == "field.missing"));
    assert!(!before.iter().any(|f| f.rule.as_str() == "constraint.min"));
    for (path, from, to, cascade) in [
        ("rules/t.md", "type: rulle", "type: rule", "field.missing"),
        (
            "procedures/i.md",
            "id: proc_i",
            "id: proc-i",
            "constraint.min",
        ),
    ] {
        let mut c2 = c.clone();
        c2.insert_file(
            RelPath::new(path).unwrap(),
            &c.files()[&RelPath::new(path).unwrap()].replace(from, to),
        );
        let after = validate(&c2).result.findings;
        let new: Vec<_> = after
            .iter()
            .filter(|f| f.path.as_str() == path)
            .map(|f| (f.rule.as_str(), f.line))
            .collect();
        assert_eq!(new, [(cascade, 1)], "{path}");
    }
}

/// US7 (FR-036, Story 7 scenarios 1–3): one `term.duplicate` per term declared in more than one
/// file, at its first declaration in (path, line) order; `related` lists every other
/// declaration (also a second one in the same file). Case and whitespace variants are the same
/// term; hyphens, plurals and `ß`/`SS` are not; prose mentions are never declarations; no hint.
#[test]
fn term_duplicates_list_all_locations() {
    check_fixture("terms/broken");
    let v = validate(&load_fixture("terms/broken"));
    type Located<'a> = (&'a str, u32, Vec<(&'a str, u32)>);
    let got: Vec<Located> = v
        .result
        .findings
        .iter()
        .map(|f| {
            assert_eq!(f.rule.as_str(), "term.duplicate");
            assert_eq!(f.suggestion, None);
            (
                f.path.as_str(),
                f.line,
                f.related
                    .iter()
                    .map(|l| (l.path.as_str(), l.line))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "definitions/due-a.md",
                6,
                vec![("definitions/due-a.md", 7), ("definitions/due-b.md", 6)]
            ),
            (
                "definitions/echeance-1.md",
                6,
                vec![("definitions/echeance-2.md", 6)]
            ),
            (
                "definitions/payment-tab.md",
                6,
                vec![
                    ("definitions/payment-term-copy.md", 6),
                    ("definitions/payment-term.md", 6)
                ]
            ),
        ]
    );
    let messages: Vec<&str> = v
        .result
        .findings
        .iter()
        .map(|f| f.message.as_str())
        .collect();
    assert!(
        messages[0].contains("`due date`") && messages[0].contains("3 times in 2 files"),
        "{}",
        messages[0]
    );
    assert!(messages[2].contains("`payment term`"), "{}", messages[2]);
}

/// FR-036: the same term twice in one file is not a duplicate across files.
#[test]
fn term_declared_twice_in_one_file_is_not_a_finding() {
    check_fixture("terms/clean");
}

/// 003 T006: mention markers. Inline ones in a paragraph, heading, list item and table row and
/// a marker-block mention line without an anchor marker are valid; the broken positions are the
/// hand-written findings of `expected-errors.json`. Mention markers are recorded with their
/// block or section and create no edge.
#[test]
fn mention_markers() {
    use plumb_core::parse::markdown::MentionScope;

    check_fixture("mentions-markers");
    let corpus = load_fixture("mentions-markers");
    let parsed = corpus.parse();
    let doc = |p: &str| {
        parsed
            .documents
            .iter()
            .find(|d| d.path.as_str() == p)
            .unwrap()
    };
    let alpha = doc("rules/alpha.md");
    let src = &corpus.files()[&RelPath::new("rules/alpha.md").unwrap()];
    // Inline markers, each in the block it is written in.
    let inline: Vec<(&str, u32, &str)> = alpha
        .text_blocks
        .iter()
        .flat_map(|b| {
            b.inline_markers
                .iter()
                .map(move |m| (m.target.as_str(), m.line, b.text.as_str()))
        })
        .collect();
    assert_eq!(
        inline,
        [
            (
                "rule-beta",
                9,
                "Alpha follows rule-beta\u{0} in every case."
            ),
            ("rule-beta#scope", 11, "Terms rule-beta#scope \u{0}"),
            (
                "rule-beta#limits",
                15,
                "See rule-beta#limits \u{0} for limits."
            ),
            ("rule-beta", 20, "rule-beta \u{0}\u{0}applies\u{0}"),
        ]
    );
    for b in &alpha.text_blocks {
        for m in &b.inline_markers {
            assert_eq!(m.scope, MentionScope::Block);
            assert_eq!(
                &src[m.range.clone()],
                format!("<!-- plumb:mention {} -->", m.target)
            );
        }
    }
    // The marker-block line under `## Background` (no anchor): scope is that heading's section
    // text, which runs to the end of the file.
    assert_eq!(alpha.mention_markers.len(), 1);
    let m = &alpha.mention_markers[0];
    assert_eq!((m.target.as_str(), m.line), ("rule-beta", 23));
    assert_eq!(&src[m.range.clone()], "<!-- plumb:mention rule-beta -->");
    let MentionScope::Section { range, .. } = &m.scope else {
        panic!("{:?}", m.scope)
    };
    assert_eq!(
        &src[range.clone()],
        "## Background\n<!-- plumb:mention rule-beta -->\n\nThe background is rule-beta.\n"
    );
    // Misplaced, level-1 and malformed mention markers are not recorded.
    let gamma = doc("rules/gamma.md");
    assert!(gamma.mention_markers.is_empty());
    assert!(
        gamma
            .text_blocks
            .iter()
            .all(|b| b.inline_markers.is_empty())
    );
    // Mention markers are not references and create no edge: the edges are the reference
    // markers of `rule-alpha#terms`, `rule-delta#outer` and `rule-delta#sibling` and the
    // frontmatter reference of `rule-epsilon` (T020's extension).
    assert_eq!(alpha.references().count(), 1);
    let export = plumb_core::export::export(&corpus);
    let edges: Vec<(String, String, String, String, u32)> = export
        .result
        .edges
        .iter()
        .map(|e| {
            (
                e.from.to_string(),
                e.to.to_string(),
                e.ref_type.clone(),
                e.path.to_string(),
                e.line,
            )
        })
        .collect();
    let e = |from: &str, to: &str, t: &str, path: &str, line| {
        (
            from.to_string(),
            to.to_string(),
            t.to_string(),
            path.to_string(),
            line,
        )
    };
    assert_eq!(
        edges,
        [
            e(
                "rule-alpha#terms",
                "rule-beta#limits",
                "requires",
                "rules/alpha.md",
                13
            ),
            e(
                "rule-delta#outer",
                "rule-beta#scope",
                "see-also",
                "rules/delta.md",
                11
            ),
            e(
                "rule-delta#sibling",
                "rule-epsilon#one",
                "requires",
                "rules/delta.md",
                22
            ),
            e(
                "rule-epsilon",
                "rule-gamma",
                "see-also",
                "rules/epsilon.md",
                7
            ),
        ]
    );
}

/// 003 (lead review): the fix hints of mention markers name the mention marker's own forms
/// (contracts/syntax.md "Mention marker grammar"), not a reference marker's; the hints of other
/// markers stay as they were.
#[test]
fn mention_marker_fix_hints() {
    let corpus = load_fixture("mentions-markers");
    let findings = plumb_core::validate::validate(&corpus).result.findings;
    let fix = |line: u32, value: &str| {
        findings
            .iter()
            .find(|f| f.path.as_str() == "rules/gamma.md" && f.line == line && f.value == value)
            .unwrap_or_else(|| panic!("no finding at {line} {value}"))
            .fix
            .clone()
    };
    const FORMS: &str = "inline in the paragraph, heading, list item or table row that names the item (mentions in that block), or alone on a line of the marker block directly under a level-2 to level-6 heading (mentions in that section)";
    let placed = format!("write the mention marker {FORMS}");
    assert_eq!(fix(8, "<!-- plumb:mention rule-beta -->"), placed);
    assert_eq!(fix(12, "<!-- plumb:mention rule-beta -->"), placed);
    let malformed = format!(
        "write the mention marker as `<!-- plumb:mention <id>[#<anchor>] -->` on one line, {FORMS}"
    );
    assert_eq!(fix(16, "<!-- plumb:mention -->"), malformed);
    assert_eq!(fix(18, "<!-- plumb:mention rule-beta#bad#x -->"), malformed);
    // A reference marker keeps its hint.
    assert_eq!(
        fix(18, "<!-- plumb:requires rule-beta -->"),
        "move the marker directly under the heading of the section it belongs to"
    );
}
