//! 012 T038 (US5; spec FR-040–FR-046, rows G1–G8, G11, G13, G14, G16, G19–G21;
//! contracts/cli.md "Refusal `generated.file`", "Post-edit hook", "`plumb mentions`";
//! contracts/json.md): generated files through the CLI, the post-edit hook, `plumb plugin`,
//! `plumb guide --out`, `plumb view --out`, `plumb sections`/`related` and the MCP `link` tool,
//! on temporary copies of `tests/fixtures/ab012-generated` (loaded by the CLI's discovery; the
//! variants written as its `README.md` lists them). "Nothing written" compares every file's
//! bytes before and after. Expectations are written by hand from the spec and the contracts.

mod common;
mod mcp_session;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::{fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::Env;
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const ORDERS: &str = "api/orders.md";
/// The refusal's message and fix for a write into `api/orders.md` (contracts/cli.md).
const GENERATED: &str = "api/orders.md is a generated file ([corpus] generated): plumb never writes into it, and a regeneration would drop the change";
/// G13: the tail of a mention line in a generated file (contracts/cli.md "`plumb mentions`").
const MENTION_TAIL: &str =
    " (generated file: record it as not a link or declare the reference in its source)";
/// G14: the first line of the post-edit hook's block for an edited generated file.
const HOOK_LINE: &str = "api/orders.md is generated ([corpus] generated in plumb.toml): a regeneration overwrites this edit; change the source it is generated from.";

/// A temporary project with the fixture at its root (canonical path), `edits` applied as
/// (path, from, to), each `from` occurring exactly once, and `adds` written as (path, text).
fn project(edits: &[(&str, &str, &str)], adds: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let kb = tmp.path().canonicalize().unwrap();
    mcp_session::copy_dir(&fixture_dir("ab012-generated"), &kb);
    for (path, from, to) in edits {
        let p = kb.join(path);
        let text = std::fs::read_to_string(&p).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{path}: {from:?}");
        std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
    }
    for (path, text) in adds {
        let p = kb.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
    }
    (tmp, kb)
}

fn plumb(kb: &Path, json: bool, args: &[&str]) -> common::Output {
    let mut full: Vec<&str> = Vec::new();
    if json {
        full.extend(["--format", "json"]);
    }
    full.extend_from_slice(args);
    run_cli(&full, kb, &WalkdirLister, Some(1))
}

fn json_of(o: &common::Output) -> Value {
    serde_json::from_str(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}{}", o.stdout, o.stderr))
}

/// Every file below `dir` (path → bytes).
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// `args` refused with `generated.file` for `path`, exit 1, every file's bytes unchanged; text
/// and JSON. Returns the JSON refusal.
fn refused(kb: &Path, args: &[&str], path: &str) -> Value {
    let before = tree(kb);
    let t = plumb(kb, false, args);
    assert_eq!(t.code, 1, "{args:?}: {}{}", t.stdout, t.stderr);
    assert!(
        t.stdout.contains("generated.file"),
        "{args:?}: {}",
        t.stdout
    );
    assert!(
        t.stdout
            .contains(&format!("{path} is a generated file ([corpus] generated)")),
        "{args:?}: {}",
        t.stdout
    );
    assert_eq!(tree(kb), before, "{args:?}");
    let j = plumb(kb, true, args);
    assert_eq!(j.code, 1, "{args:?}: {}", j.stdout);
    assert_eq!(tree(kb), before, "{args:?}");
    json_of(&j)["result"]["refused"].clone()
}

/// G1: `link` from the generated document: text and JSON refusal, nothing written.
#[test]
fn g01_link_refused() {
    let (_t, kb) = project(&[], &[]);
    let r = refused(
        &kb,
        &["link", "api-orders", "see-also", "note-ferry"],
        ORDERS,
    );
    assert_eq!(
        r,
        json!({
            "rule": "generated.file",
            "path": ORDERS,
            "line": null,
            "value": ORDERS,
            "message": GENERATED,
            "fix": "declare the reference in the source the file is generated from, or record the mention as not a link (plumb notlink)",
            "related": [],
        })
    );
    let t = plumb(
        &kb,
        false,
        &["link", "api-orders", "see-also", "note-ferry"],
    );
    assert_eq!(
        t.stdout.trim_end(),
        format!(
            "plumb link: refused: generated.file: {GENERATED} [api/orders.md] — fix: declare the reference in the source the file is generated from, or record the mention as not a link (plumb notlink)"
        )
    );
}

/// G2: a generated target is fine: written into `notes/ferry.md`, exit 0; the generated file
/// keeps its bytes.
#[test]
fn g02_link_to_generated_target_written() {
    let (_t, kb) = project(&[], &[]);
    let orders = std::fs::read(kb.join(ORDERS)).unwrap();
    let o = plumb(&kb, true, &["link", "note-ferry", "see-also", "api-orders"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(
        json_of(&o)["result"]["edits"],
        json!([{ "path": "notes/ferry.md", "kind": "modify" }])
    );
    assert_eq!(std::fs::read(kb.join(ORDERS)).unwrap(), orders);
}

/// G3: `anchor` with and without `--dry-run`: refused, nothing written.
#[test]
fn g03_anchor_refused() {
    let (_t, kb) = project(&[], &[]);
    for args in [
        &["anchor", "api-orders", "Fields"][..],
        &["anchor", "--dry-run", "api-orders", "Fields"],
    ] {
        let before = tree(&kb);
        let t = plumb(&kb, false, args);
        assert_eq!(t.code, 1, "{}", t.stdout);
        assert!(
            t.stdout
                .starts_with("refused: generated.file api/orders.md \"api/orders.md\"\n"),
            "{}",
            t.stdout
        );
        assert!(t.stdout.contains(GENERATED), "{}", t.stdout);
        let j = plumb(&kb, true, args);
        assert_eq!(j.code, 1);
        assert_eq!(json_of(&j)["result"]["refused"]["rule"], "generated.file");
        assert_eq!(tree(&kb), before);
    }
}

/// G4: `mentions --apply` with the accepted line: `review.link-refused`, rule
/// `generated.file`; nothing written.
#[test]
fn g04_apply_refused() {
    let (_t, kb) = project(&[], &[]);
    let review = plumb(&kb, false, &["mentions", "--review"]);
    assert_eq!(review.code, 0, "{}", review.stderr);
    let mut file = String::new();
    for (i, l) in review.stdout.lines().enumerate() {
        if i == 0 {
            file.push_str(l);
        } else {
            // Only the accepted line: an undecided line would be refused on its own.
            let mut v: Value = serde_json::from_str(l).unwrap();
            if v["from"] != "api-orders" || v["to"] != "note-ferry" {
                continue;
            }
            assert_eq!(v["generated"], true, "{v}");
            v["decision"] = json!("accept");
            v["type"] = json!("see-also");
            file.push_str(&v.to_string());
        }
        file.push('\n');
    }
    let scratch = tempfile::tempdir().unwrap();
    let rf = scratch.path().join("review.jsonl");
    std::fs::write(&rf, &file).unwrap();
    let before = tree(&kb);
    let o = plumb(&kb, true, &["mentions", "--apply", rf.to_str().unwrap()]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    let lines = json_of(&o)["result"]["refused"]["lines"].clone();
    assert_eq!(lines.as_array().unwrap().len(), 1, "{lines}");
    assert_eq!(lines[0]["code"], "review.link-refused");
    assert_eq!(lines[0]["rule"], "generated.file");
    assert_eq!(lines[0]["path"], ORDERS);
    assert_eq!(tree(&kb), before);
}

/// G5: `rename-id` whose plan touches the generated file (variant: `refs` in `api-orders`).
#[test]
fn g05_rename_refused() {
    let (_t, kb) = project(
        &[(
            ORDERS,
            "defines: [order line]\n",
            "defines: [order line]\nrefs:\n  see-also:\n    - note-ferry\n",
        )],
        &[],
    );
    let r = refused(&kb, &["rename-id", "note-ferry", "note-boat"], ORDERS);
    assert_eq!(r["related"], json!([{ "path": ORDERS, "line": 8 }]));
}

/// G6: renaming the generated document.
#[test]
fn g06_rename_generated_refused() {
    let (_t, kb) = project(&[], &[]);
    refused(&kb, &["rename-id", "api-orders", "api-items"], ORDERS);
}

/// G7: `new` in a generated path: no file created.
#[test]
fn g07_new_refused() {
    let (_t, kb) = project(&[], &[]);
    refused(
        &kb,
        &["new", "api", "--title", "Shipments"],
        "api/shipments.md",
    );
    assert!(!kb.join("api/shipments.md").exists());
}

/// G8: `adopt` skips the generated files with reason `generated`.
#[test]
fn g08_adopt_skips() {
    let (_t, kb) = project(&[], &[("api/new.md", "# New endpoints\n\nNothing yet.\n")]);
    let before = tree(&kb);
    let o = plumb(&kb, true, &["adopt", "api", "api/**"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    let skipped = json_of(&o)["result"]["skipped"].clone();
    assert_eq!(
        skipped,
        json!([
            { "path": "api/new.md", "reason": "generated", "id": null },
            { "path": ORDERS, "reason": "generated", "id": null },
        ])
    );
    assert_eq!(tree(&kb), before);
    let t = plumb(&kb, false, &["adopt", "api", "api/**"]);
    assert!(
        t.stdout.contains("api/new.md: skipped (generated)"),
        "{}",
        t.stdout
    );
}

/// G11: `validate` on `unknown-glob/`: `generated.unknown` at `plumb.toml:11`, exit 1.
#[test]
fn g11_validate_unknown_glob() {
    let tmp = tempfile::tempdir().unwrap();
    let kb = tmp.path().canonicalize().unwrap();
    mcp_session::copy_dir(
        &fixture_dir("ab012-generated-errors").join("unknown-glob"),
        &kb,
    );
    let o = plumb(&kb, true, &["validate"]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    let f: Vec<Value> = json_of(&o)["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == "generated.unknown")
        .cloned()
        .collect();
    assert_eq!(f.len(), 1, "{}", o.stdout);
    assert_eq!(
        (&f[0]["path"], &f[0]["line"], &f[0]["value"]),
        (&json!("plumb.toml"), &json!(11), &json!("apix/**"))
    );
}

/// G13: the mention line in the generated file ends with the generated tail (text, every
/// listing mode); JSON `generated: true`; `notlink` writes its record.
#[test]
fn g13_mentions_and_notlink() {
    let (_t, kb) = project(&[], &[]);
    for args in [&["mentions"][..], &["mentions", "--all"]] {
        let o = plumb(&kb, false, args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let first = format!(
            "api/orders.md:9:68  api-orders names note-ferry (address), no declared reference{MENTION_TAIL}"
        );
        assert!(o.stdout.lines().any(|l| l == first), "{}", o.stdout);
        // The mention in the other file has no tail.
        assert!(
            o.stdout.lines().any(|l| l
                == "notes/ferry.md:8:21  note-ferry names api-orders (term), no declared reference"),
            "{}",
            o.stdout
        );
    }
    let j = json_of(&plumb(&kb, true, &["mentions"]));
    let e: Vec<&Value> = j["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["path"] == ORDERS)
        .collect();
    assert_eq!(e.len(), 1);
    assert_eq!(e[0]["generated"], true);
    let o = plumb(
        &kb,
        false,
        &[
            "notlink",
            "api-orders",
            "note-ferry",
            "--text",
            "note-ferry",
            "--reason",
            "r",
        ],
    );
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let records = std::fs::read_to_string(kb.join("plumb.notlinks")).unwrap();
    assert!(records.contains("api-orders"), "{records}");
}

/// G21 (FR-045, amended after the whole-PR review): the mention in the generated file offers
/// neither `plumb link` nor a mention marker (plumb refuses the one and flags the other as
/// `generated.marker`), only the notlink command: JSON without `link_command` and `marker`, no
/// `link:` or `or mark as a plain mention:` line in any listing mode, its review line with
/// `suggested_type: null`, and no `link:` or `or mark:` line in the post-edit hook's entry. The
/// mention in `notes/ferry.md` keeps all three resolutions.
#[test]
fn g21_no_link_or_marker_offered_in_a_generated_file() {
    let (_t, kb) = project(&[], &[]);
    let j = json_of(&plumb(&kb, true, &["mentions"]));
    let entries = j["result"]["entries"].as_array().unwrap();
    let orders = entries.iter().find(|e| e["path"] == ORDERS).unwrap();
    assert!(orders.get("link_command").is_none(), "{orders}");
    assert!(orders.get("marker").is_none(), "{orders}");
    assert_eq!(
        orders["notlink_command"],
        "plumb notlink api-orders note-ferry --text note-ferry --reason '<why it is not a link>'"
    );
    let ferry = entries
        .iter()
        .find(|e| e["path"] == "notes/ferry.md")
        .unwrap();
    assert_eq!(
        ferry["link_command"],
        "plumb link note-ferry see-also api-orders"
    );
    assert_eq!(ferry["marker"], "<!-- plumb:mention api-orders -->");
    let first = format!(
        "api/orders.md:9:68  api-orders names note-ferry (address), no declared reference{MENTION_TAIL}"
    );
    for args in [&["mentions"][..], &["mentions", "--all"]] {
        let o = plumb(&kb, false, args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let block: Vec<&str> = o
            .stdout
            .lines()
            .skip_while(|l| *l != first)
            .skip(1)
            .take_while(|l| l.starts_with("  "))
            .collect();
        assert_eq!(
            block,
            [
                "  or record as not a link:  plumb notlink api-orders note-ferry --text note-ferry --reason '<why it is not a link>'"
            ],
            "{}",
            o.stdout
        );
        assert!(
            o.stdout
                .contains("  link:  plumb link note-ferry see-also api-orders"),
            "{}",
            o.stdout
        );
    }
    let review = plumb(&kb, false, &["mentions", "--review"]);
    assert_eq!(review.code, 0, "{}", review.stderr);
    let line: Value = review
        .stdout
        .lines()
        .skip(1)
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .find(|l| l["from"] == "api-orders")
        .unwrap_or_else(|| panic!("{}", review.stdout));
    assert_eq!(line["generated"], true, "{line}");
    assert_eq!(line["suggested_type"], Value::Null, "{line}");
    let ctx = post_edit(&kb, ORDERS);
    let entry: Vec<&str> = ctx
        .lines()
        .skip_while(|l| *l != "- api/orders.md:9 api-orders names note-ferry")
        .take_while(|l| l.starts_with("- api/orders.md") || l.starts_with("  "))
        .collect();
    assert_eq!(
        entry,
        [
            "- api/orders.md:9 api-orders names note-ferry",
            "  or not a link: plumb notlink api-orders note-ferry --text note-ferry --reason '<why it is not a link>'",
        ],
        "{ctx}"
    );
}

/// Run a hook with `stdin` in `cwd`.
fn run_stdin(args: &[&str], cwd: &Path, stdin: &str) -> common::Output {
    let env = Env {
        cwd: cwd.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: None,
        home: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb"];
    full.extend_from_slice(args);
    let code = plumb::run_io(full, &env, &mut stdin.as_bytes(), &mut out, &mut err);
    common::Output {
        code,
        stdout: String::from_utf8(out).unwrap(),
        stderr: String::from_utf8(err).unwrap(),
    }
}

/// The post-edit hook's context after an edit of `rel`.
fn post_edit(dir: &Path, rel: &str) -> String {
    let stdin = json!({
        "session_id": "00000000-0000-0000-0000-000000000000",
        "transcript_path": "transcript.jsonl",
        "cwd": dir.to_string_lossy(),
        "permission_mode": "default",
        "hook_event_name": "PostToolUse",
        "tool_name": "Edit",
        "tool_input": {"file_path": dir.join(rel).to_string_lossy(), "old_string": "a", "new_string": "b", "replace_all": false},
        "tool_response": {"filePath": dir.join(rel).to_string_lossy(), "success": true}
    })
    .to_string();
    let out = run_stdin(&["hook", "claude", "post-edit"], dir, &stdin);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// G14: the post-edit hook for `api/orders.md`: its block starts with the generated-file line;
/// for `notes/ferry.md` there is no such line.
#[test]
fn g14_hook_generated_line() {
    let (_t, kb) = project(&[], &[]);
    let ctx = post_edit(&kb, ORDERS);
    let at = ctx
        .lines()
        .position(|l| l == HOOK_LINE)
        .unwrap_or_else(|| panic!("{ctx}"));
    // The block's first line: nothing of the file's block before it.
    assert!(
        ctx.lines()
            .take(at)
            .all(|l| !l.contains("api/orders.md") && !l.contains("api-orders")),
        "{ctx}"
    );
    let ferry = post_edit(&kb, "notes/ferry.md");
    assert!(
        !ferry.contains("is generated ([corpus] generated"),
        "{ferry}"
    );
}

/// G16: `plumb plugin --host codex` with `AGENTS.md` in the corpus and in `generated`: refused
/// with `generated.file` for that file; nothing written.
#[test]
fn g16_plugin_refused() {
    let (_t, kb) = project(
        &[
            (
                "plumb.toml",
                "generated = [\"api/**\"]\n",
                "generated = [\"api/**\", \"AGENTS.md\"]\n",
            ),
            (
                "plumb.toml",
                "[doc_types.note]\n",
                "[doc_types.instructions]\ndescription = \"Agent instruction file.\"\nid_prefix = \"agent\"\ndir = \".\"\n[doc_types.instructions.fields.title]\ndescription = \"What the instructions cover.\"\nrequired = true\nkind = \"string\"\n\n[doc_types.note]\n",
            ),
        ],
        &[(
            "AGENTS.md",
            "---\nid: agent-codex\ntype: instructions\ntitle: Agent instructions\n---\n# Agent instructions\n\nRead notes/ferry.md first.\n",
        )],
    );
    let before = tree(&kb);
    let t = plumb(&kb, false, &["plugin", "--host", "codex"]);
    assert_eq!(t.code, 1, "{}{}", t.stdout, t.stderr);
    assert!(
        t.stdout
            .starts_with("plumb plugin: refused (generated.file): AGENTS.md is a generated file ([corpus] generated)"),
        "{}",
        t.stdout
    );
    assert_eq!(tree(&kb), before);
    let j = plumb(&kb, true, &["plugin", "--host", "codex"]);
    assert_eq!(j.code, 1);
    assert_eq!(json_of(&j)["result"]["refused"]["code"], "generated.file");
    assert_eq!(tree(&kb), before);
}

/// G19: `plumb sections api-orders --format json`: the `## Fields` segment is generated and has
/// no anchor command; `plumb related note-quay` (variant) lists it without an `anchor:` line.
#[test]
fn g19_sections_and_related() {
    let (_t, kb) = project(
        &[],
        &[(
            "notes/quay.md",
            "---\nid: note-quay\ntype: note\ntitle: Quay checks\n---\n# Quay checks\n\nAt the quay each crate is checked: its quantity, its unit price and its berth code.\n",
        )],
    );
    let o = plumb(&kb, true, &["sections", "api-orders"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    let segs = json_of(&o)["result"]["segments"].clone();
    let fields: Vec<&Value> = segs
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["heading"] == "Fields")
        .collect();
    assert_eq!(fields.len(), 1, "{segs}");
    let f = fields[0].as_object().unwrap();
    assert_eq!(f.get("generated"), Some(&json!(true)), "{segs}");
    for k in ["anchor_command", "anchor_name_required", "anchor_hint"] {
        assert!(!f.contains_key(k), "{k}: {segs}");
    }
    let t = plumb(&kb, false, &["related", "note-quay"]);
    assert_eq!(t.code, 0, "{}", t.stdout);
    assert!(
        t.stdout
            .contains("(unanchored \"Fields\" in api-orders, line 11)"),
        "{}",
        t.stdout
    );
    assert!(!t.stdout.contains("anchor:"), "{}", t.stdout);
}

/// G20: `plumb guide --out api/orders.md` is refused (exit 1, bytes unchanged; JSON `refused`);
/// `plumb view --out api/orders.md` stays refused as a corpus file (exit 5).
#[test]
fn g20_guide_and_view_out_refused() {
    let (_t, kb) = project(&[], &[]);
    let before = tree(&kb);
    let t = plumb(&kb, false, &["guide", "--out", ORDERS]);
    assert_eq!(t.code, 1, "{}{}", t.stdout, t.stderr);
    assert_eq!(
        t.stdout.trim_end(),
        "plumb guide: refused: generated.file: api/orders.md is a generated file ([corpus] generated): plumb never writes into it [api/orders.md] — fix: choose another --out"
    );
    assert_eq!(tree(&kb), before);
    let j = plumb(&kb, true, &["guide", "--out", ORDERS]);
    assert_eq!(j.code, 1);
    let r = json_of(&j)["result"]["refused"].clone();
    assert_eq!(r["rule"], "generated.file", "{r}");
    assert_eq!(r["path"], ORDERS);
    assert_eq!(r["value"], ORDERS);
    assert_eq!(tree(&kb), before);
    // `--check` writes nothing and is unchanged (exit 1: the file is no guide).
    let c = plumb(&kb, true, &["guide", "--out", ORDERS, "--check"]);
    assert!(
        json_of(&c)["result"].get("refused").is_none(),
        "{}",
        c.stdout
    );
    assert_eq!(tree(&kb), before);
    let v = plumb(&kb, false, &["view", "--out", ORDERS]);
    assert_eq!(v.code, 5, "{}{}", v.stdout, v.stderr);
    assert_eq!(tree(&kb), before);
}

/// G20, the default path: when `.claude/skills/plumb/SKILL.md` is a generated corpus file and no
/// `--out` is given, `plumb guide` is refused and its fix does not name another `--out` as if
/// one had been given: it says to pass `--out` or to un-declare the file.
#[test]
fn g20_guide_default_path_refused_with_a_fitting_fix() {
    let (_t, kb) = project(
        &[(
            "plumb.toml",
            "exclude = [\"README.md\", \"drafts/**\", \"**/.*/**\"]\ngenerated = [\"api/**\"]",
            "exclude = [\"README.md\", \"drafts/**\"]\ngenerated = [\"api/**\", \".claude/**\"]",
        )],
        &[],
    );
    let before = tree(&kb);
    let t = plumb(&kb, false, &["guide"]);
    assert_eq!(t.code, 1, "{}{}", t.stdout, t.stderr);
    assert_eq!(
        t.stdout.trim_end(),
        "plumb guide: refused: generated.file: .claude/skills/plumb/SKILL.md is a generated file ([corpus] generated): plumb never writes into it [.claude/skills/plumb/SKILL.md] — fix: pass --out with a path that is not generated, or remove the glob matching .claude/skills/plumb/SKILL.md from [corpus] generated"
    );
    assert_eq!(tree(&kb), before);
    let j = plumb(&kb, true, &["guide"]);
    assert_eq!(j.code, 1);
    let r = json_of(&j)["result"]["refused"].clone();
    assert_eq!(r["path"], ".claude/skills/plumb/SKILL.md", "{r}");
    assert!(!r["fix"].as_str().unwrap().contains("another --out"), "{r}");
    assert_eq!(tree(&kb), before);
}

/// MCP parity of `link` (G1): the tool's `structuredContent.result` equals the CLI's JSON
/// result, exit 1, nothing written.
#[test]
fn g01_mcp_link_equals_the_cli() {
    let (_t, kb) = project(&[], &[]);
    let before = tree(&kb);
    let cli = json_of(&plumb(
        &kb,
        true,
        &["link", "api-orders", "see-also", "note-ferry"],
    ));
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "link", "arguments": {"source": "api-orders", "ref_type": "see-also", "target": "note-ferry"}}})
        .to_string(),
    )];
    let s = serve(&["--root", "."], &kb, steps, None, &WalkdirLister);
    assert_eq!(s.code, 0, "{}", s.stderr);
    let v: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    let r = &v["result"];
    assert_eq!(r["structuredContent"]["result"], cli["result"]);
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    assert_eq!(
        r["structuredContent"]["result"]["refused"]["rule"],
        "generated.file"
    );
    assert_eq!(tree(&kb), before);
}
