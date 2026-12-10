//! 012 T004 (spec SC-005, research R11): no path that resolves in 0.1.9 changes its outcome
//! without a marker.
//!
//! For every fixture corpus (each `tests/fixtures/**` directory with a `plumb.toml`; `semantic-*`
//! and `followups-*` included, `ab012-*` excluded), the path elements of `plumb mentions --all
//! --format json` (`entries` of kind `path`, `ambiguous_paths`, `unresolved_paths`), each with
//! `other_candidates` removed and nothing else, are compared whole with
//! `guard_012_paths.golden.json` (readable JSON per fixture).
//!
//! The golden is written once, on the unchanged tree at c1d5710 (0.1.9), with
//! `PLUMB_GUARD_012_PATHS_BLESS=1`, and is never re-blessed. A difference is allowed only for an
//! element `guard_012.expected` lists (`path` lines: fixture, file, line, column, story) and only
//! once its story is checked in (`checked-in` lines); every other path element stays equal
//! through every phase.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use common::run_cli;
use plumb::fs::WalkdirLister;
use serde_json::{Map, Value};

/// The lists compared, in this order.
const LISTS: [&str; 3] = ["entries", "ambiguous_paths", "unresolved_paths"];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guard_012_paths.golden.json")
}

fn expected_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guard_012.expected")
}

/// Every fixture corpus below `dir` (`ab012-*` excluded), relative to the fixtures directory.
fn corpora(dir: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    entries.sort();
    for p in entries {
        let rel = p
            .strip_prefix(fixtures())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel.starts_with("ab012-") {
            continue;
        }
        if p.join("plumb.toml").is_file() {
            out.push(rel);
        }
        corpora(&p, out);
    }
}

/// The path elements of `mentions --all` on the corpus `rel`, `other_candidates` removed.
fn path_elements(rel: &str) -> Value {
    let o = run_cli(
        &["--format", "json", "mentions", "--all"],
        &fixtures().join(rel),
        &WalkdirLister,
        Some(1),
    );
    let v: Value = serde_json::from_str(&o.stdout).unwrap_or(Value::Null);
    let mut out = Map::new();
    for list in LISTS {
        let elems: Vec<Value> = v["result"][list]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| list != "entries" || e["kind"] == "path")
            .map(|e| {
                let mut e = e.clone();
                if let Some(m) = e.as_object_mut() {
                    m.remove("other_candidates");
                }
                e
            })
            .collect();
        out.insert(list.to_string(), Value::Array(elems));
    }
    Value::Object(out)
}

/// The place of an element: (file, line, column).
type Place = (String, u64, u64);

/// (list, element) of every element of `v`, by place.
fn by_place(v: &Value) -> BTreeMap<Place, Vec<(String, Value)>> {
    let mut out: BTreeMap<Place, Vec<(String, Value)>> = BTreeMap::new();
    for list in LISTS {
        for e in v[list].as_array().into_iter().flatten() {
            let place = (
                e["path"].as_str().unwrap_or_default().to_string(),
                e["line"].as_u64().unwrap_or_default(),
                e["column"].as_u64().unwrap_or_default(),
            );
            out.entry(place)
                .or_default()
                .push((list.to_string(), e.clone()));
        }
    }
    out
}

/// The `path` lines of `guard_012.expected` whose story is checked in: (fixture, place).
fn allowed() -> BTreeSet<(String, Place)> {
    let text = std::fs::read_to_string(expected_path()).expect("guard_012.expected is committed");
    let mut checked_in = BTreeSet::new();
    let mut listed = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "checked-in" => {
                checked_in.insert(f[1].to_string());
            }
            "path" => {
                assert_eq!(f.len(), 7, "guard_012.expected: {line}");
                listed.push((
                    f[5].to_string(),
                    (
                        f[1].to_string(),
                        (
                            f[2].to_string(),
                            f[3].parse().unwrap(),
                            f[4].parse().unwrap(),
                        ),
                    ),
                ));
            }
            _ => {}
        }
    }
    listed
        .into_iter()
        .filter(|(story, _)| checked_in.contains(story))
        .map(|(_, p)| p)
        .collect()
}

#[test]
fn path_outcomes_stay_0_1_9_apart_from_listed_elements() {
    let mut all = Vec::new();
    corpora(&fixtures(), &mut all);
    if std::env::var_os("PLUMB_GUARD_012_PATHS_BLESS").is_some() {
        let mut golden = Map::new();
        for rel in &all {
            golden.insert(rel.clone(), path_elements(rel));
        }
        let mut text = serde_json::to_string_pretty(&Value::Object(golden)).unwrap();
        text.push('\n');
        std::fs::write(golden_path(), text).unwrap();
        return;
    }
    let golden: Map<String, Value> = serde_json::from_str(
        &std::fs::read_to_string(golden_path()).expect("guard_012_paths.golden.json is committed"),
    )
    .unwrap();
    // The golden lists the corpora as they were at the start of 012; a fixture added later is
    // pinned by its own tests.
    assert!(golden.len() >= 100, "{} corpora", golden.len());
    let allowed = allowed();
    let mut diffs = Vec::new();
    for (rel, want) in &golden {
        assert!(fixtures().join(rel).join("plumb.toml").is_file(), "{rel}");
        let got = path_elements(rel);
        if &got == want {
            continue;
        }
        let (w, g) = (by_place(want), by_place(&got));
        let places: BTreeSet<&Place> = w.keys().chain(g.keys()).collect();
        for place in places {
            if w.get(place) == g.get(place) || allowed.contains(&(rel.clone(), place.clone())) {
                continue;
            }
            diffs.push(format!(
                "{rel}: {}:{}:{}\n  0.1.9: {}\n  now:   {}",
                place.0,
                place.1,
                place.2,
                serde_json::to_string(&w.get(place)).unwrap(),
                serde_json::to_string(&g.get(place)).unwrap()
            ));
        }
    }
    assert!(
        diffs.is_empty(),
        "path elements changed (not listed in guard_012.expected for a checked-in story):\n{}",
        diffs.join("\n")
    );
}
