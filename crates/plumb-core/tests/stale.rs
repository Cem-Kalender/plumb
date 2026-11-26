//! Staleness and lock against fixture corpora (T063, Story 3 scenarios 1–11). Expectations are
//! hand-written in each fixture's `expected.json`; baselines are derived by locking a base
//! corpus, so no fingerprint is written by hand.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::fixture_dir;
use plumb_core::Corpus;
use plumb_core::lockfile::{self, read_lock};
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_core::stale::{StaleEntry, stale};
use serde::Deserialize;

type Files = BTreeMap<String, String>;

fn read_tree(dir: &Path, root: &Path, out: &mut Files) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            read_tree(&p, root, out);
        } else {
            let rel = p.strip_prefix(root).unwrap();
            let rel: Vec<&str> = rel.iter().map(|c| c.to_str().unwrap()).collect();
            out.insert(rel.join("/"), std::fs::read_to_string(&p).unwrap());
        }
    }
}

fn tree(dir: &Path) -> Files {
    let mut out = Files::new();
    read_tree(dir, dir, &mut out);
    out
}

/// `base` with the overlay in `change` applied: `files/` replaces or adds, `delete` removes.
fn overlay(base: &Files, change: &Path) -> Files {
    let mut files = base.clone();
    if change.join("files").is_dir() {
        files.extend(tree(&change.join("files")));
    }
    if let Ok(list) = std::fs::read_to_string(change.join("delete")) {
        for p in list.lines().filter(|l| !l.is_empty()) {
            assert!(
                files.remove(p).is_some(),
                "{change:?}: nothing to delete at {p}"
            );
        }
    }
    files
}

/// A corpus from a file map: `plumb.toml` is the schema, every `.md` file is a corpus file.
fn corpus(files: &Files) -> Corpus {
    let mut c = Corpus::new(parse_schema(&files["plumb.toml"]).unwrap());
    for (p, text) in files.iter().filter(|(p, _)| p.ends_with(".md")) {
        c.insert_file(RelPath::new(p).unwrap(), text);
    }
    c
}

/// The lock text of `files` (rendered directly, without the refusal rule) committed into `c`.
fn commit_lock(c: &mut Corpus, lock_text: &str) {
    let (lock, errors) = read_lock(lock_text);
    assert!(errors.is_empty(), "{errors:?}");
    c.lock = Some(lock);
    c.lock_text = Some(lock_text.to_string());
}

#[derive(Debug, Deserialize, PartialEq, Eq, Clone)]
struct ExpEntry {
    dependent: String,
    dependency: String,
    status: String,
    deleted: bool,
}

fn entries(list: &[StaleEntry]) -> Vec<ExpEntry> {
    list.iter()
        .map(|e| {
            let deleted = e.current_fp == "deleted";
            assert_ne!(e.baseline_fp, e.current_fp, "{e:?}");
            assert_eq!(e.baseline_fp.len(), 32, "{e:?}");
            ExpEntry {
                dependent: e.dependent.to_string(),
                dependency: e.dependency.to_string(),
                status: e.status.as_str().to_string(),
                deleted,
            }
        })
        .collect()
}

#[derive(Debug, Deserialize)]
struct StaleExp {
    exit: i32,
    entries: Vec<ExpEntry>,
}

/// Exit code of `stale` per contracts/cli.md: 1 with unresolved entries, otherwise 0.
fn stale_exit(entries: &[ExpEntry]) -> i32 {
    i32::from(entries.iter().any(|e| e.status == "unresolved"))
}

/// Scenarios 1, 2, 3, 5 and FR-021 (direct only, deleted dependencies).
#[test]
fn stale_basic_overlays() {
    let root = fixture_dir("stale-basic");
    let base = tree(&root.join("base"));
    let base_corpus = corpus(&base);
    assert!(
        plumb_core::validate::validate(&base_corpus)
            .result
            .findings
            .is_empty()
    );
    let base_lock = lockfile::render(&base_corpus);
    let mut names: Vec<String> = std::fs::read_dir(root.join("changes"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 6, "{names:?}");
    for name in names {
        let change = root.join("changes").join(&name);
        let exp: StaleExp =
            serde_json::from_str(&std::fs::read_to_string(change.join("expected.json")).unwrap())
                .unwrap();
        let mut c = corpus(&overlay(&base, &change));
        commit_lock(&mut c, &base_lock);
        let s = stale(&c);
        assert!(!s.no_baseline && s.complete, "{name}");
        assert_eq!(s.result.baseline, Some("committed"), "{name}");
        let got = entries(&s.result.entries);
        assert_eq!(got, exp.entries, "{name}");
        assert_eq!(stale_exit(&got), exp.exit, "{name}");
        let unresolved = got.iter().filter(|e| e.status == "unresolved").count();
        assert_eq!(s.result.counts.unresolved, unresolved, "{name}");
        assert_eq!(s.result.counts.updated, got.len() - unresolved, "{name}");
        assert_eq!(s.result.counts.acknowledged, 0, "{name}");
    }
}

/// Scenario 6: no lock and no `--baseline` is "no baseline", not "nothing stale".
#[test]
fn no_baseline_is_distinct() {
    let c = corpus(&tree(&fixture_dir("stale-basic").join("base")));
    let s = stale(&c);
    assert!(s.no_baseline);
    assert_eq!(s.result.baseline, None);
    assert!(s.result.entries.is_empty());
}

/// An explicit baseline wins over the committed lock (FR-021) and is reported as such.
#[test]
fn explicit_baseline_wins() {
    let root = fixture_dir("stale-basic");
    let base = tree(&root.join("base"));
    let changed = overlay(&base, &root.join("changes/content-change"));
    let mut c = corpus(&changed);
    // Committed lock = the changed corpus's own lock (hides the change) ...
    commit_lock(&mut c, &lockfile::render(&corpus(&changed)));
    assert!(stale(&c).result.entries.is_empty());
    // ... explicit baseline = the base lock (reveals it).
    c.baseline = Some(read_lock(&lockfile::render(&corpus(&base))).0);
    let s = stale(&c);
    assert_eq!(s.result.baseline, Some("explicit"));
    assert_eq!(s.result.entries.len(), 2);
}

#[derive(Debug, Deserialize)]
struct CiExp {
    against_target_branch_lock: StaleExp,
    against_pr_lock: StaleExp,
    check_with_target_branch_lock: String,
    check_with_pr_lock: String,
}

/// Scenarios 7 and 8 (FR-025b).
#[test]
fn stale_ci() {
    let root = fixture_dir("stale-ci");
    let exp: CiExp =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected.json")).unwrap())
            .unwrap();
    let base_lock = lockfile::render(&corpus(&tree(&root.join("base"))));
    let pr = tree(&root.join("pr"));
    let pr_lock = lockfile::render(&corpus(&pr));
    assert_ne!(base_lock, pr_lock);

    // CI: the PR commits its own lock; staleness is computed against the target branch's.
    let mut c = corpus(&pr);
    commit_lock(&mut c, &pr_lock);
    c.baseline = Some(read_lock(&base_lock).0);
    let got = entries(&stale(&c).result.entries);
    assert_eq!(got, exp.against_target_branch_lock.entries);
    assert_eq!(stale_exit(&got), exp.against_target_branch_lock.exit);

    c.baseline = None;
    let got = entries(&stale(&c).result.entries);
    assert_eq!(got, exp.against_pr_lock.entries);
    assert_eq!(stale_exit(&got), exp.against_pr_lock.exit);
    assert_eq!(
        lockfile::check(&c).result.check,
        Some(exp.check_with_pr_lock.as_str())
    );

    let mut c = corpus(&pr);
    commit_lock(&mut c, &base_lock);
    assert_eq!(
        lockfile::check(&c).result.check,
        Some(exp.check_with_target_branch_lock.as_str())
    );
}

/// Scenario 4: unresolved stale dependents refuse the lock and are listed.
#[test]
fn lock_refused_while_unresolved() {
    let root = fixture_dir("stale-basic");
    let base = tree(&root.join("base"));
    let mut c = corpus(&overlay(&base, &root.join("changes/content-change")));
    commit_lock(&mut c, &lockfile::render(&corpus(&base)));
    let run = lockfile::lock(&c);
    assert!(!run.result.written);
    assert!(run.text.is_none());
    let got = entries(&run.result.refused_by.unresolved);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got.iter().all(|e| e.status == "unresolved"));
    assert!(run.result.refused_by.findings.is_empty());

    // Updating both dependents resolves it (scenario 5): the lock is written.
    let mut c = corpus(&overlay(&base, &root.join("changes/dependent-updated")));
    commit_lock(&mut c, &lockfile::render(&corpus(&base)));
    let run = lockfile::lock(&c);
    assert!(run.result.written, "{:?}", run.result);
    assert_eq!(run.text.as_deref(), Some(lockfile::render(&c).as_str()));
}

#[derive(Debug, Deserialize)]
struct LockExp {
    exit: i32,
    written: bool,
    nodes: Option<Vec<(String, String)>>,
    refused_findings: Vec<(String, String, u32)>,
    untouched_findings: Vec<(String, String, u32)>,
    unresolved: Vec<ExpEntry>,
    #[serde(default)]
    same_bytes_as_base_lock: bool,
}

fn findings(list: &[plumb_core::validate::finding::Finding]) -> Vec<(String, String, u32)> {
    list.iter()
        .map(|f| (f.rule.as_str().to_string(), f.path.to_string(), f.line))
        .collect()
}

fn check_lock(name: &str, c: &Corpus, exp: &LockExp, base_lock: &str) {
    let run = lockfile::lock(c);
    let r = &run.result;
    assert_eq!(r.written, exp.written, "{name}: {r:?}");
    assert_eq!(i32::from(!r.written), exp.exit, "{name}");
    assert_eq!(
        findings(&r.refused_by.findings),
        exp.refused_findings,
        "{name}"
    );
    assert_eq!(findings(&r.untouched), exp.untouched_findings, "{name}");
    assert_eq!(r.untouched_findings, exp.untouched_findings.len(), "{name}");
    assert_eq!(entries(&r.refused_by.unresolved), exp.unresolved, "{name}");
    match &run.text {
        Some(text) => {
            let (lock, errors) = read_lock(text);
            assert!(errors.is_empty(), "{name}: {errors:?}");
            let nodes: Vec<(String, String)> = lock
                .nodes
                .iter()
                .map(|(a, n)| (a.to_string(), n.path.to_string()))
                .collect();
            assert_eq!(Some(&nodes), exp.nodes.as_ref(), "{name}");
            if exp.same_bytes_as_base_lock {
                assert_eq!(text, base_lock, "{name}");
            }
        }
        None => assert!(!exp.written, "{name}"),
    }
}

/// FR-024, FR-025d and scenarios 10 and 11 (T061).
#[test]
fn lock_lifecycle() {
    let root = fixture_dir("lock-lifecycle");
    let base = tree(&root.join("base"));
    let base_lock = lockfile::render(&corpus(&base));
    let mut names: Vec<String> = std::fs::read_dir(root.join("changes"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 9, "{names:?}");
    for name in names {
        let change = root.join("changes").join(&name);
        let exp: LockExp =
            serde_json::from_str(&std::fs::read_to_string(change.join("expected.json")).unwrap())
                .unwrap();
        let mut c = corpus(&overlay(&base, &change));
        commit_lock(&mut c, &base_lock);
        check_lock(&name, &c, &exp, &base_lock);
    }
}

/// Scenario 10, second half: validation still reports the untouched finding and fails.
#[test]
fn untouched_finding_still_fails_validation() {
    let c = corpus(&tree(&fixture_dir("lock-lifecycle").join("base")));
    let v = plumb_core::validate::validate(&c);
    assert_eq!(
        findings(&v.result.findings),
        [(
            "field.unknown".to_string(),
            "rules/legacy.md".to_string(),
            5
        )]
    );
}

/// FR-024 line endings: a CRLF + BOM copy (derived here, never committed) is untouched against
/// the lock written from the LF version, and `lock` writes the same bytes.
#[test]
fn crlf_bom_copy_is_untouched() {
    let root = fixture_dir("lock-lifecycle");
    let exp: LockExp =
        serde_json::from_str(&std::fs::read_to_string(root.join("crlf-bom.json")).unwrap())
            .unwrap();
    let base = tree(&root.join("base"));
    let base_lock = lockfile::render(&corpus(&base));
    let crlf: Files = base
        .iter()
        .map(|(p, t)| {
            let t = if p.ends_with(".md") {
                format!("\u{feff}{}", t.replace('\n', "\r\n"))
            } else {
                t.clone()
            };
            (p.clone(), t)
        })
        .collect();
    let mut c = corpus(&crlf);
    commit_lock(&mut c, &base_lock);
    check_lock("crlf-bom", &c, &exp, &base_lock);
}

#[derive(Debug, Deserialize)]
struct MergeExp {
    written: bool,
    nodes: Vec<(String, String)>,
    edges: Vec<(String, String, String)>,
}

/// Scenario 9 (FR-025c): either side of a lock conflict, re-locked, gives the same bytes.
#[test]
fn lock_merge_either_side() {
    let root = fixture_dir("lock-merge");
    let exp: MergeExp =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected.json")).unwrap())
            .unwrap();
    let base = tree(&root.join("base"));
    // `ours/` and `theirs/` hold the changed files directly (no `files/` or `delete`).
    let side = |dir: &str| {
        let mut f = base.clone();
        f.extend(tree(&root.join(dir)));
        f
    };
    let (ours, theirs) = (side("ours"), side("theirs"));
    let mut merged = ours.clone();
    merged.extend(tree(&root.join("theirs")));
    let sides = [
        lockfile::render(&corpus(&ours)),
        lockfile::render(&corpus(&theirs)),
    ];
    assert_ne!(sides[0], sides[1]);
    let mut written = Vec::new();
    for side in &sides {
        let mut c = corpus(&merged);
        commit_lock(&mut c, side);
        let run = lockfile::lock(&c);
        assert_eq!(run.result.written, exp.written, "{:?}", run.result);
        let text = run.text.unwrap();
        // After writing, the lock check passes.
        let mut after = corpus(&merged);
        commit_lock(&mut after, &text);
        assert_eq!(lockfile::check(&after).result.check, Some("match"));
        written.push(text);
    }
    assert_eq!(written[0], written[1]);
    let (lock, _) = read_lock(&written[0]);
    let nodes: Vec<(String, String)> = lock
        .nodes
        .iter()
        .map(|(a, n)| (a.to_string(), n.path.to_string()))
        .collect();
    assert_eq!(nodes, exp.nodes);
    let edges: Vec<(String, String, String)> = lock
        .edges
        .iter()
        .map(|e| (e.from.to_string(), e.ref_type.clone(), e.to.to_string()))
        .collect();
    assert_eq!(edges, exp.edges);
}

/// A committed lock that cannot be read (empty, header-less, malformed) refuses `lock` with an
/// input error instead of silently treating every entry as new (which would hide staleness).
#[test]
fn malformed_committed_lock_refuses_lock() {
    let root = fixture_dir("stale-basic");
    let base = tree(&root.join("base"));
    for text in ["", "{\"node\":\"rule-x\"}\n", "<<<<<<< ours\n"] {
        let mut c = corpus(&base);
        let (lock, errors) = read_lock(text);
        assert!(!errors.is_empty());
        c.lock = Some(lock);
        c.lock_text = Some(text.to_string());
        c.input_errors.push(plumb_core::InputError {
            path: "plumb.lock".into(),
            kind: plumb_core::InputErrorKind::Lock,
            line: Some(errors[0].line),
            message: errors[0].message.clone(),
        });
        let run = lockfile::lock(&c);
        assert!(!run.result.written && run.text.is_none(), "{text:?}");
        assert!(!run.complete, "{text:?}");
    }
}

/// Without a committed lock every file is touched: any finding refuses the first lock; a clean
/// corpus is locked.
#[test]
fn first_lock() {
    let clean = corpus(&tree(&fixture_dir("stale-basic").join("base")));
    let run = lockfile::lock(&clean);
    assert!(run.result.written);
    assert_eq!(run.result.check, None);
    let broken = corpus(&tree(&fixture_dir("lock-lifecycle").join("base")));
    let run = lockfile::lock(&broken);
    assert!(!run.result.written);
    assert_eq!(
        findings(&run.result.refused_by.findings),
        [(
            "field.unknown".to_string(),
            "rules/legacy.md".to_string(),
            5
        )]
    );
    assert_eq!(run.result.untouched_findings, 0);
}
