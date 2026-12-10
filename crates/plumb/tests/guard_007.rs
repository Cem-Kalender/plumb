//! 007 T006 (FR-030, SC-006): for a schema without `forms`, `sections` and `path_roots`, every
//! output stays byte-identical. For every fixture corpus that existed before 007 (each
//! `tests/fixtures/**` directory with a `plumb.toml`, `register-precision*` excluded, listed in
//! `guard_007.golden`), the JSON output and exit code of `validate`, `graph`, `mentions --all`,
//! `status`, `lock` (in a temporary copy, with the written `plumb.lock` and `plumb.snapshot`)
//! and `guide` (in a temporary copy, with the written skill file) are recorded as FNV-1a hashes
//! and compared with the committed golden. None of these outputs carries the version string.
//!
//! The golden is written from the code at the start of 007 Phase 2, before the foundational
//! changes, with `PLUMB_GUARD_007_BLESS=1`; it must stay green through every later phase. A
//! story that changes one of these outputs on purpose rewrites it in the same commit and says
//! why here.
//!
//! Rewritten in 009 US2 (FR-015): `status` of the fixtures with files without an ID, whose next
//! step is now `adopt` (before `fix-findings`); no exit code changed.
//!
//! Rewritten in 009 US3 (FR-026): `guide` of every corpus, whose skill file gains the one
//! sentence pointing to `plumb skill onboard`; no exit code changed.
//!
//! Rewritten in 008 US1 (FR-040 classes C1 and C3): `mentions --all` and `status` of
//! `path-mentions` (C1: `docs/my%20file.md` in `CLAUDE.md` is decoded and names `def-my-file`)
//! and of `onboarding` (C3: the self ties `GEMINI.md` in `policies/GEMINI.md`, `AGENTS.md` in
//! `procedures/AGENTS.md`, `CLAUDE.md` in `rules/CLAUDE.md` are ambiguous paths); no exit code
//! changed, every other hash unchanged.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::run_cli;
use plumb::fs::WalkdirLister;

/// The skill file `plumb guide` writes by default (relative to the corpus root).
const GUIDE_FILE: &str = ".claude/skills/plumb/SKILL.md";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guard_007.golden")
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

/// Every pre-007 fixture corpus below `dir`, as paths relative to the fixtures directory.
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
        // 008: `resolution-*` fixtures are pinned by their own tests.
        if rel.starts_with("register-precision") || rel.starts_with("resolution-") {
            continue;
        }
        // 011: `followups-*` fixtures are pinned by their own tests (and guard_011), 012: `ab012-*`
        // by theirs (and guard_012); never in
        // this golden, also on a re-bless.
        if rel.starts_with("followups-") || rel.starts_with("ab012-") {
            continue;
        }
        if p.join("plumb.toml").is_file() {
            out.push(rel);
        }
        corpora(&p, out);
    }
}

/// Run `args` in a fresh copy of `root`; hash stdout, stderr (the copy's path replaced) and
/// the files `written` (absent: empty) that the command leaves in the copy.
fn in_copy(root: &Path, args: &[&str], written: &[&str]) -> (i32, u64) {
    let tmp = tempfile::tempdir().unwrap();
    let copy = tmp.path().join("kb");
    copy_dir(root, &copy);
    let o = run_cli(args, &copy, &WalkdirLister, Some(1));
    let mut bytes = format!("{}\u{0}{}\u{0}", o.stdout, o.stderr)
        .replace(&copy.to_string_lossy().into_owned(), "<root>")
        .into_bytes();
    for (i, name) in written.iter().enumerate() {
        if i > 0 {
            bytes.push(0);
        }
        bytes.extend(std::fs::read(copy.join(name)).unwrap_or_default());
    }
    (o.code, fnv(&bytes))
}

/// (command, exit code, hash) of the six outputs for the corpus `rel`.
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
    let (code, h) = in_copy(
        &root,
        &["--format", "json", "lock"],
        &["plumb.lock", "plumb.snapshot"],
    );
    out.push(("lock".to_string(), code, h));
    let (code, h) = in_copy(&root, &["--format", "json", "guide"], &[GUIDE_FILE]);
    out.push(("guide".to_string(), code, h));
    out
}

#[test]
fn schemas_without_007_keys_change_no_output() {
    if std::env::var_os("PLUMB_GUARD_007_BLESS").is_some() {
        let mut all = Vec::new();
        corpora(&fixtures(), &mut all);
        let mut text = String::new();
        for rel in &all {
            for (cmd, code, h) in outputs(rel) {
                text.push_str(&format!("{rel}\t{cmd}\t{code}\t{h:016x}\n"));
            }
        }
        std::fs::write(golden_path(), text).unwrap();
        return;
    }
    let golden = std::fs::read_to_string(golden_path()).expect("guard_007.golden is committed");
    let mut want: BTreeMap<String, Vec<(String, i32, u64)>> = BTreeMap::new();
    for line in golden.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        want.entry(f[0].to_string()).or_default().push((
            f[1].to_string(),
            f[2].parse().unwrap(),
            u64::from_str_radix(f[3], 16).unwrap(),
        ));
    }
    // The golden lists the corpora as they were at the start of 007; a fixture added later is
    // pinned by its own tests.
    assert!(want.len() >= 100, "{} corpora", want.len());
    let mut changed = Vec::new();
    for (rel, expected) in &want {
        // 011: `followups-*` and 012: `ab012-*` are never compared here (see `corpora`).
        if rel.starts_with("followups-") || rel.starts_with("ab012-") {
            continue;
        }
        assert!(fixtures().join(rel).join("plumb.toml").is_file(), "{rel}");
        let got = outputs(rel);
        assert_eq!(got.len(), expected.len(), "{rel}");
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
