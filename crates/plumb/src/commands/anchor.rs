//! `plumb anchor <scope> <heading> [--line <n>] [--anchor <name>]` (010 US1, FR-001–FR-008;
//! contracts/cli.md): the core plans the one marker line, the CLI applies it (`fs::apply_plan`,
//! which keeps the file's line endings).
//!
//! 012 (FR-004–FR-007): the result carries the mention changes of the write; `--dry-run` plans,
//! validates and reports without writing; `plumb.notlinks` is read as an advisory reader (a
//! malformed line makes the result incomplete, the exit code unchanged).
//!
//! Exit codes: 0 anchored or already anchored, 1 refused, 3 schema errors, 5 input errors or a
//! write failure.

use std::io::Write;

use plumb_core::edit::anchor::{AnchorRequest, anchor};
use plumb_core::output::{Envelope, OutputError};

use crate::cli::Cli;
use crate::exit::Exit;
use crate::fs::apply_plan;
use crate::{Env, load, located_input_errors, render, resolve_root};

pub fn run(cli: &Cli, env: &Env<'_>, req: &AnchorRequest<'_>, out: &mut dyn Write) -> i32 {
    let mut corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let root = match resolve_root(cli, env) {
        Ok(r) => r,
        Err(_) => unreachable!("load resolved the root"),
    };
    // 012 FR-007: an advisory reader of `plumb.notlinks` (006 FR-025 (b)).
    crate::fs::load_notlinks(&root, &mut corpus, false);
    let run = anchor(&corpus, req);
    let mut errors = located_input_errors(cli, env, &run.errors, None);
    let mut complete = run.complete;
    let mut result = run.result.clone();
    if errors.is_empty()
        && result.refused.is_none()
        && !req.dry_run
        && !run.plan.is_empty()
        && let Err(failure) = apply_plan(&root, &run.plan)
    {
        // Nothing was anchored: the marker line is the only write.
        complete = false;
        result = plumb_core::edit::anchor::AnchorResult::default();
        errors = failure
            .errors
            .into_iter()
            .map(|(path, message)| OutputError {
                kind: "input".into(),
                path: Some(path),
                line: None,
                key: None,
                code: None,
                message,
                cwd: None,
                resolved: None,
            })
            .collect();
    }
    let code = Exit::most_severe([
        Exit::when(!errors.is_empty(), Exit::Input),
        Exit::when(result.refused.is_some(), Exit::Negative),
    ]);
    let mut sorted = errors.clone();
    sorted.sort();
    let no_errors = errors.is_empty();
    crate::emit(
        cli,
        out,
        || Envelope::new("anchor", complete, &result, errors).to_json(),
        |out| {
            if no_errors || result.refused.is_some() {
                for line in render::anchor_lines(&result, &corpus.schema.mentions.quiet_names) {
                    let _ = writeln!(out, "{line}");
                }
            }
            for err in &sorted {
                let _ = writeln!(out, "{}", render::error_line(err));
            }
        },
    );
    code.code()
}
