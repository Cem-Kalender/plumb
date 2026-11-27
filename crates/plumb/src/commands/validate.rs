//! `plumb validate` (US1, T045).

use std::io::Write;

use plumb_core::output::Envelope;

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, load, located_input_errors, render};

/// `plumb validate` (US1): every finding. Exit 0 without findings, 1 with findings, 5 when
/// any input could not be read (contracts/cli.md).
pub fn run(cli: &Cli, env: &Env<'_>, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let v = plumb_core::validate::validate(&corpus);
    let errors = located_input_errors(cli, env, &v.errors, None);
    let code = if !corpus.input_errors.is_empty() {
        Exit::Input
    } else if v.result.findings.is_empty() {
        Exit::Ok
    } else {
        Exit::Negative
    };
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("validate", v.complete, &v.result, errors).to_json()
            );
        }
        Format::Text => {
            for f in &v.result.findings {
                let _ = writeln!(out, "{}", render::finding_line(f));
            }
            let mut errors = errors;
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(out, "{}", render::validate_summary(&v));
        }
    }
    code.code()
}
