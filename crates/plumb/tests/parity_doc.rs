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
        version: "0.1.0",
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
