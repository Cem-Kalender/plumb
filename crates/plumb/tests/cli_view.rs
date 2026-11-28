//! 004 `plumb view` through the CLI. T008: a `[view]` error is a schema error for every
//! command (contracts/config.md): `validate`, `graph` and `view` exit 3 with the same `errors`
//! entries in JSON and the same error lines in text. Expectations are written by hand from
//! `tests/fixtures/view-errors/README.md` and 001's error-line format.

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

/// (case, hand-written JSON `errors`, hand-written text lines).
fn cases() -> Vec<(&'static str, Value, &'static str)> {
    let e = |key: &str, code: &str, message: &str| {
        json!({
            "kind": "schema", "path": "plumb.toml", "line": null, "key": key, "code": code,
            "message": message, "cwd": null, "resolved": null
        })
    };
    vec![
        (
            "unknown-field",
            json!([
                e(
                    "view.exclude[0].field",
                    "unknown-field",
                    "field `stauts` is not declared for any doc type (did you mean `status`?)"
                ),
                e(
                    "view.group_by[0]",
                    "unknown-field",
                    "field `famly` is not declared for any doc type (did you mean `family`?)"
                ),
            ]),
            "error (schema): plumb.toml: [view.exclude[0].field] field `stauts` is not declared for any doc type (did you mean `status`?)\n\
             error (schema): plumb.toml: [view.group_by[0]] field `famly` is not declared for any doc type (did you mean `family`?)\n",
        ),
        (
            "several",
            json!([
                e(
                    "view.group_by[0]",
                    "unknown-field",
                    "field `famly` is not declared for any doc type (did you mean `family`?)"
                ),
                e(
                    "view.hide_ref_types[0]",
                    "unknown-ref-type",
                    "unknown reference type `nope`"
                ),
                e("view.title", "invalid-value", "must not be empty"),
                e("view.zzz", "unknown-key", "unknown key `zzz`"),
            ]),
            "error (schema): plumb.toml: [view.group_by[0]] field `famly` is not declared for any doc type (did you mean `family`?)\n\
             error (schema): plumb.toml: [view.hide_ref_types[0]] unknown reference type `nope`\n\
             error (schema): plumb.toml: [view.title] must not be empty\n\
             error (schema): plumb.toml: [view.zzz] unknown key `zzz`\n",
        ),
    ]
}

fn check_command(command: &[&str]) {
    for (case, errors, text) in cases() {
        let dir = fixture_dir("view-errors").join(case);
        let mut args = vec!["--format", "json"];
        args.extend_from_slice(command);
        let out = plumb(&args, &dir);
        assert_eq!(out.code, 3, "{case} {command:?}: {}", out.stderr);
        let v: Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(v["command"], json!(command[0]), "{case}");
        assert_eq!(v["result"], Value::Null, "{case}");
        assert_eq!(v["errors"], errors, "{case} {command:?}");

        let out = plumb(command, &dir);
        assert_eq!(out.code, 3, "{case} {command:?}");
        assert_eq!(
            format!("{}{}", out.stdout, out.stderr),
            text,
            "{case} {command:?}"
        );
    }
}

#[test]
fn view_schema_errors_exit_3_for_validate_and_graph() {
    check_command(&["validate"]);
    check_command(&["graph"]);
}

/// The same for `plumb view` itself; the command is added in T030 (US1).
#[test]
#[ignore = "plumb view is added in T030 (US1); enable then"]
fn view_schema_errors_exit_3_for_view() {
    check_command(&["view"]);
}
