//! Shared core test harness (T026): load a fixture directory into an in-memory `Corpus` and
//! snapshot JSON with insta. The core never touches disk; only tests read fixtures.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use plumb_core::Corpus;
use plumb_core::lockfile::read_lock;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;

/// `tests/fixtures/<name>` at the repository root.
pub fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

pub fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(&path, root, out);
        } else {
            let rel = path.strip_prefix(root).unwrap();
            let parts: Vec<String> = rel
                .components()
                .map(|c| c.as_os_str().to_str().unwrap().to_string())
                .collect();
            out.push(parts.join("/"));
        }
    }
}

/// Load a fixture: `plumb.toml`, every `.md` file that is not excluded by a simple
/// `README.md` / `drafts/` rule (the core harness has no glob engine; the CLI harness uses the
/// real discovery), and `plumb.lock`, `plumb.acks` and `plumb.escalations` if present.
pub fn load_fixture(name: &str) -> Corpus {
    let root = fixture_dir(name);
    let schema = parse_schema(&fs::read_to_string(root.join("plumb.toml")).unwrap()).unwrap();
    let mut corpus = Corpus::new(schema);
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    for rel in files {
        if !rel.ends_with(".md") || rel == "README.md" || rel.starts_with("drafts/") {
            continue;
        }
        let text = fs::read_to_string(root.join(&rel)).unwrap();
        corpus.insert_file(RelPath::new(&rel).unwrap(), &text);
    }
    if let Ok(text) = fs::read_to_string(root.join("plumb.acks")) {
        corpus.set_acks(&text);
    }
    if let Ok(text) = fs::read_to_string(root.join("plumb.escalations")) {
        corpus.set_escalations(&text);
    }
    if let Ok(text) = fs::read_to_string(root.join("plumb.lock")) {
        let (lock, errors) = read_lock(&text);
        assert!(
            errors.is_empty(),
            "fixture lock {name} has errors: {errors:?}"
        );
        corpus.lock = Some(lock);
    }
    corpus
}

/// Snapshot a serializable value as pretty JSON (insta, `tests/snapshots/`).
#[macro_export]
macro_rules! snapshot_json {
    ($name:expr, $value:expr) => {
        insta::assert_snapshot!($name, serde_json::to_string_pretty(&$value).unwrap())
    };
}

/// Every file of `tests/fixtures/<base>` with the files of `tests/fixtures/<overlay>` laid over
/// it (002 story fixtures keep only the changed files of a variant), corpus-relative path →
/// content.
pub fn layered_files(
    base: &str,
    overlay: Option<&str>,
) -> std::collections::BTreeMap<String, String> {
    let mut files = std::collections::BTreeMap::new();
    for dir in std::iter::once(base).chain(overlay) {
        let root = fixture_dir(dir);
        let mut rels = Vec::new();
        walk(&root, &root, &mut rels);
        for rel in rels {
            files.insert(rel.clone(), fs::read_to_string(root.join(&rel)).unwrap());
        }
    }
    files
}

/// A corpus from [`layered_files`] output: `plumb.toml`, the `.md` files (`README.md` and
/// `drafts/` excluded as in [`load_fixture`]), and the lock, acks and escalations if present.
pub fn corpus_from_files(files: &std::collections::BTreeMap<String, String>) -> Corpus {
    let schema = parse_schema(&files["plumb.toml"]).unwrap();
    let mut corpus = Corpus::new(schema);
    for (rel, text) in files {
        if rel.ends_with(".md") && rel != "README.md" && !rel.starts_with("drafts/") {
            corpus.insert_file(RelPath::new(rel).unwrap(), text);
        }
    }
    if let Some(text) = files.get("plumb.acks") {
        corpus.set_acks(text);
    }
    if let Some(text) = files.get("plumb.escalations") {
        corpus.set_escalations(text);
    }
    if let Some(text) = files.get("plumb.lock") {
        let (lock, errors) = read_lock(text);
        assert!(errors.is_empty(), "fixture lock has errors: {errors:?}");
        corpus.lock = Some(lock);
        corpus.lock_text = Some(text.clone());
    }
    // 002 US2: the committed snapshot, as the CLI loads it.
    corpus.snapshot = files.get("plumb.snapshot").cloned();
    corpus
}
