//! `plumb check` (002 FR-034; contracts/cli.md): the completion check of the stop hook, by hand,
//! without hook input. Read-only. Prints the same items as the stop hook (the same message,
//! [`crate::hook::completion_message`]) and one summary line.

use std::io::Write;

use plumb_core::completion::{Completion, Outcome};
use plumb_core::output::Envelope;

use crate::cli::Cli;
use crate::exit::Exit;
use crate::{Env, load, located_input_errors, render};

/// Exit 0 complete, 6 waiting on the user, 1 blocked; 5 when any input could not be read (then
/// no outcome is computed: the check never passes on partial input, like the stop hook); 3 on
/// schema errors.
pub fn run(cli: &Cli, env: &Env<'_>, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let errors = located_input_errors(cli, env, &corpus.input_errors, None);
    let has_lock = corpus.lock.is_some();
    let parsed = corpus.parse();
    let complete = corpus.input_errors.is_empty() && parsed.documents.iter().all(|d| d.complete);
    let c: Option<Completion> = errors
        .is_empty()
        .then(|| plumb_core::completion::completion_parsed(&corpus, &parsed));
    let code = Exit::most_severe([
        Exit::when(!errors.is_empty(), Exit::Input),
        match c.as_ref().map(|c| c.outcome) {
            Some(Outcome::Blocked) => Exit::Negative,
            Some(Outcome::WaitingOnUser) => Exit::WaitingOnUser,
            Some(Outcome::Complete) | None => Exit::Ok,
        },
    ]);
    let mut sorted = errors.clone();
    sorted.sort();
    crate::emit(
        cli,
        out,
        || Envelope::new("check", complete && c.is_some(), &c, errors).to_json(),
        |out| {
            if let Some(c) = &c
                && let Some(m) = crate::hook::completion_message(&crate::hook::Items::of(c))
            {
                let _ = writeln!(out, "{}", m.text);
            }
            for e in &sorted {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(out, "{}", render::check_summary(c.as_ref(), has_lock));
        },
    );
    code.code()
}
