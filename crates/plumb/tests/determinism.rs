//! Determinism gate (Principle I): every command, run through the CLI layer with shuffled
//! directory listings and 1/8 rayon threads, produces byte-identical output. Phase 2 covers
//! discovery + parsing (`debug-parse`); each story adds its commands here, sorted by fixture.

mod common;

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
