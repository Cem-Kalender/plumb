//! `impact --changed` (T086, T088): the changed items are the file and those of its sections
//! whose fingerprint differs from the baseline lock (all of them for a new file); without a
//! baseline the CLI exits 4 and the post-edit adapter falls back to all sections. Expected
//! values are hand-written from the stale-basic graph (see its README); the baseline is the lock
//! of `stale-basic/base`.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::fixture_dir;
use plumb_core::Corpus;
use plumb_core::impact::{ChangedRequest, ImpactResult, impact_changed};
use plumb_core::lockfile::{self, read_lock};
use plumb_core::model::RelPath;
use plumb_core::output::Envelope;
use plumb_core::schema::parse_schema;

fn read_tree(dir: &Path, root: &Path, out: &mut BTreeMap<String, String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            read_tree(&p, root, out);
        } else {
            let rel: Vec<&str> = p
                .strip_prefix(root)
                .unwrap()
                .iter()
                .map(|c| c.to_str().unwrap())
                .collect();
            out.insert(rel.join("/"), std::fs::read_to_string(&p).unwrap());
        }
    }
}

fn files(overlay: Option<&str>) -> BTreeMap<String, String> {
    let root = fixture_dir("stale-basic");
    let mut f = BTreeMap::new();
    read_tree(&root.join("base"), &root.join("base"), &mut f);
    if let Some(o) = overlay {
        let d = root.join("changes").join(o).join("files");
        read_tree(&d, &d, &mut f);
    }
    f
}

fn corpus(f: &BTreeMap<String, String>) -> Corpus {
    let mut c = Corpus::new(parse_schema(&f["plumb.toml"]).unwrap());
    for (p, t) in f.iter().filter(|(p, _)| p.ends_with(".md")) {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    c
}

/// The overlay's corpus with the base lock committed.
fn locked(overlay: Option<&str>) -> Corpus {
    let lock = lockfile::render(&corpus(&files(None)));
    let mut c = corpus(&files(overlay));
    c.lock = Some(read_lock(&lock).0);
    c.lock_text = Some(lock);
    c
}

type Entry = (String, u32, Vec<String>);

fn entries(r: &ImpactResult) -> (Vec<String>, Vec<Entry>, Vec<Entry>) {
    let e = |list: &[plumb_core::impact::ImpactEntry]| {
        list.iter()
            .map(|e| {
                (
                    e.address.to_string(),
                    e.distance,
                    e.via
                        .iter()
                        .map(|l| format!("{}:{}", l.path, l.line))
                        .collect(),
                )
            })
            .collect()
    };
    (
        r.changed.iter().map(ToString::to_string).collect(),
        e(&r.direct),
        e(&r.transitive),
    )
}

fn run(c: &Corpus, target: &str, fallback: bool) -> plumb_core::impact::ImpactChanged {
    impact_changed(
        c,
        &ChangedRequest {
            target,
            soft: false,
            fallback,
        },
    )
}

fn s(v: &str) -> String {
    v.to_string()
}

/// #limits changed: the file and #limits are the changed items, not #scope.
#[test]
fn content_change_in_one_section() {
    let r = run(
        &locked(Some("content-change")),
        "rules/payment-terms.md",
        false,
    );
    assert!(!r.no_baseline);
    assert_eq!(r.result.changed_against, Some("committed"));
    assert_eq!(
        entries(&r.result),
        (
            vec![s("rule-payment-terms"), s("rule-payment-terms#limits")],
            vec![
                (
                    s("proc-approval#step-1"),
                    1,
                    vec![s("procedures/approval.md:10")]
                ),
                (s("proc-archive"), 1, vec![s("procedures/archive.md:7")]),
            ],
            vec![],
        )
    );
}

/// #scope changed: step-2 and proc-archive direct, rule-audit (→ step-2) transitive.
#[test]
fn scope_change_reaches_transitive_dependents() {
    let r = run(&locked(Some("scope-change")), "rule-payment-terms", false);
    assert_eq!(
        entries(&r.result),
        (
            vec![s("rule-payment-terms"), s("rule-payment-terms#scope")],
            vec![
                (
                    s("proc-approval#step-2"),
                    1,
                    vec![s("procedures/approval.md:16")]
                ),
                (s("proc-archive"), 1, vec![s("procedures/archive.md:7")]),
            ],
            vec![(s("rule-audit"), 2, vec![s("rules/audit.md:7")])],
        )
    );
}

/// A formatting-only edit changes no fingerprint: nothing changed, nothing affected.
#[test]
fn formatting_only_changes_nothing() {
    let r = run(
        &locked(Some("formatting-only")),
        "rules/payment-terms.md",
        false,
    );
    assert_eq!(entries(&r.result), (vec![], vec![], vec![]));
    assert!(r.result.refused.is_none());
}

/// A file that is not in the baseline is new: all of it counts as changed.
#[test]
fn new_file_counts_entirely() {
    let mut f = files(None);
    f.insert(
        s("rules/new.md"),
        s("---\nid: rule-new\ntype: rule\ntitle: New\n---\n# New\n\n## A\n<!-- plumb:anchor a -->\n\nText.\n"),
    );
    f.insert(
        s("procedures/uses-new.md"),
        s("---\nid: proc-uses-new\ntype: procedure\ntitle: U\nrefs:\n  requires:\n    - rule-new#a\n---\n# U\n"),
    );
    let lock = lockfile::render(&corpus(&files(None)));
    let mut c = corpus(&f);
    c.lock = Some(read_lock(&lock).0);
    let r = run(&c, "rules/new.md", false);
    assert_eq!(
        entries(&r.result),
        (
            vec![s("rule-new"), s("rule-new#a")],
            vec![(s("proc-uses-new"), 1, vec![s("procedures/uses-new.md:7")])],
            vec![],
        )
    );
}

/// No baseline: the CLI reports it (exit 4); the adapter falls back to all sections.
#[test]
fn no_baseline_and_fallback() {
    let c = corpus(&files(Some("content-change")));
    let r = run(&c, "rules/payment-terms.md", false);
    assert!(r.no_baseline);
    assert_eq!(entries(&r.result), (vec![], vec![], vec![]));
    let r = run(&c, "rules/payment-terms.md", true);
    assert!(!r.no_baseline);
    assert_eq!(r.result.changed_against, Some("none"));
    let (changed, direct, _) = entries(&r.result);
    assert_eq!(
        changed,
        [
            s("rule-payment-terms"),
            s("rule-payment-terms#limits"),
            s("rule-payment-terms#scope")
        ]
    );
    let names: Vec<&str> = direct.iter().map(|e| e.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "proc-approval#step-1",
            "proc-approval#step-2",
            "proc-archive"
        ]
    );
}

/// An explicit baseline wins over the committed lock.
#[test]
fn explicit_baseline() {
    let mut c = corpus(&files(Some("content-change")));
    let changed_lock = lockfile::render(&c);
    c.lock = Some(read_lock(&changed_lock).0);
    assert!(
        run(&c, "rules/payment-terms.md", false)
            .result
            .changed
            .is_empty()
    );
    c.baseline = Some(read_lock(&lockfile::render(&corpus(&files(None)))).0);
    let r = run(&c, "rules/payment-terms.md", false);
    assert_eq!(r.result.changed_against, Some("explicit"));
    assert_eq!(r.result.changed.len(), 2);
}

/// `--changed` takes a file (path or ID); a section address is refused, as is an unknown file.
#[test]
fn section_and_unknown_targets_are_refused() {
    let c = locked(Some("content-change"));
    let r = run(&c, "rule-payment-terms#limits", false);
    assert_eq!(
        r.result.refused.as_ref().map(|e| e.rule.as_str()),
        Some("ref.malformed")
    );
    let r = run(&c, "rules/nope.md", false);
    assert_eq!(
        r.result.refused.as_ref().map(|e| e.rule.as_str()),
        Some("ref.unknown-target")
    );
}

/// The validation findings of the edited file are part of the run (the post-edit adapter
/// shows them first).
#[test]
fn file_findings() {
    let mut f = files(None);
    let edited = f["rules/payment-terms.md"].replace(
        "<!-- plumb:anchor scope -->\n",
        "<!-- plumb:anchor scope -->\n<!-- plumb:requires rule-nope -->\n",
    );
    f.insert(s("rules/payment-terms.md"), edited);
    let lock = lockfile::render(&corpus(&files(None)));
    let mut c = corpus(&f);
    c.lock = Some(read_lock(&lock).0);
    let r = run(&c, "rules/payment-terms.md", false);
    let got: Vec<(String, String)> = r
        .file_findings
        .iter()
        .map(|f| (f.rule.as_str().to_string(), f.path.to_string()))
        .collect();
    assert_eq!(
        got,
        [(s("ref.unknown-target"), s("rules/payment-terms.md"))]
    );
    // A marker-only change: no fingerprint changed.
    assert!(r.result.changed.is_empty());
}

#[test]
fn golden_impact_changed() {
    let r = run(
        &locked(Some("scope-change")),
        "rules/payment-terms.md",
        false,
    );
    insta::assert_snapshot!(
        "impact_changed_scope",
        Envelope::new("impact", r.complete, &r.result, vec![]).to_json()
    );
}
