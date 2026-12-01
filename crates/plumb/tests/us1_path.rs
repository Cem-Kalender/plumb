//! 009 SC-001: from one failing command to a schema that parses and a named next step, using
//! only commands named in plumb's own output, in at most four commands (`validate`,
//! `skill onboard`, `init`, `status`), on a copy of `tests/fixtures/agent-ready/repo/`.

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

#[test]
fn from_nothing_to_a_named_next_step() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("agent-ready/repo"), dir.path());
    let mut seen = String::new();
    let mut run = |args: &[&str], first: bool| {
        let command = format!("plumb {}", args.join(" "));
        if !first {
            assert!(
                seen.contains(&format!("`{command}`")) || seen.contains(&format!("{command}\n")),
                "`{command}` is not named in an earlier output:\n{seen}"
            );
        }
        let out = run_cli(args, dir.path(), &WalkdirLister, None);
        seen.push_str(&out.stdout);
        seen.push_str(&out.stderr);
        out
    };
    // 1. Any command fails with no-corpus, naming the setup commands (US1-1).
    let out = run(&["validate"], true);
    assert_eq!(out.code, 3);
    assert!(
        out.stdout.contains("`plumb skill onboard`"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("`plumb init`"), "{}", out.stdout);
    // 2. The onboarding workflow.
    let out = run(&["skill", "onboard"], false);
    assert_eq!(out.code, 0);
    // 3. The draft.
    let out = run(&["init"], false);
    assert_eq!(out.code, 0, "{}", out.stdout);
    plumb_core::schema::parse_schema(
        &std::fs::read_to_string(dir.path().join("plumb.toml")).unwrap(),
    )
    .unwrap();
    // 4. The next step: decide the draft (US1-4).
    let out = run(&["status"], false);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout.ends_with(
            "Next step: Decide the 12 draft entries in plumb.toml (schema.draft): for each one, answer its question, edit the table, then delete the draft line.\nRun: plumb validate\n"
        ),
        "{}",
        out.stdout
    );
}
