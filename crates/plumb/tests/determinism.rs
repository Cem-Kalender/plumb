//! Determinism gate (Principle I): every command, run through the CLI layer with shuffled
//! directory listings and 1/8 rayon threads, produces byte-identical output. Each story adds its
//! commands here; cases are sorted by fixture name.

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

/// US1 (T036): `validate` on every US1 fixture, in both formats.
#[test]
fn validate_us1_fixtures() {
    for (name, code) in [
        ("constraints", 1),
        ("cycles", 1),
        ("deleted-target", 1),
        ("heading-levels", 1),
        ("markers-in-code", 0),
        ("moved-files", 0),
        ("ordinary-links", 1),
        ("validate-broken", 1),
        ("validate-clean", 0),
    ] {
        for fmt in ["json", "text"] {
            let out = assert_deterministic(&["--format", fmt, "validate"], &fixture_dir(name));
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
