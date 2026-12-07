//! 006 T028 (US2, SC-001): on the synthetic onboarding fixture `tests/fixtures/onboarding/`, the
//! path mentions found in the instruction files (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md` at any
//! depth) cover at least 90% of the hand-checked hub links in `expected/hub-links.txt`, and
//! none of them is on a line of `expected/path-negatives.txt` (globs, `:line` suffixes, paths
//! outside the root, missing files, trailing `/`, case mismatches, backslashes, sentences in a
//! code span, URLs, self mentions, fenced blocks); 008: its self ties are its ambiguous paths.

mod common;

use std::collections::BTreeSet;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::Value;

/// The data lines of an `expected/` file, split at tabs.
fn expected(name: &str) -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(fixture_dir("onboarding").join("expected").join(name))
        .unwrap()
        .replace("\r\n", "\n");
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| l.split('\t').map(str::to_string).collect())
        .collect()
}

#[test]
fn instruction_file_path_mentions_cover_the_hub_links() {
    let dir = fixture_dir("onboarding");
    let out = run_cli(
        &["--format", "json", "mentions", "--all"],
        &dir,
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    let instruction = |p: &str| {
        matches!(
            p.rsplit('/').next(),
            Some("CLAUDE.md" | "AGENTS.md" | "GEMINI.md")
        )
    };
    let found: BTreeSet<Vec<String>> = v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "path" && instruction(m["path"].as_str().unwrap()))
        .map(|m| {
            let s = |k: &str| m[k].as_str().unwrap().to_string();
            vec![
                format!("{}:{}:{}", s("path"), m["line"], m["column"]),
                s("source"),
                s("target"),
                s("text"),
            ]
        })
        .collect();

    let hubs = expected("hub-links.txt");
    assert!(hubs.len() >= 30, "{} hub links", hubs.len());
    let covered = hubs.iter().filter(|h| found.contains(*h)).count();
    assert!(
        covered * 10 >= hubs.len() * 9,
        "{covered} of {} hub links found; missing: {:?}",
        hubs.len(),
        hubs.iter()
            .filter(|h| !found.contains(*h))
            .collect::<Vec<_>>()
    );
    // Every path mention in an instruction file is a hub link (the truth set is complete).
    let extra: Vec<_> = found.iter().filter(|f| !hubs.contains(f)).collect();
    assert!(extra.is_empty(), "not in hub-links.txt: {extra:?}");

    // No path mention on the line of any negative.
    let lines: BTreeSet<String> = found
        .iter()
        .map(|f| f[0].rsplit_once(':').unwrap().0.to_string())
        .collect();
    let negatives = expected("path-negatives.txt");
    assert!(negatives.len() >= 50, "{} negatives", negatives.len());
    for n in &negatives {
        let at = n[0].rsplit_once(':').unwrap().0;
        assert!(!lines.contains(at), "negative {n:?} is a path mention");
    }
    // 008 FR-004 (C3): the negatives that are self ties are exactly the ambiguous paths.
    let ambiguous: BTreeSet<String> = v["result"]["ambiguous_paths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            format!(
                "{}:{}:{}",
                a["path"].as_str().unwrap(),
                a["line"],
                a["column"]
            )
        })
        .collect();
    let self_ties: BTreeSet<String> = negatives
        .iter()
        .filter(|n| n[2].starts_with("ambiguous path"))
        .map(|n| n[0].clone())
        .collect();
    assert_eq!(self_ties.len(), 3);
    assert_eq!(ambiguous, self_ties);
}
