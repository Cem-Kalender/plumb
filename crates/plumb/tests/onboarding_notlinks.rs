//! 006 T035a (US3, SC-002): on the synthetic onboarding fixture `tests/fixtures/onboarding/`,
//! recording every line of `expected/false-suggestions.jsonl` with `plumb notlink` removes
//! exactly those suggestions from `plumb mentions`, also after an unrelated edit of each
//! mentioning section (FR-023); every other planted mention is still listed.

mod common;

use std::collections::BTreeSet;
use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::Value;

type Key = (String, String, String);

fn copy_dir(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            std::fs::create_dir_all(&target).unwrap();
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

/// The keys of the unlinked mentions `plumb mentions` lists.
fn unlinked(dir: &Path) -> BTreeSet<Key> {
    let out = run_cli(&["--format", "json", "mentions"], dir, &WalkdirLister, None);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            let s = |k: &str| m[k].as_str().unwrap().to_string();
            (s("source"), s("target"), s("text"))
        })
        .collect()
}

/// The corpus file whose frontmatter declares `id`.
fn file_of(dir: &Path, id: &str) -> std::path::PathBuf {
    let needle = format!("\nid: {id}\n");
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "md")
                && std::fs::read_to_string(&p).unwrap().contains(&needle)
            {
                return p;
            }
        }
    }
    panic!("no document {id}");
}

#[test]
fn recorded_false_suggestions_are_no_longer_listed() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    copy_dir(&fixture_dir("onboarding"), dir);
    let text = std::fs::read_to_string(dir.join("expected/false-suggestions.jsonl")).unwrap();
    let records: Vec<Value> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(records.len(), 8);
    let s = |r: &Value, k: &str| r[k].as_str().unwrap().to_string();
    let false_keys: BTreeSet<Key> = records
        .iter()
        .map(|r| (s(r, "from"), s(r, "to"), s(r, "text")))
        .collect();

    let before = unlinked(dir);
    assert!(
        false_keys.is_subset(&before),
        "every false suggestion is listed before: {:?}",
        false_keys.difference(&before).collect::<Vec<_>>()
    );
    for r in &records {
        let out = run_cli(
            &[
                "notlink",
                &s(r, "from"),
                &s(r, "to"),
                "--text",
                &s(r, "text"),
                "--reason",
                &s(r, "reason"),
            ],
            dir,
            &WalkdirLister,
            None,
        );
        assert_eq!(out.code, 0, "{r}: {}", out.stdout);
    }
    let want: BTreeSet<Key> = before.difference(&false_keys).cloned().collect();
    assert_eq!(unlinked(dir), want);

    // An unrelated edit of each mentioning section: the records still apply.
    for r in &records {
        let from = s(r, "from");
        let (id, anchor) = from.split_once('#').unwrap();
        let path = file_of(dir, id);
        let marker = format!("<!-- plumb:anchor {anchor} -->\n");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(&marker), "{from}");
        if !text.contains("Reviewed in the spring.") {
            std::fs::write(
                &path,
                text.replacen(&marker, &format!("{marker}\nReviewed in the spring.\n"), 1),
            )
            .unwrap();
        }
    }
    assert_eq!(unlinked(dir), want);
    let lines = std::fs::read_to_string(dir.join("plumb.notlinks")).unwrap();
    assert_eq!(lines.lines().count(), 9);
}
