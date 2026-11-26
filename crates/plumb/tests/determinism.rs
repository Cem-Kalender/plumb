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
