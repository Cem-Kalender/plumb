//! 008 T001 (spec FR-040, SC-005): for a schema without `unresolved_paths`, `binds`,
//! `ambiguous`, `headings` and `code_spans`, every output stays 0.1.6's apart from the listed
//! advisory mention occurrences.
//!
//! For every pre-008 fixture corpus (each `tests/fixtures/**` directory with a `plumb.toml`,
//! `resolution-*` excluded, listed in `guard_008.golden`), the JSON output and exit code of
//! `validate`, `graph`, `mentions --all`, `status`, `lock` (in a temporary copy, with the written
//! `plumb.lock` and `plumb.snapshot`) and `guide` (in a temporary copy, with the written skill
//! file) are recorded as FNV-1a hashes, the release version replaced by `<version>`. Every hash
//! must stay equal, except `mentions --all` and `status` of the fixtures listed in
//! `guard_008.expected` (research R1, hand-reviewed in T002): for those the golden also holds the
//! full JSON, compared member by member and byte for byte (compact serialization, member order
//! kept) after taking out the listed occurrences that are in their 0.1.7 form:
//!
//! - an occurrence in its 0.1.7 form is the `entries` element (`mention`), the `ambiguous_paths`
//!   element (`ambiguous`) or the open `unresolved_paths` element (`unresolved`) at its path,
//!   line and column with the listed source, text, target and status, candidate paths or hint;
//!   it is removed, and its listed derived count changes are subtracted (from `status` too,
//!   decided by the same fixture's `mentions --all` output);
//! - a member absent from the golden that is then zero (a number 0, or an object or array of
//!   nothing but zeros, or empty) is an additive 0.1.7 member and removed (FR-041);
//! - what remains must equal the golden exactly, so an unlisted occurrence, a listed one in any
//!   other form or a wrong count is a difference.
//!
//! An occurrence in its 0.1.6 form is simply absent (every listed 0.1.6 outcome is silence or a
//! dropped self mention), so while a story is not yet built the output equals the golden.
//! [`STRICT`] (set by T030 after every story) requires every listed occurrence in its 0.1.7 form.
//!
//! The golden is written from 0.1.6 code at the start of 008 (Phase 1) with
//! `PLUMB_GUARD_008_BLESS=1` and must stay green through every later phase without re-blessing.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use common::run_cli;
use plumb::fs::WalkdirLister;
use serde_json::Value;

/// Set to `true` by T030 (every story built): every occurrence listed in `guard_008.expected` must
/// be in its 0.1.7 form (and `mentions --all` and `status` of every listed fixture differ from
/// 0.1.6). While `false`, each listed occurrence could have its 0.1.6 or its listed 0.1.7 form.
const STRICT: bool = true;

/// The skill file `plumb guide` writes by default (relative to the corpus root).
const GUIDE_FILE: &str = ".claude/skills/plumb/SKILL.md";

/// The commands whose JSON is compared member by member for listed fixtures.
const MENTIONS: &str = "mentions --all";
const STATUS: &str = "status";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guard_008.golden")
}

fn expected_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guard_008.expected")
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// `text` with the release version replaced by `<version>`.
fn unversioned(text: &str) -> String {
    text.replace(env!("CARGO_PKG_VERSION"), "<version>")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let p = e.unwrap().path();
        let t = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &t);
        } else {
            std::fs::copy(&p, &t).unwrap();
        }
    }
}

/// Every pre-008 fixture corpus below `dir`, as paths relative to the fixtures directory.
fn corpora(dir: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    entries.sort();
    for p in entries {
        let rel = p
            .strip_prefix(fixtures())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel.starts_with("resolution-") {
            continue;
        }
        // 011: `followups-*` fixtures are pinned by their own tests (and guard_011), 012: `ab012-*`
        // by theirs (and guard_012); never in
        // this golden, also on a re-bless.
        if rel.starts_with("followups-") || rel.starts_with("ab012-") {
            continue;
        }
        if p.join("plumb.toml").is_file() {
            out.push(rel);
        }
        corpora(&p, out);
    }
}

/// One command's result: name, exit code, hash of stdout and stderr (and written files), and
/// the stdout and stderr themselves (version replaced).
struct Run {
    cmd: String,
    code: i32,
    hash: u64,
    stdout: String,
    stderr: String,
}

/// Run `args` in a fresh copy of `root`; hash stdout, stderr (the copy's path replaced) and
/// the files `written` (absent: empty) that the command leaves in the copy.
fn in_copy(root: &Path, cmd: &str, args: &[&str], written: &[&str]) -> Run {
    let tmp = tempfile::tempdir().unwrap();
    let copy = tmp.path().join("kb");
    copy_dir(root, &copy);
    let o = run_cli(args, &copy, &WalkdirLister, Some(1));
    let mut bytes = unversioned(&format!("{}\u{0}{}\u{0}", o.stdout, o.stderr))
        .replace(&copy.to_string_lossy().into_owned(), "<root>")
        .into_bytes();
    for (i, name) in written.iter().enumerate() {
        if i > 0 {
            bytes.push(0);
        }
        let file = std::fs::read(copy.join(name)).unwrap_or_default();
        bytes.extend(unversioned(&String::from_utf8_lossy(&file)).into_bytes());
    }
    Run {
        cmd: cmd.to_string(),
        code: o.code,
        hash: fnv(&bytes),
        stdout: String::new(),
        stderr: String::new(),
    }
}

/// The six outputs for the corpus `rel`.
fn outputs(rel: &str) -> Vec<Run> {
    let root = fixtures().join(rel);
    let mut out = Vec::new();
    for args in [
        &["--format", "json", "validate"][..],
        &["--format", "json", "graph"],
        &["--format", "json", "mentions", "--all"],
        &["--format", "json", "status"],
    ] {
        let o = run_cli(args, &root, &WalkdirLister, Some(1));
        let (stdout, stderr) = (unversioned(&o.stdout), unversioned(&o.stderr));
        let hash = fnv(format!("{stdout}\u{0}{stderr}").as_bytes());
        out.push(Run {
            cmd: args[2..].join(" "),
            code: o.code,
            hash,
            stdout,
            stderr,
        });
    }
    out.push(in_copy(
        &root,
        "lock",
        &["--format", "json", "lock"],
        &["plumb.lock", "plumb.snapshot"],
    ));
    out.push(in_copy(
        &root,
        "guide",
        &["--format", "json", "guide"],
        &[GUIDE_FILE],
    ));
    out
}

/// The 0.1.7 form of a listed occurrence (`guard_008.expected`, column 9).
#[derive(Debug)]
enum Form {
    Mention { target: String, status: String },
    Ambiguous(Vec<String>),
    Unresolved(Option<String>),
}

/// One row of `guard_008.expected`.
#[derive(Debug)]
struct Occurrence {
    fixture: String,
    file: String,
    line: u64,
    column: u64,
    class: String,
    text: String,
    source: String,
    form: Form,
    /// (command, member path under `result`, change).
    derived: Vec<(String, Vec<String>, i64)>,
}

impl Occurrence {
    fn label(&self) -> String {
        format!(
            "{} {}:{}:{} {} ({})",
            self.fixture, self.file, self.line, self.column, self.text, self.class
        )
    }

    /// Whether `v` (an element of the member this form lives in) is this occurrence's 0.1.7
    /// form.
    fn is(&self, v: &Value) -> bool {
        let at = v["path"] == self.file.as_str()
            && v["line"] == self.line
            && v["column"] == self.column
            && v["source"] == self.source.as_str()
            && v["text"] == self.text.as_str();
        at && match &self.form {
            Form::Mention { target, status } => {
                v["kind"] == "path"
                    && v["target"] == target.as_str()
                    && v["status"] == status.as_str()
            }
            Form::Ambiguous(paths) => {
                let mut got: Vec<&str> = v["candidates"]
                    .as_array()
                    .map(|c| c.iter().filter_map(|c| c["path"].as_str()).collect())
                    .unwrap_or_default();
                got.sort_unstable();
                got == paths.iter().map(String::as_str).collect::<Vec<_>>()
            }
            Form::Unresolved(hint) => {
                v["status"] == "open"
                    && match hint {
                        Some(h) => v["hint"] == h.as_str(),
                        None => v["hint"].is_null(),
                    }
            }
        }
    }

    /// The `mentions --all` result member holding the 0.1.7 form.
    fn member(&self) -> &'static str {
        match self.form {
            Form::Mention { .. } => "entries",
            Form::Ambiguous(_) => "ambiguous_paths",
            Form::Unresolved(_) => "unresolved_paths",
        }
    }
}

fn read_expected() -> Vec<Occurrence> {
    let text = std::fs::read_to_string(expected_path()).expect("guard_008.expected is committed");
    let mut out = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        assert_eq!(f.len(), 10, "guard_008.expected: {line}");
        assert!(
            matches!(f[4], "C1" | "C2" | "C3" | "C4" | "C5" | "C6"),
            "class: {line}"
        );
        let (kind, rest) = f[8].split_once(' ').unwrap_or((f[8], ""));
        let form = match kind {
            "mention" => {
                let (target, status) = rest.split_once(' ').expect("mention <target> <status>");
                Form::Mention {
                    target: target.to_string(),
                    status: status.to_string(),
                }
            }
            "ambiguous" => {
                let mut paths: Vec<String> = rest.split(',').map(str::to_string).collect();
                paths.sort();
                Form::Ambiguous(paths)
            }
            "unresolved" => Form::Unresolved((rest != "-").then(|| rest.to_string())),
            other => panic!("0.1.7 form {other}: {line}"),
        };
        let derived = f[9]
            .split(' ')
            .map(|d| {
                let (cmd, rest) = d.split_once(':').expect("<command>:<path>+<n>");
                let (path, n) = rest.split_once('+').expect("<command>:<path>+<n>");
                let cmd = match cmd {
                    "mentions" => MENTIONS,
                    "status" => STATUS,
                    other => panic!("derived command {other}: {line}"),
                };
                (
                    cmd.to_string(),
                    path.split('.').map(str::to_string).collect(),
                    n.parse().unwrap(),
                )
            })
            .collect();
        out.push(Occurrence {
            fixture: f[0].to_string(),
            file: f[1].to_string(),
            line: f[2].parse().unwrap(),
            column: f[3].parse().unwrap(),
            class: f[4].to_string(),
            text: f[5].to_string(),
            source: f[6].to_string(),
            form,
            derived,
        });
    }
    out
}

/// Whether `v` is zero: a number 0, or an object or array of nothing but zeros (or empty).
fn is_zero(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_i64() == Some(0),
        Value::Object(m) => m.values().all(is_zero),
        Value::Array(a) => a.iter().all(is_zero),
        _ => false,
    }
}

/// Remove from `got` every member absent from `want` that is zero, recursively.
fn drop_new_zeros(got: &mut Value, want: &Value) {
    if let (Value::Object(g), Value::Object(w)) = (got, want) {
        g.retain(|k, v| w.contains_key(k) || !is_zero(v));
        for (k, v) in g.iter_mut() {
            if let Some(wv) = w.get(k) {
                drop_new_zeros(v, wv);
            }
        }
    }
}

/// Subtract `n` from the number at `path` below `result` in `v`; false when there is none.
fn subtract(v: &mut Value, path: &[String], n: i64) -> bool {
    let mut at = &mut v["result"];
    for p in path {
        match at.get_mut(p.as_str()) {
            Some(next) => at = next,
            None => return false,
        }
    }
    match at.as_i64() {
        Some(x) => {
            *at = Value::from(x - n);
            true
        }
        None => false,
    }
}

/// The first difference between `got` and `want`, as a member path with both values.
fn first_difference(got: &Value, want: &Value, path: &str) -> String {
    match (got, want) {
        (Value::Object(g), Value::Object(w)) => {
            let gk: Vec<&String> = g.keys().collect();
            let wk: Vec<&String> = w.keys().collect();
            if gk != wk {
                return format!("{path}: members {gk:?}, golden {wk:?}");
            }
            for (k, gv) in g {
                if gv != &w[k] {
                    return first_difference(gv, &w[k], &format!("{path}.{k}"));
                }
            }
            format!("{path}: member order")
        }
        (Value::Array(g), Value::Array(w)) => {
            for (i, (gv, wv)) in g.iter().zip(w).enumerate() {
                if gv != wv {
                    return first_difference(gv, wv, &format!("{path}[{i}]"));
                }
            }
            format!("{path}: {} elements, golden {}", g.len(), w.len())
        }
        _ => format!("{path}: {got}, golden {want}"),
    }
}

/// Compare a listed fixture's `mentions --all` or `status` JSON with the golden's, allowing the
/// listed occurrences' 0.1.7 forms. `found` holds the occurrences found in their 0.1.7 form (set
/// from `mentions --all`, which is compared first, read for `status`). Returns the differences.
fn compare_listed(
    rel: &str,
    run: &Run,
    golden: &(String, Value),
    listed: &[&Occurrence],
    found: &mut BTreeSet<usize>,
) -> Vec<String> {
    let (want_stderr, want) = golden;
    let mut diffs = Vec::new();
    if &run.stderr != want_stderr {
        diffs.push(format!(
            "{rel}: {}: stderr changed: {}",
            run.cmd, run.stderr
        ));
    }
    let Ok(mut got) = serde_json::from_str::<Value>(&run.stdout) else {
        return vec![format!("{rel}: {}: stdout is not JSON", run.cmd)];
    };
    if run.cmd == MENTIONS {
        for (i, o) in listed.iter().enumerate() {
            let Some(items) = got["result"]
                .get_mut(o.member())
                .and_then(Value::as_array_mut)
            else {
                continue;
            };
            let before = items.len();
            items.retain(|v| !o.is(v));
            match before - items.len() {
                0 => {}
                1 => {
                    found.insert(i);
                }
                n => diffs.push(format!("{}: {n} elements in its 0.1.7 form", o.label())),
            }
        }
        // An emptied 0.1.7 member is omitted when empty (FR-041).
        if let Some(r) = got["result"].as_object_mut() {
            for m in ["ambiguous_paths", "unresolved_paths"] {
                if r.get(m)
                    .and_then(Value::as_array)
                    .is_some_and(Vec::is_empty)
                    && want["result"].get(m).is_none()
                {
                    r.shift_remove(m);
                }
            }
        }
    }
    for &i in found.iter() {
        let o = listed[i];
        for (cmd, path, n) in &o.derived {
            if cmd == &run.cmd && !subtract(&mut got, path, *n) {
                diffs.push(format!(
                    "{}: {cmd}: no count result.{} to change",
                    o.label(),
                    path.join(".")
                ));
            }
        }
    }
    drop_new_zeros(&mut got, want);
    if serde_json::to_string(&got).unwrap() != serde_json::to_string(want).unwrap() {
        diffs.push(format!(
            "{rel}: {}: unlisted difference at {}",
            run.cmd,
            first_difference(&got, want, "")
        ));
    }
    diffs
}

/// The golden: per corpus, (command, exit code, hash); per listed corpus and compared command,
/// (stderr, stdout JSON).
type Golden = (
    BTreeMap<String, Vec<(String, i32, u64)>>,
    BTreeMap<(String, String), (String, Value)>,
);

fn read_golden() -> Golden {
    let text = std::fs::read_to_string(golden_path()).expect("guard_008.golden is committed");
    let mut hashes: BTreeMap<String, Vec<(String, i32, u64)>> = BTreeMap::new();
    let mut json = BTreeMap::new();
    for line in text.lines() {
        let f: Vec<&str> = line.splitn(4, '\t').collect();
        if f[0] == "json" {
            let v: Value = serde_json::from_str(f[3]).unwrap();
            let stderr = v["stderr"].as_str().unwrap().to_string();
            json.insert(
                (f[1].to_string(), f[2].to_string()),
                (stderr, v["stdout"].clone()),
            );
        } else {
            hashes.entry(f[0].to_string()).or_default().push((
                f[1].to_string(),
                f[2].parse().unwrap(),
                u64::from_str_radix(f[3], 16).unwrap(),
            ));
        }
    }
    (hashes, json)
}

fn bless(listed: &BTreeSet<&str>) {
    let mut all = Vec::new();
    corpora(&fixtures(), &mut all);
    let mut text = String::new();
    let mut json = String::new();
    for rel in &all {
        for r in outputs(rel) {
            text.push_str(&format!("{rel}\t{}\t{}\t{:016x}\n", r.cmd, r.code, r.hash));
            if listed.contains(rel.as_str()) && (r.cmd == MENTIONS || r.cmd == STATUS) {
                let stdout: Value = serde_json::from_str(&r.stdout).unwrap();
                let v = serde_json::json!({ "stderr": r.stderr, "stdout": stdout });
                json.push_str(&format!("json\t{rel}\t{}\t{v}\n", r.cmd));
            }
        }
    }
    text.push_str(&json);
    std::fs::write(golden_path(), text).unwrap();
}

#[test]
fn schemas_without_008_keys_change_only_listed_mentions() {
    let expected = read_expected();
    let listed: BTreeSet<&str> = expected.iter().map(|o| o.fixture.as_str()).collect();
    if std::env::var_os("PLUMB_GUARD_008_BLESS").is_some() {
        bless(&listed);
        return;
    }
    let (want, json) = read_golden();
    // The golden lists the corpora as they were at the start of 008; a fixture added later is
    // pinned by its own tests.
    assert!(want.len() >= 100, "{} corpora", want.len());
    for f in &listed {
        assert!(
            want.contains_key(*f),
            "listed fixture {f} is not in the golden"
        );
    }
    let mut changed = Vec::new();
    for (rel, expected_runs) in &want {
        // 011: `followups-*` and 012: `ab012-*` are never compared here (see `corpora`).
        if rel.starts_with("followups-") || rel.starts_with("ab012-") {
            continue;
        }
        assert!(fixtures().join(rel).join("plumb.toml").is_file(), "{rel}");
        let got = outputs(rel);
        assert_eq!(got.len(), expected_runs.len(), "{rel}");
        let rows: Vec<&Occurrence> = expected.iter().filter(|o| &o.fixture == rel).collect();
        let mut found = BTreeSet::new();
        for (w, g) in expected_runs.iter().zip(&got) {
            assert_eq!(w.0, g.cmd, "{rel}");
            if w.1 != g.code {
                changed.push(format!("{rel}: {} (exit {} → {})", w.0, w.1, g.code));
                continue;
            }
            if w.2 == g.hash {
                continue;
            }
            match json.get(&(rel.clone(), g.cmd.clone())) {
                Some(golden) if !rows.is_empty() => {
                    changed.extend(compare_listed(rel, g, golden, &rows, &mut found));
                }
                _ => changed.push(format!("{rel}: {} (output changed)", w.0)),
            }
        }
        if STRICT {
            for (i, o) in rows.iter().enumerate() {
                if !found.contains(&i) {
                    changed.push(format!("{}: not in its 0.1.7 form", o.label()));
                }
            }
        }
    }
    assert!(
        changed.is_empty(),
        "outputs changed:\n{}",
        changed.join("\n")
    );
}

/// The comparison itself: a listed occurrence's 0.1.7 form and its derived counts are allowed,
/// anything else is not (synthetic JSON, no corpus).
#[test]
fn listed_forms_are_the_only_allowed_differences() {
    let row = |form: Form, derived: &str| Occurrence {
        fixture: "f".into(),
        file: "a.md".into(),
        line: 3,
        column: 4,
        class: "C4".into(),
        text: "x.md".into(),
        source: "doc-a".into(),
        form,
        derived: derived
            .split(' ')
            .map(|d| {
                let (cmd, rest) = d.split_once(':').unwrap();
                let (path, n) = rest.split_once('+').unwrap();
                (
                    if cmd == "mentions" { MENTIONS } else { STATUS }.to_string(),
                    path.split('.').map(str::to_string).collect(),
                    n.parse().unwrap(),
                )
            })
            .collect(),
    };
    let unresolved = row(
        Form::Unresolved(None),
        "mentions:counts.unresolved_paths+1 status:mentions.unresolved_paths.corpus+1",
    );
    let golden_m: Value = serde_json::json!({"result": {"entries": [], "counts": {"unlinked": 0}}});
    let golden_s: Value = serde_json::json!({"result": {"mentions": {"corpus": 0}}});
    let element = serde_json::json!({"path": "a.md", "line": 3, "column": 4, "source": "doc-a",
        "text": "x.md", "status": "open", "hint": null});
    let run = |cmd: &str, v: &Value| Run {
        cmd: cmd.into(),
        code: 0,
        hash: 0,
        stdout: v.to_string(),
        stderr: String::new(),
    };
    let check = |m: &Value, s: &Value| {
        let mut found = BTreeSet::new();
        let mut d = compare_listed(
            "f",
            &run(MENTIONS, m),
            &(String::new(), golden_m.clone()),
            &[&unresolved],
            &mut found,
        );
        d.extend(compare_listed(
            "f",
            &run(STATUS, s),
            &(String::new(), golden_s.clone()),
            &[&unresolved],
            &mut found,
        ));
        (d, found.len())
    };
    // 0.1.6 form: equal to the golden.
    assert_eq!(check(&golden_m, &golden_s), (vec![], 0));
    // 0.1.7 form with its derived counts.
    let m = serde_json::json!({"result": {"entries": [], "unresolved_paths": [element],
        "counts": {"unlinked": 0, "unresolved_paths": 1}}});
    let s = serde_json::json!({"result": {"mentions": {"corpus": 0,
        "unresolved_paths": {"touched": 0, "corpus": 1}}}});
    assert_eq!(check(&m, &s), (vec![], 1));
    // A wrong count, another hint, or an unlisted element is a difference.
    let wrong_count = serde_json::json!({"result": {"entries": [], "unresolved_paths": [element],
        "counts": {"unlinked": 1, "unresolved_paths": 1}}});
    assert_eq!(check(&wrong_count, &s).0.len(), 1);
    let mut other = element.clone();
    other["hint"] = Value::from("y.md");
    let m2 = serde_json::json!({"result": {"entries": [], "unresolved_paths": [other],
        "counts": {"unlinked": 0, "unresolved_paths": 1}}});
    assert!(!check(&m2, &golden_s).0.is_empty());
    let s2 = serde_json::json!({"result": {"mentions": {"corpus": 0,
        "unresolved_paths": {"touched": 0, "corpus": 1}}}});
    assert!(
        !check(&golden_m, &s2).0.is_empty(),
        "status count without the occurrence"
    );
}
