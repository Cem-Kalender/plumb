//! 006 US4 (T043; spec FR-044, FR-045, SC-004): applying a review file writes byte for byte what
//! the equivalent sequence of `plumb notlink` and `plumb link` calls (in key order) writes, on
//! `tests/fixtures/review-apply/` and on the onboarding fixture; a second apply writes nothing;
//! a partial file leaves the undecided suggestions alone; no reference exists without an accept.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::Env;
use plumb::fs::WalkdirLister;
use serde_json::Value;

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

fn corpus(fixture: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir(fixture), dir.path());
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

/// Every file under `dir`, path → bytes.
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_str().unwrap().to_string();
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// The decision lines of a review file (after the header), as JSON objects.
fn decisions(text: &str) -> Vec<Value> {
    text.lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn s<'v>(v: &'v Value, k: &str) -> &'v str {
    v[k].as_str().unwrap()
}

/// The keys of the current unlinked suggestions (`mentions --review`).
fn open_keys(dir: &Path) -> BTreeSet<(String, String, String)> {
    let out = plumb(&["--format", "json", "mentions", "--review"], dir);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    v["result"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (s(l, "from").into(), s(l, "to").into(), s(l, "text").into()))
        .collect()
}

/// The equivalent individual calls for `review` on `dir`: `plumb notlink` for each rejected
/// open suggestion, then `plumb link` for each accepted one, in key order; keys already linked
/// or dismissed get no call (as `--apply` writes nothing for them).
fn sequential(dir: &Path, review: &str) {
    let open = open_keys(dir);
    let mut by_key: BTreeMap<(String, String, String), Value> = BTreeMap::new();
    for d in decisions(review) {
        let key = (
            s(&d, "from").to_string(),
            s(&d, "to").to_string(),
            s(&d, "text").to_string(),
        );
        by_key.insert(key, d);
    }
    for ((from, to, text), d) in &by_key {
        if open.contains(&(from.clone(), to.clone(), text.clone())) && s(d, "decision") == "reject"
        {
            let out = plumb(
                &[
                    "notlink",
                    "--text",
                    text,
                    "--reason",
                    s(d, "reason"),
                    "--",
                    from,
                    to,
                ],
                dir,
            );
            assert_eq!(out.code, 0, "notlink {from} {to}: {}", out.stdout);
        }
    }
    for ((from, to, text), d) in &by_key {
        if open.contains(&(from.clone(), to.clone(), text.clone())) && s(d, "decision") == "accept"
        {
            let out = plumb(&["link", "--", from, s(d, "type"), to], dir);
            assert_eq!(out.code, 0, "link {from} {to}: {}", out.stdout);
        }
    }
}

fn apply(dir: &Path, file: &Path) -> Value {
    let out = plumb(
        &[
            "--format",
            "json",
            "mentions",
            "--apply",
            file.to_str().unwrap(),
        ],
        dir,
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    serde_json::from_str(&out.stdout).unwrap()
}

/// The declared references of the corpus: (from, type, to).
fn edges(dir: &Path) -> BTreeSet<(String, String, String)> {
    let out = plumb(&["--format", "json", "graph"], dir);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    v["result"]["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (s(e, "from").into(), s(e, "type").into(), s(e, "to").into()))
        .collect()
}

/// Batch apply on one copy, the individual calls on another: every file byte-identical.
fn assert_equivalent(fixture: &str, review: &str, prepare: impl Fn(&Path)) -> tempfile::TempDir {
    let (a, b) = (corpus(fixture), corpus(fixture));
    prepare(a.path());
    prepare(b.path());
    let file = a.path().join("review-under-test.jsonl");
    std::fs::write(&file, review).unwrap();
    std::fs::write(b.path().join("review-under-test.jsonl"), review).unwrap();
    let before = edges(a.path());
    let v = apply(a.path(), &file);
    assert!(v["result"]["refused"].is_null(), "{v}");
    sequential(b.path(), review);
    let (ta, tb) = (tree(a.path()), tree(b.path()));
    assert_eq!(
        ta.keys().collect::<Vec<_>>(),
        tb.keys().collect::<Vec<_>>(),
        "{fixture}: paths"
    );
    for (p, bytes) in &ta {
        assert!(
            *bytes == tb[p],
            "{fixture}: {p} differs from the individual calls\n--- apply\n{}\n--- calls\n{}",
            String::from_utf8_lossy(bytes),
            String::from_utf8_lossy(&tb[p])
        );
    }
    // FR-045: every new reference is an accept of the file.
    let accepted: BTreeSet<(String, String, String)> = decisions(review)
        .iter()
        .filter(|d| s(d, "decision") == "accept")
        .map(|d| (s(d, "from").into(), s(d, "type").into(), s(d, "to").into()))
        .collect();
    let added: BTreeSet<_> = edges(a.path()).difference(&before).cloned().collect();
    assert!(
        added.is_subset(&accepted),
        "{fixture}: references without an accept: {:?}",
        added.difference(&accepted).collect::<Vec<_>>()
    );
    // A second apply writes nothing; everything is counted as already decided.
    let again = apply(a.path(), &file);
    assert_eq!(again["result"]["edits"], serde_json::json!([]), "{again}");
    assert_eq!(again["result"]["accepted"], 0);
    assert_eq!(again["result"]["rejected"], 0);
    assert_eq!(tree(a.path()), ta, "{fixture}: the second apply wrote");
    a
}

#[test]
fn review_apply_fixture_equals_individual_calls() {
    let review = std::fs::read_to_string(fixture_dir("review-apply").join("review.jsonl")).unwrap();
    let a = assert_equivalent("review-apply", &review, |_| {});
    // Hand-written expectation of the counts: 9 accepted keys (one line repeated exactly), 3
    // rejected, `policies-backup` → `def-glossary` already linked by its frontmatter, the
    // marked `def-ledger` in `policies-access#records` already dismissed.
    let dir = corpus("review-apply");
    let v = apply(dir.path(), &dir.path().join("review.jsonl"));
    let r = &v["result"];
    assert_eq!(
        (
            r["accepted"].as_u64(),
            r["rejected"].as_u64(),
            r["already_linked"].as_u64(),
            r["already_dismissed"].as_u64(),
            r["undecided"].as_u64()
        ),
        (Some(9), Some(3), Some(1), Some(1), Some(0)),
        "{v}"
    );
    assert_eq!(
        r["edits"],
        serde_json::json!([
            {"path": "CLAUDE.md", "kind": "modify"},
            {"path": "plumb.notlinks", "kind": "create"},
            {"path": "policies/access.md", "kind": "modify"},
            {"path": "policies/backup.md", "kind": "modify"},
            {"path": "policies/payments.md", "kind": "modify"},
            {"path": "policies/retention.md", "kind": "modify"}
        ])
    );
    // plumb's managed block in CLAUDE.md is untouched (its text is never a mention).
    let claude = std::fs::read_to_string(a.path().join("CLAUDE.md")).unwrap();
    assert!(claude.ends_with(
        "<!-- >>> plumb (generated by plumb plugin; edit plumb.toml, not this block) >>> -->\nRead `.claude/skills/plumb/SKILL.md` first; `policies/backup.md` and def-ledger are only examples.\n<!-- <<< plumb <<< -->\n"
    ));
    // Nothing left to review; the result validates.
    assert!(open_keys(a.path()).is_empty());
    assert_eq!(plumb(&["validate"], a.path()).code, 0);
}

/// CRLF files stay CRLF and still equal the individual calls (the writer restores them once).
#[test]
fn crlf_files_equal_individual_calls() {
    let review = std::fs::read_to_string(fixture_dir("review-apply").join("review.jsonl")).unwrap();
    let to_crlf = |dir: &Path| {
        for rel in ["policies/retention.md", "CLAUDE.md"] {
            let p = dir.join(rel);
            let t = std::fs::read_to_string(&p).unwrap();
            std::fs::write(&p, t.replace('\n', "\r\n")).unwrap();
        }
    };
    let a = assert_equivalent("review-apply", &review, to_crlf);
    let t = std::fs::read_to_string(a.path().join("policies/retention.md")).unwrap();
    assert!(t.contains("<!-- plumb:requires def-ledger -->\r\n"), "{t}");
    assert!(!t.replace("\r\n", "").contains('\n'));
}

/// The review file through stdin (`--apply -`) writes the same.
#[test]
fn stdin_equals_file() {
    let review = std::fs::read_to_string(fixture_dir("review-apply").join("review.jsonl")).unwrap();
    let (a, b) = (corpus("review-apply"), corpus("review-apply"));
    apply(a.path(), &a.path().join("review.jsonl"));
    let env = Env {
        cwd: b.path().to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: None,
        home: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = plumb::run_io(
        ["plumb", "mentions", "--apply", "-"],
        &env,
        &mut review.as_bytes(),
        &mut out,
        &mut err,
    );
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&out));
    assert_eq!(tree(a.path()), tree(b.path()));
}

/// Scenario 4: only the decided suggestions change; the rest stay unlinked and untouched.
#[test]
fn partial_file_leaves_the_rest() {
    let dir = corpus("review-apply");
    let before = tree(dir.path());
    let open_before = open_keys(dir.path());
    let v = apply(dir.path(), &dir.path().join("review-partial.jsonl"));
    let r = &v["result"];
    assert_eq!(r["accepted"], 2, "{v}");
    assert_eq!(r["undecided"], 10, "{v}");
    assert_eq!(
        r["edits"],
        serde_json::json!([
            {"path": "CLAUDE.md", "kind": "modify"},
            {"path": "policies/backup.md", "kind": "modify"}
        ])
    );
    let after = tree(dir.path());
    for (p, bytes) in &before {
        // `tree` keys use the platform's separator (`\` on Windows).
        let rel = p.replace('\\', "/");
        if rel != "CLAUDE.md" && rel != "policies/backup.md" {
            assert_eq!(&after[p], bytes, "{p} changed");
        }
    }
    assert!(!after.contains_key("plumb.notlinks"));
    let open_after = open_keys(dir.path());
    assert_eq!(open_before.len() - open_after.len(), 2);
    assert!(open_after.is_subset(&open_before));
}

/// The onboarding fixture: the path and name decisions of `expected/decisions.jsonl` equal the
/// individual calls, and the result validates and locks (SC-004 for the kinds that exist
/// before US5's citations).
#[test]
fn onboarding_path_and_name_decisions_equal_individual_calls() {
    let all = std::fs::read_to_string(fixture_dir("onboarding").join("expected/decisions.jsonl"))
        .unwrap();
    let mut review: Vec<&str> = vec![all.lines().next().unwrap()];
    review.extend(
        all.lines()
            .skip(1)
            .filter(|l| l.contains("\"kind\":\"path\"") || l.contains("\"kind\":\"name\"")),
    );
    let review = review.join("\n") + "\n";
    let a = assert_equivalent("onboarding", &review, |_| {});
    // What stays open is exactly the citations (US5): the `key` and `undefined` lines, and
    // (008 C4) the `unresolved` path lines.
    let citations: BTreeSet<(String, String, String)> = decisions(&all)
        .iter()
        .filter(|d| d["kind"] == "key" || d["kind"] == "undefined" || d["kind"] == "unresolved")
        .map(|d| (s(d, "from").into(), s(d, "to").into(), s(d, "text").into()))
        .collect();
    assert_eq!(open_keys(a.path()), citations);
    assert_eq!(plumb(&["validate"], a.path()).code, 0);
    assert_eq!(plumb(&["lock"], a.path()).code, 0);
    assert_eq!(plumb(&["lock", "--check"], a.path()).code, 0);
}

/// SC-004 on the whole truth set, citations included (US5's `key` mentions and undefined
/// citations, T056/T057).
#[test]
fn onboarding_full_decisions_review_apply_validate_lock() {
    let all = std::fs::read_to_string(fixture_dir("onboarding").join("expected/decisions.jsonl"))
        .unwrap();
    let a = assert_equivalent("onboarding", &all, |_| {});
    assert!(open_keys(a.path()).is_empty());
    assert_eq!(plumb(&["validate"], a.path()).code, 0);
    assert_eq!(plumb(&["lock"], a.path()).code, 0);
}
