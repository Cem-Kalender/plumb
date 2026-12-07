//! 008 US3 (T020; spec FR-020–FR-027, US3 acceptance scenarios): key bindings at the CLI on
//! the synthetic `resolution-keys` fixture and its broken twin `resolution-keys-errors`
//! (hand-written truth sets in their `expected/`; see the fixtures' READMEs): `mentions`,
//! `validate` (`numbering.unknown-bind`, `citation.ambiguous`), schema errors (exit 3),
//! the `rename-id` refusal and the guide lines.

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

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

fn snapshot_files(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// A temporary copy of `resolution-keys` with `schema` (relative to the fixture) as its
/// `plumb.toml`, edited by `edit`.
fn with_schema(schema: &str, edit: impl Fn(&str) -> String) -> tempfile::TempDir {
    let src = fixture_dir("resolution-keys");
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&src, dir.path());
    let text = std::fs::read_to_string(src.join(schema)).unwrap();
    std::fs::write(dir.path().join("plumb.toml"), edit(&text)).unwrap();
    dir
}

fn variant(name: &str) -> tempfile::TempDir {
    let rel = if name == "plumb" {
        "plumb.toml".to_string()
    } else {
        format!("variants/{name}.toml")
    };
    with_schema(&rel, str::to_string)
}

fn text(args: &[&str], root: &Path) -> (i32, String) {
    let o = run_cli(args, root, &WalkdirLister, Some(1));
    (o.code, format!("{}{}", o.stdout, o.stderr))
}

fn json_of(args: &[&str], root: &Path) -> (i32, Value) {
    let mut full = vec!["--format", "json"];
    full.extend_from_slice(args);
    let o = run_cli(&full, root, &WalkdirLister, Some(1));
    let v =
        serde_json::from_str(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}{}", o.stdout, o.stderr));
    (o.code, v)
}

fn view(f: &Value) -> Value {
    json!({
        "rule": f["rule"],
        "path": f["path"],
        "line": f["line"],
        "value": f["value"],
        "message": f["message"],
        "fix": f["fix"],
        "related": f["related"],
        "suggestion": f["suggestion"],
    })
}

/// Acceptance 1, 2 and K12 at the CLI: `mentions --all` lists the K4 and K12 key mentions and
/// the K3 undefined citation of `intake-steps`; nothing for K2 or K5; `none.toml` gives 0.1.4's.
#[test]
fn mentions_follow_the_bindings() {
    let dir = variant("plumb");
    let (code, v) = json_of(&["mentions", "--all"], dir.path());
    assert_eq!(code, 0, "{v}");
    let r = &v["result"];
    let keys: Vec<(String, u64, u64, String, String)> = r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["path"].as_str().unwrap().to_string(),
                m["line"].as_u64().unwrap(),
                m["column"].as_u64().unwrap(),
                m["source"].as_str().unwrap().to_string(),
                m["target"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let row = |p: &str, l, c, s: &str, t: &str| (p.to_string(), l, c, s.to_string(), t.to_string());
    assert_eq!(
        keys,
        [
            row(
                "policies/access.md",
                7,
                52,
                "policy-access",
                "exceptions-register"
            ),
            row("policies/billing.md", 8, 30, "policy-billing", "ops-b-log"),
            row(
                "policies/escalation.md",
                7,
                25,
                "policy-escalation",
                "procedure-intake"
            ),
            row(
                "procedures/intake.md",
                20,
                54,
                "procedure-intake#external-references",
                "exceptions-register"
            ),
        ]
    );
    let undefined = r["undefined"].as_array().unwrap();
    assert_eq!(undefined.len(), 1, "{undefined:?}");
    assert_eq!(undefined[0]["path"], "procedures/intake.md");
    assert_eq!(undefined[0]["line"], 15);
    assert_eq!(undefined[0]["column"], 62);
    assert_eq!(undefined[0]["numbering"], "intake-steps");
    assert_eq!(undefined[0]["key"], "E9");
    assert_eq!(undefined[0]["hint"], json!(["E5", "E6"]));
    assert_eq!(
        r["ambiguous_keys"],
        json!([{ "numbering": "billing-b", "key": "B7", "definitions": ["billing-b-log", "ops-b-log"] }])
    );

    let dir = variant("none");
    let (_, v) = json_of(&["mentions", "--all"], dir.path());
    let targets: Vec<(&str, &str)> = v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["path"].as_str().unwrap(), m["target"].as_str().unwrap()))
        .collect();
    assert_eq!(
        targets,
        [
            ("policies/access.md", "exceptions-register"),
            ("policies/billing.md", "ops-b-log"),
            ("policies/escalation.md", "exceptions-register"),
            ("procedures/intake.md", "exceptions-register"),
        ]
    );
    assert_eq!(v["result"]["undefined"], json!([]));
}

/// The fixture validates clean with `binds` (no finding for a non-empty region).
#[test]
fn bound_fixture_validates_clean() {
    let dir = variant("plumb");
    let (code, out) = text(&["validate"], dir.path());
    assert_eq!(code, 0, "{out}");
}

/// K7 (acceptance 3): with `ambiguous = "finding"` on `ops-b`, `validate` reports exactly
/// `citation.ambiguous` at the K6 occurrence (exit 1) and `plumb lock` refuses.
#[test]
fn strict_ambiguity_fails_validate_and_lock() {
    let dir = variant("strict");
    let (code, v) = json_of(&["validate"], dir.path());
    assert_eq!(code, 1, "{v}");
    let got: Vec<Value> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let mut f = view(f);
            f.as_object_mut().unwrap().remove("related");
            f
        })
        .collect();
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(
            fixture_dir("resolution-keys").join("expected/findings-strict.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(Value::Array(got), want);
    let (code, out) = text(&["lock"], dir.path());
    assert_ne!(code, 0, "{out}");
    assert!(!dir.path().join("plumb.lock").exists());
}

/// K13, K14 (acceptance 4): the broken fixture's findings are exactly `expected/findings.json`.
#[test]
fn unknown_bind_findings() {
    let root = fixture_dir("resolution-keys-errors");
    let (code, v) = json_of(&["validate"], &root);
    assert_eq!(code, 1, "{v}");
    let got: Vec<Value> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(view)
        .collect();
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected/findings.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(Value::Array(got), want);
}

/// Acceptance 5 (must fail): `binds = []` and a repeated entry are schema errors (exit 3), as
/// is every other `errors/` schema.
#[test]
fn malformed_binds_exit_3() {
    let src = fixture_dir("resolution-keys");
    let mut files: Vec<String> = std::fs::read_dir(src.join("errors"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert!(files.contains(&"binds-empty.toml".to_string()));
    assert!(files.contains(&"binds-repeated.toml".to_string()));
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(src.join("expected/schema-errors.json")).unwrap(),
    )
    .unwrap();
    for file in files {
        let dir = with_schema(&format!("errors/{file}"), str::to_string);
        let o = run_cli(
            &["--format", "json", "validate"],
            dir.path(),
            &WalkdirLister,
            Some(1),
        );
        assert_eq!(o.code, 3, "{file}: {}{}", o.stdout, o.stderr);
        let v: Value = serde_json::from_str(&o.stdout).unwrap();
        let codes: Vec<&str> = v["errors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["code"].as_str().unwrap())
            .collect();
        let want: Vec<&str> = expected[&file]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["code"].as_str().unwrap())
            .collect();
        assert_eq!(codes, want, "{file}: {v}");
    }
}

/// Acceptance 5 (must fail), FR-026: `rename-id` of an ID or section address named in `binds`
/// is refused (exit 1, rule `numbering.unknown-bind`, value the old address), nothing changed.
#[test]
fn rename_id_refuses_what_binds_names() {
    for (old, new, part, what) in [
        (
            "procedure-intake",
            "procedure-intake-steps",
            "ID",
            "its ID is the document of a `doc:` entry",
        ),
        (
            "procedure-intake#external-references",
            "procedure-intake#outside-references",
            "anchor",
            "it is a `doc:` entry",
        ),
    ] {
        let dir = variant("plumb");
        let before = snapshot_files(dir.path());
        let (code, v) = json_of(&["rename-id", old, new], dir.path());
        assert_eq!(code, 1, "{v}");
        let refusal = &v["result"]["refused"];
        let r = if refusal.is_array() {
            &refusal[0]
        } else {
            refusal
        };
        assert_eq!(r["rule"], "numbering.unknown-bind", "{v}");
        assert_eq!(r["value"], old, "{v}");
        // `exc` (name order) names `procedure-intake#external-references`, so it is first
        // for the ID as well.
        let numbering = "exc";
        assert_eq!(
            r["message"],
            format!(
                "`{old}` is named in `binds` of [numberings.{numbering}] in plumb.toml ({what}); with a new {part} that entry would name no part of the corpus; nothing was changed"
            ),
            "{v}"
        );
        assert_eq!(
            r["fix"],
            format!(
                "change the {part} in the document and in `binds` of plumb.toml by hand, then run plumb rename-id <old> <new> to rewrite the references"
            ),
            "{v}"
        );
        assert_eq!(snapshot_files(dir.path()), before, "{old}");
    }
}

/// The "Numbered items" section of the guide `plumb guide` writes for the corpus in `root`.
fn numbered_items(root: &Path) -> String {
    let (code, out) = text(&["guide"], root);
    assert_eq!(code, 0, "{out}");
    let guide = std::fs::read_to_string(root.join(".claude/skills/plumb/SKILL.md")).unwrap();
    let start = guide.find("\n## Numbered items\n").expect("numbered items");
    let rest = &guide[start + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |e| e + 4);
    rest[..end].to_string()
}

/// The part of the numbered-items section for numbering `name` (up to the next numbering),
/// ending in one newline.
fn numbering_part(section: &str, name: &str) -> String {
    let head = format!("### `{name}`\n");
    let start = section.find(&head).unwrap_or_else(|| panic!("{name}"));
    let rest = &section[start..];
    let end = rest[head.len()..]
        .find("\n### ")
        .map_or(rest.len(), |e| e + head.len() + 1);
    format!("{}\n", rest[..end].trim_end())
}

const BINDS_TAIL: &str =
    ". In these regions this numbering's keys are the ones meant; the nearest binding wins.\n";
const STRICT_LINE: &str = "- A citation that matches several definitions is a validation error; write the entry or section address.\n";

/// FR-027 (contracts/cli.md "Guide text"): a `- Binds:` line (entries as code spans, sorted)
/// as the last line of each numbering declaring `binds`; the strict-ambiguity line directly
/// after `- Undefined citations:` only with `ambiguous = "finding"`; neither otherwise.
#[test]
fn guide_lines_for_binds_and_ambiguous() {
    let dir = variant("strict");
    let section = numbered_items(dir.path());
    let exc = numbering_part(&section, "exc");
    assert!(
        exc.ends_with(&format!(
            "- Binds: `doc:procedure-intake#external-references`{BINDS_TAIL}"
        )),
        "{exc}"
    );
    let steps = numbering_part(&section, "intake-steps");
    assert!(
        steps.ends_with(&format!(
            "- Binds: `doc:procedure-intake`, `policies/escalation.md`{BINDS_TAIL}"
        )),
        "{steps}"
    );
    let ops = numbering_part(&section, "ops-b");
    let undefined = ops.find("- Undefined citations:").expect("undefined line");
    let next = &ops[undefined..];
    let after = &next[next.find('\n').unwrap() + 1..];
    assert!(after.starts_with(STRICT_LINE), "{ops}");
    for name in ["billing-b", "ops-b"] {
        assert!(
            !numbering_part(&section, name).contains("- Binds:"),
            "{name}"
        );
    }
    for name in ["billing-b", "exc", "intake-steps"] {
        assert!(
            !numbering_part(&section, name).contains(STRICT_LINE),
            "{name}"
        );
    }
    // Without the new keys: neither line, and the guide equals the one written without them.
    let none = numbered_items(variant("none").path());
    assert!(!none.contains("- Binds:"), "{none}");
    assert!(!none.contains(STRICT_LINE), "{none}");
    let mut stripped = section.clone();
    for line in [
        format!("- Binds: `doc:procedure-intake#external-references`{BINDS_TAIL}"),
        format!("- Binds: `doc:procedure-intake`, `policies/escalation.md`{BINDS_TAIL}"),
        STRICT_LINE.to_string(),
    ] {
        stripped = stripped.replacen(&line, "", 1);
    }
    assert_eq!(stripped, none);
}
