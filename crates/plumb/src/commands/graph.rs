//! `plumb graph` (US9, T112): export the full graph (contracts/output-json.md). JSON is the
//! export; text prints a summary, every finding that makes the export incomplete, and input
//! errors.

use std::io::Write;

use plumb_core::export::{Export, export};
use plumb_core::output::Envelope;

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, load, located_input_errors, render};

/// Exit 0 for a complete export, 1 when validation findings make it incomplete, 5 when any
/// input could not be read (contracts/cli.md; 3 for schema errors comes from `load`).
pub fn run(cli: &Cli, env: &Env<'_>, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let e = export(&corpus);
    let errors = located_input_errors(cli, env, &e.errors, None);
    let code = Exit::most_severe([
        Exit::when(!corpus.input_errors.is_empty(), Exit::Input),
        Exit::when(!e.complete, Exit::Negative),
    ]);
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("graph", e.complete, &e.result, errors).to_json()
            );
        }
        Format::Text => {
            let _ = writeln!(out, "{}", summary(&e));
            for f in &e.result.findings {
                let _ = writeln!(out, "{}", render::finding_line(f));
            }
            let mut errors = errors;
            errors.sort();
            for err in &errors {
                let _ = writeln!(out, "{}", render::error_line(err));
            }
            if !e.complete {
                let _ = writeln!(out, "{}", incomplete(&e));
            }
        }
    }
    code.code()
}

use crate::render::plural;

fn summary(e: &Export) -> String {
    let r = &e.result;
    let files = r.nodes.iter().filter(|n| n.kind == "file").count();
    let hard = r.edges.iter().filter(|x| x.class == "hard").count();
    let mut s = format!(
        "plumb graph: {} ({}, {}), {} ({} hard, {} soft), {}",
        plural(r.nodes.len(), "node", "nodes"),
        plural(files, "file", "files"),
        plural(r.nodes.len() - files, "section", "sections"),
        plural(r.edges.len(), "edge", "edges"),
        hard,
        r.edges.len() - hard,
        plural(r.cycles.len(), "cycle component", "cycle components"),
    );
    // 012 FR-053: the nodes with `superseded_by` (only when there are any).
    let superseded = r
        .nodes
        .iter()
        .filter(|n| !n.superseded_by.is_empty())
        .count();
    if superseded > 0 {
        s.push_str(&format!(
            ", {}",
            plural(superseded, "superseded node", "superseded nodes")
        ));
    }
    s
}

fn incomplete(e: &Export) -> String {
    let findings = &e.result.findings;
    // 012 FR-052: a `ref.superseded` reference is an edge of the graph; when it is the only kind
    // of finding, nothing is missing (review 012-us6-1).
    let kept = |f: &plumb_core::validate::finding::Finding| {
        f.rule == plumb_core::validate::finding::RuleCode::RefSuperseded
    };
    let what = if !findings.is_empty() && findings.iter().all(kept) {
        "every reference with a finding (ref.superseded) is in the graph"
    } else {
        "references and documents with findings are missing from the graph"
    };
    let mut s = format!(
        "plumb graph: incomplete: {}; {what}",
        plural(findings.len(), "finding", "findings")
    );
    if !e.errors.is_empty() {
        s.push_str("; some input could not be processed");
    }
    s
}
