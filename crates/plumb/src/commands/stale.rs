//! `plumb stale [--baseline <lock>] [--baseline-snapshot <file>]` (US3, T072; 002 US2).

use std::io::Write;
use std::path::Path;

use plumb_core::output::{Envelope, OutputError};

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, load, located_input_errors, render};

/// Exit 5 when any input could not be read (including the baseline), 4 without a baseline,
/// 1 with unresolved entries, 6 with escalated (and no unresolved) entries, otherwise 0
/// (contracts/cli.md; 002 FR-008).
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
            covers: s.result.covers,
        };
        s.no_baseline = false;
        s.complete = false;
    }
    let mut errors = located_input_errors(cli, env, &s.errors, baseline);
    // 002 US2 (Q1): a baseline snapshot that cannot be found or read is a path error too.
    if let Some(given) = baseline {
        let (resolved, shown, _) =
            crate::fs::baseline_snapshot_path(&env.cwd, given, baseline_snapshot);
        for e in errors
            .iter_mut()
            .filter(|e| e.line.is_none() && e.path.as_deref() == Some(shown.as_str()))
        {
            e.message = format!(
                "{}; pass --baseline-snapshot an existing snapshot file, or put the baseline's plumb.snapshot next to the baseline lock",
                e.message
            );
            e.cwd = Some(env.cwd.display().to_string());
            e.resolved = Some(resolved.display().to_string());
        }
    }
    if s.no_baseline {
        errors.push(OutputError::new(
            "no-baseline",
            "no baseline: there is no plumb.lock and no --baseline; run `plumb lock` to create one"
                .into(),
        ));
    }
    let code = Exit::most_severe([
        Exit::when(!s.errors.is_empty(), Exit::Input),
        Exit::when(s.no_baseline, Exit::NoBaseline),
        Exit::when(s.result.counts.unresolved > 0, Exit::Negative),
        // 002 FR-008: nothing unresolved, but escalated pairs wait on the user.
        Exit::when(s.result.counts.escalated > 0, Exit::WaitingOnUser),
    ]);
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
                for r in &e.requirements {
                    let _ = writeln!(out, "{}", render::requirement_line("  direct", r));
                }
            }
            errors.sort();
            // The summary line already says "no baseline"; print it once.
            for e in errors.iter().filter(|e| e.kind != "no-baseline") {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(out, "{}", render::stale_summary(&s));
            // 003 FR-026: what the result covers.
            let _ = writeln!(out, "{}", render::DECLARED_HARD_ONLY);
        }
    }
    code.code()
}
