//! 006 T006: the foundational refactors (Phase 2) change no output. For every fixture corpus that
//! existed before 006 (each `tests/fixtures/**` directory with a `plumb.toml`, listed in
//! `guard_006.golden`), the JSON output and exit code of `validate`, `graph`, `mentions --all`,
//! `status` and `lock` (in a temporary copy, with the written `plumb.lock` and
//! `plumb.snapshot`) are recorded as FNV-1a hashes and compared with the committed golden.
//!
//! The golden is written from the code before the refactors with `PLUMB_GUARD_006_BLESS=1`; a
//! story that changes one of these outputs on purpose (SC-010's additive differences) rewrites
//! it in the same commit and says why. Rewritten in US1: `validate` gains `plumb_owned_files`,
//! the example schema (copied by the fixture schemas) gains the `instructions` type, so type
//! lists in fixes name it, and the `frontmatter.missing` fix shows the frontmatter to add; no
//! exit code changed, and every other byte of the five outputs was compared with the pre-006
//! binary on all fixtures.
//!
//! Rewritten in US2 (path mentions, FR-010): `mentions --all` of `ordinary-links` and
//! `validate-clean`, and `status` of `ordinary-links` (its unlinked-mention count line), the only
//! pre-006 fixtures with code spans or link destinations naming corpus files; their path
//! mentions are pinned by hand in `cli_mentions.rs` (`path_mentions_in_pre_006_fixtures`).
//! `validate`, `graph` and `lock` stay byte-identical everywhere (FR-014).
//!
//! Rewritten in US3 (not-a-link records, FR-022, contracts/cli.md): `mentions --all` of every
//! fixture, whose result gains `counts.dismissed`, `unused_notlinks` and `notlinks_problems` and
//! whose mentions gain `notlink_command` (the third resolution); no exit code changed, and
//! `validate`, `graph`, `status` and `lock` stay byte-identical (none of them reads
//! `plumb.notlinks`, and status's `notlinks_problems` is absent when empty). The new
//! `mentions-schema-errors` cases of the names table form (exit 3) are recorded too.
//!
//! Rewritten in US5 (numberings, FR-036, contracts/cli.md): `mentions --all` of every fixture,
//! whose result gains `undefined`, `ambiguous_keys` and `counts.undefined` /
//! `counts.undefined_dismissed`, and `status`, whose `mentions` gains `undefined: { touched,
//! corpus }` (all empty or zero: no pre-006 fixture declares a numbering); no exit code changed,
//! and `validate`, `graph` and `lock` stay byte-identical.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::run_cli;
use plumb::fs::WalkdirLister;

/// Fixture corpora added by 006: not guarded here (their own tests pin them).
const NEW_IN_006: [&str; 13] = [
    "entries",
    "entries-errors",
    "instruction-files",
    "managed-block-broken",
    "names-scoped",
    "new-root-dir",
    "notlinks-basic",
    "notlinks-malformed",
    "notlinks-union-merge",
    "numbering",
    "numbering-schema-errors",
    "onboarding",
    "path-mentions",
];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guard_006.golden")
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let p = e.unwrap().path();
        let t = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &t);
        } else {
            std::fs::copy(&p, &t).unwrap();
        }
    }
}

/// Every fixture corpus below `dir`, as paths relative to the fixtures directory.
fn corpora(dir: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    entries.sort();
    for p in entries {
        if p.join("plumb.toml").is_file() {
            let rel = p.strip_prefix(fixtures()).unwrap();
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
        corpora(&p, out);
    }
}

/// (command, exit code, hash) of the five outputs for the corpus `rel`.
fn outputs(rel: &str) -> Vec<(String, i32, u64)> {
    let root = fixtures().join(rel);
    let mut out = Vec::new();
    for args in [
        &["--format", "json", "validate"][..],
        &["--format", "json", "graph"],
        &["--format", "json", "mentions", "--all"],
        &["--format", "json", "status"],
    ] {
        let o = run_cli(args, &root, &WalkdirLister, Some(1));
        let text = format!("{}\u{0}{}", o.stdout, o.stderr);
        out.push((args[2..].join(" "), o.code, fnv(text.as_bytes())));
    }
    let tmp = tempfile::tempdir().unwrap();
    let copy = tmp.path().join("kb");
    copy_dir(&root, &copy);
    let o = run_cli(
        &["--format", "json", "lock"],
        &copy,
        &WalkdirLister,
        Some(1),
    );
    let read = |name: &str| std::fs::read(copy.join(name)).unwrap_or_default();
    let mut bytes = format!("{}\u{0}{}\u{0}", o.stdout, o.stderr)
        .replace(&copy.to_string_lossy().into_owned(), "<root>")
        .into_bytes();
    bytes.extend(read("plumb.lock"));
    bytes.push(0);
    bytes.extend(read("plumb.snapshot"));
    out.push(("lock".to_string(), o.code, fnv(&bytes)));
    out
}

#[test]
fn foundational_refactors_change_no_output() {
    if std::env::var_os("PLUMB_GUARD_006_BLESS").is_some() {
        let mut all = Vec::new();
        corpora(&fixtures(), &mut all);
        let mut text = String::new();
        for rel in all
            .iter()
            .filter(|r| !NEW_IN_006.iter().any(|n| r.split('/').next() == Some(*n)))
        {
            for (cmd, code, h) in outputs(rel) {
                text.push_str(&format!("{rel}\t{cmd}\t{code}\t{h:016x}\n"));
            }
        }
        std::fs::write(golden_path(), text).unwrap();
        return;
    }
    let golden = std::fs::read_to_string(golden_path()).expect("guard_006.golden is committed");
    let mut want: BTreeMap<String, Vec<(String, i32, u64)>> = BTreeMap::new();
    for line in golden.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        want.entry(f[0].to_string()).or_default().push((
            f[1].to_string(),
            f[2].parse().unwrap(),
            u64::from_str_radix(f[3], 16).unwrap(),
        ));
    }
    assert!(want.len() >= 90, "{} corpora", want.len());
    let mut changed = Vec::new();
    for (rel, expected) in &want {
        assert!(fixtures().join(rel).join("plumb.toml").is_file(), "{rel}");
        let got = outputs(rel);
        for (w, g) in expected.iter().zip(&got) {
            if w != g {
                changed.push(format!("{rel}: {} (exit {} → {})", w.0, w.1, g.1));
            }
        }
    }
    assert!(
        changed.is_empty(),
        "outputs changed:\n{}",
        changed.join("\n")
    );
}
