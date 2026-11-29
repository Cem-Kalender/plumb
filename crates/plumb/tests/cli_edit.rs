//! `plumb new`, `plumb link` and `plumb rename-id` through the CLI layer (US6, T101): the
//! written files, exit codes 0/1/5, line endings kept, symbolic links never written through,
//! and all or nothing when a temporary file cannot be written.

mod common;

use std::fs;
use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;

fn copy_dir(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy_dir(&p, &target);
        } else {
            fs::copy(&p, &target).unwrap();
        }
    }
}

fn fixture_copy(name: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir(name), dir.path());
    dir
}

fn expected(fixture: &str, rel: &str) -> String {
    fs::read_to_string(
        fixture_dir(fixture)
            .join("expected")
            .join(format!("{rel}.expected")),
    )
    .unwrap()
}

fn json(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let mut all = vec!["--format", "json"];
    all.extend_from_slice(args);
    let out = run_cli(&all, dir, &WalkdirLister, None);
    (out.code, serde_json::from_str(&out.stdout).unwrap())
}

/// 006 T022 (research R16, bug fix): a type with `dir = "."` writes `<slug>.md` at the corpus
/// root; before the fix `plumb new` panicked on the path `./<slug>.md`.
#[test]
fn new_with_root_dir_writes_at_the_corpus_root() {
    let dir = fixture_copy("new-root-dir");
    let (code, v) = json(&["new", "instructions", "--title", "Claude"], dir.path());
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        v["result"]["edits"],
        serde_json::json!([{"path": "claude.md", "kind": "create"}])
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("claude.md")).unwrap(),
        expected("new-root-dir", "new-claude.md")
    );
    let out = run_cli(&["validate"], dir.path(), &WalkdirLister, None);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

#[test]
fn new_writes_the_file_and_refuses_collisions() {
    let dir = fixture_copy("scaffold");
    let (code, v) = json(&["new", "rule", "--title", "Late fees"], dir.path());
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["edits"][0]["path"], "rules/late-fees.md");
    assert_eq!(v["result"]["fill_in"], serde_json::json!(["owner"]));
    assert_eq!(
        fs::read_to_string(dir.path().join("rules/late-fees.md")).unwrap(),
        expected("scaffold", "new-late-fees.md")
    );
    // The same title again: the generated ID now exists.
    let (code, v) = json(&["new", "rule", "--title", "Late fees"], dir.path());
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["result"]["refused"]["rule"], "id.duplicate");
    assert_eq!(v["result"]["refused"]["path"], "rules/late-fees.md");
    assert_eq!(v["result"]["edits"], serde_json::json!([]));
    let text = run_cli(
        &["new", "rule", "--title", "€"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(text.code, 1);
    assert!(
        text.stdout.starts_with("plumb new: refused: id.format: "),
        "{}",
        text.stdout
    );
}

#[test]
fn link_keeps_crlf_and_is_idempotent() {
    let dir = fixture_copy("scaffold");
    let path = dir.path().join("rules/payment-terms.md");
    let crlf = fs::read_to_string(&path).unwrap().replace('\n', "\r\n");
    fs::write(&path, &crlf).unwrap();
    let args = [
        "link",
        "rule-payment-terms#limits",
        "requires",
        "reg-act#a1",
    ];
    let out = run_cli(&args, dir.path(), &WalkdirLister, None);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(out.stdout, "modified rules/payment-terms.md\n");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        expected("scaffold", "link-section.md").replace('\n', "\r\n")
    );
    let again = run_cli(&args, dir.path(), &WalkdirLister, None);
    assert_eq!(
        (again.code, again.stdout.as_str()),
        (0, "plumb link: nothing to change\n")
    );
    let (code, v) = json(
        &["link", "def-invoice", "see-also", "rule-payment-term"],
        dir.path(),
    );
    assert_eq!(code, 1);
    assert_eq!(v["result"]["refused"]["suggestion"], "rule-payment-terms");
}

/// Scenario 6 end to end: lock, rename, then validate, stale and `lock --check` all pass
/// (the rename made nothing stale and touched nothing; the lock it wrote is the lock).
#[test]
fn rename_id_end_to_end() {
    let dir = fixture_copy("renames");
    assert_eq!(run_cli(&["lock"], dir.path(), &WalkdirLister, None).code, 0);
    let (code, v) = json(
        &["rename-id", "rule-payment-terms", "rule-payment-conditions"],
        dir.path(),
    );
    assert_eq!(code, 0, "{v}");
    // 002 FR-055: plumb.snapshot is re-keyed in the same step; 003 T027: the seventh edit is
    // `definitions/invoice.md`, for its inline mention marker.
    assert_eq!(v["result"]["edits"].as_array().unwrap().len(), 7);
    assert!(
        v["result"]["edits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["path"] == "plumb.snapshot" && e["kind"] == "modify"),
        "{v}"
    );
    for p in [
        "rules/payment-terms.md",
        "rules/late-fees.md",
        "procedures/collect.md",
        "definitions/invoice.md",
        "plumb.acks",
    ] {
        assert_eq!(
            fs::read_to_string(dir.path().join(p)).unwrap(),
            expected("renames", &format!("rename-id/{p}")),
            "{p}"
        );
    }
    for cmd in [&["validate"][..], &["stale"][..], &["lock", "--check"][..]] {
        let out = run_cli(cmd, dir.path(), &WalkdirLister, None);
        assert_eq!(out.code, 0, "{cmd:?}: {}", out.stdout);
    }
    // Scenario 7: the new ID exists; nothing is changed.
    let before = fs::read_to_string(dir.path().join("plumb.lock")).unwrap();
    let (code, v) = json(
        &["rename-id", "rule-payment-conditions", "rule-late-fees"],
        dir.path(),
    );
    assert_eq!(code, 1);
    assert_eq!(v["result"]["refused"]["rule"], "id.duplicate");
    assert_eq!(
        fs::read_to_string(dir.path().join("plumb.lock")).unwrap(),
        before
    );
}

/// Writers never follow a symbolic link below the root: an in-root link at a file or at a
/// directory on the way is refused (exit 5) and nothing is written.
#[cfg(unix)]
#[test]
fn symbolic_links_are_never_written_through() {
    let dir = fixture_copy("scaffold");
    let schema = fs::read_to_string(dir.path().join("plumb.toml")).unwrap();
    // definitions/invoice.md becomes a link to a file that is not itself in the corpus.
    let real = dir.path().join("definitions/invoice.real");
    fs::rename(dir.path().join("definitions/invoice.md"), &real).unwrap();
    std::os::unix::fs::symlink(&real, dir.path().join("definitions/invoice.md")).unwrap();
    let (code, v) = json(
        &["link", "def-invoice", "see-also", "rule-payment-terms"],
        dir.path(),
    );
    assert_eq!(code, 5, "{v}");
    assert_eq!(v["complete"], false);
    assert_eq!(
        v["errors"][0]["message"],
        "`definitions/invoice.md` is a symbolic link; plumb does not write through links"
    );
    assert!(!fs::read_to_string(&real).unwrap().contains("see-also"));
    // A link at the type's directory.
    fs::create_dir(dir.path().join("elsewhere")).unwrap();
    fs::rename(
        dir.path().join("procedures"),
        dir.path().join("elsewhere/procedures"),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        dir.path().join("elsewhere/procedures"),
        dir.path().join("procedures"),
    )
    .unwrap();
    let (code, v) = json(&["new", "procedure", "--title", "Refund"], dir.path());
    assert_eq!(code, 5, "{v}");
    assert!(!dir.path().join("elsewhere/procedures/refund.md").exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("plumb.toml")).unwrap(),
        schema
    );
}

/// All or nothing (R15): when one temporary file cannot be written, no file is replaced.
#[cfg(unix)]
#[test]
fn a_failed_temporary_write_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fixture_copy("renames");
    assert_eq!(run_cli(&["lock"], dir.path(), &WalkdirLister, None).code, 0);
    let snapshot = |p: &str| fs::read_to_string(dir.path().join(p)).unwrap();
    let paths = [
        "plumb.acks",
        "plumb.lock",
        "procedures/collect.md",
        "rules/late-fees.md",
        "rules/payment-terms.md",
    ];
    let before: Vec<String> = paths.iter().map(|p| snapshot(p)).collect();
    let rules = dir.path().join("rules");
    fs::set_permissions(&rules, fs::Permissions::from_mode(0o555)).unwrap();
    let (code, v) = json(
        &["rename-id", "rule-payment-terms", "rule-payment-conditions"],
        dir.path(),
    );
    fs::set_permissions(&rules, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(code, 5, "{v}");
    assert_eq!(v["complete"], false);
    assert!(
        v["errors"][0]["message"]
            .as_str()
            .unwrap()
            .ends_with("nothing was written"),
        "{v}"
    );
    let after: Vec<String> = paths.iter().map(|p| snapshot(p)).collect();
    assert_eq!(after, before);
    let leftovers: Vec<_> = fs::read_dir(dir.path().join("procedures"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .filter(|n| n.to_string_lossy().contains(".tmp-"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

/// Review round 1: `edits` lists what was written. When nothing is written (exit 5), it is
/// empty. Repro: a link `rules/x.md` → `../plumb.toml`, then `new rule --title x`.
#[cfg(unix)]
#[test]
fn nothing_written_means_no_edits() {
    let dir = fixture_copy("scaffold");
    let schema = fs::read_to_string(dir.path().join("plumb.toml")).unwrap();
    std::os::unix::fs::symlink("../plumb.toml", dir.path().join("rules/x.md")).unwrap();
    let (code, v) = json(&["new", "rule", "--title", "x"], dir.path());
    assert_eq!(code, 5, "{v}");
    assert_eq!(v["complete"], false);
    assert_eq!(v["result"]["edits"], serde_json::json!([]), "{v}");
    assert_eq!(
        fs::read_to_string(dir.path().join("plumb.toml")).unwrap(),
        schema
    );
}
