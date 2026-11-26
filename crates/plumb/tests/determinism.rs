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
