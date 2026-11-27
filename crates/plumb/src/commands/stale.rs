//! `plumb stale [--baseline <lock>]` (US3, T072).

use std::io::Write;
use std::path::Path;

use plumb_core::output::{Envelope, OutputError};

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, load, located_input_errors, render};

/// Exit 5 when any input could not be read (including the baseline), 4 without a baseline,
/// 1 with unresolved entries, 6 with escalated (and no unresolved) entries, otherwise 0
/// (contracts/cli.md; 002 FR-008).
pub fn run(cli: &Cli, env: &Env<'_>, baseline: Option<&Path>, out: &mut dyn Write) -> i32 {
    let mut corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    if let Some(given) = baseline {
        match crate::fs::read_baseline(&env.cwd, given) {
            Ok(lock) => corpus.baseline = Some(lock),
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
        };
        s.no_baseline = false;
        s.complete = false;
    }
    let mut errors = located_input_errors(cli, env, &s.errors, baseline);
    if s.no_baseline {
        errors.push(OutputError::new(
            "no-baseline",
            "no baseline: there is no plumb.lock and no --baseline; run `plumb lock` to create one"
                .into(),
        ));
    }
    let code = if !s.errors.is_empty() {
        Exit::Input
    } else if s.no_baseline {
        Exit::NoBaseline
    } else if s.result.counts.unresolved > 0 {
        Exit::Negative
    } else if s.result.counts.escalated > 0 {
        // 002 FR-008: nothing unresolved, but escalated pairs wait on the user.
        Exit::WaitingOnUser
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
                for line in render::passed_on_text_lines(e) {
                    let _ = writeln!(out, "{line}");
                }
                for r in &e.requirements {
                    let _ = writeln!(out, "{}", render::requirement_line("  requirement", r));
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
