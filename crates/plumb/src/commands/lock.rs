//! `plumb lock [--check]` (US3, T072): write `plumb.lock` atomically, or compare (FR-024,
//! FR-025b).

use std::io::Write;

use plumb_core::output::{Envelope, OutputError};

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, load, located_input_errors, render, resolve_root};

/// `lock`: exit 0 when written, 1 when refused, 5 on any input error or a failed write.
/// `lock --check`: 0 on match, 1 on mismatch, 5 on any input error.
pub fn run(cli: &Cli, env: &Env<'_>, check: bool, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let mut run = if check {
        plumb_core::lockfile::check(&corpus)
    } else {
        plumb_core::lockfile::lock(&corpus)
    };
    let mut errors = located_input_errors(cli, env, &run.errors, None);
    if let Some(text) = run.text.take() {
        let snapshot = run.snapshot.take().unwrap_or_default();
        let written = resolve_root(cli, env)
            .map_err(|e| e.message)
            .and_then(|root| crate::fs::write_lock_files(&root, &text, &snapshot));
        if let Err(message) = written {
            run.result.written = false;
            run.result.snapshot_written = false;
            run.complete = false;
            errors.push(OutputError {
                kind: "input".into(),
                path: Some(crate::fs::LOCK_FILE.into()),
                line: None,
                key: None,
                code: None,
                message,
                cwd: None,
                resolved: None,
            });
        }
    }
    let code = if !errors.is_empty() {
        Exit::Input
    } else if check {
        if run.result.check == Some("match") && run.result.snapshot_check == Some("match") {
            Exit::Ok
        } else {
            Exit::Negative
        }
    } else if run.result.written {
        Exit::Ok
    } else {
        Exit::Negative
    };
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("lock", run.complete, &run.result, errors).to_json()
            );
        }
        Format::Text => {
            for line in render::lock_lines(&run.result) {
                let _ = writeln!(out, "{line}");
            }
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(
                out,
                "{}",
                render::lock_summary(&run.result, !errors.is_empty())
            );
        }
    }
    code.code()
}
