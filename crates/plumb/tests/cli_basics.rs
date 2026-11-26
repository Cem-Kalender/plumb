//! CLI skeleton (T022–T023): root resolution, exit codes, discovery.

mod common;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;

#[test]
fn root_from_nested_working_directory() {
    let cwd = fixture_dir("harness-smoke").join("procedures/sub");
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        &cwd,
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["plumb_format"], 1);
    assert_eq!(v["command"], "debug-parse");
    let paths: Vec<&str> = v["result"]["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap())
        .collect();
    // README.md and drafts/** are excluded by the schema; paths are corpus-relative.
    assert_eq!(
        paths,
        [
            "definitions/invoice.md",
            "procedures/sub/invoice-approval.md",
            "regulations/late-payment.md",
            "rules/payment-terms.md"
        ]
    );
}

#[test]
fn no_corpus_is_exit_3_with_relative_message() {
    let dir = tempfile::tempdir().unwrap();
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 3);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    assert_eq!(v["errors"][0]["kind"], "no-corpus");
    assert!(
        !out.stdout.contains(dir.path().to_str().unwrap()),
        "no absolute paths in output"
    );
    let out = run_cli(
        &["--root", "nope", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 3);
    assert!(out.stdout.contains("no plumb.toml in --root `nope`"));
}

#[test]
fn schema_error_is_exit_3() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("plumb.toml"), "schema_version = 1\n").unwrap();
    let out = run_cli(&["debug-parse"], dir.path(), &WalkdirLister, None);
    assert_eq!(out.code, 3);
    assert!(out.stdout.contains("[doc_types]"), "{}", out.stdout);
}

#[test]
fn usage_errors_and_stubs() {
    let cwd = fixture_dir("harness-smoke");
    assert_eq!(run_cli(&["--bogus"], &cwd, &WalkdirLister, None).code, 2);
    let out = run_cli(&["graph"], &cwd, &WalkdirLister, None);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("not implemented yet"));
    let help = run_cli(&["--help"], &cwd, &WalkdirLister, None);
    assert_eq!(help.code, 0);
    assert!(
        !help.stdout.contains("debug-parse"),
        "internal command stays hidden"
    );
}

#[cfg(unix)]
#[test]
fn invalid_utf8_content_and_path_are_input_errors() {
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("plumb.toml"),
        plumb_fixtures::EXAMPLE_SCHEMA,
    )
    .unwrap();
    std::fs::write(dir.path().join("bad.md"), b"---\nid: a\xff\n---\n").unwrap();
    let name = std::ffi::OsStr::from_bytes(b"caf\xe9.md");
    // Some filesystems (e.g. APFS) reject non-UTF-8 names; then only the content case runs.
    let path_case = std::fs::write(dir.path().join(name), "x").is_ok();
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    let errors = v["errors"].as_array().unwrap();
    assert!(
        errors
            .iter()
            .any(|e| e["path"] == "bad.md" && e["kind"] == "input")
    );
    if path_case {
        assert!(
            errors
                .iter()
                .any(|e| e["message"] == "path is not valid UTF-8")
        );
    }
}

#[cfg(unix)]
#[test]
fn invalid_corpus_path_is_reported_not_dropped() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("plumb.toml"),
        plumb_fixtures::EXAMPLE_SCHEMA,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("ok.md"),
        "---\nid: def-a\ntype: definition\ntitle: A\n---\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("back\\slash.md"),
        "---\nid: def-b\ntype: definition\ntitle: B\n---\n",
    )
    .unwrap();
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    let e = &v["errors"][0];
    assert_eq!(e["path"], "back\\slash.md");
    assert_eq!(e["kind"], "input");
    assert!(
        e["message"]
            .as_str()
            .unwrap()
            .starts_with("not a valid corpus path")
    );
}

#[cfg(unix)]
#[test]
fn unlistable_directory_error_has_relative_deterministic_text() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("plumb.toml"),
        plumb_fixtures::EXAMPLE_SCHEMA,
    )
    .unwrap();
    let locked = dir.path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::write(locked.join("x.md"), "x").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if out.code == 0 {
        return; // privileges that ignore permissions (e.g. root): nothing to test here
    }
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let e = &v["errors"][0];
    assert_eq!(e["path"], "locked");
    assert_eq!(e["message"], "cannot list: permission denied");
    let tmp = dir.path().to_str().unwrap();
    let canonical = dir.path().canonicalize().unwrap();
    for abs in [tmp, canonical.to_str().unwrap()] {
        assert!(
            !out.stdout.contains(abs),
            "absolute path leaked: {}",
            out.stdout
        );
    }
}
