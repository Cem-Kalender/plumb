//! `plumb stale [--baseline <lock>] [--baseline-snapshot <file>]` (US3, T072; 002 US2).

use std::io::Write;
use std::path::Path;

use plumb_core::output::{Envelope, OutputError};

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, input_output_errors, load, render};

/// Exit 5 when any input could not be read (including the baseline), 4 without a baseline,
/// 1 with unresolved entries, otherwise 0 (contracts/cli.md).
pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    baseline: Option<&Path>,
    baseline_snapshot: Option<&Path>,
    out: &mut dyn Write,
) -> i32 {
    let mut corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    if let Some(given) = baseline {
        match crate::fs::read_baseline(&env.cwd, given) {
            Ok(lock) => corpus.baseline = Some(lock),
            Err(errors) => corpus.input_errors.extend(errors),
        }
        // 002 FR-017: the old texts come from the snapshot supplied with the baseline.
        match crate::fs::read_baseline_snapshot(&env.cwd, given, baseline_snapshot) {
            Ok(s) => corpus.baseline_snapshot = s,
            Err(errors) => corpus.input_errors.extend(errors),
        }
    }
    let explicit_failed = baseline.is_some() && corpus.baseline.is_none();
    let mut s = plumb_core::stale::stale(&corpus);
    if explicit_failed {
        // An unreadable explicit baseline is never replaced by the committed lock.
        s.result = plumb_core::stale::StaleResult {
            baseline: Some("explicit"),
            entries: Vec::new(),
            counts: Default::default(),
            snapshot: s.result.snapshot,
        };
        s.no_baseline = false;
        s.complete = false;
    }
    let mut errors = input_output_errors(&s.errors);
    if s.no_baseline {
        errors.push(OutputError {
            kind: "no-baseline".into(),
            path: None,
            line: None,
            key: None,
            code: None,
            message: "no baseline: there is no plumb.lock and no --baseline; run `plumb lock` to create one".into(),
        cwd: None,
resolved: None,
});
    }
    let code = if !s.errors.is_empty() {
        Exit::Input
    } else if s.no_baseline {
        Exit::NoBaseline
    } else if s.result.counts.unresolved > 0 {
        Exit::Negative
    } else {
        Exit::Ok
    };
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("stale", s.complete, &s.result, errors).to_json()
            );
        }
        Format::Text => {
            for e in &s.result.entries {
                let _ = writeln!(out, "{}", render::stale_line(e));
                for line in render::change_lines(&e.change) {
                    let _ = writeln!(out, "  {line}");
                }
            }
            errors.sort();
            // The summary line already says "no baseline"; print it once.
            for e in errors.iter().filter(|e| e.kind != "no-baseline") {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(out, "{}", render::stale_summary(&s));
        }
    }
    code.code()
}
