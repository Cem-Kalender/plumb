//! Determinism gate (Principle I): every command, run through the CLI layer with shuffled
//! directory listings and 1/8 rayon threads, produces byte-identical output. Phase 2 covers
//! discovery + parsing (`debug-parse`); each story adds its commands here, sorted by fixture.

mod common;
mod mcp_session;

use common::{assert_deterministic, fixture_dir, generated_corpus};

#[test]
fn debug_parse_generated_1000() {
    let dir = generated_corpus(3, 1000);
    for fmt in ["json", "text"] {
        let out = assert_deterministic(&["--format", fmt, "debug-parse"], dir.path());
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
}

#[test]
fn debug_parse_harness_smoke() {
    let out = assert_deterministic(
        &["--format", "json", "debug-parse"],
        &fixture_dir("harness-smoke"),
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("\"documents\""));
}

/// Input errors and several files whose discovery order would reach the text output if any
/// sort in discovery were missing: the shuffled listings must not change a byte.
#[test]
fn debug_parse_with_input_errors() {
    let dir = tempfile::tempdir().unwrap();
    let w = |rel: &str, bytes: &[u8]| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    };
    w("plumb.toml", plumb_fixtures::EXAMPLE_SCHEMA.as_bytes());
    for (i, name) in [
        "e/zeta.md",
        "a/alpha.md",
        "m/mid.md",
        "b/beta.md",
        "q/quux.md",
    ]
    .iter()
    .enumerate()
    {
        w(
            name,
            format!("---\nid: def-d{i}\ntype: definition\ntitle: D\n---\n").as_bytes(),
        );
    }
    for name in ["z/bad1.md", "c/bad2.md", "k/bad3.md", "a/bad4.md"] {
        w(name, b"---\nid: x\xff\n---\n");
    }
    // Unlistable directories produce listing errors in listing order: only the final sort of
    // input errors makes them deterministic.
    #[cfg(unix)]
    let locked: Vec<std::path::PathBuf> = ["n/locked-one", "d/locked-two", "y/locked-three"]
        .iter()
        .map(|rel| {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.path().join(rel);
            std::fs::create_dir_all(&p).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
            p
        })
        .collect();
    let outputs: Vec<_> = ["text", "json"]
        .iter()
        .map(|fmt| assert_deterministic(&["--format", fmt, "debug-parse"], dir.path()))
        .collect();
    #[cfg(unix)]
    for p in &locked {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    for out in outputs {
        assert_eq!(out.code, 5);
    }
}

/// US1 (T036): `validate` on every US1 fixture, in both formats.
#[test]
fn validate_us1_fixtures() {
    // Every directory (at any depth) with an `expected-errors.json`, derived from disk so none
    // is forgotten;
    // the exit code follows from whether findings are expected.
    fn walk(dir: &std::path::Path, rel: &str, out: &mut Vec<(String, i32)>) {
        if let Ok(text) = std::fs::read_to_string(dir.join("expected-errors.json")) {
            let expected: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
            out.push((rel.to_string(), if expected.is_empty() { 0 } else { 1 }));
        }
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                let name = p.file_name().unwrap().to_str().unwrap();
                let rel = if rel.is_empty() {
                    name.to_string()
                } else {
                    format!("{rel}/{name}")
                };
                walk(&p, &rel, out);
            }
        }
    }
    let mut fixtures = Vec::new();
    walk(&fixture_dir(""), "", &mut fixtures);
    fixtures.sort();
    assert!(
        fixtures.iter().any(|(n, _)| n == "orphan-refs")
            && fixtures.iter().any(|(n, _)| n == "terms/broken"),
        "{fixtures:?}"
    );
    for (name, code) in fixtures {
        for fmt in ["json", "text"] {
            let out = assert_deterministic(&["--format", fmt, "validate"], &fixture_dir(&name));
            assert_eq!(out.code, code, "{name} {fmt}: {}{}", out.stdout, out.stderr);
        }
    }
}

/// US1 (T036): `validate` on a generated broken corpus of 1,000 files.
#[test]
fn validate_generated_broken_1000() {
    let dir = common::generated_broken_corpus(2, 1000);
    let out = assert_deterministic(&["--format", "json", "validate"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stderr);
}

/// US2 (T052): `impact` on every case of every fixture with an `expected-impact/` directory, in
/// both formats; the case list is derived from disk. A refused target exits 1, otherwise 0.
#[test]
fn impact_fixture_cases() {
    let mut cases: Vec<(String, String, bool, bool)> = Vec::new();
    for e in std::fs::read_dir(fixture_dir("")).unwrap() {
        let dir = e.unwrap().path();
        let Ok(list) = std::fs::read_dir(dir.join("expected-impact")) else {
            continue;
        };
        let fixture = dir.file_name().unwrap().to_str().unwrap().to_string();
        for c in list {
            let text = std::fs::read_to_string(c.unwrap().path()).unwrap();
            let exp: serde_json::Value = serde_json::from_str(&text).unwrap();
            cases.push((
                fixture.clone(),
                exp["target"].as_str().unwrap().to_string(),
                exp["soft"].as_bool().unwrap(),
                exp.get("refused").is_some(),
            ));
        }
    }
    cases.sort();
    assert!(cases.len() >= 20, "{cases:?}");
    for (fixture, target, soft, refused) in cases {
        for fmt in ["json", "text"] {
            let mut args = vec!["--format", fmt, "impact", target.as_str()];
            if soft {
                args.push("--soft");
            }
            let out = assert_deterministic(&args, &fixture_dir(&fixture));
            let want = if refused { 1 } else { 0 };
            assert_eq!(
                out.code, want,
                "{fixture} {target} {fmt}: {}{}",
                out.stdout, out.stderr
            );
        }
    }
}

/// 002 US4 (T057): `requirements` on every case of every fixture with an
/// `expected-requirements/` directory, in both formats; a refused target exits 1, otherwise 0.
#[test]
fn requirements_fixture_cases() {
    let mut cases: Vec<(String, String, bool, bool)> = Vec::new();
    for e in std::fs::read_dir(fixture_dir("")).unwrap() {
        let dir = e.unwrap().path();
        let Ok(list) = std::fs::read_dir(dir.join("expected-requirements")) else {
            continue;
        };
        let fixture = dir.file_name().unwrap().to_str().unwrap().to_string();
        for c in list {
            let text = std::fs::read_to_string(c.unwrap().path()).unwrap();
            let exp: serde_json::Value = serde_json::from_str(&text).unwrap();
            cases.push((
                fixture.clone(),
                exp["target"].as_str().unwrap().to_string(),
                exp["soft"].as_bool().unwrap(),
                exp.get("refused").is_some(),
            ));
        }
    }
    cases.sort();
    assert!(cases.len() >= 8, "{cases:?}");
    // The eval's invoicing corpus (S3, S5).
    for target in [
        "rule-payment-terms#standard-term",
        "rule-retention#period",
        "rules/payment-terms.md",
    ] {
        cases.push(("invoicing".into(), target.into(), true, false));
    }
    for (fixture, target, soft, refused) in cases {
        for fmt in ["json", "text"] {
            let mut args = vec!["--format", fmt, "requirements", target.as_str()];
            if soft {
                args.push("--soft");
            }
            let out = assert_deterministic(&args, &fixture_dir(&fixture));
            let want = if refused { 1 } else { 0 };
            assert_eq!(
                out.code, want,
                "{fixture} {target} {fmt}: {}{}",
                out.stdout, out.stderr
            );
        }
    }
}

/// 002 US4 (T057): `requirements` on a generated corpus of 1,000 files, for the source of the
/// first `requires` edge in sorted order (an address with requirements) and its file.
#[test]
fn requirements_generated_1000() {
    let dir = generated_corpus(3, 1000);
    let out = assert_deterministic(&["--format", "json", "debug-parse"], dir.path());
    let dump: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let edge = dump["result"]["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e.as_str().unwrap())
        .find(|e| e.contains(" -requires-> "))
        .unwrap();
    let source = edge.split(' ').next().unwrap().to_string();
    let file = source.split('#').next().unwrap().to_string();
    for target in [&source, &file] {
        for fmt in ["json", "text"] {
            let out = assert_deterministic(
                &["--format", fmt, "requirements", target, "--soft"],
                dir.path(),
            );
            assert_eq!(out.code, 0, "{target}: {}", out.stderr);
            if fmt == "json" {
                let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
                let direct = v["result"]["direct"].as_array().unwrap();
                assert!(!direct.is_empty(), "{target}: no requirements");
            }
        }
    }
}

/// 002 US4 (T057): stale entries with requirements (eval S5) are deterministic.
#[test]
fn stale_with_requirements() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), dir.path());
    let p = dir.path().join("rules/retention.md");
    let text = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, text.replace("for 7 years", "for 5 years")).unwrap();
    for fmt in ["json", "text"] {
        let out = assert_deterministic(&["--format", fmt, "stale"], dir.path());
        assert_eq!(out.code, 1, "{}", out.stdout);
        assert!(out.stdout.contains("reg-record-retention#article-2"));
    }
}

/// US2 (T052): `impact` on a generated corpus of 1,000 files, on a heavily referenced address.
#[test]
fn impact_generated_1000() {
    let dir = generated_corpus(3, 1000);
    let out = assert_deterministic(&["--format", "json", "debug-parse"], dir.path());
    let dump: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    // The target of the first edge in sorted order: deterministic and always an address.
    let edge = dump["result"]["edges"][0].as_str().unwrap();
    let target = edge.rsplit("-> ").next().unwrap().to_string();
    for fmt in ["json", "text"] {
        let out = assert_deterministic(&["--format", fmt, "impact", &target, "--soft"], dir.path());
        assert_eq!(out.code, 0, "{target}: {}", out.stderr);
    }
}

/// Copy `from` into `to` (created when missing), overwriting files that exist there.
fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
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

/// US3 (T065): `stale` and `lock --check` on every stale-basic overlay against the base lock,
/// in both formats. `lock` itself writes the file, so it runs once per variant on a fresh copy
/// and the written bytes are compared.
#[test]
fn stale_and_lock_fixture_overlays() {
    let root = fixture_dir("stale-basic");
    let mut overlays: Vec<String> = std::fs::read_dir(root.join("changes"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    overlays.sort();
    assert!(overlays.len() >= 6, "{overlays:?}");
    for name in overlays {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&root.join("base"), dir.path());
        let first = common::run_cli(&["lock"], dir.path(), &plumb::fs::WalkdirLister, None);
        assert_eq!(first.code, 0, "{}", first.stdout);
        let change = root.join("changes").join(&name);
        if change.join("files").is_dir() {
            copy_dir(&change.join("files"), dir.path());
        }
        if let Ok(list) = std::fs::read_to_string(change.join("delete")) {
            for p in list.lines().filter(|l| !l.is_empty()) {
                std::fs::remove_file(dir.path().join(p)).unwrap();
            }
        }
        for fmt in ["json", "text"] {
            assert_deterministic(&["--format", fmt, "stale"], dir.path());
            assert_deterministic(&["--format", fmt, "lock", "--check"], dir.path());
        }
        // `lock` writes: run it on identical copies under every lister/thread variant.
        let mut written: Vec<(i32, String, Option<String>, Option<String>)> = Vec::new();
        for (seed, threads) in [(0u64, 1usize), (0x9e37_79b9, 8), (42, 1), (0, 8)] {
            let copy = tempfile::tempdir().unwrap();
            copy_dir(dir.path(), copy.path());
            let out = if seed == 0 {
                common::run_cli(
                    &["--format", "json", "lock"],
                    copy.path(),
                    &plumb::fs::WalkdirLister,
                    Some(threads),
                )
            } else {
                common::run_cli(
                    &["--format", "json", "lock"],
                    copy.path(),
                    &common::ShuffledLister { seed },
                    Some(threads),
                )
            };
            written.push((
                out.code,
                out.stdout,
                std::fs::read_to_string(copy.path().join("plumb.lock")).ok(),
                // 002 US2: the snapshot is written with the lock.
                std::fs::read_to_string(copy.path().join("plumb.snapshot")).ok(),
            ));
        }
        assert!(
            written.windows(2).all(|w| w[0] == w[1]),
            "{name}: lock differs"
        );
    }
}

/// 002 US2 (T043): `stale` with old → new texts on every snapshot fixture (text and JSON),
/// `--baseline` with the snapshot next to it and `--baseline-snapshot`, and on a generated
/// 1,000-file corpus with changed rules; `lock` writes the same snapshot bytes under every
/// lister/thread variant, equal to the generator's.
#[test]
fn snapshot_and_stale_with_text() {
    // (fixture, overlay, exit code): `new-ref` only has an `updated` pair.
    let cases = [
        ("snapshot-basic", Some("rate-10"), 1),
        ("snapshot-basic", Some("new-ref"), 0),
        ("snapshot-missing", Some("rate-10"), 1),
        ("snapshot-mismatch", Some("rate-10"), 1),
        ("snapshot-deleted-dependency", Some("delete-rate"), 1),
        ("snapshot-file-target", Some("waivers-50"), 1),
    ];
    for (fixture, change, code) in cases {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&fixture_dir(fixture).join("base"), dir.path());
        if let Some(c) = change {
            copy_dir(
                &fixture_dir(fixture).join("changes").join(c).join("files"),
                dir.path(),
            );
        }
        for fmt in ["json", "text"] {
            let out = assert_deterministic(&["--format", fmt, "stale"], dir.path());
            assert_eq!(out.code, code, "{fixture}: {}", out.stdout);
        }
    }
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("snapshot-baseline"), dir.path());
    let pr = dir.path().join("pr");
    for fmt in ["json", "text"] {
        let out = assert_deterministic(
            &[
                "--format",
                fmt,
                "stale",
                "--baseline",
                "../baseline/plumb.lock",
            ],
            &pr,
        );
        assert_eq!(out.code, 1, "{}", out.stdout);
        assert_deterministic(
            &[
                "--format",
                fmt,
                "stale",
                "--baseline",
                "../locks/target.lock",
                "--baseline-snapshot",
                "../snapshots/target.snapshot",
            ],
            &pr,
        );
    }

    let g = plumb_fixtures::generate(5, 1000);
    let dir = common::generated_corpus(5, 1000);
    // Every rule's last section (and file) changes.
    for (p, c) in g.files.iter().filter(|(p, _)| p.starts_with("rules/")) {
        std::fs::write(dir.path().join(p), format!("{c}\nChanged.\n")).unwrap();
    }
    for fmt in ["json", "text"] {
        let out = assert_deterministic(&["--format", fmt, "stale"], dir.path());
        assert_eq!(out.code, 1, "some generated rule has hard dependents");
        if fmt == "json" {
            assert!(out.stdout.contains("\"old\": {\n"), "texts are shown");
        }
    }
    let fresh = common::generated_corpus(5, 1000);
    std::fs::remove_file(fresh.path().join("plumb.snapshot")).unwrap();
    let mut written = Vec::new();
    for (seed, threads) in [(0u64, 1usize), (0x9e37_79b9, 8), (42, 1), (0, 8)] {
        let copy = tempfile::tempdir().unwrap();
        copy_dir(fresh.path(), copy.path());
        let out = if seed == 0 {
            common::run_cli(
                &["lock"],
                copy.path(),
                &plumb::fs::WalkdirLister,
                Some(threads),
            )
        } else {
            common::run_cli(
                &["lock"],
                copy.path(),
                &common::ShuffledLister { seed },
                Some(threads),
            )
        };
        assert_eq!(out.code, 0, "{}", out.stdout);
        written.push(std::fs::read_to_string(copy.path().join("plumb.snapshot")).unwrap());
    }
    assert!(
        written.iter().all(|w| *w == g.snapshot),
        "snapshot bytes differ"
    );
}

/// US3 (T065): `stale` and `lock --check` on generated corpora with their generated locks.
#[test]
fn stale_and_lock_check_generated() {
    let dir = generated_corpus(3, 1000);
    for fmt in ["json", "text"] {
        let out = assert_deterministic(&["--format", fmt, "stale"], dir.path());
        assert_eq!(out.code, 0, "{}", out.stdout);
        let out = assert_deterministic(&["--format", fmt, "lock", "--check"], dir.path());
        assert_eq!(
            out.code, 0,
            "the generated lock is what plumb lock writes: {}",
            out.stdout
        );
    }
    let broken = common::generated_broken_corpus(2, 1000);
    for fmt in ["json", "text"] {
        assert_deterministic(&["--format", fmt, "stale"], broken.path());
        assert_deterministic(&["--format", fmt, "lock", "--check"], broken.path());
    }
}

/// US8 (T075): `check` and `status` on a generated corpus with its lock (complete, nothing to
/// do), on the same corpus after a generated edit, and on a generated broken corpus.
#[test]
fn check_and_status_generated() {
    let dir = generated_corpus(3, 1000);
    for fmt in ["json", "text"] {
        let out = assert_deterministic(&["--format", fmt, "check"], dir.path());
        assert_eq!(out.code, 0, "{}", out.stdout);
        let out = assert_deterministic(&["--format", fmt, "status"], dir.path());
        assert_eq!(out.code, 0, "{}", out.stdout);
    }
    let g = plumb_fixtures::generate(3, 1000);
    let (path, content) = g
        .files
        .iter()
        .find(|(_, c)| c.contains("plumb:anchor"))
        .unwrap();
    std::fs::write(dir.path().join(path), format!("{content}\nChanged.\n")).unwrap();
    for fmt in ["json", "text"] {
        assert_deterministic(&["--format", fmt, "check"], dir.path());
        assert_deterministic(&["--format", fmt, "status"], dir.path());
    }
    let broken = common::generated_broken_corpus(2, 1000);
    for fmt in ["json", "text"] {
        assert_deterministic(&["--format", fmt, "check"], broken.path());
        assert_deterministic(&["--format", fmt, "status"], broken.path());
    }
}

/// US4 (T077): `ack`, `ack --prune` and `ack --normalize` write files; each runs on identical
/// copies under every lister/thread variant and the output and written bytes must match.
#[test]
fn ack_operations() {
    let base = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("ack-expiry/base"), base.path());
    let lock = common::run_cli(&["lock"], base.path(), &plumb::fs::WalkdirLister, None);
    assert_eq!(lock.code, 0, "{}", lock.stdout);
    copy_dir(&fixture_dir("ack-expiry/v2"), base.path());
    let union = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("acks-union-merge/duplicate"), union.path());
    let cases: [(&std::path::Path, Vec<&str>); 4] = [
        (
            base.path(),
            vec![
                "ack",
                "proc-approval#step-1",
                "--on",
                "rule-payment-terms#limits",
                "--reason",
                "No number in step 1.",
            ],
        ),
        (base.path(), vec!["ack", "--prune"]),
        (union.path(), vec!["ack", "--normalize"]),
        (base.path(), vec!["stale"]),
    ];
    for (dir, args) in cases {
        for fmt in ["json", "text"] {
            let mut full = vec!["--format", fmt];
            full.extend(args.iter().copied());
            let mut seen: Vec<(i32, String, Option<String>)> = Vec::new();
            for (seed, threads) in [(0u64, 1usize), (0x9e37_79b9, 8), (42, 1), (0, 8)] {
                let copy = tempfile::tempdir().unwrap();
                copy_dir(dir, copy.path());
                let out = if seed == 0 {
                    common::run_cli(&full, copy.path(), &plumb::fs::WalkdirLister, Some(threads))
                } else {
                    common::run_cli(
                        &full,
                        copy.path(),
                        &common::ShuffledLister { seed },
                        Some(threads),
                    )
                };
                seen.push((
                    out.code,
                    out.stdout,
                    std::fs::read_to_string(copy.path().join("plumb.acks")).ok(),
                ));
            }
            assert!(seen.windows(2).all(|w| w[0] == w[1]), "{args:?} {fmt}");
        }
    }
}

/// US5 (T087): `impact --changed` on every stale-basic overlay against the base lock, and on a
/// generated corpus with its lock (unchanged: no changed items), in both formats.
#[test]
fn impact_changed_overlays() {
    let root = fixture_dir("stale-basic");
    let mut overlays: Vec<String> = std::fs::read_dir(root.join("changes"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    overlays.sort();
    for name in overlays {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&root.join("base"), dir.path());
        let first = common::run_cli(&["lock"], dir.path(), &plumb::fs::WalkdirLister, None);
        assert_eq!(first.code, 0, "{}", first.stdout);
        let change = root.join("changes").join(&name);
        if change.join("files").is_dir() {
            copy_dir(&change.join("files"), dir.path());
        }
        for fmt in ["json", "text"] {
            let out = assert_deterministic(
                &[
                    "--format",
                    fmt,
                    "impact",
                    "--changed",
                    "rules/payment-terms.md",
                ],
                dir.path(),
            );
            assert_eq!(out.code, 0, "{name}: {}", out.stdout);
        }
    }
    let g = generated_corpus(3, 1000);
    let target = plumb_fixtures::generate(3, 1000)
        .files
        .keys()
        .next()
        .unwrap()
        .clone();
    for fmt in ["json", "text"] {
        let out =
            assert_deterministic(&["--format", fmt, "impact", "--changed", &target], g.path());
        assert_eq!(out.code, 0, "{}", out.stdout);
    }
}

/// Every file under `dir`, relative path → content (sorted).
fn tree(dir: &std::path::Path) -> std::collections::BTreeMap<String, String> {
    fn walk(
        base: &std::path::Path,
        d: &std::path::Path,
        out: &mut std::collections::BTreeMap<String, String>,
    ) {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                let rel = p
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, std::fs::read_to_string(&p).unwrap_or_default());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// US6 (T096): `new`, `link` and `rename-id` edit plans. Each variant (shuffled listings, 1 or
/// 8 threads, both formats) runs on a fresh copy of the fixture; the exit code, the output and
/// every written byte must be identical.
#[test]
fn edit_commands() {
    use common::{ShuffledLister, run_cli};
    use plumb::fs::{Lister, WalkdirLister};
    let cases: [(&str, &[&str]); 6] = [
        ("scaffold", &["new", "rule", "--title", "Late fees"]),
        ("scaffold", &["new", "rule", "--title", "Payment terms"]),
        (
            "scaffold",
            &["link", "rule-discounts", "requires", "reg-act#a1"],
        ),
        (
            "scaffold",
            &["link", "def-invoice", "see-also", "rule-payment-term"],
        ),
        (
            "renames",
            &["rename-id", "rule-payment-terms", "rule-payment-conditions"],
        ),
        (
            "renames",
            &[
                "rename-id",
                "rule-payment-terms#grace-period",
                "rule-payment-terms#grace",
            ],
        ),
    ];
    for (fixture, args) in cases {
        for fmt in ["json", "text"] {
            let mut all = vec!["--format", fmt];
            all.extend_from_slice(args);
            let run = |lister: &dyn Lister, threads: usize| {
                let dir = tempfile::tempdir().unwrap();
                copy_dir(&fixture_dir(fixture), dir.path());
                // A lock with real fingerprints, written by the CLI itself.
                assert_eq!(
                    run_cli(&["lock"], dir.path(), &WalkdirLister, Some(1)).code,
                    0
                );
                let out = run_cli(&all, dir.path(), lister, Some(threads));
                (out.code, out.stdout, out.stderr, tree(dir.path()))
            };
            let base = run(&WalkdirLister, 1);
            for (lister, threads) in [
                (&ShuffledLister { seed: 0x9e37_79b9 } as &dyn Lister, 8),
                (&ShuffledLister { seed: 42 }, 1),
                (&WalkdirLister, 8),
            ] {
                assert_eq!(
                    run(lister, threads),
                    base,
                    "{fixture} {all:?} ({threads} threads)"
                );
            }
        }
    }
}

/// 002 T015: `plumb.escalations` is loaded with the corpus; `validate` reports its findings
/// identically under shuffled listings and 1/8 threads. The invoicing corpus with an unsorted
/// (findings, exit 1), a malformed (exit 5) and a canonical (exit 0) escalations file.
#[test]
fn validate_with_escalations_files() {
    fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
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
    for (file, code) in [
        ("escalations-union-merge/unsorted.escalations", 1),
        ("escalations-malformed/malformed.escalations", 5),
        ("escalations-union-merge/canonical.escalations", 0),
    ] {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&fixture_dir("invoicing"), dir.path());
        std::fs::copy(fixture_dir(file), dir.path().join("plumb.escalations")).unwrap();
        for fmt in ["json", "text"] {
            let out = assert_deterministic(&["--format", fmt, "validate"], dir.path());
            assert_eq!(out.code, code, "{file} {fmt}: {}", out.stdout);
            if code != 0 {
                assert!(
                    out.stdout.contains("escalations."),
                    "{file}: {}",
                    out.stdout
                );
            }
        }
    }
}

/// 002 T031 (US1): `escalate` (pair, finding, prune, normalize), `ack` removing an escalation,
/// `rename-id` rewriting escalations, `stale`, `lock`, `validate` and the stop hook on the
/// `escalate-s5` variants: byte-identical output, exit code and written files under shuffled
/// listings and 1 and 8 threads.
#[test]
fn escalation_commands() {
    use common::{ShuffledLister, run_cli};
    use plumb::fs::{Lister, WalkdirLister};
    let q = "Keep 5 or revert to 7?";
    let union = "{\"finding\":{\"path\":\"procedures/disputes.md\",\"rule\":\"constraint.min\",\"value\":\"0\"},\"question\":\"Q?\"}\n{\"plumb_escalations\":1}\n";
    let cases: Vec<(Option<&str>, Option<&str>, Vec<&str>)> = vec![
        (
            None,
            None,
            vec![
                "escalate",
                "proc-archiving#step-1",
                "--on",
                "rule-retention#period",
                "--question",
                q,
            ],
        ),
        (
            Some("blocked-mixed"),
            None,
            vec![
                "escalate",
                "--finding",
                "procedures/refunds.md",
                "--rule",
                "constraint.min",
                "--value",
                "0",
                "--question",
                q,
            ],
        ),
        (
            Some("dependency-changed-again"),
            None,
            vec!["escalate", "--prune"],
        ),
        (
            Some("finding-escalated"),
            Some(union),
            vec!["escalate", "--normalize"],
        ),
        (
            Some("escalated"),
            None,
            vec![
                "ack",
                "proc-archiving#step-1",
                "--on",
                "rule-retention#period",
                "--reason",
                "Decided.",
            ],
        ),
        (
            Some("finding-escalated"),
            None,
            vec!["rename-id", "rule-retention", "rule-records"],
        ),
        (Some("escalated"), None, vec!["stale"]),
        (Some("finding-escalated"), None, vec!["lock"]),
        (Some("finding-escalated"), None, vec!["validate"]),
        (
            Some("finding-escalated"),
            None,
            vec!["hook", "claude", "stop"],
        ),
        (Some("blocked-mixed"), None, vec!["hook", "claude", "stop"]),
        (
            Some("complete-caveat"),
            None,
            vec!["hook", "claude", "stop"],
        ),
        // Spec 005 (T048): the Cursor stop adapter.
        (
            Some("finding-escalated"),
            None,
            vec!["hook", "cursor", "stop"],
        ),
        (Some("blocked-mixed"), None, vec!["hook", "cursor", "stop"]),
        (
            Some("complete-caveat"),
            None,
            vec!["hook", "cursor", "stop"],
        ),
        // US8 (T075): check and status in every state.
        (None, None, vec!["check"]),
        (None, None, vec!["status"]),
        (Some("escalated"), None, vec!["check"]),
        (Some("finding-escalated"), None, vec!["check"]),
        (Some("finding-escalated"), None, vec!["status"]),
        (Some("blocked-mixed"), None, vec!["check"]),
        (Some("blocked-mixed"), None, vec!["status"]),
        (Some("dependency-changed-again"), None, vec!["status"]),
        (Some("complete-caveat"), None, vec!["check"]),
        (Some("complete-caveat"), None, vec!["status"]),
    ];
    for (variant, escalations, args) in cases {
        for fmt in ["json", "text"] {
            let mut all = vec!["--format", fmt];
            all.extend(args.iter().copied());
            let run = |lister: &dyn Lister, threads: usize| {
                let dir = tempfile::tempdir().unwrap();
                copy_dir(&fixture_dir("escalate-s5/base"), dir.path());
                if let Some(v) = variant {
                    copy_dir(&fixture_dir("escalate-s5").join(v), dir.path());
                }
                if let Some(text) = escalations {
                    std::fs::write(dir.path().join("plumb.escalations"), text).unwrap();
                }
                let out = if args[0] == "hook" {
                    let env = plumb::Env {
                        cwd: dir.path().to_path_buf(),
                        lister,
                        threads: Some(threads),
                        claude_project_dir: None,
                        home: None,
                    };
                    let (mut o, mut e) = (Vec::new(), Vec::new());
                    let mut full = vec!["plumb"];
                    full.extend(all.iter().copied());
                    let code = plumb::run_io(full, &env, &mut "{}".as_bytes(), &mut o, &mut e);
                    common::Output {
                        code,
                        stdout: String::from_utf8(o).unwrap(),
                        stderr: String::from_utf8(e).unwrap(),
                    }
                } else {
                    run_cli(&all, dir.path(), lister, Some(threads))
                };
                (out.code, out.stdout, out.stderr, tree(dir.path()))
            };
            let base = run(&WalkdirLister, 1);
            for (lister, threads) in [
                (&ShuffledLister { seed: 0x9e37_79b9 } as &dyn Lister, 8),
                (&ShuffledLister { seed: 42 }, 1),
                (&WalkdirLister, 8),
            ] {
                assert_eq!(
                    run(lister, threads),
                    base,
                    "{variant:?} {all:?} ({threads} threads)"
                );
            }
        }
    }
}

/// US6a (T070): the recorded MCP sessions of the 001-command tools (with their tool lists) and
/// MCP calls on a generated broken corpus, with shuffled listings
/// and 1/8 threads: byte-identical protocol output (`session-truncated` covers the
/// 40,000-character cut).
#[test]
fn mcp_sessions() {
    use mcp_session::{Step, golden, project, serve};
    use plumb::fs::{Lister, WalkdirLister};
    static SHUFFLED_A: common::ShuffledLister = common::ShuffledLister { seed: 0x9e37_79b9 };
    static SHUFFLED_B: common::ShuffledLister = common::ShuffledLister { seed: 42 };
    let variants: [(&'static (dyn Lister + Send + Sync), usize); 4] = [
        (&WalkdirLister, 1),
        (&SHUFFLED_A, 8),
        (&SHUFFLED_B, 1),
        (&WalkdirLister, 8),
    ];
    let run = |dir: &std::path::Path, args: &[&str], steps: Vec<Step>, v: usize| {
        let (lister, threads) = variants[v];
        let s = serve(args, dir, steps, Some(threads), lister);
        assert_eq!(s.code, 0, "{}", s.stderr);
        common::redact_dir(&s.stdout, &[dir], "<DIR>")
    };
    for (name, root) in [
        ("session-initialize", "kb"),
        ("session-validate", "kb"),
        ("session-errors", "missing"),
        ("session-list-changed", "kb"),
        ("session-truncated", "kb"),
        ("session-status", "kb"),
        ("session-check", "kb"),
        ("session-escalate", "kb"),
        ("session-requirements", "kb"),
    ] {
        let outputs: Vec<String> = (0..variants.len())
            .map(|v| {
                let dir = project();
                run(dir.path(), &["--root", root], golden(name, &[]).0, v)
            })
            .collect();
        for o in &outputs[1..] {
            assert_eq!(&outputs[0], o, "{name}");
        }
    }
    let call = |id: u32, tool: &str, args: serde_json::Value| {
        Step::Send(
            serde_json::json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
                               "params": {"name": tool, "arguments": args}})
            .to_string(),
        )
    };
    let dir = common::generated_broken_corpus(5, 1000);
    let outputs: Vec<String> = (0..variants.len())
        .map(|v| {
            let steps = vec![
                Step::Send(r#"{"jsonrpc":"2.0","id":0,"method":"tools/list"}"#.into()),
                call(1, "validate", serde_json::json!({})),
                call(2, "validate", serde_json::json!({"limit": 3})),
                call(3, "stale", serde_json::json!({})),
                call(4, "status", serde_json::json!({})),
                call(5, "check", serde_json::json!({"limit": 2})),
                call(
                    6,
                    "requirements",
                    serde_json::json!({"target": "proc-p000001"}),
                ),
            ];
            run(dir.path(), &[], steps, v)
        })
        .collect();
    let full: serde_json::Value = serde_json::from_str(outputs[0].lines().nth(1).unwrap()).unwrap();
    assert_eq!(full["result"]["structuredContent"]["exit_code"], 1);
    for o in &outputs[1..] {
        assert_eq!(&outputs[0], o, "generated corpus");
    }
}

/// 002 US3 (T050): `stale` (both formats) on every passed-on fixture after the intermediates
/// are acknowledged, and the passed-on `ack` itself (output and written `plumb.acks` under every
/// lister/thread variant).
#[test]
fn passed_on_fixtures() {
    let run = |args: &[&str], dir: &std::path::Path| {
        let out = common::run_cli(args, dir, &plumb::fs::WalkdirLister, None);
        assert_eq!(out.code, 0, "{args:?}: {}", out.stdout);
    };
    // (fixture, overlay, acknowledgements made first, the passed-on ack measured)
    type Ack<'a> = (&'a str, &'a str, Option<&'a str>);
    let cases: [(&str, &str, Vec<Ack>, Ack); 5] = [
        (
            "passed-on-chain",
            "v2",
            vec![("rule-b#reminder", "rule-a#term", None)],
            ("rule-c#escalate", "rule-b#reminder", None),
        ),
        (
            "passed-on-scope",
            "file-also-changed",
            vec![("rule-i#inner", "rule-o#s", None)],
            ("proc-x#b", "rule-i#outer", None),
        ),
        (
            "passed-on-cycle",
            "v2",
            vec![
                ("rule-b#reminder", "rule-a#term", None),
                ("rule-c#interest", "rule-b#reminder", None),
            ],
            ("rule-b#reminder", "rule-c#interest", None),
        ),
        (
            "passed-on-origins",
            "v2",
            vec![
                ("rule-i#s", "rule-o1#s", None),
                ("rule-i#s", "rule-o2#s", None),
            ],
            ("proc-x#step-1", "rule-i#s", Some("rule-o2#s")),
        ),
        (
            "invoicing",
            "../passed-on-s1/changes/standard-term-45",
            vec![(
                "rule-reminders#first-reminder",
                "rule-payment-terms#standard-term",
                None,
            )],
            ("proc-dunning#step-1", "rule-reminders#first-reminder", None),
        ),
    ];
    let ack_args = |(dependent, on, origin): Ack<'_>| {
        let mut v = vec!["ack", dependent, "--on", on, "--reason", "Holds."];
        if let Some(o) = origin {
            v.extend(["--origin", o]);
        }
        v.into_iter().map(String::from).collect::<Vec<_>>()
    };
    for (fixture, overlay, before, measured) in cases {
        let dir = tempfile::tempdir().unwrap();
        let root = fixture_dir(fixture);
        if root.join("base").is_dir() {
            copy_dir(&root.join("base"), dir.path());
            run(&["lock"], dir.path());
            copy_dir(
                &root.join("changes").join(overlay).join("files"),
                dir.path(),
            );
        } else {
            copy_dir(&root, dir.path());
            copy_dir(&root.join(overlay).join("files"), dir.path());
        }
        for a in before {
            let args = ack_args(a);
            run(
                &args.iter().map(String::as_str).collect::<Vec<_>>(),
                dir.path(),
            );
        }
        for fmt in ["json", "text"] {
            let out = assert_deterministic(&["--format", fmt, "stale"], dir.path());
            assert_eq!(out.code, 1, "{fixture} {fmt}: {}", out.stdout);
        }
        let args = ack_args(measured);
        for fmt in ["json", "text"] {
            let mut full = vec!["--format", fmt];
            full.extend(args.iter().map(String::as_str));
            let mut seen: Vec<(i32, String, Option<String>)> = Vec::new();
            for (seed, threads) in [(0u64, 1usize), (0x9e37_79b9, 8), (42, 1), (0, 8)] {
                let copy = tempfile::tempdir().unwrap();
                copy_dir(dir.path(), copy.path());
                let out = if seed == 0 {
                    common::run_cli(&full, copy.path(), &plumb::fs::WalkdirLister, Some(threads))
                } else {
                    common::run_cli(
                        &full,
                        copy.path(),
                        &common::ShuffledLister { seed },
                        Some(threads),
                    )
                };
                assert_eq!(out.code, 0, "{fixture} {fmt}: {}", out.stdout);
                seen.push((
                    out.code,
                    out.stdout,
                    std::fs::read_to_string(copy.path().join("plumb.acks")).ok(),
                ));
            }
            assert!(seen.windows(2).all(|w| w[0] == w[1]), "{fixture} {fmt}");
        }
    }
}

/// US6b (T094): the plugin bundle of both layouts is byte-identical across listings and thread
/// counts (it reads only plumb.toml; the listing must not leak in).
#[test]
fn plugin_bundle() {
    use plumb::fs::WalkdirLister;
    for args in [
        &["plugin", "--project"][..],
        &["plugin", "--layout", "project"][..],
        // Spec 005: through the host registry.
        &["plugin", "--host", "claude-code", "--project"][..],
        &["plugin", "--host", "all", "--layout", "project"][..],
        // Spec 005 US2 (T033): the Codex files.
        &["plugin", "--host", "codex"][..],
        &["plugin", "--host", "copilot"][..],
        &["plugin", "--host", "cursor"][..],
    ] {
        let trees: Vec<std::collections::BTreeMap<String, String>> = [
            (0usize, Some(1usize)),
            (1, Some(8)),
            (2, Some(1)),
            (0, Some(8)),
        ]
        .iter()
        .map(|&(l, threads)| {
            let dir = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(dir.path().join("kb")).unwrap();
            copy_dir(&fixture_dir("invoicing"), &dir.path().join("kb"));
            let listers: [&dyn plumb::fs::Lister; 3] = [
                &WalkdirLister,
                &common::ShuffledLister { seed: 0x9e37_79b9 },
                &common::ShuffledLister { seed: 42 },
            ];
            let mut full = vec!["--root", "kb"];
            full.extend_from_slice(args);
            let out = common::run_cli(&full, dir.path(), listers[l], threads);
            assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
            let mut t = tree(dir.path());
            t.retain(|k, _| !k.starts_with("kb/"));
            t.insert("stdout".into(), out.stdout);
            t
        })
        .collect();
        for t in &trees[1..] {
            assert_eq!(&trees[0], t, "{args:?}");
        }
    }
}

/// 002 T098 (SC-013): the sweep over the 002 commands on one scenario that has everything at
/// once — committed lock and snapshot, an acknowledgement whose review is passed on, an edited
/// regulation section (`plumb_fixtures::scenario`, 300 files): `status`, `check`, `stale`,
/// `stale --baseline` with the baseline's snapshot, `lock --check`, `impact --changed`,
/// `requirements` of a changed address, `guide --check` and the post-edit hook. Byte-identical
/// output and exit code under shuffled listings and 1/8 threads. (MCP sessions, the stop hook,
/// the plugin and the write commands have their own sweeps above and in `hooks.rs`.)
#[test]
fn scenario_sweep_002() {
    use plumb::fs::{Lister, WalkdirLister};
    let s = plumb_fixtures::scenario(1, 300);
    let dir = tempfile::tempdir().unwrap();
    for (rel, text) in s.disk_files() {
        let p = dir.path().join(&rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    // A baseline elsewhere (as CI copies the target branch's lock and snapshot).
    let base = tempfile::tempdir().unwrap();
    std::fs::write(base.path().join("plumb.lock"), &s.lock).unwrap();
    std::fs::write(base.path().join("plumb.snapshot"), &s.snapshot).unwrap();
    let baseline = base.path().join("plumb.lock");
    let baseline = baseline.to_str().unwrap();
    assert_eq!(
        common::run_cli(&["guide"], dir.path(), &WalkdirLister, None).code,
        0
    );
    let stale = assert_deterministic(&["--format", "json", "stale"], dir.path());
    let v: serde_json::Value = serde_json::from_str(&stale.stdout).unwrap();
    let entries = v["result"]["entries"].as_array().unwrap();
    assert!(entries.iter().any(|e| e["passed_on"].is_object()));
    assert!(
        entries
            .iter()
            .any(|e| e["change"]["old"]["text"].is_string())
    );
    let changed = entries
        .iter()
        .find(|e| e["passed_on"].is_null())
        .and_then(|e| e["dependency"].as_str())
        .unwrap()
        .to_string();
    for fmt in ["text", "json"] {
        for args in [
            &["status"][..],
            &["check"],
            &["stale"],
            &["stale", "--baseline", baseline],
            &["lock", "--check"],
            &["impact", "--changed", &s.edited],
            &["requirements", &changed],
            &["guide", "--check"],
        ] {
            let mut full = vec!["--format", fmt];
            full.extend_from_slice(args);
            assert_deterministic(&full, dir.path());
        }
        // The post-edit hook (stdin: the Edit tool's hook input).
        let input = serde_json::json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "Edit",
            "cwd": dir.path(),
            "tool_input": {"file_path": dir.path().join(&s.edited)}
        })
        .to_string();
        let shuffled = [
            common::ShuffledLister { seed: 0x9e37_79b9 },
            common::ShuffledLister { seed: 42 },
        ];
        let listers: [(&dyn Lister, usize); 4] = [
            (&WalkdirLister, 1),
            (&shuffled[0], 8),
            (&shuffled[1], 1),
            (&WalkdirLister, 8),
        ];
        let outs: Vec<(i32, Vec<u8>)> = listers
            .iter()
            .map(|&(lister, threads)| {
                let env = plumb::Env {
                    cwd: dir.path().to_path_buf(),
                    lister,
                    threads: Some(threads),
                    claude_project_dir: None,
                    home: None,
                };
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let code = plumb::run_io(
                    ["plumb", "--format", fmt, "hook", "claude", "post-edit"],
                    &env,
                    &mut input.as_bytes(),
                    &mut out,
                    &mut err,
                );
                (code, out)
            })
            .collect();
        assert!(!outs[0].1.is_empty());
        assert!(outs.windows(2).all(|w| w[0] == w[1]), "post-edit {fmt}");
    }
}

/// 003 US2 (T044, T045): `coverage` in both formats on the coverage fixtures and on a generated
/// corpus (with `--covered`), and the `coverage` MCP session, under shuffled listings and 1/8
/// threads: byte-identical.
#[test]
fn coverage_cases() {
    for (fixture, args) in [
        (
            "invoicing",
            &[
                "coverage",
                "--from",
                "procedure",
                "--from-kind",
                "section",
                "--to",
                "regulation",
                "--covered",
            ][..],
        ),
        (
            "coverage-containment",
            &[
                "coverage",
                "--from",
                "",
                "--to",
                "",
                "--via",
                "class:soft",
                "--via",
                "class:hard",
                "--covered",
            ][..],
        ),
        (
            "coverage-containment",
            &[
                "coverage",
                "--from",
                "",
                "--to",
                "",
                "--direction",
                "downstream",
                "--covered",
            ][..],
        ),
        (
            "nist-slice",
            &[
                "coverage",
                "--from",
                "control",
                "--to",
                "enhancement",
                "--via",
                "enhances",
                "--direction",
                "downstream",
                "--covered",
            ][..],
        ),
        (
            "impact-errors",
            &["coverage", "--from", "", "--to", "", "--covered"][..],
        ),
    ] {
        for fmt in ["json", "text"] {
            let mut full = vec!["--format", fmt];
            full.extend_from_slice(args);
            let out = assert_deterministic(&full, &fixture_dir(fixture));
            assert_eq!(out.code, 0, "{fixture} {args:?}: {}", out.stderr);
        }
    }
    let dir = generated_corpus(3, 1000);
    for (from, to, direction) in [
        ("regulation", "procedure", "downstream"),
        ("procedure", "regulation", "upstream"),
    ] {
        for fmt in ["json", "text"] {
            let out = assert_deterministic(
                &[
                    "--format",
                    fmt,
                    "coverage",
                    "--from",
                    from,
                    "--from-kind",
                    "section",
                    "--to",
                    to,
                    "--direction",
                    direction,
                    "--covered",
                ],
                dir.path(),
            );
            assert_eq!(out.code, 0, "{}", out.stderr);
        }
    }
    // The MCP session, as in `mcp_sessions`.
    use mcp_session::{golden, project, serve};
    use plumb::fs::{Lister, WalkdirLister};
    static SHUFFLED_A: common::ShuffledLister = common::ShuffledLister { seed: 0x9e37_79b9 };
    static SHUFFLED_B: common::ShuffledLister = common::ShuffledLister { seed: 42 };
    let variants: [(&'static (dyn Lister + Send + Sync), usize); 4] = [
        (&WalkdirLister, 1),
        (&SHUFFLED_A, 8),
        (&SHUFFLED_B, 1),
        (&WalkdirLister, 8),
    ];
    let outputs: Vec<String> = variants
        .iter()
        .map(|(lister, threads)| {
            let dir = project();
            let s = serve(
                &["--root", "kb"],
                dir.path(),
                golden("session-coverage", &[]).0,
                Some(*threads),
                *lister,
            );
            assert_eq!(s.code, 0, "{}", s.stderr);
            common::redact_dir(&s.stdout, &[dir.path()], "<DIR>")
        })
        .collect();
    for o in &outputs[1..] {
        assert_eq!(&outputs[0], o, "session-coverage");
    }
}

/// 003 US3 (T054): `ref-profile` on the NIST-like fixtures, invoicing and the generated corpus.
#[test]
fn ref_profile_fixtures_and_generated() {
    for fixture in ["invoicing", "nist-slice", "nist-slice-wrong-enhances"] {
        for fmt in ["json", "text"] {
            for args in [
                &["--format", fmt, "ref-profile"][..],
                &["--format", fmt, "ref-profile", "--ref-type", "enhances"],
            ] {
                assert_deterministic(args, &fixture_dir(fixture));
            }
        }
    }
    let dir = generated_corpus(3, 1000);
    for fmt in ["json", "text"] {
        let out = assert_deterministic(&["--format", fmt, "ref-profile"], dir.path());
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
}

/// 003: `mentions` (default, `--all`, `--touched`, a target) on the mention fixtures and on the
/// generated corpus with mentions; status with its mention counts. Shuffled listing, 1 and 8
/// threads.
#[test]
fn mentions_outputs() {
    for name in [
        "invoicing",
        "mentions-markers",
        "mentions-basic",
        "mentions-names",
    ] {
        let dir = fixture_dir(name);
        for fmt in ["json", "text"] {
            for args in [
                &["mentions"][..],
                &["mentions", "--all"][..],
                &["mentions", "--touched"][..],
                &["status"][..],
            ] {
                let mut full = vec!["--format", fmt];
                full.extend_from_slice(args);
                assert_deterministic(&full, &dir);
            }
        }
    }
    let g = plumb_fixtures::with_mentions(3, 300);
    let dir = tempfile::tempdir().unwrap();
    for (p, c) in &g.files {
        let p = dir.path().join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }
    std::fs::write(dir.path().join("plumb.toml"), &g.schema).unwrap();
    let out = assert_deterministic(&["--format", "json", "mentions", "--all"], dir.path());
    assert_eq!(out.code, 0);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert!(v["result"]["entries"].as_array().unwrap().len() > 20);
}

/// Runs the post-edit hook for `file` in `dir` under the four lister/thread variants and returns
/// the output, after checking that every variant gives the same bytes and exit code.
fn post_edit_deterministic(dir: &std::path::Path, file: &str, fmt: &str) -> String {
    use plumb::fs::{Lister, WalkdirLister};
    let input = serde_json::json!({
        "hook_event_name": "PostToolUse",
        "tool_name": "Edit",
        "cwd": dir,
        "tool_input": {"file_path": dir.join(file)}
    })
    .to_string();
    let shuffled = [
        common::ShuffledLister { seed: 0x9e37_79b9 },
        common::ShuffledLister { seed: 42 },
    ];
    let listers: [(&dyn Lister, usize); 4] = [
        (&WalkdirLister, 1),
        (&shuffled[0], 8),
        (&shuffled[1], 1),
        (&WalkdirLister, 8),
    ];
    let outs: Vec<(i32, Vec<u8>)> = listers
        .iter()
        .map(|&(lister, threads)| {
            let env = plumb::Env {
                cwd: dir.to_path_buf(),
                lister,
                threads: Some(threads),
                claude_project_dir: None,
                home: None,
            };
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = plumb::run_io(
                ["plumb", "--format", fmt, "hook", "claude", "post-edit"],
                &env,
                &mut input.as_bytes(),
                &mut out,
                &mut err,
            );
            (code, out)
        })
        .collect();
    assert!(outs.windows(2).all(|w| w[0] == w[1]), "post-edit {file}");
    String::from_utf8(outs[0].1.clone()).unwrap()
}

/// 003 T066 (Principle I): every new and changed 003 output on one corpus that has all of it —
/// `plumb_fixtures::with_mentions(3, 300)` (names, terms, address mentions) with lock and
/// snapshot committed and one file edited to add mentions: `mentions` with every flag and each
/// kind of target, `coverage` with `--covered`, `ref-profile`, `graph` (file nodes' `fields`),
/// `impact` and `requirements` of mentioned and mentioning items (their mention lists),
/// `status` (mention counts, `link-mentions`), the post-edit hook's mention block (outbound and
/// inbound), and the `mentions` and `ref_profile` MCP sessions (the `coverage` session is in
/// `coverage_cases`). Both formats; shuffled listings, 1 and 8 threads: byte-identical.
#[test]
fn sweep_003() {
    let g = plumb_fixtures::with_mentions(3, 300);
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    for (p, c) in &g.files {
        write(p, c);
    }
    write("plumb.toml", &g.schema);
    write("plumb.lock", &g.lock);
    write("plumb.snapshot", &g.snapshot);
    // The full scan before the edit: a mentioned item and its document, a mentioning section.
    let all = assert_deterministic(&["--format", "json", "mentions", "--all"], dir.path());
    let all: serde_json::Value = serde_json::from_str(&all.stdout).unwrap();
    let entries = all["result"]["entries"].as_array().unwrap();
    let section_target = entries
        .iter()
        .find_map(|m| m["target"].as_str().filter(|t| t.contains('#')))
        .unwrap()
        .to_string();
    let file_target = section_target.split('#').next().unwrap().to_string();
    let section_source = entries
        .iter()
        .find_map(|m| m["source"].as_str().filter(|s| s.contains('#')))
        .unwrap()
        .to_string();
    let source_path = entries[0]["path"].as_str().unwrap().to_string();
    // The edit: a paragraph naming the mentioned section, appended to a file of a document
    // other than its own.
    let edited = g
        .files
        .keys()
        .find(|p| p.starts_with("procedures/") && !p.contains(file_target.as_str()))
        .unwrap()
        .clone();
    let text = format!(
        "{}\nThis now names {section_target} and {file_target}.\n",
        g.files[&edited]
    );
    write(&edited, &text);
    for fmt in ["text", "json"] {
        for args in [
            &["mentions"][..],
            &["mentions", "--all"],
            &["mentions", "--touched"],
            &["mentions", "--touched", "--all"],
            &["mentions", source_path.as_str()],
            &["mentions", "--all", file_target.as_str()],
            &["mentions", section_source.as_str()],
            &["coverage", "--from", "", "--to", "", "--covered"],
            &[
                "coverage",
                "--from",
                "procedure",
                "--from-kind",
                "section",
                "--to",
                "regulation",
                "--covered",
            ],
            &["ref-profile"],
            &["ref-profile", "--ref-type", "requires"],
            &["graph"],
            &["impact", section_target.as_str()],
            &["impact", "--soft", file_target.as_str()],
            &["impact", "--changed", edited.as_str()],
            &["requirements", section_source.as_str()],
            &["requirements", "--soft", edited.as_str()],
            &["status"],
            &["stale"],
        ] {
            let mut full = vec!["--format", fmt];
            full.extend_from_slice(args);
            let out = assert_deterministic(&full, dir.path());
            assert!(out.code < 2, "{full:?}: {}", out.stderr);
        }
        // The post-edit hook on the edited file (outbound) and on the mentioned file (inbound).
        let out = post_edit_deterministic(dir.path(), &edited, fmt);
        assert!(out.contains("Named without a declared reference"), "{out}");
        let target_path = g
            .files
            .iter()
            .find(|(_, c)| c.contains(&format!("id: {file_target}\n")))
            .map(|(p, _)| p.clone())
            .unwrap();
        let out = post_edit_deterministic(dir.path(), &target_path, fmt);
        assert!(!out.is_empty());
    }
    let graph = assert_deterministic(&["--format", "json", "graph"], dir.path());
    let graph: serde_json::Value = serde_json::from_str(&graph.stdout).unwrap();
    assert!(
        graph["result"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["fields"].is_object())
    );

    // The MCP sessions of the new tools, as in `mcp_sessions`.
    use mcp_session::{golden, project, serve};
    use plumb::fs::{Lister, WalkdirLister};
    static SHUFFLED_A: common::ShuffledLister = common::ShuffledLister { seed: 0x9e37_79b9 };
    static SHUFFLED_B: common::ShuffledLister = common::ShuffledLister { seed: 42 };
    let variants: [(&'static (dyn Lister + Send + Sync), usize); 4] = [
        (&WalkdirLister, 1),
        (&SHUFFLED_A, 8),
        (&SHUFFLED_B, 1),
        (&WalkdirLister, 8),
    ];
    for name in ["session-mentions", "session-ref-profile"] {
        let outputs: Vec<String> = variants
            .iter()
            .map(|(lister, threads)| {
                let dir = if name == "session-mentions" {
                    project()
                } else {
                    let d = tempfile::tempdir().unwrap();
                    mcp_session::copy_dir(
                        &mcp_session::fixture_dir("nist-slice-wrong-enhances"),
                        &d.path().join("kb"),
                    );
                    d
                };
                let s = serve(
                    &["--root", "kb"],
                    dir.path(),
                    golden(name, &[]).0,
                    Some(*threads),
                    *lister,
                );
                assert_eq!(s.code, 0, "{}", s.stderr);
                common::redact_dir(&s.stdout, &[dir.path()], "<DIR>")
            })
            .collect();
        assert!(outputs[0].lines().count() > 2, "{name}");
        for o in &outputs[1..] {
            assert_eq!(&outputs[0], o, "{name}");
        }
    }
}

/// 004 T023 (SC-004, FR-006): `plumb view` on invoicing, `view-nist`, `view-edge`,
/// `view-hostile` and the generated 1,000-file corpus, text and JSON, with and without
/// `--no-text` (US7 T061), with `--out` into the run's temporary directory: stdout, exit code
/// and the written file's bytes are identical under the real and shuffled listings and with 1
/// and 8 threads.
#[test]
fn view_outputs() {
    use plumb::fs::WalkdirLister;
    let generated = common::generated_corpus(1, 1000);
    let corpora = [
        fixture_dir("invoicing"),
        fixture_dir("view-nist"),
        fixture_dir("view-edge"),
        fixture_dir("view-hostile"),
        generated.path().to_path_buf(),
    ];
    let out_dir = tempfile::tempdir().unwrap();
    let file = out_dir.path().join("view.html");
    let file_arg = file.to_string_lossy().into_owned();
    for root in &corpora {
        for (format, no_text) in [
            ("text", false),
            ("json", false),
            ("text", true),
            ("json", true),
        ] {
            let mut args = vec!["--format", format, "view", "--out", file_arg.as_str()];
            if no_text {
                args.push("--no-text");
            }
            let runs: Vec<(i32, String, Vec<u8>)> = [
                (0usize, Some(1usize)),
                (1, Some(8)),
                (2, Some(1)),
                (0, Some(8)),
            ]
            .iter()
            .map(|&(l, threads)| {
                let listers: [&dyn plumb::fs::Lister; 3] = [
                    &WalkdirLister,
                    &common::ShuffledLister { seed: 0x9e37_79b9 },
                    &common::ShuffledLister { seed: 42 },
                ];
                let _ = std::fs::remove_file(&file);
                let out = common::run_cli(&args, root, listers[l], threads);
                assert!(out.code == 0 || out.code == 1, "{root:?}: {}", out.stdout);
                (out.code, out.stdout, std::fs::read(&file).unwrap())
            })
            .collect();
            for r in &runs[1..] {
                assert_eq!(runs[0].0, r.0, "{root:?} {format} {no_text}: exit code");
                assert_eq!(runs[0].1, r.1, "{root:?} {format} {no_text}: stdout");
                assert!(
                    runs[0].2 == r.2,
                    "{root:?} {format} {no_text}: the view file differs"
                );
            }
        }
    }
}

/// Spec 005 US1 (T025): `plumb hook gemini post-edit|stop` in each outcome and `plumb plugin
/// --host gemini` (write, then `--check`), in both formats: byte-identical output, exit code
/// and written files under shuffled listings and 1 and 8 threads, each run on a fresh copy.
#[test]
fn gemini_host() {
    use common::ShuffledLister;
    use plumb::fs::{Lister, WalkdirLister};
    // (setup, global options, command, stdin)
    type Setup = fn(&std::path::Path);
    let invoicing_edited: Setup = |d| {
        copy_dir(&fixture_dir("invoicing"), &mkdir(&d.join("kb")));
        let f = d.join("kb/rules/payment-terms.md");
        let t = std::fs::read_to_string(&f).unwrap();
        std::fs::write(&f, t.replace("within 30 days", "within 14 days")).unwrap();
    };
    let invoicing_no_lock: Setup = |d| {
        copy_dir(&fixture_dir("invoicing"), &mkdir(&d.join("kb")));
        std::fs::remove_file(d.join("kb/plumb.lock")).unwrap();
    };
    let s5_blocked: Setup = |d| s5_copy(d, "blocked-mixed");
    let s5_waiting: Setup = |d| s5_copy(d, "finding-escalated");
    let s5_caveat: Setup = |d| s5_copy(d, "complete-caveat");
    let example: Setup = |d| {
        mkdir(&d.join("kb"));
        std::fs::write(d.join("kb/plumb.toml"), plumb_fixtures::EXAMPLE_SCHEMA).unwrap();
    };
    let post = |d: &std::path::Path| {
        serde_json::json!({
            "cwd": d,
            "hook_event_name": "AfterTool",
            "tool_name": "replace",
            "tool_input": {"file_path": d.join("kb/rules/payment-terms.md")}
        })
        .to_string()
    };
    let stop = |_: &std::path::Path| {
        "{\"hook_event_name\":\"AfterAgent\",\"stop_hook_active\":false}".to_string()
    };
    let none = |_: &std::path::Path| String::new();
    type Stdin = fn(&std::path::Path) -> String;
    let kb: &[&str] = &["--root", "kb"];
    let cases: Vec<(Setup, &[&str], &[&str], Stdin)> = vec![
        (invoicing_edited, kb, &["hook", "gemini", "post-edit"], post),
        (
            invoicing_no_lock,
            kb,
            &["hook", "gemini", "post-edit"],
            post,
        ),
        (invoicing_edited, kb, &["hook", "gemini", "stop"], stop),
        (invoicing_no_lock, kb, &["hook", "gemini", "stop"], stop),
        (s5_blocked, &[], &["hook", "gemini", "stop"], stop),
        (s5_waiting, &[], &["hook", "gemini", "stop"], stop),
        (s5_caveat, &[], &["hook", "gemini", "stop"], stop),
        (example, kb, &["plugin", "--host", "gemini"], none),
        (
            example,
            kb,
            &["plugin", "--host", "gemini", "--check"],
            none,
        ),
    ];
    for (setup, global, args, stdin) in cases {
        for fmt in ["json", "text"] {
            let run = |lister: &dyn Lister, threads: usize| {
                let tmp = tempfile::tempdir().unwrap();
                let d = tmp.path().canonicalize().unwrap();
                setup(&d);
                let env = plumb::Env {
                    cwd: d.clone(),
                    lister,
                    threads: Some(threads),
                    claude_project_dir: None,
                    home: None,
                };
                let mut full = vec!["plumb", "--format", fmt];
                full.extend_from_slice(global);
                full.extend_from_slice(args);
                let (mut o, mut e) = (Vec::new(), Vec::new());
                let input = stdin(&d);
                let code = plumb::run_io(full, &env, &mut input.as_bytes(), &mut o, &mut e);
                let clean = |b: Vec<u8>| {
                    String::from_utf8(b)
                        .unwrap()
                        .replace(&*d.to_string_lossy(), "<dir>")
                };
                (code, clean(o), clean(e), tree(&d))
            };
            let base = run(&WalkdirLister, 1);
            assert!(!base.1.is_empty(), "{args:?} {fmt}: no output");
            for (lister, threads) in [
                (&ShuffledLister { seed: 0x9e37_79b9 } as &dyn Lister, 8),
                (&ShuffledLister { seed: 42 }, 1),
                (&WalkdirLister, 8),
            ] {
                assert_eq!(
                    run(lister, threads),
                    base,
                    "{args:?} {fmt} ({threads} threads)"
                );
            }
        }
    }
}

fn mkdir(p: &std::path::Path) -> std::path::PathBuf {
    std::fs::create_dir_all(p).unwrap();
    p.to_path_buf()
}

fn s5_copy(d: &std::path::Path, variant: &str) {
    copy_dir(&fixture_dir("escalate-s5/base"), d);
    copy_dir(&fixture_dir("escalate-s5").join(variant), d);
}

/// Spec 005 US3 (T041): `plumb hook copilot stop` (blocked, complete, input error, both
/// formats) and the Claude Code adapter's silent run under Copilot are byte-identical, with the
/// same files written, under shuffled listings and 1/8 threads, on fresh copies.
#[test]
fn copilot_stop_outputs() {
    use plumb::fs::{Lister, WalkdirLister};
    let payloads =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hosts/copilot/payloads");
    let read = |name: &str| std::fs::read_to_string(payloads.join(name)).unwrap();
    let shuffled = [
        common::ShuffledLister { seed: 0x9e37_79b9 },
        common::ShuffledLister { seed: 42 },
    ];
    let listers: [(&dyn Lister, usize); 4] = [
        (&WalkdirLister, 1),
        (&shuffled[0], 8),
        (&shuffled[1], 1),
        (&WalkdirLister, 8),
    ];
    let cases: [(&str, &str, &str); 4] = [
        ("payment-terms-limits", "copilot", "agent_stop.json"),
        ("new-file", "copilot", "agent_stop.json"),
        ("new-file", "copilot", "not_json.txt"),
        ("new-file", "claude", "claude_stop_with_timestamp.json"),
    ];
    for (edit, host, payload) in cases {
        for fmt in ["text", "json"] {
            let runs: Vec<(i32, String, std::collections::BTreeMap<String, String>)> = listers
                .iter()
                .map(|&(lister, threads)| {
                    let p = common::hosts::project(Some(edit));
                    if host == "claude" {
                        let out = common::run_cli(
                            &["--root", "kb", "plugin", "--host", "copilot"],
                            &p.root,
                            &WalkdirLister,
                            None,
                        );
                        assert_eq!(out.code, 0, "{}", out.stdout);
                    }
                    // the path as the inside of a JSON string (a Windows path's `\` escaped)
                    let cwd = serde_json::to_string(&p.root.to_string_lossy()).unwrap();
                    let stdin = read(payload).replace("{CWD}", &cwd[1..cwd.len() - 1]);
                    let env = plumb::Env {
                        cwd: p.root.clone(),
                        lister,
                        threads: Some(threads),
                        claude_project_dir: None,
                        home: None,
                    };
                    let (mut out, mut err) = (Vec::new(), Vec::new());
                    let code = plumb::run_io(
                        [
                            "plumb", "--format", fmt, "--root", "kb", "hook", host, "stop",
                        ],
                        &env,
                        &mut stdin.as_bytes(),
                        &mut out,
                        &mut err,
                    );
                    let mut t = tree(&p.root);
                    t.retain(|k, _| !k.starts_with(".git/"));
                    let text = String::from_utf8(out).unwrap();
                    (code, text.replace(&*p.root.to_string_lossy(), "<root>"), t)
                })
                .collect();
            for r in &runs[1..] {
                assert_eq!(&runs[0], r, "{edit} {host} {payload} {fmt}");
            }
        }
    }
}

/// Spec 005 US2 (T033): `plumb hook codex post-edit` (a two-file patch: the joined texts) and
/// `plumb hook codex stop` (blocked, and complete with its lock written), in both formats:
/// byte-identical stdout, exit code and written files under shuffled listings and 1/8 threads.
#[test]
fn codex_hooks() {
    use common::hosts::{apply_edit, project};
    use plumb::fs::{Lister, WalkdirLister};
    let shuffled = [
        common::ShuffledLister { seed: 0x9e37_79b9 },
        common::ShuffledLister { seed: 42 },
    ];
    let listers: [(&dyn Lister, usize); 4] = [
        (&WalkdirLister, 1),
        (&shuffled[0], 8),
        (&shuffled[1], 1),
        (&WalkdirLister, 8),
    ];
    let patch = "*** Begin Patch\n*** Update File: kb/rules/retention.md\n@@\n-a\n+b\n*** Update File: kb/rules/payment-terms.md\n@@\n-a\n+b\n*** End Patch\n";
    for fmt in ["text", "json"] {
        for (event, edit) in [
            ("post-edit", "two-files"),
            ("stop", "two-files"),
            ("stop", "outside-corpus"),
        ] {
            let runs: Vec<(i32, String, std::collections::BTreeMap<String, String>)> = listers
                .iter()
                .map(|&(lister, threads)| {
                    let p = project(None);
                    apply_edit(&p, edit);
                    let stdin = serde_json::json!({
                        "hook_event_name": if event == "stop" { "Stop" } else { "PostToolUse" },
                        "cwd": p.root,
                        "tool_name": "apply_patch",
                        "tool_input": {"command": patch}
                    })
                    .to_string();
                    let env = plumb::Env {
                        cwd: p.root.clone(),
                        lister,
                        threads: Some(threads),
                        claude_project_dir: None,
                        home: None,
                    };
                    let root = p.root.to_str().unwrap().to_string();
                    let (mut out, mut err) = (Vec::new(), Vec::new());
                    let code = plumb::run_io(
                        [
                            "plumb",
                            "--format",
                            fmt,
                            "--project-dir",
                            &root,
                            "--root",
                            "kb",
                            "hook",
                            "codex",
                            event,
                        ],
                        &env,
                        &mut stdin.as_bytes(),
                        &mut out,
                        &mut err,
                    );
                    let stdout = String::from_utf8(out).unwrap().replace(&root, "<root>");
                    let mut files = tree(&p.kb);
                    files.retain(|k, _| k.starts_with("plumb."));
                    (code, stdout, files)
                })
                .collect();
            assert!(!runs[0].1.is_empty() && runs[0].1 != "{}\n" || edit == "outside-corpus");
            for r in &runs[1..] {
                assert_eq!(&runs[0], r, "{fmt} {event} {edit}");
            }
        }
    }
}

/// Spec 005 T065: `plumb plugin --host all` (write, then `--check`, plugin and project layouts)
/// and `plumb hook cursor stop` (blocked, complete, input error) in both formats: byte-identical
/// output, exit code and written files under shuffled listings and 1 and 8 threads, repeated on
/// fresh copies. (Gemini and Copilot have their own sweeps above.)
#[test]
fn all_hosts_and_cursor_stop() {
    use plumb::fs::{Lister, WalkdirLister};
    let payloads =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hosts/cursor/payloads");
    let shuffled = [
        common::ShuffledLister { seed: 0x9e37_79b9 },
        common::ShuffledLister { seed: 42 },
    ];
    let listers: [(&dyn Lister, usize); 5] = [
        (&WalkdirLister, 1),
        (&shuffled[0], 8),
        (&shuffled[1], 1),
        (&WalkdirLister, 8),
        (&WalkdirLister, 1),
    ];
    // (edit applied to the locked invoicing copy, arguments after `--root kb`, payload file,
    // whether `plugin --host all` runs first)
    type Case<'a> = (Option<&'a str>, &'a [&'a str], Option<&'a str>, bool);
    let cases: [Case; 8] = [
        (None, &["plugin", "--host", "all"], None, false),
        (None, &["plugin", "--host", "all", "--check"], None, true),
        (
            None,
            &["plugin", "--host", "all", "--layout", "project", "--check"],
            None,
            true,
        ),
        (
            Some("payment-terms-limits"),
            &["hook", "cursor", "stop"],
            Some("stop_completed.json"),
            false,
        ),
        (
            Some("new-file"),
            &["hook", "cursor", "stop"],
            Some("stop_completed.json"),
            false,
        ),
        (
            None,
            &["hook", "cursor", "stop"],
            Some("not_json.txt"),
            false,
        ),
        (
            Some("new-file"),
            &["hook", "claude", "stop"],
            Some("claude_stop_from_cursor.json"),
            true,
        ),
        (
            Some("payment-terms-limits"),
            &["hook", "cursor", "stop"],
            Some("stop_continued.json"),
            true,
        ),
    ];
    for (edit, args, payload, generate_first) in cases {
        for fmt in ["text", "json"] {
            let runs: Vec<(i32, String, std::collections::BTreeMap<String, String>)> = listers
                .iter()
                .map(|&(lister, threads)| {
                    let p = common::hosts::project(edit);
                    if generate_first {
                        let out = common::run_cli(
                            &["--root", "kb", "plugin", "--host", "all"],
                            &p.root,
                            &WalkdirLister,
                            None,
                        );
                        assert_eq!(out.code, 0, "{}", out.stdout);
                    }
                    let root = p.root.to_string_lossy().to_string();
                    let stdin = payload.map_or(String::new(), |f| {
                        std::fs::read_to_string(payloads.join(f))
                            .unwrap()
                            .replace("{CWD}", &root)
                            .replace("{ROOT}", &root)
                    });
                    let env = plumb::Env {
                        cwd: p.root.clone(),
                        lister,
                        threads: Some(threads),
                        claude_project_dir: None,
                        home: None,
                    };
                    let mut full = vec!["plumb", "--format", fmt, "--root", "kb"];
                    full.extend_from_slice(args);
                    let (mut out, mut err) = (Vec::new(), Vec::new());
                    let code = plumb::run_io(full, &env, &mut stdin.as_bytes(), &mut out, &mut err);
                    let mut t = tree(&p.root);
                    t.retain(|k, _| !k.starts_with(".git/"));
                    let text = String::from_utf8(out).unwrap();
                    (code, text.replace(&root, "<root>"), t)
                })
                .collect();
            assert!(!runs[0].1.is_empty() || args[0] == "hook", "{args:?} {fmt}");
            for r in &runs[1..] {
                assert_eq!(&runs[0], r, "{edit:?} {args:?} {payload:?} {fmt}");
            }
        }
    }
}

/// 004 T069 (SC-004): the determinism sweep of `plumb view` over every fixture corpus (each
/// `tests/fixtures/<name>/` with a `plumb.toml`) and every `view-edge` variant schema, default
/// and `--no-text`, text and JSON, with `--out` into the run's temporary directory: exit code,
/// stdout and the written file (or its absence) are identical under the real and shuffled
/// listings and with 1 and 8 threads.
#[test]
fn sweep_004() {
    use plumb::fs::WalkdirLister;
    let fixtures = fixture_dir("invoicing").parent().unwrap().to_path_buf();
    let mut corpora: Vec<std::path::PathBuf> = std::fs::read_dir(&fixtures)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("plumb.toml").is_file())
        .collect();
    corpora.sort();
    assert!(corpora.len() >= 29, "{} corpora", corpora.len());
    // The `view-edge` variants: a copy with `variants/<name>.toml` as its `plumb.toml`.
    let variants_dir = tempfile::tempdir().unwrap();
    let mut variants: Vec<String> = std::fs::read_dir(fixture_dir("view-edge").join("variants"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    variants.sort();
    assert!(variants.len() >= 7, "{variants:?}");
    for v in &variants {
        let to = variants_dir.path().join(v.trim_end_matches(".toml"));
        copy_dir(&fixture_dir("view-edge"), &to);
        std::fs::copy(
            fixture_dir("view-edge").join("variants").join(v),
            to.join("plumb.toml"),
        )
        .unwrap();
        corpora.push(to);
    }
    let out_dir = tempfile::tempdir().unwrap();
    let file = out_dir.path().join("view.html");
    let file_arg = file.to_string_lossy().into_owned();
    let mut written = 0;
    for root in &corpora {
        for format in ["text", "json"] {
            for no_text in [false, true] {
                let mut args = vec!["--format", format, "view", "--out", file_arg.as_str()];
                if no_text {
                    args.push("--no-text");
                }
                let runs: Vec<(i32, String, Option<Vec<u8>>)> =
                    [(0usize, 1usize), (1, 8), (2, 1), (0, 8)]
                        .iter()
                        .map(|&(l, threads)| {
                            let listers: [&dyn plumb::fs::Lister; 3] = [
                                &WalkdirLister,
                                &common::ShuffledLister { seed: 0x9e37_79b9 },
                                &common::ShuffledLister { seed: 42 },
                            ];
                            let _ = std::fs::remove_file(&file);
                            let out = common::run_cli(&args, root, listers[l], Some(threads));
                            assert!([0, 1, 3, 5].contains(&out.code), "{root:?}: {}", out.stdout);
                            (out.code, out.stdout, std::fs::read(&file).ok())
                        })
                        .collect();
                for r in &runs[1..] {
                    assert_eq!(runs[0].0, r.0, "{root:?} {format} {no_text}: exit code");
                    assert_eq!(runs[0].1, r.1, "{root:?} {format} {no_text}: stdout");
                    assert!(
                        runs[0].2 == r.2,
                        "{root:?} {format} {no_text}: the view file differs"
                    );
                }
                written += usize::from(runs[0].2.is_some());
            }
        }
    }
    // Most corpora are views (a corpus with schema errors writes nothing, exit 3).
    assert!(
        written * 2 > corpora.len() * 4,
        "{written} of {}",
        corpora.len() * 4
    );
}

/// 006 Polish (T068), part of `sweep_006`: the read-only outputs not swept by the stories, on
/// the onboarding fixture (validation, graph, status, staleness, lock check, review) and on the
/// schema-error fixtures 006 added (numberings, the names table form) and `new-root-dir`.
fn sweep_006_polish() {
    for fmt in ["json", "text"] {
        for args in [
            &["validate"][..],
            &["graph"][..],
            &["status"][..],
            &["stale"][..],
            &["lock", "--check"][..],
            &["check"][..],
        ] {
            let mut full = vec!["--format", fmt];
            full.extend_from_slice(args);
            assert_deterministic(&full, &fixture_dir("onboarding"));
        }
        let mut cases: Vec<String> = Vec::new();
        for dir in ["numbering-schema-errors", "mentions-schema-errors"] {
            for e in std::fs::read_dir(fixture_dir(dir)).unwrap() {
                let p = e.unwrap().path();
                if p.join("plumb.toml").is_file() {
                    cases.push(format!(
                        "{dir}/{}",
                        p.file_name().unwrap().to_string_lossy()
                    ));
                }
            }
        }
        cases.push("new-root-dir".to_string());
        cases.sort();
        for case in &cases {
            for args in [&["validate"][..], &["mentions", "--all"][..]] {
                let mut full = vec!["--format", fmt];
                full.extend_from_slice(args);
                assert_deterministic(&full, &fixture_dir(case));
            }
        }
    }
}

/// 006 US4 (T050), part of `sweep_006`: `mentions --review` output, and the bytes `mentions
/// --apply` writes (a full and a partial review file) and its output, identical under shuffled
/// listings and 1/8 threads.
fn sweep_006_us4() {
    use plumb::fs::WalkdirLister;
    for fmt in ["json", "text"] {
        for fixture in ["review-apply", "onboarding"] {
            assert_deterministic(
                &["--format", fmt, "mentions", "--review"],
                &fixture_dir(fixture),
            );
        }
        for review in [
            "review.jsonl",
            "review-partial.jsonl",
            "bad-reviews/several.jsonl",
        ] {
            let runs: Vec<(i32, String, std::collections::BTreeMap<String, String>)> = [
                (0usize, Some(1usize)),
                (1, Some(8)),
                (2, Some(1)),
                (0, Some(8)),
            ]
            .iter()
            .map(|&(l, threads)| {
                let dir = tempfile::tempdir().unwrap();
                copy_dir(&fixture_dir("review-apply"), dir.path());
                let listers: [&dyn plumb::fs::Lister; 3] = [
                    &WalkdirLister,
                    &common::ShuffledLister { seed: 0x9e37_79b9 },
                    &common::ShuffledLister { seed: 42 },
                ];
                let out = common::run_cli(
                    &["--format", fmt, "mentions", "--apply", review],
                    dir.path(),
                    listers[l],
                    threads,
                );
                (out.code, out.stdout, tree(dir.path()))
            })
            .collect();
            assert!(runs.windows(2).all(|w| w[0] == w[1]), "{fmt} {review}");
        }
    }
}

/// 006 `sweep_006` (each story adds its fixtures and outputs). US1 (T025): `validate`, `graph`,
/// `mentions --all` and `status` on the instruction-file fixtures (`instruction-files`,
/// `managed-block-broken`), and `plumb plugin --host all` with the instruction files in the
/// corpus (first block writes into a locked `AGENTS.md` and `GEMINI.md`, refreshing
/// `plumb.lock` and `plumb.snapshot`), each variant on a fresh copy: exit code, output and every
/// written byte identical under shuffled listings and 1/8 threads. US2 (T032): the same four
/// outputs on `path-mentions`, plus `mentions --all`, `impact` of a path-mentioned document
/// (inbound path mentions) and `requirements` of an instruction file on `onboarding`.
#[test]
fn sweep_006() {
    use plumb::fs::WalkdirLister;
    sweep_006_us4();
    sweep_006_polish();
    for fmt in ["json", "text"] {
        for args in [
            &["mentions", "--all"][..],
            &["impact", "register-decisions"][..],
            &["requirements", "CLAUDE.md"][..],
        ] {
            let mut full = vec!["--format", fmt];
            full.extend_from_slice(args);
            assert_deterministic(&full, &fixture_dir("onboarding"));
        }
    }
    for fixture in ["instruction-files", "managed-block-broken", "path-mentions"] {
        for fmt in ["json", "text"] {
            for args in [
                &["validate"][..],
                &["graph"][..],
                &["mentions", "--all"][..],
                &["status"][..],
            ] {
                let mut full = vec!["--format", fmt];
                full.extend_from_slice(args);
                assert_deterministic(&full, &fixture_dir(fixture));
            }
        }
    }
    // US6 (T066): entry addresses — graph, lock check, mentions, impact and requirements of
    // entries, coverage with entry selectors, and the findings of the error fixture.
    for fixture in ["entries", "entries-errors"] {
        for fmt in ["json", "text"] {
            for args in [
                &["validate"][..],
                &["graph"][..],
                &["lock", "--check"][..],
                &["stale"][..],
                &["mentions", "--all"][..],
                &["status"][..],
                &["impact", "register-decisions@ADR-12"][..],
                &["requirements", "pol-retention#scope"][..],
                &["impact", "register-decisions@ADR-7"][..],
                &[
                    "coverage",
                    "--from=register",
                    "--from-kind=entry",
                    "--to=rule",
                    "--covered",
                ][..],
            ] {
                let mut full = vec!["--format", fmt];
                full.extend_from_slice(args);
                assert_deterministic(&full, &fixture_dir(fixture));
            }
        }
    }
    // Writes: `link` from an entry, `rename-id` of an entry, `lock`, in any listing order.
    for args in [
        &[
            "link",
            "register-decisions@ADR-12",
            "requires",
            "rule-logging#scope",
        ][..],
        &[
            "rename-id",
            "register-decisions@ADR-12",
            "register-decisions@ADR-120",
        ][..],
    ] {
        let written: Vec<std::collections::BTreeMap<String, String>> =
            [(0usize, Some(1usize)), (1, Some(8)), (2, Some(1))]
                .iter()
                .map(|&(l, threads)| {
                    let dir = tempfile::tempdir().unwrap();
                    copy_dir(&fixture_dir("entries"), dir.path());
                    let listers: [&dyn plumb::fs::Lister; 3] = [
                        &WalkdirLister,
                        &common::ShuffledLister { seed: 0x9e37_79b9 },
                        &common::ShuffledLister { seed: 42 },
                    ];
                    let out = common::run_cli(args, dir.path(), listers[l], threads);
                    assert_eq!(out.code, 0, "{args:?}: {}", out.stdout);
                    let out = common::run_cli(&["lock"], dir.path(), listers[l], threads);
                    assert_eq!(out.code, 0, "{args:?}: {}", out.stdout);
                    [
                        "docs/decisions.md",
                        "policies/retention.md",
                        "plumb.lock",
                        "plumb.snapshot",
                    ]
                    .iter()
                    .map(|f| {
                        (
                            f.to_string(),
                            std::fs::read_to_string(dir.path().join(f)).unwrap(),
                        )
                    })
                    .collect()
                })
                .collect();
        assert!(written.windows(2).all(|w| w[0] == w[1]), "{args:?}");
    }
    // US3 (T041): not-a-link records (canonical, union-merged, malformed) and scoped names.
    for fixture in [
        "notlinks-basic",
        "notlinks-union-merge",
        "notlinks-malformed",
        "names-scoped",
    ] {
        for fmt in ["json", "text"] {
            for args in [
                &["mentions"][..],
                &["mentions", "--all"][..],
                &["status"][..],
                &["impact", "def-glossary"][..],
                &["requirements", "policies-retention"][..],
            ] {
                let mut full = vec!["--format", fmt];
                full.extend_from_slice(args);
                assert_deterministic(&full, &fixture_dir(fixture));
            }
        }
    }
    // Writes: `notlink --normalize` of a union-merged file and `notlink` in any listing order
    // write the same bytes.
    for args in [
        &["notlink", "--normalize"][..],
        &[
            "notlink",
            "policies-retention#scope",
            "def-ledger",
            "--text",
            "Ledger",
            "--reason",
            "the book",
        ][..],
    ] {
        let written: Vec<String> = [(0usize, Some(1usize)), (1, Some(8)), (2, Some(1))]
            .iter()
            .map(|&(l, threads)| {
                let dir = tempfile::tempdir().unwrap();
                copy_dir(&fixture_dir("notlinks-union-merge"), dir.path());
                let listers: [&dyn plumb::fs::Lister; 3] = [
                    &WalkdirLister,
                    &common::ShuffledLister { seed: 0x9e37_79b9 },
                    &common::ShuffledLister { seed: 42 },
                ];
                let out = common::run_cli(args, dir.path(), listers[l], threads);
                assert_eq!(out.code, 0, "{args:?}: {}", out.stdout);
                std::fs::read_to_string(dir.path().join("plumb.notlinks")).unwrap()
            })
            .collect();
        assert!(written.windows(2).all(|w| w[0] == w[1]), "{args:?}");
    }
    for fmt in ["json", "text"] {
        let trees: Vec<std::collections::BTreeMap<String, String>> = [
            (0usize, Some(1usize)),
            (1, Some(8)),
            (2, Some(1)),
            (0, Some(8)),
        ]
        .iter()
        .map(|&(l, threads)| {
            let dir = tempfile::tempdir().unwrap();
            copy_dir(&fixture_dir("instruction-files"), dir.path());
            std::fs::write(
                dir.path().join("AGENTS.md"),
                "---\nid: agent-agents\ntype: instructions\ntitle: Agent instructions\n---\n# Agent instructions\n\n## Workflow\n<!-- plumb:anchor workflow -->\n\nRun the checks.",
            )
            .unwrap();
            std::fs::write(
                dir.path().join("GEMINI.md"),
                "---\nid: agent-gemini\ntype: instructions\ntitle: Gemini instructions\n---\n# Gemini instructions\n",
            )
            .unwrap();
            let listers: [&dyn plumb::fs::Lister; 3] = [
                &WalkdirLister,
                &common::ShuffledLister { seed: 0x9e37_79b9 },
                &common::ShuffledLister { seed: 42 },
            ];
            let lock = common::run_cli(&["lock"], dir.path(), listers[l], threads);
            assert_eq!(lock.code, 0, "{}", lock.stdout);
            let out = common::run_cli(
                &["--format", fmt, "plugin", "--host", "all"],
                dir.path(),
                listers[l],
                threads,
            );
            assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
            assert!(out.stdout.contains("plumb.lock"), "{}", out.stdout);
            let mut t = tree(dir.path());
            t.insert("stdout".into(), out.stdout);
            t
        })
        .collect();
        for t in &trees[1..] {
            assert_eq!(&trees[0], t, "{fmt}");
        }
    }
}

/// 006 `sweep_006`, US5 (T059): numberings. On `numbering` (with and without the
/// `undefined = "finding"` variant for `adr`) and `onboarding`: `validate`, `mentions`,
/// `mentions --all`, `status`, `impact` of a register and `requirements` of a citing policy,
/// text and JSON, identical under shuffled listings and 1/8 threads; `notlink` on an undefined
/// citation writes the same bytes in any listing order; and the same corpus with CRLF line
/// endings gives the same `mentions --all` and `validate` output.
#[test]
fn sweep_006_us5() {
    use plumb::fs::WalkdirLister;
    let variant = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("numbering"), variant.path());
    std::fs::copy(
        fixture_dir("numbering").join("variants/adr-finding.toml"),
        variant.path().join("plumb.toml"),
    )
    .unwrap();
    let roots = [
        (fixture_dir("numbering"), "pol-retention"),
        (variant.path().to_path_buf(), "pol-retention"),
        (fixture_dir("onboarding"), "policies/access-invoice-0010.md"),
    ];
    for (root, citing) in &roots {
        for fmt in ["json", "text"] {
            for args in [
                &["validate"][..],
                &["mentions"][..],
                &["mentions", "--all"][..],
                &["status"][..],
                &["impact", "register-decisions"][..],
                &["requirements", citing][..],
            ] {
                let mut full = vec!["--format", fmt];
                full.extend_from_slice(args);
                assert_deterministic(&full, root);
            }
        }
    }
    let args = [
        "notlink",
        "pol-retention#scope",
        "adr:ADR-100",
        "--text",
        "ADR-100",
        "--reason",
        "reserved",
    ];
    let written: Vec<String> = [(0usize, Some(1usize)), (1, Some(8)), (2, Some(1))]
        .iter()
        .map(|&(l, threads)| {
            let dir = tempfile::tempdir().unwrap();
            copy_dir(&fixture_dir("numbering"), dir.path());
            let listers: [&dyn plumb::fs::Lister; 3] = [
                &WalkdirLister,
                &common::ShuffledLister { seed: 0x9e37_79b9 },
                &common::ShuffledLister { seed: 42 },
            ];
            let out = common::run_cli(&args, dir.path(), listers[l], threads);
            assert_eq!(out.code, 0, "{}", out.stdout);
            std::fs::read_to_string(dir.path().join("plumb.notlinks")).unwrap()
        })
        .collect();
    assert!(written.windows(2).all(|w| w[0] == w[1]));
    assert!(
        written[0].contains("\"to\":\"adr:ADR-100\""),
        "{}",
        written[0]
    );
    // CRLF: the same positions and results.
    let crlf = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("numbering"), crlf.path());
    fn to_crlf(dir: &std::path::Path) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                to_crlf(&p);
            } else if p.extension().is_some_and(|x| x == "md") {
                let t = std::fs::read_to_string(&p).unwrap();
                std::fs::write(&p, t.replace('\n', "\r\n")).unwrap();
            }
        }
    }
    to_crlf(crlf.path());
    for args in [
        &["--format", "json", "mentions", "--all"][..],
        &["--format", "json", "validate"],
    ] {
        let lf = common::run_cli(args, &fixture_dir("numbering"), &WalkdirLister, Some(1));
        let cr = common::run_cli(args, crlf.path(), &WalkdirLister, Some(1));
        assert_eq!((lf.code, &lf.stdout), (cr.code, &cr.stdout), "{args:?}");
    }
}

/// 007 Polish (T029; spec FR-033, SC-007): on `register-precision` with each schema (`plumb.toml`
/// and the four `variants/`) and on `register-precision-errors`, every command of 007
/// contracts/cli.md "Commands" whose output can change — validation, the stop and post-edit
/// hooks, `lock --check`, `mentions` (all modes), `status`, `impact`, `requirements`, `graph`,
/// `view`, `stale`, `coverage` with entry selectors and `guide` — in both formats, identical under
/// shuffled listings and 1/8 threads; and the bytes `link` (from and to an emphasis-line entry),
/// `rename-id` of an entry and `lock` write, in any listing order.
#[test]
fn sweep_007() {
    use plumb::fs::WalkdirLister;
    let precision = fixture_dir("register-precision");
    let copies = tempfile::tempdir().unwrap();
    let mut roots: Vec<(String, std::path::PathBuf)> = Vec::new();
    for variant in ["plumb", "none", "us1", "us2", "us3"] {
        let to = copies.path().join(variant);
        copy_dir(&precision, &to);
        if variant != "plumb" {
            std::fs::copy(
                precision.join("variants").join(format!("{variant}.toml")),
                to.join("plumb.toml"),
            )
            .unwrap();
        }
        roots.push((variant.to_string(), to));
    }
    roots.push((
        "errors".to_string(),
        fixture_dir("register-precision-errors"),
    ));
    let out_dir = tempfile::tempdir().unwrap();
    let view_file = out_dir.path().join("view.html");
    let view_arg = view_file.to_string_lossy().into_owned();
    for (name, root) in &roots {
        for fmt in ["json", "text"] {
            for args in [
                &["validate"][..],
                &["check"][..],
                &["hook", "claude", "stop"][..],
                &["lock", "--check"][..],
                &["mentions"][..],
                &["mentions", "--all"][..],
                &["mentions", "--review"][..],
                &["status"][..],
                &["graph"][..],
                &["stale"][..],
                &["impact", "decisions-log"][..],
                &["impact", "billing-decisions"][..],
                &["impact", "billing-decisions@RFC-12"][..],
                &["requirements", "policy-retention"][..],
                &["requirements", "billing-guide-invoicing"][..],
                &[
                    "coverage",
                    "--from=billing",
                    "--from-kind=entry",
                    "--to=policy",
                    "--covered",
                ][..],
            ] {
                let mut full = vec!["--format", fmt];
                full.extend_from_slice(args);
                assert_deterministic(&full, root);
            }
            for file in [
                "services/billing/docs/guide/invoicing.md",
                "services/billing/docs/decisions.md",
                "policies/retention.md",
                "docs/decisions.md",
            ] {
                if root.join(file).is_file() {
                    post_edit_deterministic(root, file, fmt);
                }
            }
            // `view` and `guide` write files: compare stdout and the written bytes.
            let runs: Vec<_> = [(0usize, 1usize), (1, 8), (2, 1), (0, 8)]
                .iter()
                .map(|&(l, threads)| {
                    let dir = tempfile::tempdir().unwrap();
                    copy_dir(root, dir.path());
                    let listers: [&dyn plumb::fs::Lister; 3] = [
                        &WalkdirLister,
                        &common::ShuffledLister { seed: 0x9e37_79b9 },
                        &common::ShuffledLister { seed: 42 },
                    ];
                    let _ = std::fs::remove_file(&view_file);
                    let view = common::run_cli(
                        &["--format", fmt, "view", "--out", view_arg.as_str()],
                        dir.path(),
                        listers[l],
                        Some(threads),
                    );
                    let guide = common::run_cli(
                        &["--format", fmt, "guide"],
                        dir.path(),
                        listers[l],
                        Some(threads),
                    );
                    (
                        view.code * 16 + guide.code,
                        format!(
                            "{}{}{}{}",
                            view.stdout, view.stderr, guide.stdout, guide.stderr
                        ),
                        std::fs::read(&view_file).ok(),
                        std::fs::read(dir.path().join(".claude/skills/plumb/SKILL.md")).ok(),
                    )
                })
                .collect();
            assert!(
                runs.windows(2).all(|w| w[0] == w[1]),
                "{name} {fmt}: view, guide"
            );
        }
    }
    // Writes on the full schema: `link` to and from emphasis-line entries, `lock`, `rename-id`
    // of an entry (rewriting the references), `lock` again.
    let steps: [&[&str]; 5] = [
        &[
            "link",
            "policy-retention",
            "requires",
            "billing-decisions@RFC-12",
        ],
        &[
            "link",
            "billing-decisions@RFC-16",
            "see-also",
            "policy-archive",
        ],
        &["lock"],
        &[
            "rename-id",
            "billing-decisions@RFC-12",
            "billing-decisions@RFC-120",
        ],
        &["lock"],
    ];
    let written: Vec<std::collections::BTreeMap<String, String>> = [
        (0usize, Some(1usize)),
        (1, Some(8)),
        (2, Some(1)),
        (0, Some(8)),
    ]
    .iter()
    .map(|&(l, threads)| {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&precision, dir.path());
        let listers: [&dyn plumb::fs::Lister; 3] = [
            &WalkdirLister,
            &common::ShuffledLister { seed: 0x9e37_79b9 },
            &common::ShuffledLister { seed: 42 },
        ];
        let mut t = std::collections::BTreeMap::new();
        for (i, args) in steps.iter().enumerate() {
            let out = common::run_cli(args, dir.path(), listers[l], threads);
            assert_eq!(out.code, 0, "{args:?}: {}{}", out.stdout, out.stderr);
            t.insert(format!("stdout {i}"), out.stdout);
        }
        t.extend(tree(dir.path()));
        t
    })
    .collect();
    assert!(written[0].contains_key("plumb.lock"));
    assert!(
        written[0]["services/billing/docs/decisions.md"].contains("RFC-120"),
        "rename-id rewrote nothing"
    );
    for w in &written[1..] {
        assert_eq!(&written[0], w);
    }
}

/// 009 (SC-004, FR-010): `plumb init` output and the written draft are byte-identical with the
/// real and two shuffled listings, at 1 and 8 threads, for the repository fixture and every
/// variant (the files git cannot hold are created as `cli_init.rs` does).
#[test]
fn sweep_009() {
    use plumb::fs::WalkdirLister;
    let prepare = |name: &str, dir: &std::path::Path| {
        let src = if name == "repo" {
            fixture_dir("agent-ready/repo")
        } else {
            fixture_dir("agent-ready/variants").join(name)
        };
        copy_dir(&src, dir);
        let write = |rel: &str| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "# Created\n").unwrap();
        };
        match name {
            "repo" => {
                for rel in [
                    "build/out.md",
                    "docs/scratch.md",
                    "docs/guides/wip.draft.md",
                    ".venv/lib/readme.md",
                ] {
                    write(rel);
                }
                #[cfg(unix)]
                {
                    std::os::unix::fs::symlink("overview.md", dir.join("docs/link-to-overview.md"))
                        .unwrap();
                    std::os::unix::fs::symlink("guides", dir.join("docs/linked-guides")).unwrap();
                }
            }
            "ignored-only" => write("generated/out.md"),
            "odd-folders" => write("[gen]/x.md"),
            _ => {}
        }
    };
    let listers: [(&dyn plumb::fs::Lister, Option<usize>); 4] = [
        (&WalkdirLister, Some(1)),
        (&common::ShuffledLister { seed: 0x9e37_79b9 }, Some(8)),
        (&common::ShuffledLister { seed: 42 }, Some(1)),
        (&WalkdirLister, Some(8)),
    ];
    for name in [
        "repo",
        "collisions",
        "foreign-keys",
        "ignored-only",
        "malformed",
        "mixed-kinds",
        "odd-folders",
        "reserved",
    ] {
        for args in [
            &["init"][..],
            &["init", "--format", "json"],
            &["init", "--out", "-"],
        ] {
            let runs: Vec<(i32, String, String, Option<String>)> = listers
                .iter()
                .map(|(lister, threads)| {
                    let dir = tempfile::tempdir().unwrap();
                    prepare(name, dir.path());
                    let out = common::run_cli(args, dir.path(), *lister, *threads);
                    let draft = std::fs::read_to_string(dir.path().join("plumb.toml")).ok();
                    (out.code, out.stdout, out.stderr, draft)
                })
                .collect();
            assert!(runs[0].0 <= 1, "{name} {args:?}: {}", runs[0].1);
            for r in &runs[1..] {
                assert_eq!(&runs[0], r, "{name} {args:?}");
            }
        }
    }
    // `adopt` (SC-004): on `repo/` with the judgments applied, every command `init` listed, in
    // its order; the outputs and every markdown file are byte-identical across listings.
    let judgments = fixture_dir("agent-ready/judgments");
    // (outputs, (path, content) of every markdown file)
    type AdoptRun = (Vec<String>, Vec<(String, String)>);
    let adopt_runs: Vec<AdoptRun> = listers
        .iter()
        .map(|(lister, threads)| {
            let dir = tempfile::tempdir().unwrap();
            prepare("repo", dir.path());
            let init =
                common::run_cli(&["init", "--format", "json"], dir.path(), *lister, *threads);
            assert_eq!(init.code, 0, "{}", init.stdout);
            for j in ["plumb.toml.patch", "frontmatter.patch"] {
                common::apply_patch(
                    dir.path(),
                    &std::fs::read_to_string(judgments.join(j)).unwrap(),
                );
            }
            let v: serde_json::Value = serde_json::from_str(&init.stdout).unwrap();
            let mut outputs = Vec::new();
            for g in v["result"]["groups"].as_array().unwrap() {
                let Some(c) = g["adopt"].as_str() else {
                    continue;
                };
                let words = common::shell_words(c);
                for format in [None, Some("json")] {
                    let mut args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
                    if let Some(f) = format {
                        args.extend(["--format", f]);
                    }
                    let out = common::run_cli(&args, dir.path(), *lister, *threads);
                    assert_eq!(out.code, 0, "{c}: {}", out.stdout);
                    outputs.push(out.stdout);
                }
            }
            let mut files = Vec::new();
            let mut dirs = vec![dir.path().to_path_buf()];
            while let Some(d) = dirs.pop() {
                for e in std::fs::read_dir(&d).unwrap() {
                    let p = e.unwrap().path();
                    if p.is_symlink() {
                        continue;
                    }
                    if p.is_dir() {
                        dirs.push(p);
                    } else if p.extension().is_some_and(|x| x == "md") {
                        let rel = p
                            .strip_prefix(dir.path())
                            .unwrap()
                            .to_string_lossy()
                            .into_owned();
                        files.push((rel, std::fs::read_to_string(&p).unwrap()));
                    }
                }
            }
            files.sort();
            (outputs, files)
        })
        .collect();
    assert!(
        adopt_runs[0]
            .0
            .iter()
            .any(|o| o.contains("adopted 3 files"))
    );
    for r in &adopt_runs[1..] {
        assert_eq!(&adopt_runs[0], r, "adopt");
    }
}

/// 008 Polish (T030; spec FR-043, SC-007): on `resolution-paths` (`plumb.toml`,
/// `variants/strict.toml`), `resolution-keys` (`plumb.toml`, `variants/none.toml`,
/// `variants/strict.toml`), `resolution-keys-errors` and `resolution-titles` (`plumb.toml`,
/// `variants/none.toml`, `variants/no-spans.toml`), the commands whose output 008 changes —
/// validation, the stop hook, `lock --check`, `mentions` (all modes), `status`, `graph`, `impact`,
/// `requirements` — in both formats, identical under shuffled listings and 1/8 threads; the same
/// outputs with `path_roots`, `binds` and `names` written in reverse order; and the bytes `notlink
/// <from> path:` writes, in any listing order.
#[test]
fn sweep_008() {
    use plumb::fs::WalkdirLister;
    // (name, fixture, variant schema or None, (schema line, the same line reordered))
    type Case = (
        &'static str,
        &'static str,
        Option<&'static str>,
        Option<(&'static str, &'static str)>,
    );
    let roots_in_order = "path_roots = [\n  { dir = \"services\", description = \"Services area; its documents write paths relative to services.\" },\n  { dir = \"services/billing\", description = \"Billing service sub-project; its instruction file and docs write paths relative to services/billing.\" },\n]";
    let roots_reversed = "path_roots = [\n  { dir = \"services/billing\", description = \"Billing service sub-project; its instruction file and docs write paths relative to services/billing.\" },\n  { dir = \"services\", description = \"Services area; its documents write paths relative to services.\" },\n]";
    let binds = (
        "binds = [\"doc:procedure-intake\", \"policies/escalation.md\"]",
        "binds = [\"policies/escalation.md\", \"doc:procedure-intake\"]",
    );
    let names = (
        "names = [\"code\", { headings = true, case = \"ignore\" }]",
        "names = [{ headings = true, case = \"ignore\" }, \"code\"]",
    );
    let cases: [Case; 9] = [
        (
            "paths",
            "resolution-paths",
            None,
            Some((roots_in_order, roots_reversed)),
        ),
        (
            "paths-strict",
            "resolution-paths",
            Some("strict"),
            Some((roots_in_order, roots_reversed)),
        ),
        ("keys", "resolution-keys", None, Some(binds)),
        ("keys-none", "resolution-keys", Some("none"), None),
        (
            "keys-strict",
            "resolution-keys",
            Some("strict"),
            Some(binds),
        ),
        ("keys-errors", "resolution-keys-errors", None, None),
        ("titles", "resolution-titles", None, Some(names)),
        ("titles-none", "resolution-titles", Some("none"), None),
        (
            "titles-no-spans",
            "resolution-titles",
            Some("no-spans"),
            None,
        ),
    ];
    let ids = |fixture: &str| -> [&'static str; 2] {
        match fixture {
            "resolution-paths" => ["doc-decisions", "doc-billing-notes"],
            "resolution-titles" => ["policy-retention", "note-spans"],
            _ => ["exceptions-register", "policy-escalation"],
        }
    };
    let copies = tempfile::tempdir().unwrap();
    for (name, fixture, variant, reorder) in cases {
        let src = fixture_dir(fixture);
        let base = copies.path().join(name);
        copy_dir(&src, &base);
        if let Some(v) = variant {
            std::fs::copy(
                src.join("variants").join(format!("{v}.toml")),
                base.join("plumb.toml"),
            )
            .unwrap();
        }
        let mut roots = vec![base.clone()];
        if let Some((from, to)) = reorder {
            let schema = std::fs::read_to_string(base.join("plumb.toml")).unwrap();
            assert_eq!(schema.matches(from).count(), 1, "{name}: {from}");
            let other = copies.path().join(format!("{name}-reordered"));
            copy_dir(&base, &other);
            std::fs::write(other.join("plumb.toml"), schema.replace(from, to)).unwrap();
            roots.push(other);
        }
        let [impact_id, requirements_id] = ids(fixture);
        for fmt in ["json", "text"] {
            for args in [
                &["validate"][..],
                &["check"][..],
                &["hook", "claude", "stop"][..],
                &["lock", "--check"][..],
                &["mentions"][..],
                &["mentions", "--all"][..],
                &["mentions", "--review"][..],
                &["status"][..],
                &["graph"][..],
                &["impact", impact_id][..],
                &["requirements", requirements_id][..],
            ] {
                let mut full = vec!["--format", fmt];
                full.extend_from_slice(args);
                let outs: Vec<_> = roots
                    .iter()
                    .map(|r| assert_deterministic(&full, r))
                    .collect();
                for o in &outs[1..] {
                    assert_eq!(
                        (outs[0].code, &outs[0].stdout, &outs[0].stderr),
                        (o.code, &o.stdout, &o.stderr),
                        "{name} {full:?}: reordered schema"
                    );
                }
            }
        }
    }
    // `notlink <from> path:` on an unresolved path writes the same bytes in any listing order.
    let written: Vec<std::collections::BTreeMap<String, String>> = [
        (0usize, Some(1usize)),
        (1, Some(8)),
        (2, Some(1)),
        (0, Some(8)),
    ]
    .iter()
    .map(|&(l, threads)| {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&fixture_dir("resolution-paths"), dir.path());
        let listers: [&dyn plumb::fs::Lister; 3] = [
            &WalkdirLister,
            &common::ShuffledLister { seed: 0x9e37_79b9 },
            &common::ShuffledLister { seed: 42 },
        ];
        let out = common::run_cli(
            &[
                "notlink",
                "doc-missing#retired",
                "path:",
                "--text",
                "docs/retired.md",
                "--reason",
                "The retired guide was removed on purpose.",
            ],
            dir.path(),
            listers[l],
            threads,
        );
        assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
        let mut t = tree(dir.path());
        t.insert("stdout".into(), out.stdout);
        t
    })
    .collect();
    assert!(
        written[0].values().any(|c| c.contains("docs/retired.md")
            && c.contains("The retired guide was removed on purpose.")),
        "notlink wrote nothing"
    );
    for w in &written[1..] {
        assert_eq!(&written[0], w);
    }
}

/// 010 Polish (T030; spec FR-062, SC-007): `related` (document, section and file-path subjects,
/// `--limit`), `related --all`, `sections` (all, by ID, by path) and `anchor` in both formats, on
/// `semantic-related`, `semantic-anchor`, `semantic-gold` and the generated corpus with mentions
/// (`plumb_fixtures::with_mentions(1, 300)`): exit code and output identical under shuffled
/// listings and 1/8 threads. `anchor` (a success, an existing anchor, an ambiguous heading, a
/// derived name in another fixture) and `notlink --related` run on a fresh copy per variant, and
/// the bytes they write must be identical too.
#[test]
fn sweep_010() {
    use common::{ShuffledLister, run_cli};
    use plumb::fs::{Lister, WalkdirLister};
    let generated = tempfile::tempdir().unwrap();
    {
        let g = plumb_fixtures::with_mentions(1, 300);
        let write = |rel: &str, text: &str| {
            let p = generated.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        for (p, c) in &g.files {
            write(p, c);
        }
        write("plumb.toml", &g.schema);
    }
    let first_rule = |dir: &std::path::Path| -> String {
        let mut rules: Vec<_> = std::fs::read_dir(dir.join("rules"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        rules.sort();
        let text = std::fs::read_to_string(&rules[0]).unwrap();
        text.lines()
            .find_map(|l| l.strip_prefix("id: "))
            .unwrap()
            .to_string()
    };
    let rule = first_rule(generated.path());
    let reads: Vec<(std::path::PathBuf, Vec<&str>)> = vec![
        (
            fixture_dir("semantic-related"),
            vec!["related", "proc-archive"],
        ),
        (
            fixture_dir("semantic-related"),
            vec!["related", "note-canal#moorings"],
        ),
        (
            fixture_dir("semantic-related"),
            vec!["related", "--limit", "3", "policies/backup.md"],
        ),
        (
            fixture_dir("semantic-related"),
            vec!["related", "nothing-here"],
        ),
        (fixture_dir("semantic-related"), vec!["related", "--all"]),
        (
            fixture_dir("semantic-related"),
            vec!["related", "--all", "--limit", "5"],
        ),
        (fixture_dir("semantic-related"), vec!["sections"]),
        (
            fixture_dir("semantic-related"),
            vec!["sections", "policy-backup", "notes/quay.md"],
        ),
        (
            fixture_dir("semantic-related"),
            vec!["sections", "policy-retention#retention-periods"],
        ),
        (fixture_dir("semantic-anchor"), vec!["sections"]),
        (fixture_dir("semantic-gold"), vec!["related", "--all"]),
        (fixture_dir("semantic-gold"), vec!["sections"]),
        (generated.path().to_path_buf(), vec!["related", &rule]),
        (generated.path().to_path_buf(), vec!["related", "--all"]),
        (generated.path().to_path_buf(), vec!["sections"]),
    ];
    for (dir, args) in &reads {
        for fmt in ["text", "json"] {
            let mut all = vec!["--format", fmt];
            all.extend_from_slice(args);
            assert_deterministic(&all, dir);
        }
    }
    // Writes: output and every written byte, each variant on a fresh copy.
    // (fixture, arguments, exit code): created, already anchored, ambiguous, created, recorded.
    let writes: [(&str, &[&str], i32); 5] = [
        (
            "semantic-anchor",
            &["anchor", "policy-retention", "Retention periods"],
            0,
        ),
        (
            "semantic-anchor",
            &["anchor", "policy-retention", "Retention"],
            0,
        ),
        (
            "semantic-anchor",
            &["anchor", "policy-retention", "Exceptions"],
            1,
        ),
        (
            "semantic-related",
            &["anchor", "policy-retention", "Offsite copies"],
            0,
        ),
        (
            "semantic-related",
            &[
                "notlink",
                "proc-archive",
                "policy-backup",
                "--related",
                "--reason",
                "same words, unrelated",
            ],
            0,
        ),
    ];
    for (fixture, args, code) in writes {
        for fmt in ["text", "json"] {
            let mut all = vec!["--format", fmt];
            all.extend_from_slice(args);
            let run = |lister: &dyn Lister, threads: usize| {
                let dir = tempfile::tempdir().unwrap();
                copy_dir(&fixture_dir(fixture), dir.path());
                let out = run_cli(&all, dir.path(), lister, Some(threads));
                (out.code, out.stdout, out.stderr, tree(dir.path()))
            };
            let base = run(&WalkdirLister, 1);
            assert_eq!(base.0, code, "{fixture} {all:?}: {}", base.1);
            for (lister, threads) in [
                (&ShuffledLister { seed: 0x9e37_79b9 } as &dyn Lister, 8),
                (&ShuffledLister { seed: 42 }, 1),
                (&WalkdirLister, 8),
            ] {
                assert_eq!(
                    run(lister, threads),
                    base,
                    "{fixture} {all:?} ({threads} threads)"
                );
            }
        }
    }
}

/// 011 T028 (FR-006, research R9): `mentions --all` and `mentions` (suffix hints and `matches`,
/// common terms and quiet terms) on `followups-paths` and `followups-terms`, `validate` on each
/// `followups-terms-errors` case (the `quiet_terms` schema errors) and `related` (the 0.1.9
/// exclusion of mentioned pairs) on `semantic-related`, in both formats: exit code and output
/// identical under shuffled listings and 1/8 threads.
#[test]
fn sweep_011() {
    let mut runs: Vec<(std::path::PathBuf, Vec<&str>, i32)> = Vec::new();
    for fixture in ["followups-paths", "followups-terms"] {
        runs.push((fixture_dir(fixture), vec!["mentions", "--all"], 0));
        runs.push((fixture_dir(fixture), vec!["mentions"], 0));
    }
    let errors = fixture_dir("followups-terms-errors");
    let mut cases: Vec<String> = std::fs::read_dir(&errors)
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.path().join("plumb.toml").is_file())
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    cases.sort();
    assert_eq!(cases.len(), 5, "{cases:?}");
    for case in &cases {
        // `undeclared` is a finding (exit 1); the others are schema errors (exit 3).
        let code = if case == "undeclared" { 1 } else { 3 };
        runs.push((errors.join(case), vec!["validate"], code));
    }
    runs.push((
        fixture_dir("semantic-related"),
        vec!["related", "proc-archive"],
        0,
    ));
    runs.push((fixture_dir("semantic-related"), vec!["related", "--all"], 0));
    for (dir, args, code) in &runs {
        for fmt in ["text", "json"] {
            let mut all = vec!["--format", fmt];
            all.extend_from_slice(args);
            let out = assert_deterministic(&all, dir);
            assert_eq!(out.code, *code, "{} {all:?}: {}", dir.display(), out.stdout);
        }
    }
}

/// 012 T049 (FR-062, research R13): every `ab012-*` fixture and each of its on-disk variants
/// (`ab012-*-errors/<case>`): `validate` and `mentions --all` (local labels, `local_keys`,
/// `common_names`, `other_candidates`, `not-a-candidate` markers, `generated`, `superseded_by`
/// and the schema errors), `mentions` on the bases; `anchor --dry-run` (the mention report and
/// `title_name`) on `ab012-anchor` and `ab012-titles`; `impact`, `requirements` and `graph` on
/// `ab012-superseded`; in both formats: exit code and output identical under shuffled listings
/// and 1/8 threads.
#[test]
fn sweep_012() {
    // (fixture, `validate`'s exit code): 1 for findings, 3 for a schema error.
    let bases = [
        ("ab012-anchor", 0),
        ("ab012-generated", 0),
        ("ab012-keys", 0),
        ("ab012-paths", 1),
        ("ab012-superseded", 1),
        ("ab012-titles", 0),
    ];
    let variants = [
        ("ab012-generated-errors/bad-glob", 3),
        ("ab012-generated-errors/duplicate", 3),
        ("ab012-generated-errors/empty-entry", 3),
        ("ab012-generated-errors/markers", 1),
        ("ab012-generated-errors/not-a-list", 3),
        ("ab012-generated-errors/unknown-glob", 1),
        ("ab012-superseded-errors/chain", 1),
        ("ab012-superseded-errors/hints", 1),
        ("ab012-superseded-errors/mutual", 1),
        ("ab012-superseded-errors/not-a-bool", 3),
        ("ab012-superseded-errors/unknown-target", 1),
        ("ab012-titles-errors/blank-entry", 3),
        ("ab012-titles-errors/duplicate", 3),
        ("ab012-titles-errors/empty-entry", 3),
        ("ab012-titles-errors/empty-names", 3),
        ("ab012-titles-errors/not-a-list", 3),
        ("ab012-titles-errors/number-entry", 3),
        ("ab012-titles-errors/without-names", 3),
    ];
    // Every on-disk variant is listed.
    let mut on_disk: Vec<String> = Vec::new();
    for errors in [
        "ab012-generated-errors",
        "ab012-superseded-errors",
        "ab012-titles-errors",
    ] {
        for e in std::fs::read_dir(fixture_dir(errors)).unwrap() {
            let e = e.unwrap();
            if e.path().join("plumb.toml").is_file() {
                on_disk.push(format!("{errors}/{}", e.file_name().into_string().unwrap()));
            }
        }
    }
    on_disk.sort();
    let listed: Vec<String> = variants.iter().map(|(v, _)| v.to_string()).collect();
    assert_eq!(on_disk, listed);

    let mut runs: Vec<(std::path::PathBuf, Vec<&str>, i32)> = Vec::new();
    for (fixture, code) in bases.iter().chain(variants.iter()) {
        let dir = fixture_dir(fixture);
        // A schema error stops every command with exit 3; else `mentions` exits 0.
        let mentions = if *code == 3 { 3 } else { 0 };
        runs.push((dir.clone(), vec!["validate"], *code));
        runs.push((dir.clone(), vec!["mentions", "--all"], mentions));
    }
    for (fixture, _) in bases {
        runs.push((fixture_dir(fixture), vec!["mentions"], 0));
    }
    let anchor = fixture_dir("ab012-anchor");
    runs.push((
        anchor.clone(),
        vec!["anchor", "--dry-run", "note-ferry", "Crossing"],
        0,
    ));
    runs.push((anchor, vec!["anchor", "--dry-run", "reg-dec", "Log"], 0));
    runs.push((
        fixture_dir("ab012-titles"),
        vec!["anchor", "--dry-run", "note-a", "Requirements"],
        0,
    ));
    let superseded = fixture_dir("ab012-superseded");
    runs.push((superseded.clone(), vec!["impact", "reg-dec@B1"], 0));
    runs.push((superseded.clone(), vec!["requirements", "note-ferry"], 0));
    runs.push((superseded, vec!["graph"], 1));
    for (dir, args, code) in &runs {
        for fmt in ["text", "json"] {
            let mut all = vec!["--format", fmt];
            all.extend_from_slice(args);
            let out = assert_deterministic(&all, dir);
            assert_eq!(out.code, *code, "{} {all:?}: {}", dir.display(), out.stdout);
        }
    }
}
