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
//!
//! Rewritten in 009 US2 (FR-015): `status` of the fixtures with files without an ID, whose next
//! step is now `adopt` (before `fix-findings`); no exit code changed, and every other output is
//! byte-identical. `sc010_only_additive_differences_from_0_1_1` maps that step back to the
//! `fix-findings` step 0.1.1 gave.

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
        let rel = p.strip_prefix(fixtures()).unwrap();
        // 011: `followups-*` fixtures are pinned by their own tests (and guard_011), 012: `ab012-*`
        // by theirs (and guard_012); never in
        // this golden, also on a re-bless.
        if rel.to_string_lossy().starts_with("followups-")
            || rel.to_string_lossy().starts_with("ab012-")
        {
            continue;
        }
        if p.join("plumb.toml").is_file() {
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
        // 011: `followups-*` and 012: `ab012-*` are never compared here (see `corpora`).
        if rel.starts_with("followups-") || rel.starts_with("ab012-") {
            continue;
        }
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

// ---- 006 T068 (SC-010): only the listed additive differences from plumb 0.1.1 ----

/// Pre-006 fixtures with code spans or link destinations naming corpus files: their path
/// mentions are hand-written expectations (`cli_mentions.rs`,
/// `path_mentions_in_pre_006_fixtures`), so `mentions --all` and `status` (its unlinked count)
/// are not compared with 0.1.1. The test checks that no other fixture has a path mention.
const PATH_FIXTURES: [&str; 2] = ["ordinary-links", "validate-clean"];

/// Keys 006 adds to the JSON results (contracts/cli.md, additive within format 1): removed
/// wherever they occur before the comparison. `undefined` and `dismissed` are removed only in
/// `counts` and in `status`'s `mentions`, where 0.1.1 has neither.
const ADDED_KEYS: [&str; 8] = [
    "plumb_owned_files",
    "notlinks_problems",
    "unused_notlinks",
    "notlink_command",
    "ambiguous_keys",
    "undefined_dismissed",
    // 008 US2 (research R6): unresolved paths, their counts and status counts (C4).
    "unresolved_paths",
    "unresolved_dismissed",
];

fn sc010_golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sc010_0_1_1.golden")
}

/// The output with 006's additive fields removed and the `frontmatter.missing` fix (FR-001a,
/// new text) blanked; everything else is kept byte for byte (re-serialized compactly).
fn sc010_normalize(stdout: &str, top: bool) -> String {
    fn strip(v: &mut serde_json::Value, parent: &str) {
        match v {
            serde_json::Value::Object(m) => {
                for k in ADDED_KEYS {
                    m.remove(k);
                }
                if parent == "counts" || parent == "mentions" {
                    m.remove("undefined");
                }
                if parent == "counts" {
                    m.remove("dismissed");
                }
                if parent.is_empty() {
                    // `mentions --all`'s list of undefined citations sits in the result.
                    m.remove("undefined");
                }
                if m.get("rule").and_then(|r| r.as_str()) == Some("frontmatter.missing") {
                    m.insert("fix".into(), "<fix>".into());
                }
                for (k, x) in m.iter_mut() {
                    strip(x, k);
                }
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(|x| strip(x, parent)),
            _ => {}
        }
    }
    match serde_json::from_str::<serde_json::Value>(stdout) {
        Ok(mut v) => {
            if let Some(r) = v.get_mut("result") {
                strip(r, if top { "" } else { "result" });
                adopt_to_fix_findings(r);
            }
            v.to_string()
        }
        Err(_) => stdout.to_string(),
    }
}

/// 009 FR-015: the `adopt` next step comes before `fix-findings`, which 0.1.1 gave for the same
/// state; the comparison maps it back (the message as `status.rs` writes it).
fn adopt_to_fix_findings(r: &mut serde_json::Value) {
    if r["next_step"]["kind"] != "adopt" {
        return;
    }
    let n = r["touched_findings"].as_array().map_or(0, Vec::len);
    let place = if r["baseline"].is_null() {
        "(there is no lock yet, so every file counts as changed)"
    } else {
        "in files changed since the last lock"
    };
    let (noun, them) = if n == 1 {
        ("validation finding", "it")
    } else {
        ("validation findings", "one")
    };
    r["next_step"] = serde_json::json!({
        "kind": "fix-findings",
        "message": format!("Fix the {n} {noun} {place}, or escalate {them} to the user if only the user can decide."),
        "command": "plumb validate"
    });
}

/// (command, exit code, hash of the normalized output) of the five outputs for `rel`, run by
/// `run` (the in-process CLI, or the 0.1.1 binary when blessing).
/// A CLI run: (exit code, stdout, stderr).
type Run<'a> = &'a dyn Fn(&[&str], &Path) -> (i32, String, String);

fn sc010_outputs(rel: &str, run: Run<'_>) -> Vec<(String, i32, u64)> {
    let root = fixtures().join(rel);
    let path_fixture = PATH_FIXTURES.contains(&rel);
    let mut out = Vec::new();
    for args in [
        &["--format", "json", "validate"][..],
        &["--format", "json", "graph"],
        &["--format", "json", "mentions", "--all"],
        &["--format", "json", "status"],
    ] {
        if path_fixture && matches!(args[2], "mentions" | "status") {
            continue;
        }
        let (code, stdout, stderr) = run(args, &root);
        let text = format!(
            "{}\u{0}{stderr}",
            sc010_normalize(&stdout, args[2] == "mentions")
        );
        out.push((args[2..].join(" "), code, fnv(text.as_bytes())));
    }
    let tmp = tempfile::tempdir().unwrap();
    let copy = tmp.path().join("kb");
    copy_dir(&root, &copy);
    let (code, stdout, stderr) = run(&["--format", "json", "lock"], &copy);
    let read = |name: &str| std::fs::read(copy.join(name)).unwrap_or_default();
    let mut bytes = format!("{}\u{0}{stderr}\u{0}", sc010_normalize(&stdout, false))
        .replace(&copy.to_string_lossy().into_owned(), "<root>")
        .into_bytes();
    bytes.extend(read("plumb.lock"));
    bytes.push(0);
    bytes.extend(read("plumb.snapshot"));
    out.push(("lock".to_string(), code, fnv(&bytes)));
    out
}

fn pre_006_corpora() -> Vec<String> {
    let mut all = Vec::new();
    corpora(&fixtures(), &mut all);
    // Also new in 006 (`guard_006.golden` recorded them as written): `review-apply` (US4) and
    // the names-table cases of `mentions-schema-errors` (US3), which 0.1.1 cannot read.
    const NEW_CASES_IN_006: [&str; 6] = [
        "review-apply",
        "mentions-schema-errors/bad-case",
        "mentions-schema-errors/duplicate-name-table",
        "mentions-schema-errors/empty-scope",
        "mentions-schema-errors/unknown-name-key",
        "mentions-schema-errors/unknown-scope-type",
    ];
    let mut v: Vec<String> = all
        .into_iter()
        .filter(|r| {
            let top = r.split('/').next();
            // Fixtures added after 006 (007: `register-precision*`; 009: `draft-schema`; 008:
            // `resolution-*`) are not pre-006 corpora.
            !NEW_IN_006.iter().any(|n| top == Some(*n))
                && !top.is_some_and(|t| t.starts_with("register-precision"))
                && !top.is_some_and(|t| t.starts_with("resolution-"))
                && top != Some("draft-schema")
                && !top.is_some_and(|t| t.starts_with("resolution-"))
                // 010: `semantic-*` fixtures are pinned by their own tests.
                && !top.is_some_and(|t| t.starts_with("semantic-"))
                && !NEW_CASES_IN_006
                    .iter()
                    .any(|n| r == n || r.starts_with(&format!("{n}/")))
        })
        .collect();
    v.sort();
    v
}

/// SC-010: on every pre-006 fixture, `validate`, `graph`, `mentions --all`, `status` and `lock`
/// (with the written `plumb.lock` and `plumb.snapshot`) give the exit code and output of plumb
/// 0.1.1 once 006's additive fields are removed and the `frontmatter.missing` fix is blanked
/// (`sc010_0_1_1.golden`, written from the 0.1.1 release binary with
/// `PLUMB_SC010_BLESS_WITH=<path to plumb 0.1.1>`). The example-schema lines and the guide
/// sections are the same input for both (the fixture schemas are read as they are now).
#[test]
fn sc010_only_additive_differences_from_0_1_1() {
    if let Some(bin) = std::env::var_os("PLUMB_SC010_BLESS_WITH") {
        let run = |args: &[&str], cwd: &Path| {
            let o = std::process::Command::new(&bin)
                .args(args)
                .current_dir(cwd)
                .output()
                .unwrap();
            (
                o.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&o.stdout).into_owned(),
                String::from_utf8_lossy(&o.stderr).into_owned(),
            )
        };
        let mut text = String::new();
        for rel in pre_006_corpora() {
            for (cmd, code, h) in sc010_outputs(&rel, &run) {
                text.push_str(&format!("{rel}\t{cmd}\t{code}\t{h:016x}\n"));
            }
        }
        std::fs::write(sc010_golden_path(), text).unwrap();
        return;
    }
    let run = |args: &[&str], cwd: &Path| {
        let o = run_cli(args, cwd, &WalkdirLister, Some(1));
        (o.code, o.stdout, o.stderr)
    };
    let golden = std::fs::read_to_string(sc010_golden_path()).expect("sc010_0_1_1.golden");
    let mut want: BTreeMap<String, Vec<(String, i32, u64)>> = BTreeMap::new();
    for line in golden.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        want.entry(f[0].to_string()).or_default().push((
            f[1].to_string(),
            f[2].parse().unwrap(),
            u64::from_str_radix(f[3], 16).unwrap(),
        ));
    }
    let corpora = pre_006_corpora();
    assert_eq!(
        want.keys().cloned().collect::<Vec<_>>(),
        corpora,
        "the golden covers every pre-006 fixture"
    );
    let mut changed = Vec::new();
    for rel in &corpora {
        // The scan behind PATH_FIXTURES: no other pre-006 fixture has a path mention.
        if !PATH_FIXTURES.contains(&rel.as_str()) {
            let o = run_cli(
                &["--format", "json", "mentions", "--all"],
                &fixtures().join(rel),
                &WalkdirLister,
                Some(1),
            );
            assert!(
                !o.stdout.contains("\"kind\": \"path\""),
                "{rel} has a path mention: add it to PATH_FIXTURES with hand-written expectations"
            );
        }
        let got = sc010_outputs(rel, &run);
        assert_eq!(got.len(), want[rel].len(), "{rel}");
        for (w, g) in want[rel].iter().zip(&got) {
            if w != g {
                changed.push(format!("{rel}: {} (exit {} → {})", w.0, w.1, g.1));
            }
        }
    }
    assert!(
        changed.is_empty(),
        "outputs differ from 0.1.1 beyond SC-010's additive fields:\n{}",
        changed.join("\n")
    );
}
