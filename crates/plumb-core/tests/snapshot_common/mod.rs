//! Shared loader for the 002 US2 snapshot tests: a fixture directory (optionally with an
//! overlay) as an in-memory corpus with its lock and snapshot.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use plumb_core::Corpus;
use plumb_core::lockfile::read_lock;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;

pub fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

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

/// The files of `dir` (relative paths → content), with `overlay` (`<fixture>/changes/<name>`)
/// laid over them and `removed` paths taken out.
pub fn files(dir: &Path, overlay: Option<&Path>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    read_tree(dir, dir, &mut out);
    if let Some(o) = overlay {
        let mut over = BTreeMap::new();
        read_tree(&o.join("files"), &o.join("files"), &mut over);
        out.extend(over);
    }
    out
}

/// A corpus from a file map: markdown files (README.md excluded), `plumb.lock` (with its
/// text) and `plumb.snapshot` when present.
pub fn corpus(files: &BTreeMap<String, String>) -> Corpus {
    let schema = parse_schema(&files["plumb.toml"]).unwrap();
    let mut c = Corpus::new(schema);
    for (p, text) in files {
        if p.ends_with(".md") && p != "README.md" {
            c.insert_file(RelPath::new(p).unwrap(), text);
        }
    }
    if let Some(text) = files.get("plumb.lock") {
        let (lock, errors) = read_lock(text);
        assert!(errors.is_empty(), "{errors:?}");
        c.lock = Some(lock);
        c.lock_text = Some(text.clone());
    }
    c.snapshot = files.get("plumb.snapshot").cloned();
    c
}

/// `<fixture>/base` with `changes/<change>` applied.
pub fn load(fixture: &str, change: Option<&str>) -> Corpus {
    let dir = fixture_dir(fixture);
    let overlay = change.map(|c| dir.join("changes").join(c));
    corpus(&files(&dir.join("base"), overlay.as_deref()))
}
