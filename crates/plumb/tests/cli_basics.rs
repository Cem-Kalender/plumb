//! CLI skeleton (T022–T023): root resolution, exit codes, discovery.

mod common;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;

/// The fix of a corpus entry that cannot be read (002 FR-030).
#[cfg(unix)]
const D: &str = "; make it a readable file or directory, or exclude it in plumb.toml";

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
fn no_corpus_is_exit_3_and_names_the_working_directory() {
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
    // 002 FR-030 amends 001's "no absolute paths" rule for path-resolution errors only: the
    // working directory is named (`cwd`), so the fix can be stated. Pinned in cli_paths.rs.
    assert_eq!(
        v["errors"][0]["cwd"].as_str(),
        dir.path().to_str(),
        "the working directory as given"
    );
    let out = run_cli(
        &["--root", "nope", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 3);
    assert!(out.stdout.contains("no plumb.toml in --root `nope`"));
    // 009 FR-001: every no-corpus message ends with the setup pointer.
    assert!(
        out.stdout.contains(
            "; to set plumb up here, run `plumb skill onboard` for the steps and `plumb init` for a draft schema (MCP: the `skill` tool)"
        ),
        "{}",
        out.stdout
    );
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
fn usage_errors_and_help() {
    let cwd = fixture_dir("harness-smoke");
    assert_eq!(run_cli(&["--bogus"], &cwd, &WalkdirLister, None).code, 2);
    // Every command is implemented: no stub remains.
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
    assert_eq!(
        e["message"],
        "cannot list: permission denied; make it a readable file or directory, or exclude it in plumb.toml"
    );
    // 002 FR-030: a path error carries the working directory and the resolved path, and
    // absolute paths appear nowhere else.
    let tmp = dir.path().to_str().unwrap();
    assert_eq!(e["cwd"], tmp);
    assert_eq!(e["resolved"], dir.path().join("locked").to_str().unwrap());
    let mut v = v.clone();
    v["errors"][0]["cwd"] = serde_json::Value::Null;
    v["errors"][0]["resolved"] = serde_json::Value::Null;
    let rest = v.to_string();
    let canonical = dir.path().canonicalize().unwrap();
    for abs in [tmp, canonical.to_str().unwrap()] {
        assert!(!rest.contains(abs), "absolute path leaked: {rest}");
    }
}

#[cfg(unix)]
#[test]
fn symlinks_are_followed_and_broken_ones_reported() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("plumb.toml"),
        plumb_fixtures::EXAMPLE_SCHEMA,
    )
    .unwrap();
    std::fs::create_dir_all(outside.path().join("defs")).unwrap();
    std::fs::write(
        outside.path().join("defs/a.md"),
        "---\nid: def-a\ntype: definition\ntitle: A\n---\n",
    )
    .unwrap();
    std::fs::write(
        outside.path().join("b.md"),
        "---\nid: def-b\ntype: definition\ntitle: B\n---\n",
    )
    .unwrap();
    symlink(outside.path().join("defs"), dir.path().join("linked-dir")).unwrap();
    symlink(outside.path().join("b.md"), dir.path().join("linked.md")).unwrap();
    symlink(
        dir.path().join("missing.md"),
        dir.path().join("dangling.md"),
    )
    .unwrap();
    std::fs::create_dir(dir.path().join("loopy")).unwrap();
    symlink(dir.path(), dir.path().join("loopy/back")).unwrap();
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    let paths: Vec<&str> = v["result"]["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["linked-dir/a.md", "linked.md"]);
    let errors: Vec<(String, String)> = v["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["path"].as_str().unwrap().to_string(),
                e["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        errors,
        [
            (
                "dangling.md".to_string(),
                format!("cannot follow symbolic link: entity not found{D}")
            ),
            ("loopy/back".to_string(), format!("symbolic link loop{D}")),
        ]
    );
    // 002 FR-030: each error carries the working directory and its resolved path (the link
    // itself, below the root, never its target); absolute paths appear nowhere else.
    let mut v = v.clone();
    for (e, rel) in v["errors"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(["dangling.md", "loopy/back"])
    {
        assert_eq!(e["cwd"], dir.path().to_str().unwrap());
        assert_eq!(e["resolved"], dir.path().join(rel).to_str().unwrap());
        e["cwd"] = serde_json::Value::Null;
        e["resolved"] = serde_json::Value::Null;
    }
    let rest = v.to_string();
    for abs in [dir.path(), outside.path()] {
        assert!(
            !rest.contains(abs.to_str().unwrap()),
            "absolute path leaked"
        );
    }
}

#[cfg(unix)]
#[test]
fn excluded_subtrees_are_not_walked() {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("plumb.toml"),
        plumb_fixtures::EXAMPLE_SCHEMA,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("a.md"),
        "---\nid: def-a\ntype: definition\ntitle: A\n---\n",
    )
    .unwrap();
    let secret = dir.path().join("drafts/secret");
    std::fs::create_dir_all(&secret).unwrap();
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
    std::fs::create_dir_all(dir.path().join(".git/objects")).unwrap();
    std::fs::write(dir.path().join(".git/objects/x.md"), b"\xff").unwrap();
    symlink(
        dir.path().join("nowhere"),
        dir.path().join("drafts/dangling.md"),
    )
    .unwrap();
    // An excluded file that is a dangling link is not an error either.
    symlink(dir.path().join("nowhere"), dir.path().join("README.md")).unwrap();
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(out.code, 0, "{}", out.stdout);
}

/// An excluded directory whose descendants are not provably excluded is still walked, and an
/// error listing it is reported (exclude = ["secret"] excludes the path `secret`, not
/// `secret/s.md`).
#[cfg(unix)]
#[test]
fn error_on_excluded_dir_with_includable_descendants_is_reported() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let schema = plumb_fixtures::EXAMPLE_SCHEMA.replace(
        "exclude = [\"README.md\", \"drafts/**\", \"**/.*/**\"]",
        "exclude = [\"secret\"]",
    );
    assert!(schema.contains("exclude = [\"secret\"]"));
    std::fs::write(dir.path().join("plumb.toml"), schema).unwrap();
    let secret = dir.path().join("secret");
    std::fs::create_dir(&secret).unwrap();
    std::fs::write(
        secret.join("s.md"),
        "---\nid: def-s\ntype: definition\ntitle: S\n---\n",
    )
    .unwrap();
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o755)).unwrap();
    if out.code == 0 && out.stdout.contains("secret/s.md") {
        return; // privileges that ignore permissions (e.g. root): the file was read
    }
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["errors"][0]["path"], "secret");
    assert_eq!(
        v["errors"][0]["message"],
        format!("cannot list: permission denied{D}")
    );
}

/// FIFOs, sockets and devices are never opened; an included one is an input error.
#[cfg(unix)]
#[test]
fn non_regular_files_are_reported_not_read() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("plumb.toml"),
        plumb_fixtures::EXAMPLE_SCHEMA,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("a.md"),
        "---\nid: def-a\ntype: definition\ntitle: A\n---\n",
    )
    .unwrap();
    let mkfifo = |name: &str| {
        let ok = std::process::Command::new("mkfifo")
            .arg(dir.path().join(name))
            .status()
            .unwrap()
            .success();
        assert!(ok, "mkfifo {name}");
    };
    mkfifo("pipe.md");
    mkfifo("pipe.txt"); // not included: not about the corpus
    std::os::unix::fs::symlink("/dev/null", dir.path().join("null.md")).unwrap();
    // If a FIFO were opened, this would block forever; the test finishing proves it is not.
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    let errors: Vec<(String, String)> = v["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["path"].as_str().unwrap().to_string(),
                e["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        errors,
        [
            ("null.md".to_string(), format!("not a regular file{D}")),
            ("pipe.md".to_string(), format!("not a regular file{D}")),
        ]
    );
    let docs = v["result"]["documents"].as_array().unwrap();
    assert_eq!(docs.len(), 1);
}

#[test]
fn empty_or_blank_lock_is_an_input_error() {
    for text in ["", " \n\n"] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("plumb.toml"),
            plumb_fixtures::EXAMPLE_SCHEMA,
        )
        .unwrap();
        std::fs::write(dir.path().join("plumb.lock"), text).unwrap();
        let out = run_cli(
            &["--format", "json", "debug-parse"],
            dir.path(),
            &WalkdirLister,
            None,
        );
        assert_eq!(out.code, 5, "{text:?}: {}", out.stdout);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(v["complete"], false);
        assert_eq!(v["errors"][0]["kind"], "lock");
        assert_eq!(v["errors"][0]["path"], "plumb.lock");
        assert!(
            v["errors"][0]["message"]
                .as_str()
                .unwrap()
                .starts_with("missing header")
        );
    }
}

#[test]
fn schema_errors_keep_their_code() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("plumb.toml"), "schema_version = 1\n").unwrap();
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 3);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let codes: Vec<&str> = v["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, ["missing-key", "missing-key"]);
}

/// Errors of `debug-parse --format json` as (path, message), after restoring permissions.
#[cfg(unix)]
fn errors_with_locked(
    dir: &std::path::Path,
    locked: &std::path::Path,
    mode: u32,
) -> Option<(i32, Vec<(String, String)>)> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(locked, std::fs::Permissions::from_mode(mode)).unwrap();
    // Privileges that ignore permissions (e.g. root): nothing to test.
    let bypassed = std::fs::read_dir(locked)
        .and_then(|mut d| d.try_for_each(|e| e.and_then(|e| e.metadata()).map(drop)))
        .is_ok();
    let out = run_cli(
        &["--format", "json", "debug-parse"],
        dir,
        &WalkdirLister,
        None,
    );
    std::fs::set_permissions(locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if bypassed {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], out.code == 0);
    let errors = v["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let s = |k: &str| e[k].as_str().unwrap().to_string();
            (s("path"), s("message"))
        })
        .collect();
    Some((out.code, errors))
}

/// A directory whose entries cannot be stat-ed (mode 444: readable, not searchable) hides
/// a subdirectory whose type is unknown; it is reported, not dropped as a non-`.md` path.
#[cfg(unix)]
#[test]
fn unstatable_subdirectory_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("plumb.toml"),
        plumb_fixtures::EXAMPLE_SCHEMA,
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("a/b")).unwrap();
    std::fs::write(
        dir.path().join("a/b/b.md"),
        "---\nid: def-b\ntype: definition\ntitle: B\n---\n",
    )
    .unwrap();
    let Some((code, errors)) = errors_with_locked(dir.path(), &dir.path().join("a"), 0o444) else {
        return;
    };
    assert_eq!(code, 5);
    assert_eq!(
        errors,
        [(
            "a/b".to_string(),
            format!("cannot list: permission denied{D}")
        )]
    );
}

/// A link whose target cannot be stat-ed may lead to a directory; it is reported.
#[cfg(unix)]
#[test]
fn unstatable_link_target_is_reported() {
    let top = tempfile::tempdir().unwrap();
    let root = top.path().join("corpus");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("plumb.toml"), plumb_fixtures::EXAMPLE_SCHEMA).unwrap();
    std::fs::create_dir_all(top.path().join("ext/X/y")).unwrap();
    std::fs::write(
        top.path().join("ext/X/y/y.md"),
        "---\nid: def-y\ntype: definition\ntitle: Y\n---\n",
    )
    .unwrap();
    std::os::unix::fs::symlink("../ext/X/y", root.join("docs")).unwrap();
    let Some((code, errors)) = errors_with_locked(&root, &top.path().join("ext/X"), 0o644) else {
        return;
    };
    assert_eq!(code, 5);
    assert_eq!(
        errors,
        [(
            "docs".to_string(),
            format!("cannot follow symbolic link: permission denied{D}")
        )]
    );
}

/// Run `debug-parse --format json` in `dir` on a thread; `None` if it does not finish in 10 s
/// (a regression that opens a FIFO blocks forever: the test fails instead of hanging).
#[cfg(unix)]
fn run_with_timeout(dir: std::path::PathBuf) -> Option<common::Output> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(run_cli(
            &["--format", "json", "debug-parse"],
            &dir,
            &WalkdirLister,
            None,
        ));
    });
    rx.recv_timeout(std::time::Duration::from_secs(10)).ok()
}

/// A FIFO or dangling link at `plumb.lock` / `plumb.acks` is an input error, never opened.
#[cfg(unix)]
#[test]
fn non_regular_lock_or_acks_is_an_input_error() {
    for (file, kind) in [("plumb.lock", "lock"), ("plumb.acks", "input")] {
        for fifo in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(
                dir.path().join("plumb.toml"),
                plumb_fixtures::EXAMPLE_SCHEMA,
            )
            .unwrap();
            let target = dir.path().join(file);
            let expected = if fifo {
                let ok = std::process::Command::new("mkfifo")
                    .arg(&target)
                    .status()
                    .unwrap()
                    .success();
                assert!(ok, "mkfifo");
                "not a regular file"
            } else {
                std::os::unix::fs::symlink("missing", &target).unwrap();
                "dangling symbolic link"
            };
            // Keep the reader end openable so a hung run can be released after the timeout.
            let out = run_with_timeout(dir.path().to_path_buf());
            if out.is_none() && fifo {
                let _ = std::fs::OpenOptions::new().write(true).open(&target);
            }
            let out = out.unwrap_or_else(|| panic!("{file} (fifo {fifo}): run blocked"));
            assert_eq!(out.code, 5, "{file}: {}", out.stdout);
            let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
            assert_eq!(v["complete"], false);
            let errors = v["errors"].as_array().unwrap();
            assert_eq!(errors.len(), 1, "{file}: {errors:?}");
            assert_eq!(errors[0]["kind"], kind);
            assert_eq!(errors[0]["path"], file);
            assert_eq!(
                errors[0]["message"],
                format!("{expected}; make it a readable regular file")
            );
            // 002 FR-030: the working directory and the resolved path.
            assert_eq!(errors[0]["cwd"], dir.path().to_str().unwrap());
            assert_eq!(errors[0]["resolved"], target.to_str().unwrap());
        }
    }
}
