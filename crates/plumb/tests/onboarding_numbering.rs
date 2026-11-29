//! 006 T053: onboarding acceptance for numberings (spec US5, SC-003, SC-005). The synthetic
//! onboarding fixture (`tests/fixtures/onboarding/`, research R15) declares the numberings `adr`,
//! `b-policies` and `b-procedures`; its hand-written truth set lists every undefined citation
//! (`expected/undefined.json`) and every defined `B` citation with the register it resolves to
//! (`expected/b-numbering.json`).

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::Value;

fn onboarding() -> std::path::PathBuf {
    fixture_dir("onboarding")
}

fn json(args: &[&str], root: &Path) -> (i32, Value) {
    let mut full = vec!["--format", "json"];
    full.extend_from_slice(args);
    let o = run_cli(&full, root, &WalkdirLister, Some(1));
    let v = serde_json::from_str(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}", o.stdout));
    (o.code, v)
}

fn read_json(rel: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(onboarding().join(rel)).unwrap()).unwrap()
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

/// A temporary copy of the onboarding fixture whose `plumb.toml` is `edit(plumb.toml)`.
fn copy_with_schema(edit: impl Fn(&str) -> String) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&onboarding(), dir.path());
    let schema = std::fs::read_to_string(dir.path().join("plumb.toml")).unwrap();
    std::fs::write(dir.path().join("plumb.toml"), edit(&schema)).unwrap();
    dir
}

/// The schema without its `[numberings.*]` tables (they are the last tables of the file).
fn without_numberings(schema: &str) -> String {
    let at = schema.find("\n[numberings.").expect("numberings declared");
    format!("{}\n", schema[..at].trim_end())
}

/// The fixture declares the three numberings its README names, and they define keys without
/// a finding: no duplicate key, no unknown register.
#[test]
fn onboarding_declares_its_numberings() {
    let schema = std::fs::read_to_string(onboarding().join("plumb.toml")).unwrap();
    let s = plumb_core::schema::parse_schema(&schema).unwrap();
    let names: Vec<&str> = s.numberings.keys().map(String::as_str).collect();
    assert_eq!(names, ["adr", "b-policies", "b-procedures"]);
    let (code, v) = json(&["validate"], &onboarding());
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["findings"], serde_json::json!([]));
}

/// Invariance (FR-034): advisory citations change no exit code. Every command exits as it does
/// for the same corpus without numberings.
#[test]
fn advisory_citations_change_no_exit_code() {
    let plain = copy_with_schema(without_numberings);
    for args in [
        &["validate"][..],
        &["stale"],
        &["lock", "--check"],
        &["status"],
        &["mentions", "--all"],
    ] {
        let (with, _) = json(args, &onboarding());
        let (without, _) = json(args, plain.path());
        assert_eq!(with, without, "{args:?}");
    }
}

/// SC-005: exactly the planted undefined citations are reported (`ADR-7a` is no citation; every
/// defined citation is not in the list).
#[test]
fn undefined_citations_match_the_truth_set() {
    let (code, v) = json(&["mentions", "--all"], &onboarding());
    assert_eq!(code, 0);
    let got: Vec<Value> = v["result"]["undefined"]
        .as_array()
        .expect("`undefined` in the mentions result")
        .iter()
        .map(|u| {
            let mut u = u.clone();
            let o = u.as_object_mut().unwrap();
            assert!(o.remove("notlink_command").is_some(), "{u}");
            u
        })
        .collect();
    assert_eq!(Value::Array(got), read_json("expected/undefined.json"));
}

/// SC-003: every defined `B` citation is a `key` mention of the register its numbering's scope
/// selects (a policy's `B1` the policy register's, a procedure's the procedure register's).
#[test]
fn b_citations_resolve_per_scope() {
    let (code, v) = json(&["mentions", "--all"], &onboarding());
    assert_eq!(code, 0);
    let is_b_key = |t: &str| {
        t.strip_prefix('B')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let mut got: Vec<Value> = v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "key" && is_b_key(m["text"].as_str().unwrap()))
        .map(|m| {
            let path = m["path"].as_str().unwrap();
            let numbering = if path.starts_with("policies/") {
                "b-policies"
            } else {
                assert!(path.starts_with("procedures/"), "{m}");
                "b-procedures"
            };
            let target = m["target"].as_str().unwrap();
            serde_json::json!({
                "path": path,
                "line": m["line"],
                "column": m["column"],
                "source": m["source"],
                "numbering": numbering,
                "key": m["text"],
                "target": target.split('#').next().unwrap(),
            })
        })
        .collect();
    got.sort_by_key(|m| {
        (
            m["path"].as_str().unwrap().to_string(),
            m["line"].as_u64(),
            m["column"].as_u64(),
        )
    });
    assert_eq!(Value::Array(got), read_json("expected/b-numbering.json"));
}

/// FR-034: with `undefined = "finding"` on every numbering, `validate` exits 1 with exactly one
/// `citation.undefined` finding per planted undefined citation (validate never reads
/// `plumb.notlinks`).
#[test]
fn strict_numberings_make_exactly_those_findings() {
    let strict = copy_with_schema(|s| {
        s.replace(
            "pattern = \"ADR-[1-9][0-9]*\"\n",
            "pattern = \"ADR-[1-9][0-9]*\"\nundefined = \"finding\"\n",
        )
        .replace(
            "pattern = \"B[1-9][0-9]*\"\n",
            "pattern = \"B[1-9][0-9]*\"\nundefined = \"finding\"\n",
        )
    });
    let schema = std::fs::read_to_string(strict.path().join("plumb.toml")).unwrap();
    assert_eq!(schema.matches("undefined = \"finding\"").count(), 3);
    let (code, v) = json(&["validate"], strict.path());
    assert_eq!(code, 1, "{v}");
    let got: Vec<(String, u64, String, String)> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["path"].as_str().unwrap().to_string(),
                f["line"].as_u64().unwrap(),
                f["rule"].as_str().unwrap().to_string(),
                f["value"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let mut want: Vec<(String, u64, String, String)> = read_json("expected/undefined.json")
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            (
                u["path"].as_str().unwrap().to_string(),
                u["line"].as_u64().unwrap(),
                "citation.undefined".to_string(),
                u["key"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    want.sort();
    assert_eq!(got, want);
}

// 006 T056/T057 on the hand-written numbering fixture (`tests/fixtures/numbering/`, T051).

fn numbering() -> std::path::PathBuf {
    fixture_dir("numbering")
}

fn read_numbering_json(rel: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(numbering().join(rel)).unwrap()).unwrap()
}

/// A temporary copy of the numbering fixture.
fn numbering_copy() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&numbering(), dir.path());
    dir
}

/// FR-033, FR-034: `mentions --all` lists exactly `expected/undefined.json` (dismissed
/// `ADR-101` included; the strict `ctl` citations without a `notlink_command`) and exactly the
/// `key` mentions of `expected/key-mentions.json`; no key is ambiguous.
#[test]
fn numbering_fixture_matches_its_truth_set() {
    let (code, v) = json(&["mentions", "--all"], &numbering());
    assert_eq!(code, 0, "{v}");
    let r = &v["result"];
    let undefined: Vec<Value> = r["undefined"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            let mut u = u.clone();
            let o = u.as_object_mut().unwrap();
            let cmd = o.remove("notlink_command").unwrap();
            let strict = o["numbering"] == "ctl";
            assert_eq!(cmd.is_null(), strict, "{u}");
            if !strict {
                let to = format!(
                    "{}:{}",
                    o["numbering"].as_str().unwrap(),
                    o["key"].as_str().unwrap()
                );
                assert!(cmd.as_str().unwrap().contains(&to), "{cmd}");
            }
            u
        })
        .collect();
    assert_eq!(
        Value::Array(undefined),
        read_numbering_json("expected/undefined.json")
    );
    // `key-mentions.json` names the numbering and the defined key; a mention carries neither,
    // so they are derived from the text (the numbering by prefix, the key in upper case for the
    // case-`ignore` numberings, which are all upper case in the registers).
    let numbering_of = |m: &Value| -> &str {
        let t = m["text"].as_str().unwrap().to_ascii_uppercase();
        let path = m["path"].as_str().unwrap();
        match t.split('-').next().unwrap() {
            "ADR" => "adr",
            "KPI" => "kpi",
            "STD" => "std",
            "CTL" => "ctl",
            _ if path.starts_with("policies/") => "b-policies",
            _ => "b-procedures",
        }
    };
    let keys: Vec<Value> = r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "key")
        .map(|m| {
            let n = numbering_of(m);
            let text = m["text"].as_str().unwrap();
            let key = if matches!(n, "adr" | "kpi" | "std") {
                text.to_ascii_uppercase()
            } else {
                text.to_string()
            };
            serde_json::json!({
                "path": m["path"], "line": m["line"], "column": m["column"],
                "source": m["source"], "numbering": n, "key": key, "text": text,
                "target": m["target"],
            })
        })
        .collect();
    assert_eq!(
        Value::Array(keys),
        read_numbering_json("expected/key-mentions.json")
    );
    assert_eq!(r["ambiguous_keys"], serde_json::json!([]));
    assert_eq!(r["counts"]["undefined"], 7);
    assert_eq!(r["counts"]["undefined_dismissed"], 1);
    // FR-035: the record for the strict `CTL-8` is never applied and is listed as unused.
    let unused: Vec<&str> = r["unused_notlinks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["to"].as_str().unwrap())
        .collect();
    assert_eq!(unused, ["ctl:CTL-8"]);
    // Without `--all`: the open ones only, the counts unchanged.
    let (_, v) = json(&["mentions"], &numbering());
    let open: Vec<&str> = v["result"]["undefined"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        open,
        [
            "CTL-8", "ADR-100", "ADR-123", "B30", "KPI-9", "CTL-9", "B12"
        ]
    );
    assert_eq!(v["result"]["counts"], r["counts"]);
}

fn findings(root: &Path) -> (i32, Value) {
    let (code, v) = json(&["validate"], root);
    let f: Vec<Value> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            serde_json::json!({
                "rule": f["rule"], "path": f["path"], "line": f["line"], "value": f["value"],
                "related": f["related"].as_array().unwrap().iter()
                    .map(|l| format!("{}:{}", l["path"].as_str().unwrap(), l["line"]))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    (code, Value::Array(f))
}

/// FR-034: `citation.undefined` only for `undefined = "finding"` (`ctl`, and `adr` in the
/// variant), with its fix; validate never reads `plumb.notlinks`, so the recorded `ADR-101` is a
/// finding in the variant.
#[test]
fn numbering_fixture_findings() {
    let (code, got) = findings(&numbering());
    assert_eq!(code, 1);
    assert_eq!(got, read_numbering_json("expected/findings.json"));
    let (_, v) = json(&["validate"], &numbering());
    let f = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule"] == "citation.undefined")
        .unwrap()
        .clone();
    assert_eq!(
        f["message"],
        "key `CTL-8` of numbering `ctl` is not defined in any register"
    );
    assert_eq!(
        f["fix"],
        "define the key in a register or correct the citation"
    );
    let dir = numbering_copy();
    std::fs::copy(
        numbering().join("variants/adr-finding.toml"),
        dir.path().join("plumb.toml"),
    )
    .unwrap();
    let (code, got) = findings(dir.path());
    assert_eq!(code, 1);
    assert_eq!(
        got,
        read_numbering_json("expected/findings-adr-finding.json")
    );
}

fn cli(args: &[&str], root: &Path) -> (i32, Value) {
    json(args, root)
}

/// FR-035 with `plumb notlink`: an open undefined citation of an advisory numbering is
/// recorded and then dismissed; a strict numbering's undefined citation is refused with
/// `notlink.strict-numbering` while a `key` mention of the same numbering is recorded; a
/// dismissed citation is `already-dismissed`; `--prune` removes the record for the strict
/// citation only.
#[test]
fn notlink_on_citations() {
    let dir = numbering_copy();
    let root = dir.path();
    let (code, v) = cli(
        &[
            "notlink",
            "pol-retention#scope",
            "adr:ADR-100",
            "--text",
            "ADR-100",
            "--reason",
            "reserved",
        ],
        root,
    );
    assert_eq!(code, 0, "{v}");
    let (_, v) = cli(&["mentions", "--all"], root);
    let u = v["result"]["undefined"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["key"] == "ADR-100")
        .unwrap()
        .clone();
    assert_eq!(u["status"], "dismissed");
    assert_eq!(v["result"]["counts"]["undefined_dismissed"], 2);
    let (code, v) = cli(
        &[
            "notlink",
            "pol-retention#controls",
            "ctl:CTL-9",
            "--text",
            "CTL-9",
            "--reason",
            "r",
        ],
        root,
    );
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["result"]["refused"]["code"], "notlink.strict-numbering");
    let (code, v) = cli(
        &[
            "notlink",
            "pol-retention#controls",
            "register-controls",
            "--text",
            "CTL-2",
            "--reason",
            "only an example",
        ],
        root,
    );
    assert_eq!(code, 0, "{v}");
    let (code, v) = cli(
        &[
            "notlink",
            "pol-archive#archive",
            "adr:ADR-101",
            "--text",
            "ADR-101",
            "--reason",
            "r",
        ],
        root,
    );
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["result"]["refused"]["code"], "notlink.already-dismissed");
    let (code, v) = cli(
        &[
            "notlink",
            "pol-retention#scope",
            "adr:ADR-12",
            "--text",
            "ADR-12",
            "--reason",
            "r",
        ],
        root,
    );
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["result"]["refused"]["code"], "notlink.no-mention");
    let (code, v) = cli(&["notlink", "--prune"], root);
    assert_eq!(code, 0, "{v}");
    let pruned: Vec<&str> = v["result"]["pruned"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["to"].as_str().unwrap())
        .collect();
    assert_eq!(pruned, ["ctl:CTL-8"]);
}

/// A small locked corpus whose only open advisory output after the edit is one undefined
/// citation in a touched file; `numberings` decides whether the schema declares `adr`.
fn status_corpus(numberings: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let schema = std::fs::read_to_string(numbering().join("plumb.toml")).unwrap();
    let mut schema = without_numberings(&schema);
    if numberings {
        schema.push_str(
            "\n[numberings.adr]\ndescription = \"Decisions, for example ADR-1.\"\npattern = \"ADR-[0-9]+\"\nregisters = [\"register-decisions\"]\n",
        );
    }
    std::fs::write(root.join("plumb.toml"), schema).unwrap();
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::create_dir_all(root.join("policies")).unwrap();
    std::fs::write(
        root.join("docs/decisions.md"),
        "---\nid: register-decisions\ntype: register\ntitle: Decisions\n---\n\n# Decisions\n\n| Key | Decision |\n|-----|----------|\n| ADR-1 | Keep it simple |\n",
    )
    .unwrap();
    std::fs::write(
        root.join("policies/p.md"),
        "---\nid: pol-p\ntype: policy\ntitle: P\n---\n\n# P\n\nNothing cited yet.\n",
    )
    .unwrap();
    let (code, v) = cli(&["lock"], root);
    assert_eq!(code, 0, "{v}");
    std::fs::write(
        root.join("policies/p.md"),
        "---\nid: pol-p\ntype: policy\ntitle: P\n---\n\n# P\n\nSee ADR-7.\n",
    )
    .unwrap();
    dir
}

/// FR-036: status counts open undefined citations in touched files and the corpus, shows them
/// in their own advisory line, and never selects the next step by them (the next step is as
/// without the numbering).
#[test]
fn status_shows_undefined_citations_without_a_next_step() {
    let with = status_corpus(true);
    let without = status_corpus(false);
    let (code, v) = cli(&["status"], with.path());
    let (code0, v0) = cli(&["status"], without.path());
    assert_eq!(code, code0);
    let m = &v["result"]["mentions"];
    assert_eq!(m["touched"], 0, "{v}");
    assert_eq!(
        m["undefined"],
        serde_json::json!({"touched": 1, "corpus": 1})
    );
    assert_eq!(
        v0["result"]["mentions"]["undefined"],
        serde_json::json!({"touched": 0, "corpus": 0})
    );
    assert_eq!(v["result"]["next_step"], v0["result"]["next_step"]);
    let text = run_cli(&["status"], with.path(), &WalkdirLister, Some(1)).stdout;
    assert!(
        text.contains("1 citation of an undefined key in touched files, 1 in the corpus (advisory; plumb mentions --touched)."),
        "{text}"
    );
    let text0 = run_cli(&["status"], without.path(), &WalkdirLister, Some(1)).stdout;
    assert!(!text0.contains("undefined key"), "{text0}");
}

/// T058 (contracts/mcp.md "Guide sections" 3): the guide's "Numbered items" section is derived
/// from the schema: one subsection per numbering with its description, pattern and case,
/// registers, scope and undefined rule; the CLI guide names `plumb notlink`, the MCP guide the
/// tool; absent without numberings, and the mention kinds name numbered keys only with them.
#[test]
fn guide_numbered_items_are_schema_derived() {
    use plumb_core::guide::{Access, CorpusRoot, generate_for};
    let toml = std::fs::read_to_string(numbering().join("plumb.toml")).unwrap();
    let schema = plumb_core::schema::parse_schema(&toml).unwrap();
    let root = CorpusRoot::default_location();
    let cli = generate_for(&schema, &root, Access::Cli);
    let at = cli.find("\n## Numbered items\n").expect("section");
    let section = &cli[at..];
    assert!(section.contains(
        "\n### `ctl`\n\nControls. Citing a control key that no register defines is an error.\n\n- Pattern: `CTL-[0-9]+` (letter case as written)\n- Registers: `register-controls`\n- Cited from: the whole knowledge base\n- Undefined citations: validation findings (`citation.undefined`): define the key in a register or correct the citation; they cannot be recorded as not a link\n"
    ), "{section}");
    assert!(section.contains(
        "- Registers: `register-procedure-checks`\n- Cited from: `procedures/**`, documents of type `procedure`\n"
    ));
    assert!(section.contains("- Registers: documents of type `standard`\n"));
    assert!(section.contains("- Pattern: `ADR-[0-9]+` (any letter case)\n"));
    assert!(section.contains(
        "record an intentional one (a reserved number) with `plumb notlink` and a reason"
    ));
    assert_eq!(section.matches("\n### ").count(), 6);
    assert!(cli.contains("names a document, section or numbered key without"));
    let mcp = generate_for(&schema, &root, Access::Mcp);
    assert!(mcp.contains("with the `notlink` tool and a reason"));
    let plain = plumb_core::schema::parse_schema(&without_numberings(&toml)).unwrap();
    let g = generate_for(&plain, &root, Access::Cli);
    assert!(!g.contains("Numbered items") && !g.contains("numbered key"));
    assert_eq!(g, generate_for(&plain, &root, Access::Cli));
}

/// A temporary corpus with the numbering fixture's types, `numberings` appended to the schema,
/// and `files` (path, body) as documents (frontmatter from the path: `docs/<x>.md` is the
/// register `register-<x>`, `policies/<x>.md` the policy `pol-<x>`).
fn small_corpus(numberings: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let schema = std::fs::read_to_string(numbering().join("plumb.toml")).unwrap();
    std::fs::write(
        root.join("plumb.toml"),
        format!("{}{numberings}", without_numberings(&schema)),
    )
    .unwrap();
    for (path, body) in files {
        let (dir_name, stem) = path.trim_end_matches(".md").split_once('/').unwrap();
        let (id, ty) = match dir_name {
            "docs" => (format!("register-{stem}"), "register"),
            _ => (format!("pol-{stem}"), "policy"),
        };
        std::fs::create_dir_all(root.join(dir_name)).unwrap();
        std::fs::write(
            root.join(path),
            format!("---\nid: {id}\ntype: {ty}\ntitle: {stem}\n---\n\n# {stem}\n\n{body}"),
        )
        .unwrap();
    }
    dir
}

/// FR-033, FR-034: the hint lists up to two defined keys before and up to two after the cited
/// key in (length, byte) order; two numberings sharing a pattern pool their definitions for a
/// file in both scopes (one is a `key` mention, two are an ambiguous key listed once, none is an
/// undefined citation of each numbering); a register's own definition always wins.
#[test]
fn hints_ambiguity_and_own_definitions() {
    let nums = "\n[numberings.p]\ndescription = \"P keys.\"\npattern = \"B[0-9]+\"\nregisters = [\"register-a\"]\n\n[numberings.q]\ndescription = \"Q keys.\"\npattern = \"B[0-9]+\"\nregisters = [\"register-b\"]\n";
    let dir = small_corpus(
        nums,
        &[
            (
                "docs/a.md",
                "- B1 first\n- B2 second\n- B5 fifth\n- B10 tenth\n- B11 eleventh\n\nSee B1 and B3.\n",
            ),
            ("docs/b.md", "- B1 other first\n- B3 third\n"),
            ("policies/x.md", "Cites B1, B3, B7 and B0.\n"),
        ],
    );
    let (code, v) = json(&["mentions", "--all"], dir.path());
    assert_eq!(code, 0, "{v}");
    let r = &v["result"];
    assert_eq!(
        r["ambiguous_keys"],
        serde_json::json!([{"numbering": "p", "key": "B1", "definitions": ["register-a", "register-b"]}])
    );
    let keys: Vec<(String, String, String)> = r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "key")
        .map(|m| {
            (
                m["source"].as_str().unwrap().to_string(),
                m["text"].as_str().unwrap().to_string(),
                m["target"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    // In `register-a`, `B1` is its own definition; `B3` is `q`'s (the file is in its scope).
    let want = |s: &str, t: &str, g: &str| (s.to_string(), t.to_string(), g.to_string());
    assert_eq!(
        keys,
        [
            want("register-a", "B3", "register-b"),
            want("pol-x", "B3", "register-b")
        ]
    );
    let undefined: Vec<(String, String, Vec<String>)> = r["undefined"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            (
                u["numbering"].as_str().unwrap().to_string(),
                u["key"].as_str().unwrap().to_string(),
                u["hint"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|h| h.as_str().unwrap().to_string())
                    .collect(),
            )
        })
        .collect();
    let h = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        undefined,
        [
            ("p".into(), "B7".into(), h(&["B2", "B5", "B10", "B11"])),
            ("q".into(), "B7".into(), h(&["B1", "B3"])),
            ("p".into(), "B0".into(), h(&["B1", "B2"])),
            ("q".into(), "B0".into(), h(&["B1", "B3"])),
        ]
    );
}

/// T057 (FR-035, FR-040, FR-043; contracts/files.md): `mentions --review` writes one
/// `undefined` line per open undefined citation of an advisory numbering (no line for the strict
/// `ctl`, none for the dismissed `ADR-101`); `--apply` refuses an accept on an undefined line with
/// `review.accept-undefined` (also when already dismissed), writes a reject as `plumb notlink`
/// would, counts a dismissed one as `already_dismissed`, and decides a strict numbering's `key`
/// mention like any mention.
#[test]
fn review_and_apply_of_citations() {
    let dir = numbering_copy();
    let root = dir.path();
    let (code, v) = cli(&["mentions", "--review"], root);
    assert_eq!(code, 0, "{v}");
    let undefined: Vec<(String, String, Value)> = v["result"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "undefined")
        .map(|l| {
            assert_eq!(l["suggested_type"], Value::Null);
            assert_eq!(l["decision"], Value::Null);
            (
                l["to"].as_str().unwrap().to_string(),
                l["text"].as_str().unwrap().to_string(),
                l["locations"].clone(),
            )
        })
        .collect();
    let tos: Vec<&str> = undefined.iter().map(|u| u.0.as_str()).collect();
    assert_eq!(
        tos,
        [
            "b-policies:B30",
            "kpi:KPI-9",
            "adr:ADR-100",
            "adr:ADR-123",
            "b-procedures:B12"
        ]
    );
    assert_eq!(
        undefined[2].2,
        serde_json::json!([{"path": "policies/retention.md", "line": 12, "column": 1}])
    );
    let apply = |lines: &[&str]| {
        let mut text = String::from("{\"plumb_review\":1}\n");
        for l in lines {
            text.push_str(l);
            text.push('\n');
        }
        std::fs::write(root.join("r.jsonl"), text).unwrap();
        let out = cli(&["mentions", "--apply", "r.jsonl"], root);
        std::fs::remove_file(root.join("r.jsonl")).unwrap();
        out
    };
    let accept_open = r#"{"from":"pol-retention#scope","to":"adr:ADR-100","text":"ADR-100","decision":"accept","type":"see-also"}"#;
    let accept_dismissed = r#"{"from":"pol-archive#archive","to":"adr:ADR-101","text":"ADR-101","decision":"accept","type":"see-also"}"#;
    let before = std::fs::read_to_string(root.join("plumb.notlinks")).unwrap();
    let (code, v) = apply(&[accept_open, accept_dismissed]);
    assert_eq!(code, 1, "{v}");
    let codes: Vec<(u64, &str)> = v["result"]["refused"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (l["line"].as_u64().unwrap(), l["code"].as_str().unwrap()))
        .collect();
    assert_eq!(
        codes,
        [
            (2, "review.accept-undefined"),
            (3, "review.accept-undefined")
        ]
    );
    assert_eq!(
        std::fs::read_to_string(root.join("plumb.notlinks")).unwrap(),
        before
    );
    let (code, v) = apply(&[
        r#"{"from":"pol-retention#scope","to":"adr:ADR-100","text":"ADR-100","decision":"reject","reason":"reserved"}"#,
        r#"{"from":"pol-archive#archive","to":"adr:ADR-101","text":"ADR-101","decision":"reject","reason":"reserved"}"#,
        r#"{"from":"pol-retention#controls","to":"register-controls","text":"CTL-2","decision":"accept","type":"see-also"}"#,
    ]);
    assert_eq!(code, 0, "{v}");
    let r = &v["result"];
    assert_eq!(
        (
            r["accepted"].as_u64(),
            r["rejected"].as_u64(),
            r["already_dismissed"].as_u64()
        ),
        (Some(1), Some(1), Some(1)),
        "{v}"
    );
    let notlinks = std::fs::read_to_string(root.join("plumb.notlinks")).unwrap();
    assert!(notlinks.contains(r#"{"from":"pol-retention#scope","to":"adr:ADR-100","text":"ADR-100","reason":"reserved"}"#), "{notlinks}");
    let (_, v) = cli(&["mentions", "--review"], root);
    let open: Vec<&str> = v["result"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "undefined")
        .map(|l| l["to"].as_str().unwrap())
        .collect();
    assert!(!open.contains(&"adr:ADR-100"), "{open:?}");
    // A strict numbering's undefined citation that exists: `review.strict-numbering`, not
    // `review.accept-undefined`.
    let (code, v) = apply(&[
        r#"{"from":"pol-retention#controls","to":"ctl:CTL-9","text":"CTL-9","decision":"accept","type":"see-also"}"#,
    ]);
    assert_eq!(code, 1);
    assert_eq!(
        v["result"]["refused"]["lines"][0]["code"],
        "review.strict-numbering"
    );
}

/// FR-031: a table row or heading inside a blockquote or a list item defines no key, so a
/// citation of it is an undefined citation, not a `key` mention (the review's repro).
#[test]
fn nested_rows_and_headings_define_nothing() {
    let nums = "\n[numberings.adr]\ndescription = \"Decisions.\"\npattern = \"ADR-[0-9]+\"\nregisters = [\"register-a\"]\n";
    let dir = small_corpus(
        nums,
        &[
            (
                "docs/a.md",
                "| Key | Text |\n|-----|------|\n| ADR-1 | top row |\n\n> | Key | Text |\n> |-----|------|\n> | ADR-500 | quoted row |\n\n> ### ADR-501 quoted heading\n\n- item\n\n  ### ADR-502 heading in an item\n",
            ),
            (
                "policies/x.md",
                "Cites ADR-1, ADR-500, ADR-501 and ADR-502.\n",
            ),
        ],
    );
    let (code, v) = json(&["mentions", "--all"], dir.path());
    assert_eq!(code, 0, "{v}");
    let r = &v["result"];
    let keys: Vec<&str> = r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "key")
        .map(|m| m["text"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["ADR-1"]);
    let undefined: Vec<(&str, &str)> = r["undefined"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| (u["path"].as_str().unwrap(), u["key"].as_str().unwrap()))
        .collect();
    // In the register they are citations of its own numbering too (no definition of them).
    assert_eq!(
        undefined,
        [
            ("docs/a.md", "ADR-500"),
            ("docs/a.md", "ADR-501"),
            ("docs/a.md", "ADR-502"),
            ("policies/x.md", "ADR-500"),
            ("policies/x.md", "ADR-501"),
            ("policies/x.md", "ADR-502"),
        ]
    );
}
