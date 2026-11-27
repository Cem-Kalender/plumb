//! `plumb ref-profile [--ref-type <name>]` (003 US3, T058; FR-021–FR-024). Read-only: never
//! writes `plumb.toml` or any other file; suggestions are text to copy.

use std::io::Write;

use plumb_core::output::Envelope;
use plumb_core::profile::{ProfileRequest, ref_profile};

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, load, located_input_errors, render};

/// Exit 0 when the profile was computed, 1 when `--ref-type` names an unknown reference type,
/// 5 when any input could not be read (003 contracts/cli.md; 2 and 3 as every command).
pub fn run(cli: &Cli, env: &Env<'_>, ref_type: Option<&str>, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let p = ref_profile(&corpus, &ProfileRequest { ref_type });
    let mut errors = located_input_errors(cli, env, &p.errors, None);
    let code = Exit::most_severe([
        Exit::when(!corpus.input_errors.is_empty(), Exit::Input),
        Exit::when(p.result.refused.is_some(), Exit::Negative),
    ]);
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("ref-profile", p.complete, &p.result, errors).to_json()
            );
        }
        Format::Text => {
            for line in render::ref_profile_lines(&p.result) {
                let _ = writeln!(out, "{line}");
            }
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(out, "{}", render::ref_profile_summary(&p, ref_type));
        }
    }
    code.code()
}
