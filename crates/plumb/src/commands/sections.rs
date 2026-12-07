//! `plumb sections [<file|id>...]` (010 US4, FR-040–FR-042; contracts/cli.md): the section
//! export of `plumb-related`, outside the deterministic core (research R1: this file and
//! `related.rs` are the only commands that use it). Never writes.
//!
//! Exit codes: 0 the export (possibly empty), 1 `sections.unknown`, 3 schema errors, 5 input
//! errors.

use std::io::Write;

use plumb_core::output::Envelope;
use plumb_related::sections::SectionsResult;
use plumb_related::segments::words;

use crate::cli::Cli;
use crate::exit::Exit;
use crate::render::{esc, plural};
use crate::{Env, load, located_input_errors};

pub fn run(cli: &Cli, env: &Env<'_>, targets: &[String], out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let targets: Vec<&str> = targets.iter().map(String::as_str).collect();
    let run = plumb_related::sections::sections(&corpus, &targets);
    let errors = located_input_errors(cli, env, &run.errors, None);
    let code = Exit::most_severe([
        Exit::when(!errors.is_empty(), Exit::Input),
        Exit::when(run.result.refused.is_some(), Exit::Negative),
    ]);
    let mut sorted = errors.clone();
    sorted.sort();
    crate::emit(
        cli,
        out,
        || Envelope::new("sections", run.complete, &run.result, errors).to_json(),
        |out| {
            if sorted.is_empty() {
                for line in lines(&run.result) {
                    let _ = writeln!(out, "{line}");
                }
            }
            for e in &sorted {
                let _ = writeln!(out, "{}", crate::render::error_line(e));
            }
        },
    );
    code.code()
}

/// The text (contracts/cli.md): one line per segment, `<path>:<line>  <address or (within ›
/// heading)>  <n> words`, then one line per skipped file; the JSON carries prose and signals.
pub fn lines(r: &SectionsResult) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(x) = &r.refused {
        out.push(format!("refused: {} \"{}\"", x.rule, esc(&x.value)));
        out.push(format!("  {}", esc(&x.hint)));
        return out;
    }
    if r.segments.is_empty() {
        out.push("plumb sections: no segments".to_string());
    }
    for s in &r.segments {
        let c = &s.segment;
        let place = match (&c.address, &c.within) {
            (Some(a), _) => esc(a),
            (None, within) => format!(
                "({} › {})",
                esc(within.as_deref().unwrap_or_default()),
                esc(c.heading.as_deref().unwrap_or_default())
            ),
        };
        out.push(format!(
            "{}:{}  {place}  {}",
            esc(c.path.as_str()),
            c.lines[0],
            plural(words(&s.prose).len(), "word", "words")
        ));
    }
    for p in &r.skipped {
        out.push(format!("skipped: {} (no usable ID)", esc(p.as_str())));
    }
    out
}
