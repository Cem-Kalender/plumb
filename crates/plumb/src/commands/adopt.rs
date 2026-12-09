//! `plumb adopt <doc-type> <pattern>...` (009 spec FR-011–FR-014; contracts/cli.md): the core
//! plans the frontmatter edits ([`plumb_core::edit::adopt`]), the CLI applies them with the
//! shared all-or-nothing writer (`fs::apply_plan`).
//!
//! Exit codes: 0 adopted or nothing to do, 1 refused (nothing written; an unknown document type
//! included), 3 schema errors, 5 input errors or a write failure.

use std::io::Write;

use plumb_core::edit::adopt::adopt;
use plumb_core::output::{Envelope, OutputError};

use crate::cli::Cli;
use crate::exit::Exit;
use crate::fs::apply_plan;
use crate::{Env, load, located_input_errors, render, resolve_root};

pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    doc_type: &str,
    patterns: &[String],
    out: &mut dyn Write,
) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let root = match resolve_root(cli, env) {
        Ok(r) => r,
        Err(_) => unreachable!("load resolved the root"),
    };
    let run = adopt(&corpus, doc_type, patterns);
    let mut errors = located_input_errors(cli, env, &run.errors, None);
    let mut complete = run.complete;
    let mut result = run.result.clone();
    if errors.is_empty()
        && result.refused.is_empty()
        && !run.plan.is_empty()
        && let Err(failure) = apply_plan(&root, &run.plan)
    {
        complete = false;
        // `adopted` lists what was written: nothing, or what a failed rename left replaced.
        result
            .adopted
            .retain(|a| failure.written.iter().any(|w| *w == a.path.as_str()));
        errors = failure
            .errors
            .into_iter()
            .map(|(path, message)| {
                let mut e = OutputError::new("input", message);
                e.path = Some(path);
                e
            })
            .collect();
    }
    let code = Exit::most_severe([
        Exit::when(!errors.is_empty(), Exit::Input),
        Exit::when(!result.refused.is_empty(), Exit::Negative),
    ]);
    let mut sorted = errors.clone();
    sorted.sort();
    crate::emit(
        cli,
        out,
        || Envelope::new("adopt", complete, &result, errors).to_json(),
        |out| {
            // Adopted and skipped files in path order, then the refusals, then the summary.
            let mut lines: Vec<(&str, String)> = result
                .adopted
                .iter()
                .map(|a| (a.path.as_str(), render::esc(&a.id)))
                .chain(result.skipped.iter().map(|s| {
                    let why = match (s.reason, &s.id) {
                        ("has-id", Some(id)) => format!("skipped (has id {})", render::esc(id)),
                        ("has-id", None) => "skipped (has id)".to_string(),
                        ("plumb-owned", _) => {
                            "skipped (only plumb's managed block, not a document)".to_string()
                        }
                        // 012 FR-042: plumb never writes into a generated file.
                        ("generated", _) => "skipped (generated)".to_string(),
                        _ => "skipped (instruction file; adopt it with a pattern naming it)"
                            .to_string(),
                    };
                    (s.path.as_str(), why)
                }))
                .collect();
            lines.sort();
            for (path, what) in lines {
                let _ = writeln!(out, "{}: {what}", render::esc(path));
            }
            for r in &result.refused {
                let mut line = format!(
                    "{}: {} {}",
                    render::esc(&r.path),
                    r.kind,
                    render::esc(&r.message)
                );
                if let Some(s) = &r.suggestion {
                    line.push_str(&format!("; did you mean {}?", render::esc(s)));
                }
                let _ = writeln!(out, "{line}");
            }
            for e in &sorted {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            if !result.refused.is_empty() {
                let _ = writeln!(out, "refused; nothing written");
            } else if sorted.is_empty() {
                let _ = writeln!(
                    out,
                    "adopted {}",
                    render::plural(result.adopted.len(), "file", "files")
                );
            }
        },
    );
    code.code()
}
