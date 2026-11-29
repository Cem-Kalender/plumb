//! `plumb requirements <target> [--soft]` (002 US4, T056; FR-025, FR-026).

use std::io::Write;

use plumb_core::output::Envelope;
use plumb_core::requirements::{RequirementsRequest, requirements};

use crate::cli::{Cli, Format};
use crate::commands::impact::{corpus_relative, explain_outside};
use crate::exit::Exit;
use crate::{Env, located_input_errors, render, resolve_root};

/// Exit 0 when the requirements were computed, 1 when the target was refused, 5 when any input
/// could not be read (contracts/cli.md).
pub fn run(cli: &Cli, env: &Env<'_>, target: &str, soft: bool, out: &mut dyn Write) -> i32 {
    let corpus = match crate::load_reading_notlinks(cli, env, out, false) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let root = resolve_root(cli, env).ok();
    let given = target;
    let target = match &root {
        Some(root) => corpus_relative(target, &env.cwd, root),
        None => target.to_string(),
    };
    let mut r = requirements(
        &corpus,
        &RequirementsRequest {
            target: &target,
            soft,
        },
    );
    explain_outside(&mut r.result.refused, given, &env.cwd, root.as_deref());
    let mut errors = located_input_errors(cli, env, &r.errors, None);
    let code = Exit::most_severe([
        Exit::when(!corpus.input_errors.is_empty(), Exit::Input),
        Exit::when(r.result.refused.is_some(), Exit::Negative),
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
            // 003 FR-026: what the result covers (a refused target has no result).
            if r.result.refused.is_none() {
                let _ = writeln!(out, "{}", render::DECLARED_ONLY);
            }
        }
    }
    code.code()
}
