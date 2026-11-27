//! Acknowledgements against fixture corpora (T075): Story 4 scenarios 1–8, "prune never changes
//! stale results" (SC-013) and normalize. Expectations are hand-written in each fixture's
//! `expected.json`; fingerprints come from locking the named corpus version, never by hand.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::fixture_dir;
use plumb_core::Corpus;
use plumb_core::acks::{self, AckRequest, AckRun};
use plumb_core::lockfile::{self, read_lock};
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_core::stale::stale;
use serde::Deserialize;
use serde_json::Value;

type Files = BTreeMap<String, String>;

fn read_tree(dir: &Path, root: &Path, out: &mut Files) {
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

fn tree(dir: &Path) -> Files {
    let mut out = Files::new();
    read_tree(dir, dir, &mut out);
    out
}

/// `base/` of `fixture` with `version/` (if any) laid over it.
fn version(fixture: &str, version: &str) -> Files {
    let root = fixture_dir(fixture);
    let mut f = tree(&root.join("base"));
    if version != "base" {
        f.extend(tree(&root.join(version)));
    }
    f
}

fn corpus(files: &Files) -> Corpus {
    let mut c = Corpus::new(parse_schema(&files["plumb.toml"]).unwrap());
    for (p, t) in files.iter().filter(|(p, _)| p.ends_with(".md")) {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    if let Some(text) = files.get("plumb.acks") {
        c.set_acks(text);
    }
    c
}

fn commit_lock(c: &mut Corpus, text: &str) {
    let (lock, errors) = read_lock(text);
    assert!(errors.is_empty(), "{errors:?}");
    c.lock = Some(lock);
    c.lock_text = Some(text.to_string());
}

fn triples(c: &Corpus) -> Vec<(String, String, String)> {
    stale(c)
        .result
        .entries
        .iter()
        .map(|e| {
            (
                e.dependent.to_string(),
                e.dependency.to_string(),
                e.status.as_str().to_string(),
            )
        })
        .collect()
}

fn want_triples(v: &Value) -> Vec<(String, String, String)> {
    serde_json::from_value(v["entries"].clone()).unwrap()
}

fn exit_of(c: &Corpus) -> i64 {
    i64::from(stale(c).result.counts.unresolved > 0)
}

fn refused(run: &AckRun) -> Option<&str> {
    run.result.refused.as_ref().map(|r| r.code)
}

fn ack(c: &Corpus, dependent: &str, dependency: &str, reason: &str) -> AckRun {
    acks::ack(
        c,
        &AckRequest {
            dependent,
            dependency,
            origin: None,
            reason,
            caveat: None,
        },
    )
}

/// Story 4 scenarios 1–5 and 7 (ack-expiry).
#[test]
fn ack_expiry() {
    let exp: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("ack-expiry").join("expected.json")).unwrap(),
    )
    .unwrap();
    let s = &exp["steps"];
    let (dependent, dependency, reason) = (
        exp["dependent"].as_str().unwrap(),
        exp["dependency"].as_str().unwrap(),
        exp["reason"].as_str().unwrap(),
    );
    let base_lock = lockfile::render(&corpus(&version("ack-expiry", "base")));
    let v2 = version("ack-expiry", "v2");
    let mut c = corpus(&v2);
    commit_lock(&mut c, &base_lock);

    assert_eq!(triples(&c), want_triples(&s["v2_before_ack"]));
    assert_eq!(exit_of(&c), s["v2_before_ack"]["exit"].as_i64().unwrap());

    for (step, r) in [
        ("ack_without_reason", ""),
        ("ack_whitespace_reason", " \t\n"),
    ] {
        let run = ack(&c, dependent, dependency, r);
        assert_eq!(refused(&run), s[step]["refused"].as_str(), "{step}");
        assert!(run.text.is_none() && run.result.added.is_empty(), "{step}");
    }
    for step in ["ack_not_stale", "ack_unknown_pair"] {
        let run = ack(
            &c,
            s[step]["dependent"].as_str().unwrap(),
            s[step]["dependency"].as_str().unwrap(),
            reason,
        );
        assert_eq!(refused(&run), s[step]["refused"].as_str(), "{step}");
        assert!(!run.result.refused.as_ref().unwrap().message.is_empty());
        assert!(run.text.is_none(), "{step}");
    }

    let run = ack(&c, dependent, dependency, reason);
    assert_eq!(refused(&run), None);
    assert_eq!(
        run.result.added.len(),
        s["ack"]["added"].as_u64().unwrap() as usize
    );
    let text = run.text.clone().unwrap();
    // Scenario 4: header plus one readable line with all four fields, in key order.
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        s["ack"]["acks_lines"].as_u64().unwrap() as usize
    );
    assert_eq!(lines[0], "{\"plumb_acks\":1}");
    let current_fp = stale(&c).result.entries[0].current_fp.clone();
    assert_eq!(
        lines[1],
        format!(
            "{{\"dependent\":\"{dependent}\",\"dependency\":\"{dependency}\",\"fp\":\"{current_fp}\",\"reason\":{}}}",
            serde_json::to_string(reason).unwrap()
        )
    );
    c.set_acks(&text);

    let again = ack(&c, dependent, dependency, "another reason");
    assert_eq!(refused(&again), s["ack_again"]["refused"].as_str());

    assert_eq!(triples(&c), want_triples(&s["v2_after_ack"]));
    assert_eq!(exit_of(&c), s["v2_after_ack"]["exit"].as_i64().unwrap());

    // Scenario 7: lock succeeds and never touches plumb.acks.
    let lock = lockfile::lock(&c);
    assert_eq!(
        lock.result.written,
        s["lock_after_ack"]["written"].as_bool().unwrap()
    );
    assert_eq!(c.acks.as_deref(), Some(text.as_str()));

    // Scenario 3: the dependency changes again; the acknowledgement stops applying.
    let mut c3 = corpus(&version("ack-expiry", "v3"));
    commit_lock(&mut c3, &lock.text.unwrap());
    c3.set_acks(&text);
    assert_eq!(triples(&c3), want_triples(&s["v3_after_lock"]));
    assert_eq!(exit_of(&c3), s["v3_after_lock"]["exit"].as_i64().unwrap());
}

/// `{fp:<version>:<address>}` → that address's fingerprint in the lock of that version.
fn fill(template: &str, locks: &BTreeMap<&str, String>) -> String {
    let mut out = template.to_string();
    while let Some(i) = out.find("{fp:") {
        let j = i + out[i..].find('}').unwrap();
        let spec = &out[i + 4..j];
        let (ver, addr) = spec.split_once(':').unwrap();
        let (lock, _) = read_lock(&locks[ver]);
        let fp = lock.nodes[&plumb_core::model::Address::parse(addr).unwrap()]
            .fp
            .clone();
        out.replace_range(i..=j, &fp);
    }
    out
}

fn reasons(list: &[plumb_core::acks::Ack]) -> Vec<String> {
    let mut v: Vec<String> = list.iter().map(|a| a.reason.clone()).collect();
    v.sort();
    v
}

#[derive(Debug, Deserialize)]
struct MainBranch {
    pruned_reasons: Vec<String>,
    kept_reasons: Vec<String>,
    stale_against_base_lock: Value,
    stale_against_committed_lock: Value,
}

/// Scenario 6 and SC-013 (ack-prune).
#[test]
fn ack_prune() {
    let root = fixture_dir("ack-prune");
    let exp: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected.json")).unwrap())
            .unwrap();
    let main: MainBranch = serde_json::from_value(exp["main_branch"].clone()).unwrap();
    let mut locks = BTreeMap::new();
    for v in ["base", "v2", "v3"] {
        locks.insert(v, lockfile::render(&corpus(&version("ack-prune", v))));
    }
    let template = std::fs::read_to_string(root.join("plumb.acks.template")).unwrap();
    let acks_text = fill(&template, &locks);

    let mut c = corpus(&version("ack-prune", "v2"));
    commit_lock(&mut c, &locks["v2"]);
    c.set_acks(&acks_text);
    let with_base = |c: &Corpus| {
        let mut b = c.clone();
        b.baseline = Some(read_lock(&locks["base"]).0);
        triples(&b)
    };
    let before = (triples(&c), with_base(&c));
    assert_eq!(before.0, want_triples(&main.stale_against_committed_lock));
    assert_eq!(before.1, want_triples(&main.stale_against_base_lock));

    let run = acks::prune(&c);
    assert_eq!(refused(&run), None, "{:?}", run.result.refused);
    assert_eq!(reasons(&run.result.pruned), main.pruned_reasons);
    let text = run.text.unwrap();
    c.set_acks(&text);
    let (kept, problems) = acks::read_acks(&text);
    assert!(problems.is_empty());
    assert_eq!(
        reasons(&kept.into_iter().map(|(_, a)| a).collect::<Vec<_>>()),
        main.kept_reasons
    );
    // SC-013: no staleness result changes.
    assert_eq!((triples(&c), with_base(&c)), before);

    // Lock out of date: an active entry would be pruned → refused.
    let ood = &exp["lock_out_of_date"];
    let mut c = corpus(&version("ack-prune", "v3"));
    commit_lock(&mut c, &locks["v2"]);
    let e = &ood["extra_entry"];
    let extra = format!(
        "{{\"dependent\":{},\"dependency\":{},\"fp\":\"{}\",\"reason\":{}}}\n",
        e["dependent"],
        e["dependency"],
        fill(e["fp"].as_str().unwrap(), &locks),
        e["reason"]
    );
    c.set_acks(&format!("{acks_text}{extra}"));
    let run = acks::prune(&c);
    assert_eq!(refused(&run), ood["refused"].as_str());
    assert!(run.text.is_none());

    // No committed lock: nothing to compare with → refused.
    let mut c = corpus(&version("ack-prune", "v2"));
    c.set_acks(&acks_text);
    assert_eq!(
        refused(&acks::prune(&c)),
        exp["no_lock"]["refused"].as_str()
    );
}

/// Scenario 8 and the union-merge table (T074): findings and normalize per fixture.
#[test]
fn union_merge_fixtures() {
    let root = fixture_dir("acks-union-merge");
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .map(|p| p.file_name().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "conflict",
            "duplicate",
            "header-misplaced",
            "malformed",
            "unsorted"
        ]
    );
    for name in names {
        let dir = root.join(&name);
        let exp: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("expected.json")).unwrap())
                .unwrap();
        let c = corpus(&tree(&dir));
        let v = plumb_core::validate::validate(&c);
        let got: Vec<Value> = v
            .result
            .findings
            .iter()
            .map(|f| {
                let mut o = serde_json::json!({
                    "rule": f.rule.as_str(), "path": f.path.as_str(), "line": f.line,
                    "suggestion": f.suggestion,
                });
                if !f.related.is_empty() {
                    o["related"] = f.related.iter().map(|l| l.line).collect();
                }
                o
            })
            .collect();
        assert_eq!(Value::Array(got), exp["findings"], "{name}");
        let malformed = exp["normalize"] == "refused-malformed";
        assert_eq!(v.complete, !malformed, "{name}");
        assert_eq!(
            c.input_errors.is_empty(),
            !malformed,
            "{name}: exit 5 iff malformed"
        );

        let run = acks::normalize(&c);
        match exp["normalize"].as_str().unwrap() {
            "rewritten" => {
                let want = std::fs::read_to_string(dir.join("expected-normalized.acks")).unwrap();
                assert!(run.result.normalized, "{name}");
                assert_eq!(run.text.as_deref(), Some(want.as_str()), "{name}");
                // After normalizing, validation passes.
                let mut after = c.clone();
                after.set_acks(&want);
                assert!(
                    plumb_core::validate::validate(&after)
                        .result
                        .findings
                        .is_empty(),
                    "{name}"
                );
                // Normalizing a canonical file changes nothing.
                let again = acks::normalize(&after);
                assert!(!again.result.normalized && again.text.is_none(), "{name}");
            }
            "refused-conflict" => assert_eq!(refused(&run), Some("conflict"), "{name}"),
            "refused-malformed" => assert_eq!(refused(&run), Some("malformed"), "{name}"),
            other => panic!("{name}: {other}"),
        }
    }
}

/// Conflicting entries still count as an acknowledgement (contracts/lock-format.md).
#[test]
fn conflicting_entries_still_acknowledge() {
    let base_lock = lockfile::render(&corpus(&version("ack-expiry", "base")));
    let mut c = corpus(&version("ack-expiry", "v2"));
    commit_lock(&mut c, &base_lock);
    let fp = stale(&c).result.entries[0].current_fp.clone();
    let line = |r: &str| {
        format!(
            "{{\"dependent\":\"proc-approval#step-1\",\"dependency\":\"rule-payment-terms#limits\",\"fp\":\"{fp}\",\"reason\":\"{r}\"}}\n"
        )
    };
    c.set_acks(&format!("{{\"plumb_acks\":1}}\n{}{}", line("a"), line("b")));
    assert_eq!(triples(&c)[0].2, "acknowledged");
}
