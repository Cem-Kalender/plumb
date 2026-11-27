//! `plumb requirements <target> [--soft]` (002 US4, T056; FR-025, FR-026).

use std::io::Write;

use plumb_core::output::Envelope;
use plumb_core::requirements::{RequirementsRequest, requirements};

use crate::cli::{Cli, Format};
use crate::commands::impact::corpus_relative;
use crate::exit::Exit;
use crate::{Env, load, located_input_errors, render, resolve_root};

/// Exit 0 when the requirements were computed, 1 when the target was refused, 5 when any input
/// could not be read (contracts/cli.md).
pub fn run(cli: &Cli, env: &Env<'_>, target: &str, soft: bool, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let target = match resolve_root(cli, env) {
        Ok(root) => corpus_relative(target, &env.cwd, &root),
        Err(_) => target.to_string(),
    };
    let r = requirements(
        &corpus,
        &RequirementsRequest {
            target: &target,
            soft,
        },
    );
    let mut errors = located_input_errors(cli, env, &r.errors, None);
    let code = Exit::most_severe([
        if corpus.input_errors.is_empty() {
            Exit::Ok
        } else {
            Exit::Input
        },
        if r.result.refused.is_some() {
            Exit::Negative
        } else {
            Exit::Ok
        },
    ]);
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("requirements", r.complete, &r.result, errors).to_json()
            );
        }
        Format::Text => {
            for line in render::requirements_lines(&r.result) {
                let _ = writeln!(out, "{line}");
            }
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(out, "{}", render::requirements_summary(&r));
        }
    }
    code.code()
}
