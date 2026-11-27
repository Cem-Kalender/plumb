//! Golden JSON output of `stale` and `lock` (written, refused, check mismatch) and of the
//! `plumb.lock` bytes (T064, Principle IV). Snapshots were checked by hand against the
//! fixtures' hand-written expectations and contracts/lock-format.md.

mod common;

use std::collections::BTreeMap;

use common::fixture_dir;
use plumb_core::Corpus;
use plumb_core::lockfile::{self, read_lock};
use plumb_core::model::RelPath;
use plumb_core::output::Envelope;
use plumb_core::schema::parse_schema;

fn files(dir: &std::path::Path, root: &std::path::Path, out: &mut BTreeMap<String, String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, root, out);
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

fn corpus(overlay: Option<&str>) -> Corpus {
    let root = fixture_dir("stale-basic");
    let mut f = BTreeMap::new();
    files(&root.join("base"), &root.join("base"), &mut f);
    if let Some(o) = overlay {
        let d = root.join("changes").join(o).join("files");
        files(&d, &d, &mut f);
    }
    let mut c = Corpus::new(parse_schema(&f["plumb.toml"]).unwrap());
    for (p, t) in f.iter().filter(|(p, _)| p.ends_with(".md")) {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    c
}

/// `c` with the base corpus's lock and (002 US2) the snapshot `plumb lock` writes with it.
fn with_base_lock(mut c: Corpus) -> Corpus {
    let base = corpus(None);
    let text = lockfile::render(&base);
    c.lock = Some(read_lock(&text).0);
    c.lock_text = Some(text);
    c.snapshot = Some(plumb_core::snapshot::render_corpus(&base, &base.parse()));
    c
}

#[test]
fn golden_lock_file_bytes() {
    insta::assert_snapshot!("lock_stale_basic", lockfile::render(&corpus(None)));
}

#[test]
fn golden_stale_unresolved() {
    let s = plumb_core::stale::stale(&with_base_lock(corpus(Some("content-change"))));
    insta::assert_snapshot!(
        "stale_content_change",
        Envelope::new("stale", s.complete, &s.result, vec![]).to_json()
    );
}

#[test]
fn golden_stale_updated() {
    let s = plumb_core::stale::stale(&with_base_lock(corpus(Some("dependent-updated"))));
    insta::assert_snapshot!(
        "stale_dependent_updated",
        Envelope::new("stale", s.complete, &s.result, vec![]).to_json()
    );
}

#[test]
fn golden_lock_written() {
    let r = lockfile::lock(&with_base_lock(corpus(Some("dependent-updated"))));
    insta::assert_snapshot!(
        "lock_written",
        Envelope::new("lock", r.complete, &r.result, vec![]).to_json()
    );
}

#[test]
fn golden_lock_refused() {
    let r = lockfile::lock(&with_base_lock(corpus(Some("content-change"))));
    insta::assert_snapshot!(
        "lock_refused",
        Envelope::new("lock", r.complete, &r.result, vec![]).to_json()
    );
}

#[test]
fn golden_lock_check_mismatch() {
    let r = lockfile::check(&with_base_lock(corpus(Some("content-change"))));
    insta::assert_snapshot!(
        "lock_check_mismatch",
        Envelope::new("lock", r.complete, &r.result, vec![]).to_json()
    );
}
