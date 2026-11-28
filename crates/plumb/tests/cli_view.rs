//! 004 `plumb view` through the CLI. T008: a `[view]` error is a schema error for every
//! command (contracts/config.md): `validate`, `graph` and `view` exit 3 with the same `errors`
//! entries in JSON and the same error lines in text. Expectations are written by hand from
//! `tests/fixtures/view-errors/README.md` and 001's error-line format.
//!
//! US1 (T019–T022): goldens of the report (text and JSON, hand-written from contracts/cli.md and
//! contracts/output-json.md), write refusals, incompleteness and the content of the written
//! file (contracts/html.md "File structure").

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

/// The same for `plumb view` itself (nothing is written).
#[test]
fn view_schema_errors_exit_3_for_view() {
    check_command(&["view"]);
}

// ---------------------------------------------------------------------------------------------
// US1 (T019–T022)
// ---------------------------------------------------------------------------------------------

#[path = "../../plumb-core/tests/common/schema_check.rs"]
mod schema_check;

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            std::fs::copy(&path, &dest).unwrap();
        }
    }
}

/// A temporary copy of a fixture corpus.
fn corpus_copy(name: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir(name), dir.path());
    dir
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout)
        .unwrap_or_else(|e| panic!("not JSON ({e}): {}{}", out.stdout, out.stderr))
}

/// The committed JSON Schema of the `view` envelope accepts `v`.
fn assert_schema_valid(v: &Value) {
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/view.schema.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(schema_check::is_valid(&schema, v), "not valid: {v}");
}

/// Temporary files the shared writer leaves next to a target on failure (`.<name>.tmp-…`).
fn temp_files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tmp-"))
        .collect()
}

/// The invoicing report of contracts/output-json.md "Example", hand-written; `path` and `bytes`
/// as given.
fn invoicing_report(path: &str, bytes: u64) -> Value {
    json!({
        "plumb_format": 1,
        "command": "view",
        "complete": true,
        "result": {
            "written": true,
            "path": path,
            "bytes": bytes,
            "title": "Knowledge graph",
            "documents": 20,
            "links": 38,
            "groups": 4,
            "grouping": ["dir"],
            "text": true,
            "excluded": { "documents": 0, "by": [] },
            "hidden_ref_types": [],
            "ungrouped": [],
            "not_shown": { "documents": 0, "references": 0 },
            "findings": []
        },
        "errors": []
    })
}

/// T019 (US1 scenarios 1, 2): the default path `plumb-view.html` in the working directory, the
/// report in text and JSON, `bytes` equal to the written file's size, exit 0; the JSON is valid
/// against `schemas/view.schema.json`.
#[test]
fn invoicing_default_path_text_and_json() {
    let dir = corpus_copy("invoicing");
    let out = plumb(&["view"], dir.path());
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let file = dir.path().join("plumb-view.html");
    let bytes = std::fs::metadata(&file).unwrap().len();
    assert_eq!(
        out.stdout,
        format!(
            "plumb view: wrote plumb-view.html ({bytes} bytes)\n\
             Knowledge graph: 20 documents, 38 links, 4 groups by folder\n"
        )
    );
    assert_eq!(out.stderr, "");

    let out = plumb(&["--format", "json", "view"], dir.path());
    assert_eq!(out.code, 0);
    let v = json_of(&out);
    assert_eq!(v, invoicing_report("plumb-view.html", bytes));
    assert_schema_valid(&v);
    // Same input, same file.
    assert_eq!(std::fs::metadata(&file).unwrap().len(), bytes);
}

/// T019 (US1 scenario 4): `--out reports/kb.html`, relative to the working directory.
#[test]
fn invoicing_out_in_a_subdirectory() {
    let dir = corpus_copy("invoicing");
    std::fs::create_dir(dir.path().join("reports")).unwrap();
    let out = plumb(
        &["--format", "json", "view", "--out", "reports/kb.html"],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let bytes = std::fs::metadata(dir.path().join("reports/kb.html"))
        .unwrap()
        .len();
    let v = json_of(&out);
    assert_eq!(v, invoicing_report("reports/kb.html", bytes));
    assert_schema_valid(&v);
    assert!(!dir.path().join("plumb-view.html").exists());

    // Outside the corpus root: `..` segments, as `guide` (working directory = a subfolder of
    // the root's parent, `--root` names the corpus).
    let outer = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), &outer.path().join("kb"));
    std::fs::create_dir(outer.path().join("site")).unwrap();
    let out = plumb(
        &["--root", "kb", "view", "--out", "site/view.html"],
        outer.path(),
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let bytes = std::fs::metadata(outer.path().join("site/view.html"))
        .unwrap()
        .len();
    assert_eq!(
        out.stdout,
        format!(
            "plumb view: wrote ../site/view.html ({bytes} bytes)\n\
             Knowledge graph: 20 documents, 38 links, 4 groups by folder\n"
        )
    );
}

/// One refusal case: run `view --out <out>`; exit 5, `written: false`, `bytes: 0`, the counts
/// still filled, one `errors` entry with `code`; the target's bytes unchanged (`before`) and no
/// temporary file left in `dir_of_target`.
fn assert_refused(dir: &Path, out_arg: &str, code: &str, path: &str, target: &Path) {
    assert_refused_in(dir, &[], out_arg, code, path, target);
}

/// [`assert_refused`] with extra global arguments (`--root`).
fn assert_refused_in(
    dir: &Path,
    global: &[&str],
    out_arg: &str,
    code: &str,
    path: &str,
    target: &Path,
) {
    let before = std::fs::symlink_metadata(target)
        .ok()
        .filter(|m| m.is_file())
        .map(|_| std::fs::read(target).unwrap());
    let existed = std::fs::symlink_metadata(target).is_ok();
    let mut args = global.to_vec();
    args.extend_from_slice(&["--format", "json", "view", "--out", out_arg]);
    let out = plumb(&args, dir);
    assert_eq!(out.code, 5, "{out_arg}: {}{}", out.stdout, out.stderr);
    let v = json_of(&out);
    assert_schema_valid(&v);
    assert_eq!(v["complete"], false, "{out_arg}");
    let r = &v["result"];
    assert_eq!(r["written"], false, "{out_arg}");
    assert_eq!(r["bytes"], 0, "{out_arg}");
    assert_eq!(r["path"], path, "{out_arg}");
    assert_eq!(r["documents"], 20, "{out_arg}");
    let errors = v["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{out_arg}: {errors:?}");
    assert_eq!(errors[0]["kind"], "input");
    assert_eq!(errors[0]["code"], code, "{out_arg}");
    assert_eq!(errors[0]["path"], path, "{out_arg}");
    let message = errors[0]["message"].as_str().unwrap();
    assert!(
        !message.contains(&*dir.to_string_lossy()),
        "absolute path in {message}"
    );
    // Unchanged.
    assert_eq!(
        std::fs::symlink_metadata(target).is_ok(),
        existed,
        "{out_arg}: existence changed"
    );
    if let Some(b) = before {
        assert_eq!(
            std::fs::read(target).unwrap(),
            b,
            "{out_arg}: bytes changed"
        );
    }
    if let Some(parent) = target.parent()
        && parent.is_dir()
    {
        assert_eq!(temp_files(parent), Vec::<String>::new(), "{out_arg}");
    }
    assert!(!dir.join("plumb-view.html").exists());
}

/// T020 (US1 scenario 4, FR-003, contracts/cli.md "Writing"): every refusal writes nothing,
/// exits 5 with its code, and leaves the target as it was.
#[test]
fn refusals_write_nothing() {
    let dir = corpus_copy("invoicing");
    let d = dir.path();
    std::fs::write(d.join("plumb.escalations"), "").unwrap();
    // A directory.
    std::fs::create_dir(d.join("adir")).unwrap();
    assert_refused(d, "adir", "not-a-file", "adir", &d.join("adir"));
    // plumb's own files, existing or not (`plumb.snapshot` exists, so do the others).
    for f in [
        "plumb.toml",
        "plumb.lock",
        "plumb.acks",
        "plumb.snapshot",
        "plumb.escalations",
    ] {
        assert_refused(d, f, "plumb-file", f, &d.join(f));
    }
    // A corpus file, and a path discovery would load (it does not exist yet).
    assert_refused(
        d,
        "definitions/invoice.md",
        "plumb-file",
        "definitions/invoice.md",
        &d.join("definitions/invoice.md"),
    );
    assert_refused(
        d,
        "rules/new.md",
        "plumb-file",
        "rules/new.md",
        &d.join("rules/new.md"),
    );
    // A missing parent directory is not created.
    assert_refused(
        d,
        "nope/kb.html",
        "missing-parent",
        "nope/kb.html",
        &d.join("nope/kb.html"),
    );
    assert!(!d.join("nope").exists());

    // The text form: the first line says nothing was written; no counts line.
    let out = plumb(&["view", "--out", "adir"], d);
    assert_eq!(out.code, 5);
    assert_eq!(
        out.stdout,
        "plumb view: nothing written: `adir` exists and is not a regular file\n"
    );
}

#[cfg(unix)]
#[test]
fn refusals_of_links_and_fifos() {
    use std::os::unix::fs::symlink;
    let dir = corpus_copy("invoicing");
    let d = dir.path();
    // A link to a file and a dangling link: refused, also with an explicit --out.
    std::fs::write(d.join("other.html"), "keep me").unwrap();
    symlink("other.html", d.join("link.html")).unwrap();
    assert_refused(d, "link.html", "symlink", "link.html", &d.join("link.html"));
    assert_eq!(
        std::fs::read_to_string(d.join("other.html")).unwrap(),
        "keep me"
    );
    symlink("nowhere.html", d.join("dangling.html")).unwrap();
    assert_refused(
        d,
        "dangling.html",
        "symlink",
        "dangling.html",
        &d.join("dangling.html"),
    );
    assert!(!d.join("nowhere.html").exists());
    // A FIFO: refused without opening it (opening would block the test).
    let status = std::process::Command::new("mkfifo")
        .arg(d.join("pipe.html"))
        .status()
        .unwrap();
    assert!(status.success());
    assert_refused(
        d,
        "pipe.html",
        "not-a-file",
        "pipe.html",
        &d.join("pipe.html"),
    );
    // A corpus file reached through a parent-directory link (outside the corpus, so discovery
    // does not see it): the reported path is the resolved one, relative to the root.
    let base = tempfile::tempdir().unwrap();
    let b = base.path();
    copy_dir(&fixture_dir("invoicing"), &b.join("kb"));
    std::fs::create_dir(b.join("links")).unwrap();
    symlink(b.join("kb/definitions"), b.join("links/alias")).unwrap();
    assert_refused_in(
        b,
        &["--root", "kb"],
        "links/alias/invoice.md",
        "plumb-file",
        "definitions/invoice.md",
        &b.join("kb/definitions/invoice.md"),
    );
    // plumb.toml through a link to the root itself.
    symlink(b.join("kb"), b.join("links/root")).unwrap();
    assert_refused_in(
        b,
        &["--root", "kb"],
        "links/root/plumb.toml",
        "plumb-file",
        "plumb.toml",
        &b.join("kb/plumb.toml"),
    );
}

/// T020 (review r1): case variants of plumb's files and of corpus files are the same files on a
/// case-insensitive filesystem (macOS, Windows) and are refused; they are reported by their
/// on-disk name. A missing case variant of plumb's files is refused everywhere (it would be read
/// as that file on such a filesystem).
#[test]
fn case_variants_are_refused() {
    let dir = corpus_copy("invoicing");
    let d = dir.path();
    assert_refused(
        d,
        "PLUMB.ESCALATIONS",
        "plumb-file",
        "PLUMB.ESCALATIONS",
        &d.join("PLUMB.ESCALATIONS"),
    );
    let insensitive = d.join("PLUMB.TOML").exists();
    if !insensitive {
        eprintln!("case-sensitive filesystem: the case-variant cases do not apply");
        return;
    }
    for (out, path) in [
        ("PLUMB.TOML", "plumb.toml"),
        ("Plumb.Lock", "plumb.lock"),
        ("definitions/invoice.MD", "definitions/invoice.md"),
        ("Definitions/Invoice.md", "definitions/invoice.md"),
    ] {
        assert_refused(d, out, "plumb-file", path, &d.join(path));
    }
}

/// Review fix (polish): a target that does not exist yet whose name is one of plumb's file
/// names once Unicode compatibility forms and case are folded (a Kelvin sign for `K`, a long s
/// for `s`, fullwidth letters) is refused on every filesystem: on a case-insensitive one it
/// could be read later as plumb's file. Nothing is created.
#[test]
fn unicode_case_variants_of_missing_plumb_files_are_refused() {
    let dir = corpus_copy("invoicing");
    let d = dir.path();
    for f in [
        "plumb.lock",
        "plumb.acks",
        "plumb.snapshot",
        "plumb.escalations",
    ] {
        let _ = std::fs::remove_file(d.join(f));
    }
    for out in [
        "plumb.loc\u{212A}",
        "plumb.\u{17F}napshot",
        "plumb.e\u{17F}calations",
        "\u{FF30}\u{FF2C}\u{FF35}\u{FF2D}\u{FF22}.acks",
    ] {
        assert!(!d.join(out).exists(), "{out:?} exists before the run");
        assert_refused(d, out, "plumb-file", out, &d.join(out));
    }
    // A name that only looks alike (l with stroke) is an ordinary target.
    let out = plumb(&["view", "--out", "plumb.tom\u{142}"], d);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(d.join("plumb.tom\u{142}").is_file());
}

/// T020 (review r1): a hard link to plumb's file, outside the corpus, is that file and refused
/// (file identity, unix).
#[cfg(unix)]
#[test]
fn hard_link_to_a_protected_file_is_refused() {
    let base = tempfile::tempdir().unwrap();
    let b = base.path();
    copy_dir(&fixture_dir("invoicing"), &b.join("kb"));
    std::fs::hard_link(b.join("kb/plumb.toml"), b.join("toml.html")).unwrap();
    std::fs::hard_link(b.join("kb/rules/payment-terms.md"), b.join("terms.html")).unwrap();
    for (out, target) in [
        ("toml.html", "kb/plumb.toml"),
        ("terms.html", "kb/rules/payment-terms.md"),
    ] {
        assert_refused_in(
            b,
            &["--root", "kb"],
            out,
            "plumb-file",
            &format!("../{out}"),
            &b.join(target),
        );
    }
}

/// T020: an existing regular file is replaced atomically (no temporary file left).
#[test]
fn existing_file_is_replaced() {
    let dir = corpus_copy("invoicing");
    let target = dir.path().join("kb.html");
    std::fs::write(&target, "old").unwrap();
    let out = plumb(&["view", "--out", "kb.html"], dir.path());
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let page = std::fs::read_to_string(&target).unwrap();
    assert!(page.starts_with("<!doctype html>\n"));
    assert_eq!(temp_files(dir.path()), Vec::<String>::new());
}

/// T021 (US1 scenario 5, FR-031): validation findings keep documents and references out; the
/// file is written, exit 1, `complete: false`, `not_shown` and `findings` as derived by hand
/// (7 files without a usable ID, 10 references of shown documents kept out: 8 with a `ref.*`
/// finding in `procedures/refs.md`, the misplaced marker and the marker under the unanchored
/// heading `C` in `rules/markers.md`, as derived in plumb-core's `tests/view.rs`; the findings are the
/// fixture's hand-written `expected-errors.json`, with one change: `plumb view` never reads
/// `plumb.lock` (contracts/cli.md), so the reference to `reg-gone`, which only the lock knows
/// as deleted, is `ref.unknown-target` instead of `ref.deleted-target`, 001 contracts/findings.md).
#[test]
fn findings_make_the_view_incomplete() {
    let dir = corpus_copy("validate-broken");
    let out = plumb(&["--format", "json", "view"], dir.path());
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    let v = json_of(&out);
    assert_schema_valid(&v);
    assert_eq!(v["complete"], false);
    let r = &v["result"];
    assert_eq!(r["written"], true);
    assert_eq!(r["documents"], 18);
    assert_eq!(r["not_shown"], json!({ "documents": 7, "references": 10 }));
    assert_eq!(v["errors"], json!([]));
    let key = |f: &Value| {
        (
            f["path"].as_str().unwrap().to_string(),
            f["line"].as_u64().unwrap(),
            f["rule"].as_str().unwrap().to_string(),
            f["value"].as_str().unwrap().to_string(),
        )
    };
    let want: Vec<Value> = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("validate-broken").join("expected-errors.json"))
            .unwrap(),
    )
    .unwrap();
    let mut want: Vec<_> = want
        .iter()
        .map(key)
        .map(|(p, l, r, v)| {
            if r == "ref.deleted-target" {
                (p, l, "ref.unknown-target".to_string(), v)
            } else {
                (p, l, r, v)
            }
        })
        .collect();
    want.sort();
    // Sorted by (path, line, rule, value) as 001.
    let got: Vec<_> = r["findings"].as_array().unwrap().iter().map(key).collect();
    assert_eq!(got, want);
    assert!(dir.path().join("plumb-view.html").is_file());

    // Text: the counts, the not-shown line, then the finding lines (as `plumb validate`).
    let out = plumb(&["view"], dir.path());
    assert_eq!(out.code, 1);
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert!(lines[0].starts_with("plumb view: wrote plumb-view.html ("));
    // 18 file nodes in 5 folders (definitions, misc, procedures, regulations, rules); 10
    // document links: the fixture's `expected-graph.json` edges aggregated by (source document,
    // target document, type): proc-norule→rule-base see-also; proc-refs, proc-status→rule-base,
    // reg-cyc→rule-cyc, reg-forbid→proc-status, rule-base, rule-many, rule-markers,
    // rule-no-title→reg-act, rule-cyc→reg-cyc requires.
    assert_eq!(
        lines[1],
        "Knowledge graph: 18 documents, 10 links, 5 groups by folder"
    );
    assert_eq!(
        lines[2],
        "not shown: 7 documents and 10 references with validation findings (run `plumb validate`)"
    );
    assert_eq!(lines.len(), 3 + 36);
    // The finding lines are `plumb validate`'s for the same corpus without the lock.
    std::fs::remove_file(dir.path().join("plumb.lock")).unwrap();
    let validate = plumb(&["validate"], dir.path());
    let finding_lines: Vec<&str> = validate
        .stdout
        .lines()
        .filter(|l| !l.starts_with("plumb validate"))
        .collect();
    for l in &lines[3..] {
        assert!(finding_lines.contains(l), "{l}");
    }
}

/// T021 (FR-005): a file that cannot be read keeps the view incomplete; the file is still
/// written from the rest, exit 5.
#[test]
fn unreadable_input_writes_from_the_rest() {
    let dir = corpus_copy("invoicing");
    std::fs::write(
        dir.path().join("rules/latin1.md"),
        b"---\nid: rule-x\n\xe9t\xe9\n---\n",
    )
    .unwrap();
    let out = plumb(&["--format", "json", "view"], dir.path());
    assert_eq!(out.code, 5, "{}{}", out.stdout, out.stderr);
    let v = json_of(&out);
    assert_schema_valid(&v);
    assert_eq!(v["complete"], false);
    assert_eq!(v["result"]["written"], true);
    assert_eq!(v["result"]["documents"], 20);
    assert_eq!(
        v["result"]["findings"][0]["rule"], "file.encoding",
        "{}",
        out.stdout
    );
    let page = std::fs::read_to_string(dir.path().join("plumb-view.html")).unwrap();
    assert!(page.contains("\"unread\":1,"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = corpus_copy("invoicing");
        let file = dir.path().join("rules/payment-terms.md");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&file).is_err() {
            let out = plumb(&["--format", "json", "view"], dir.path());
            assert_eq!(out.code, 5, "{}{}", out.stdout, out.stderr);
            let v = json_of(&out);
            assert_eq!(v["complete"], false);
            assert_eq!(v["result"]["written"], true);
            assert_eq!(v["result"]["documents"], 19);
            assert_eq!(v["errors"][0]["path"], "rules/payment-terms.md");
        }
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
}

/// Today's date as `YYYY-MM-DD` (UTC), from the system clock (days-from-civil inverse).
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The page with the base64 payloads of the embedded fonts cut out (they are opaque data: any
/// letters may occur in them).
fn without_font_payloads(page: &str) -> String {
    let mut out = String::new();
    let mut rest = page;
    while let Some(i) = rest.find("base64,") {
        out.push_str(&rest[..i + 7]);
        let after = &rest[i + 7..];
        let end = after.find(')').unwrap();
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// T022 (US1 scenario 6, FR-002, FR-006, contracts/html.md "File structure"): on every view
/// fixture, the file is one self-contained HTML document with no network reference, no
/// absolute path, no date of today, the CSP, the title and the `<noscript>` message.
#[test]
fn written_file_is_self_contained() {
    let home = std::env::var("HOME").ok().filter(|h| h.len() > 1);
    let today = today();
    for (name, title, code) in [
        ("invoicing", "Knowledge graph", 0),
        ("view-nist", "Control catalogue", 0),
        ("view-edge", "Knowledge graph", 1),
        ("view-hostile", "Knowledge graph", 0),
        ("validate-broken", "Knowledge graph", 1),
    ] {
        let dir = corpus_copy(name);
        let out = plumb(&["view"], dir.path());
        assert_eq!(out.code, code, "{name}: {}{}", out.stdout, out.stderr);
        let page = std::fs::read_to_string(dir.path().join("plumb-view.html")).unwrap();
        assert!(
            page.starts_with("<!doctype html>\n<html lang=\"en\">\n"),
            "{name}"
        );
        assert!(!page.contains('\r'), "{name}");
        assert_eq!(
            page.matches("<script type=\"application/json\" id=\"plumb-view-data\">")
                .count(),
            1,
            "{name}"
        );
        assert_eq!(page.matches("<script").count(), 2, "{name}");
        // The policy allows the one inline renderer by its SHA-256 hash (base64, 44 characters)
        // and no other script: no 'unsafe-inline' for scripts (review fix, polish).
        let csp_head = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; \
                        script-src 'sha256-";
        let csp_tail = "'; style-src 'unsafe-inline'; font-src data:; img-src data:\">";
        let at = page.find(csp_head).expect("CSP meta") + csp_head.len();
        let hash = &page[at..at + 44];
        assert!(
            hash.ends_with('=')
                && hash[..43]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/'),
            "{name}: {hash}"
        );
        assert!(page[at + 44..].starts_with(csp_tail), "{name}");
        assert!(!page.contains("'unsafe-inline'; style-src"), "{name}");
        assert!(
            page.contains(&format!("<title>{title}</title>")),
            "{name}: title"
        );
        assert!(
            page.contains("<noscript><p class=\"nojs\">This view needs JavaScript.</p></noscript>"),
            "{name}"
        );
        let text = without_font_payloads(&page);
        for bad in [
            "http:",
            "https:",
            "//",
            "@import",
            "<link",
            "fetch(",
            "XMLHttpRequest",
        ] {
            assert!(!text.contains(bad), "{name}: contains {bad}");
        }
        assert_eq!(
            text.matches("url(").count(),
            text.matches("url(data:").count(),
            "{name}: url( other than data:"
        );
        assert_eq!(
            text.matches("url(data:").count(),
            2,
            "{name}: the two fonts"
        );
        let tmp = dir.path().to_string_lossy().into_owned();
        assert!(!page.contains(&tmp), "{name}: temporary path");
        if let Some(h) = &home {
            assert!(!page.contains(h.as_str()), "{name}: home path");
        }
        assert!(!page.contains(&today), "{name}: today's date");
    }
}

// ---------------------------------------------------------------------------------------------
// US5 (T051): the `[view]` lines of the report (contracts/cli.md "Text output")
// ---------------------------------------------------------------------------------------------

/// A temporary copy of `view-edge` with `variants/<name>.toml` as its `plumb.toml`.
fn edge_variant(name: &str) -> tempfile::TempDir {
    let dir = corpus_copy("view-edge");
    std::fs::copy(
        dir.path().join(format!("variants/{name}.toml")),
        dir.path().join("plumb.toml"),
    )
    .unwrap();
    dir
}

/// The one finding of `view-edge` as `plumb validate` writes it (README "Validation").
fn edge_finding_line(dir: &Path) -> String {
    let out = plumb(&["validate"], dir);
    let lines: Vec<&str> = out
        .stdout
        .lines()
        .filter(|l| !l.starts_with("plumb validate"))
        .collect();
    assert_eq!(lines.len(), 1, "{}", out.stdout);
    assert!(lines[0].contains("type.missing"), "{}", lines[0]);
    lines[0].to_string()
}

/// US5 scenario 1 on `view-nist` (hand-written from tests/fixtures/view-nist/README.md): the
/// grouping line names the whole fallback order, the hidden line the selector and its count.
#[test]
fn view_nist_report_names_grouping_and_hidden_documents() {
    let dir = corpus_copy("view-nist");
    let out = plumb(&["view"], dir.path());
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let bytes = std::fs::metadata(dir.path().join("plumb-view.html"))
        .unwrap()
        .len();
    assert_eq!(
        out.stdout,
        format!(
            "plumb view: wrote plumb-view.html ({bytes} bytes)\n\
             Control catalogue: 19 documents, 23 links, 2 groups by family\n\
             grouped by family, then folder\n\
             hidden: 5 documents (status = withdrawn: 5)\n"
        )
    );
    assert_eq!(out.stderr, "");

    let out = plumb(&["--format", "json", "view"], dir.path());
    assert_eq!(out.code, 0);
    let v = json_of(&out);
    assert_schema_valid(&v);
    assert_eq!(
        v,
        json!({
            "plumb_format": 1,
            "command": "view",
            "complete": true,
            "result": {
                "written": true,
                "path": "plumb-view.html",
                "bytes": bytes,
                "title": "Control catalogue",
                "documents": 19,
                "links": 23,
                "groups": 2,
                "grouping": ["family", "dir"],
                "text": true,
                "excluded": { "documents": 5, "by": [
                    { "field": "status", "op": "=", "value": "withdrawn", "documents": 5 }
                ] },
                "hidden_ref_types": [],
                "ungrouped": [],
                "not_shown": { "documents": 0, "references": 0 },
                "findings": []
            },
            "errors": []
        })
    );
}

/// `view-edge` variant `family` (README "Variants"): 47 documents without a family form the
/// explicit `(no family)` group; one line names it. The untyped document's finding follows
/// (exit 1, complete).
#[test]
fn view_edge_family_report_names_the_ungrouped_documents() {
    let dir = edge_variant("family");
    let finding = edge_finding_line(dir.path());
    let out = plumb(&["view"], dir.path());
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    let bytes = std::fs::metadata(dir.path().join("plumb-view.html"))
        .unwrap()
        .len();
    assert_eq!(
        out.stdout,
        format!(
            "plumb view: wrote plumb-view.html ({bytes} bytes)\n\
             Knowledge graph: 52 documents, 16 links, 5 groups by family\n\
             (no family): 47 documents\n\
             {finding}\n"
        )
    );

    let out = plumb(&["--format", "json", "view"], dir.path());
    assert_eq!(out.code, 1);
    let mut v = json_of(&out);
    assert_schema_valid(&v);
    let findings = v["result"]["findings"].take();
    assert_eq!(findings.as_array().unwrap().len(), 1);
    assert_eq!(findings[0]["rule"], "type.missing");
    assert_eq!(findings[0]["path"], "untyped.md");
    assert_eq!(
        v,
        json!({
            "plumb_format": 1,
            "command": "view",
            "complete": true,
            "result": {
                "written": true,
                "path": "plumb-view.html",
                "bytes": bytes,
                "title": "Knowledge graph",
                "documents": 52,
                "links": 16,
                "groups": 5,
                "grouping": ["family"],
                "text": true,
                "excluded": { "documents": 0, "by": [] },
                "hidden_ref_types": [],
                "ungrouped": [{ "key": "family", "group": "(no family)", "documents": 47 }],
                "not_shown": { "documents": 0, "references": 0 },
                "findings": null
            },
            "errors": []
        })
    );
}

/// `view-edge` variants `hide-ref-types` (the 7 `see-also` links gone: 9 links) and
/// `list-field` (two selectors, `Ärger/target` matching both: 3 documents, counted once in the
/// total and in each selector).
#[test]
fn view_edge_hidden_types_and_several_selectors() {
    let dir = edge_variant("hide-ref-types");
    let finding = edge_finding_line(dir.path());
    let out = plumb(&["view"], dir.path());
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    let bytes = std::fs::metadata(dir.path().join("plumb-view.html"))
        .unwrap()
        .len();
    assert_eq!(
        out.stdout,
        format!(
            "plumb view: wrote plumb-view.html ({bytes} bytes)\n\
             Knowledge graph: 52 documents, 9 links, 8 groups by folder\n\
             hidden reference types: see-also\n\
             {finding}\n"
        )
    );
    let v = json_of(&plumb(&["--format", "json", "view"], dir.path()));
    assert_schema_valid(&v);
    assert_eq!(v["result"]["hidden_ref_types"], json!(["see-also"]));
    assert_eq!(v["result"]["links"], 9);

    let dir = edge_variant("list-field");
    let out = plumb(&["view"], dir.path());
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(
        lines[1..3],
        [
            "Knowledge graph: 49 documents, 9 links, 6 groups by folder",
            "hidden: 3 documents (tags = core: 3, status = retired: 1)",
        ]
    );
    let v = json_of(&plumb(&["--format", "json", "view"], dir.path()));
    assert_schema_valid(&v);
    assert_eq!(
        v["result"]["excluded"],
        json!({ "documents": 3, "by": [
            { "field": "tags", "op": "=", "value": "core", "documents": 3 },
            { "field": "status", "op": "=", "value": "retired", "documents": 1 }
        ] })
    );
}

/// A grouping list of three keys (`dir` written as `folder`), and `(no type)` when the list
/// ends with a field (contracts/cli.md: `<a>, then <b>, then …`).
#[test]
fn grouping_line_names_every_key() {
    let dir = edge_variant("family");
    let toml = std::fs::read_to_string(dir.path().join("plumb.toml")).unwrap();
    std::fs::write(
        dir.path().join("plumb.toml"),
        toml.replace(
            "group_by = \"family\"",
            "group_by = [\"family\", \"dir\", \"type\"]",
        ),
    )
    .unwrap();
    let out = plumb(&["view"], dir.path());
    let lines: Vec<&str> = out.stdout.lines().collect();
    // Every document falls back to `dir` at the latest: the family-dir groups (10).
    assert_eq!(
        lines[1..3],
        [
            "Knowledge graph: 52 documents, 16 links, 10 groups by family",
            "grouped by family, then folder, then type",
        ]
    );
    let dir = edge_variant("type");
    let out = plumb(&["view"], dir.path());
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(
        lines[1..3],
        [
            "Knowledge graph: 52 documents, 16 links, 3 groups by type",
            "(no type): 1 document",
        ]
    );
}

// ---------------------------------------------------------------------------------------------
// US4 (T046): the renderer never interprets text as markup (contracts/html.md "Safety")
// ---------------------------------------------------------------------------------------------

const VIEW_JS: &str = include_str!("../assets/view/view.js");
const VIEW_TEMPLATE: &str = include_str!("../assets/view/template.html");

/// `.setAttribute(` names the renderer may use; each must be a string literal. T046's list plus
/// `aria-activedescendant`, which the search box (US6, an ARIA combobox) sets to the id of the
/// highlighted result (`found-<index>`, never data).
const ATTRIBUTE_ALLOW_LIST: [&str; 8] = [
    "aria-label",
    "aria-expanded",
    "aria-selected",
    "aria-activedescendant",
    "role",
    "tabindex",
    "data-index",
    "hidden",
];

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// The byte offsets of `token` in `src`; a token that starts with an identifier character
/// must not continue one (so `eval(` does not match `retrieval(`).
fn token_at(src: &str, token: &str) -> Vec<usize> {
    let starts_ident = token.chars().next().is_some_and(is_ident);
    src.match_indices(token)
        .map(|(i, _)| i)
        .filter(|&i| !starts_ident || !src[..i].chars().next_back().is_some_and(is_ident))
        .collect()
}

/// What the T046 scan finds in a renderer source: every forbidden API, and every
/// `.setAttribute(` whose first argument is not an allowed string literal. Empty when clean.
fn renderer_violations(js: &str) -> Vec<String> {
    let mut found = Vec::new();
    let line = |i: usize| js[..i].matches('\n').count() + 1;
    for token in [
        "innerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "document.write",
        "eval(",
        "new Function",
        "Function(",
        "setTimeout(\"",
        "setTimeout('",
        "setTimeout(`",
        "setInterval(\"",
        "setInterval('",
        "setInterval(`",
        ".href =",
        ".href=",
        ".src =",
        ".src=",
        "fetch(",
        "XMLHttpRequest",
        "import(",
        "setAttributeNS",
    ] {
        for i in token_at(js, token) {
            found.push(format!("line {}: {token}", line(i)));
        }
    }
    for (i, _) in js.match_indices(".setAttribute(") {
        let args = js[i + ".setAttribute(".len()..].trim_start();
        let name = ['\'', '"']
            .into_iter()
            .find(|&q| args.starts_with(q))
            .and_then(|q| args[1..].find(q).map(|end| &args[1..=end]));
        if !name.is_some_and(|n| ATTRIBUTE_ALLOW_LIST.contains(&n)) {
            found.push(format!(
                "line {}: setAttribute with {}",
                line(i),
                name.unwrap_or("a non-literal name")
            ));
        }
    }
    found
}

/// Inline event attributes (`on…=`) in an HTML template, case-insensitive. Empty when clean.
fn inline_event_attributes(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let b = lower.as_bytes();
    let mut found = Vec::new();
    for (i, _) in lower.match_indices("on") {
        let before = i.checked_sub(1).map(|j| b[j]);
        if !matches!(before, Some(b' ' | b'\t' | b'\n' | b'/' | b'"' | b'\'')) {
            continue;
        }
        let mut j = i + 2;
        let name_start = j;
        while j < b.len() && b[j].is_ascii_alphabetic() {
            j += 1;
        }
        if j == name_start {
            continue;
        }
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        // Only inside a tag: the last `<` before is after the last `>`.
        let inside = lower[..i].rfind('<') > lower[..i].rfind('>');
        if inside && j < b.len() && b[j] == b'=' {
            found.push(lower[i..j].trim_end().to_string());
        }
    }
    found
}

/// T046 (FR-032; contracts/html.md "Safety"): the renderer source uses none of the APIs that
/// turn a string into markup or code, loads nothing, sets no link or source, and sets only
/// allow-listed attributes by literal name; the template has no inline event attribute.
#[test]
fn renderer_never_interprets_text() {
    assert_eq!(renderer_violations(VIEW_JS), Vec::<String>::new());
    assert_eq!(inline_event_attributes(VIEW_TEMPLATE), Vec::<String>::new());
}

/// The scan of T046 can fail: each forbidden form in a sample source is found.
#[test]
fn renderer_scan_finds_each_forbidden_form() {
    let samples = [
        ("a.innerHTML = s;", "innerHTML"),
        ("a.outerHTML", "outerHTML"),
        ("a.insertAdjacentHTML('beforeend', s)", "insertAdjacentHTML"),
        ("document.write(s)", "document.write"),
        ("eval(s)", "eval("),
        ("new Function(s)", "new Function"),
        ("setTimeout(\"x()\", 1)", "setTimeout(\""),
        ("setInterval('x()', 1)", "setInterval('"),
        ("a.href = s", ".href ="),
        ("img.src=s", ".src="),
        ("fetch(u)", "fetch("),
        ("new XMLHttpRequest()", "XMLHttpRequest"),
        ("import(u)", "import("),
        ("e.setAttribute(name, v)", "a non-literal name"),
        ("e.setAttribute('style', v)", "setAttribute with style"),
        (
            "e.setAttribute(\"onclick\", v)",
            "setAttribute with onclick",
        ),
        ("e.setAttributeNS(null, 'href', v)", "setAttributeNS"),
    ];
    for (src, what) in samples {
        let v = renderer_violations(src);
        assert!(v.iter().any(|f| f.contains(what)), "{src}: {v:?}");
    }
    // Clean forms are not flagged.
    for src in [
        "e.setAttribute('aria-label', 'Close')",
        "e.setAttribute( \"role\", 'button')",
        "retrieval(x); e.textContent = s; setTimeout(f, 10);",
    ] {
        assert_eq!(renderer_violations(src), Vec::<String>::new(), "{src}");
    }
    assert_eq!(
        inline_event_attributes("<button id=\"x\" onclick=\"go()\">"),
        vec!["onclick"]
    );
    assert_eq!(
        inline_event_attributes("<img src=x\nONERROR = 'a'>"),
        vec!["onerror"]
    );
    assert_eq!(
        inline_event_attributes("<p>Click on = here</p><b data-x=\"ontop\">"),
        Vec::<String>::new()
    );
}

/// US7 (T061; spec US7 scenario 3, FR-034, contracts/cli.md): `--no-text` on invoicing. The
/// file contains no sentence of any body (three hand-picked from `definitions/invoice.md`,
/// `rules/payment-terms.md` and `procedures/dunning.md`; each is in the file with text), the
/// report says `text: false` (JSON) and `text left out (--no-text)` (text, after the counts),
/// and the file is smaller than with text.
#[test]
fn no_text_leaves_the_bodies_out() {
    let sentences = [
        "is a document we issue to a customer requesting payment for goods or services",
        "These terms apply to every invoice we issue to business customers.",
        "Accounts receivable runs this procedure every working day for all open invoices.",
    ];
    let dir = corpus_copy("invoicing");
    let out = plumb(&["view", "--out", "with.html"], dir.path());
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let with = std::fs::read_to_string(dir.path().join("with.html")).unwrap();
    for s in sentences {
        assert!(with.contains(s), "with text: {s:?} missing");
    }

    let out = plumb(&["view", "--no-text", "--out", "without.html"], dir.path());
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let file = dir.path().join("without.html");
    let bytes = std::fs::metadata(&file).unwrap().len();
    assert_eq!(
        out.stdout,
        format!(
            "plumb view: wrote without.html ({bytes} bytes)\n\
             Knowledge graph: 20 documents, 38 links, 4 groups by folder\n\
             text left out (--no-text)\n"
        )
    );
    assert_eq!(out.stderr, "");
    let without = std::fs::read_to_string(&file).unwrap();
    for s in sentences {
        assert!(!without.contains(s), "--no-text: {s:?} is in the file");
    }
    assert!(
        bytes < with.len() as u64,
        "{bytes} >= {} (with text)",
        with.len()
    );

    let out = plumb(
        &[
            "--format",
            "json",
            "view",
            "--no-text",
            "--out",
            "without.html",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0);
    let v = json_of(&out);
    let mut want = invoicing_report("without.html", bytes);
    want["result"]["text"] = json!(false);
    assert_eq!(v, want);
    assert_schema_valid(&v);
}
