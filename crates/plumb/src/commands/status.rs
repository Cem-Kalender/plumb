//! `plumb status` (002 FR-035, FR-036, FR-039): the plain-language overview and the next step.
//! Read-only. The text output is short (addresses, questions, caveats, counts, the next step
//! and the commands that show details) and never prints section texts; the JSON carries the full
//! `StatusReport` with the texts.

use std::io::Write;

use plumb_core::output::Envelope;

use crate::cli::Cli;
use crate::exit::Exit;
use crate::{Env, located_input_errors, render};

/// Exit 0 whenever the overview was computed (the state is in the output; no lock is a state);
/// 5 when some input could not be read (the overview is still printed, with next step
/// `fix-error`); 3 on schema errors (no overview).
pub fn run(cli: &Cli, env: &Env<'_>, out: &mut dyn Write) -> i32 {
    let corpus = match crate::load_reading_notlinks(cli, env, out, true) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let s = plumb_core::status::status(&corpus);
    let errors = located_input_errors(cli, env, &s.errors, None);
    let code = Exit::most_severe([Exit::when(!errors.is_empty(), Exit::Input)]);
    let mut sorted = errors.clone();
    sorted.sort();
    crate::emit(
        cli,
        out,
        || Envelope::new("status", s.complete, &s.result, errors).to_json(),
        |out| {
            let (lines, next) = render::status_lines(&s.result);
            for line in lines {
                let _ = writeln!(out, "{line}");
            }
            for e in &sorted {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            for line in next {
                let _ = writeln!(out, "{line}");
            }
        },
    );
    code.code()
}
