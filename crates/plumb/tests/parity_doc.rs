//! Parity entries (spec 005 T009, data-model.md `ParityEntry`, contracts/parity.md): every
//! registered host carries the seven capabilities C1–C7 in order; an entry that is not
//! confirmed names its gap and the fallback; a confirmed entry names its tests and sources.

use plumb::hook::hosts::{HOSTS, Level, ParityEntry};

/// The problems of one host's entries (empty: valid).
fn problems(host: &str, entries: &[ParityEntry]) -> Vec<String> {
    let want = ["C1", "C2", "C3", "C4", "C5", "C6", "C7"];
    let mut out = Vec::new();
    let have: Vec<&str> = entries.iter().map(|e| e.capability).collect();
    if have != want {
        out.push(format!("{host}: capabilities {have:?}, want {want:?}"));
    }
    for e in entries {
        let c = e.capability;
        if e.route.is_empty() {
            out.push(format!("{host} {c}: no route"));
        }
        if e.level == Level::Confirmed {
            if e.tests.is_empty() {
                out.push(format!("{host} {c}: confirmed without a test"));
            }
            if e.sources.is_empty() {
                out.push(format!("{host} {c}: confirmed without a source"));
            }
        } else {
            if e.gap.is_none_or(str::is_empty) {
                out.push(format!("{host} {c}: {} without a gap", e.level.as_str()));
            }
            if e.fallback.is_none_or(str::is_empty) {
                out.push(format!(
                    "{host} {c}: {} without a fallback",
                    e.level.as_str()
                ));
            }
        }
        for (s, date) in e.sources {
            if s.is_empty() || date.is_empty() {
                out.push(format!("{host} {c}: a source without its text or date"));
            }
        }
    }
    out
}

#[test]
fn every_host_has_valid_parity_entries() {
    assert!(!HOSTS.is_empty());
    let found: Vec<String> = HOSTS
        .iter()
        .flat_map(|h| problems(h.id, h.parity))
        .collect();
    assert!(found.is_empty(), "{found:#?}");
    // Claude Code, the reference: every capability confirmed (contracts/parity.md "Summary").
    let claude = HOSTS.iter().find(|h| h.id == "claude-code").unwrap();
    assert!(claude.parity.iter().all(|e| e.level == Level::Confirmed));
}

/// The validation can fail: each rule is reported for a broken entry list.
#[test]
fn broken_entries_are_reported() {
    let entry = |capability, level, tests: &'static [&'static str], gap| ParityEntry {
        capability,
        route: "r",
        level,
        tests,
        sources: if tests.is_empty() {
            &[]
        } else {
            &[("s", "2026-11-28")]
        },
        gap,
        fallback: gap,
    };
    let entries = [
        entry("C1", Level::Confirmed, &[], None),
        entry("C2", Level::Gap, &[], None),
        entry("C4", Level::Unverified, &[], Some("g")),
    ];
    assert_eq!(
        problems("h", &entries),
        [
            "h: capabilities [\"C1\", \"C2\", \"C4\"], want [\"C1\", \"C2\", \"C3\", \"C4\", \"C5\", \"C6\", \"C7\"]",
            "h C1: confirmed without a test",
            "h C1: confirmed without a source",
            "h C2: gap without a gap",
            "h C2: gap without a fallback",
        ]
    );
}

/// FR-025 (lead ruling): every gap or caveat text of a host's parity entries appears in that
/// host's generated pointer block. Every host except Claude Code (the reference, which gets no
/// pointer block) has one.
#[test]
fn every_gap_appears_in_the_pointer_block() {
    let schema = plumb_core::schema::parse_schema(plumb_fixtures::EXAMPLE_SCHEMA).unwrap();
    let req = plumb::hook::hosts::FileRequest {
        schema: &schema,
        root: "kb",
        version: "0.1.10",
        layout: plumb_core::plugin::Layout::Plugin,
        out: plumb_core::plugin::DEFAULT_OUT,
        project: false,
    };
    let reference = plumb::hook::hosts::default_host();
    let mut missing = Vec::new();
    for h in HOSTS.iter().filter(|h| !std::ptr::eq(**h, reference)) {
        let bundle = (h.files)(&req);
        assert!(!bundle.blocks.is_empty(), "{}: no pointer block", h.id);
        missing.extend(gaps_missing(h.id, h.parity, &bundle.blocks));
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

fn gaps_missing(
    host: &str,
    entries: &[ParityEntry],
    blocks: &[plumb_core::plugin::BlockEdit],
) -> Vec<String> {
    let text: String = blocks
        .iter()
        .flat_map(|b| b.block().content)
        .collect::<Vec<_>>()
        .join("\n");
    entries
        .iter()
        .filter_map(|e| e.gap.map(|g| (e.capability, g)))
        .filter(|(_, g)| !text.contains(g))
        .map(|(c, g)| format!("{host} {c}: {g}"))
        .collect()
}

/// The check can fail: a gap missing from the block is reported.
#[test]
fn a_gap_missing_from_the_pointer_block_is_reported() {
    let entry = ParityEntry {
        capability: "C7",
        route: "r",
        level: Level::Confirmed,
        tests: &["t"],
        sources: &[("s", "2026-11-28")],
        gap: Some("notice not shown"),
        fallback: None,
    };
    let block = plumb_core::plugin::BlockEdit {
        path: "AGENTS.md".into(),
        style: plumb_core::managed_block::Style::Markdown,
        head: vec!["head".into()],
        lines: vec!["other".into()],
    };
    assert_eq!(
        gaps_missing(
            "x",
            std::slice::from_ref(&entry),
            std::slice::from_ref(&block)
        ),
        ["x C7: notice not shown"]
    );
    let mut ok = block.clone();
    ok.lines.push("X (C7): notice not shown.".into());
    assert!(gaps_missing("x", std::slice::from_ref(&entry), &[ok]).is_empty());
}

// ---- spec 005 T052: docs/hosts.md, the named tests, the e2e scripts ----

fn repo() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

const BEGIN: &str = "<!-- plumb:parity:begin -->\n";
const END: &str = "<!-- plumb:parity:end -->";

/// The text between the parity markers (`None`: markers missing or out of order).
fn generated_section(doc: &str) -> Option<&str> {
    let start = doc.find(BEGIN)? + BEGIN.len();
    let end = doc[start..].find(END)? + start;
    Some(&doc[start..end])
}

/// The section of docs/hosts.md between the markers is exactly the table rendered from the
/// host modules (contracts/parity.md, research R11).
#[test]
fn docs_hosts_parity_section_matches_the_host_modules() {
    let doc = read("docs/hosts.md");
    assert_eq!(doc.matches(BEGIN).count(), 1, "one begin marker");
    assert_eq!(doc.matches(END).count(), 1, "one end marker");
    let have = generated_section(&doc).expect("markers in order");
    let want = format!("\n{}\n", plumb::hook::hosts::parity_section(HOSTS));
    assert!(
        have == want,
        "docs/hosts.md differs from the host modules; the section must be:\n{want}"
    );
}

/// The check can fail: a changed cell or missing markers are detected.
#[test]
fn a_changed_parity_section_is_detected() {
    let want = format!("\n{}\n", plumb::hook::hosts::parity_section(HOSTS));
    let doc = format!("intro\n{BEGIN}{want}{END}\nend\n");
    assert_eq!(generated_section(&doc), Some(want.as_str()));
    let changed = doc.replacen("| gap", "| confirmed", 1);
    assert_ne!(generated_section(&changed), Some(want.as_str()));
    assert_eq!(generated_section("no markers"), None);
    assert_eq!(generated_section(&format!("{END}\n{BEGIN}")), None);
}

/// The named tests that do not exist in `crates/plumb/tests/`: `file.rs` must be a test file,
/// `file::name` a `fn name(` in `file.rs`.
fn missing_tests(names: &[&str], dir: &std::path::Path) -> Vec<String> {
    names
        .iter()
        .filter(|n| {
            let found = match n.split_once("::") {
                Some((file, test)) => std::fs::read_to_string(dir.join(format!("{file}.rs")))
                    .is_ok_and(|t| t.contains(&format!("fn {test}("))),
                None => n.ends_with(".rs") && dir.join(n).is_file(),
            };
            !found
        })
        .map(|n| n.to_string())
        .collect()
}

/// Every `ParityEntry.tests` name exists as a test (file) in `crates/plumb/tests/`.
#[test]
fn every_named_test_exists() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut names = Vec::new();
    for h in HOSTS {
        for e in h.parity {
            names.extend_from_slice(e.tests);
        }
    }
    assert!(names.len() > 20, "{}", names.len());
    let missing = missing_tests(&names, &dir);
    assert!(missing.is_empty(), "{missing:#?}");
}

/// The check can fail: an unknown file, an unknown test and a non-test name are reported.
#[test]
fn a_missing_named_test_is_reported() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    assert_eq!(
        missing_tests(
            &[
                "parity_doc.rs",
                "parity_doc::every_named_test_exists",
                "parity_doc::no_such_test",
                "no_such_file.rs",
                "parity_doc",
            ],
            &dir
        ),
        ["parity_doc::no_such_test", "no_such_file.rs", "parity_doc"]
    );
}

/// The STATUS.md row of a host (`| <id> | …`).
fn status_row<'a>(status: &'a str, id: &str) -> Option<&'a str> {
    status.lines().find(|l| l.starts_with(&format!("| {id} |")))
}

/// FR-030, SC-007: every host has `tests/e2e/hosts/<id>/run.sh` (executable, valid shell syntax)
/// and `README.md`, and a "not yet run" row in `tests/e2e/hosts/STATUS.md` with its target
/// version.
#[test]
fn every_host_has_an_e2e_script_not_yet_run() {
    let status = read("tests/e2e/hosts/STATUS.md");
    for h in HOSTS {
        let dir = repo().join("tests/e2e/hosts").join(h.id);
        let script = dir.join("run.sh");
        assert!(script.is_file(), "{}: no run.sh", h.id);
        assert!(dir.join("README.md").is_file(), "{}: no README.md", h.id);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&script).unwrap().permissions().mode();
            assert!(mode & 0o111 != 0, "{}: run.sh is not executable", h.id);
            if let Ok(o) = std::process::Command::new("bash")
                .arg("-n")
                .arg(&script)
                .output()
            {
                assert!(
                    o.status.success(),
                    "{}: {}",
                    h.id,
                    String::from_utf8_lossy(&o.stderr)
                );
            }
        }
        let row = status_row(&status, h.id).unwrap_or_else(|| panic!("{}: no STATUS row", h.id));
        assert!(row.contains("| not yet run |"), "{row}");
    }
    let rows = status
        .lines()
        .filter(|l| l.contains("| not yet run |"))
        .count();
    assert_eq!(rows, HOSTS.len(), "one row per host");
}

/// FR-027 and FR-026: the unmeasured-model statement is in docs/hosts.md, and docs/ci.md has the
/// "stands in for" column.
#[test]
fn docs_state_the_unmeasured_models_and_the_ci_stand_ins() {
    let sentence = "How well non-Anthropic models act on plumb's feedback is not measured.";
    assert!(read("docs/hosts.md").contains(sentence));
    let ci = read("docs/ci.md");
    assert!(
        ci.lines()
            .any(|l| l.starts_with('|') && l.contains("| Stands in for")),
        "docs/ci.md has no \"Stands in for\" column"
    );
}
