//! `plumb impact <target> [--soft]` (US2, T056). `--changed` and `--baseline` belong to US3.

use std::io::Write;
use std::path::{Component, Path};

use plumb_core::impact::{ImpactRequest, impact};
use plumb_core::output::Envelope;

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, input_output_errors, load, render, resolve_root};

/// A target that names an existing file relative to the working directory (or absolute) is
/// turned into its corpus-relative path, so `plumb impact payment-terms.md` works from inside
/// `rules/`. Anything else is passed on unchanged (an ID, an address, or a corpus-relative
/// path given from the root).
fn corpus_relative(target: &str, cwd: &Path, root: &Path) -> String {
    let candidate = cwd.join(target);
    if !candidate.is_file() {
        return target.to_string();
    }
    let (Ok(file), Ok(root)) = (candidate.canonicalize(), root.canonicalize()) else {
        return target.to_string();
    };
    let Ok(rel) = file.strip_prefix(&root) else {
        return target.to_string();
    };
    let parts: Option<Vec<&str>> = rel
        .components()
        .map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    parts.map_or_else(|| target.to_string(), |p| p.join("/"))
}

/// Exit 0 when the impact was computed, 1 when the target was refused, 5 when any input could
/// not be read (contracts/cli.md).
pub fn run(cli: &Cli, env: &Env<'_>, target: &str, soft: bool, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let target = match resolve_root(cli, &env.cwd) {
        Ok(root) => corpus_relative(target, &env.cwd, &root),
        Err(_) => target.to_string(),
    };
    let i = impact(
        &corpus,
        &ImpactRequest {
            target: &target,
            soft,
        },
    );
    let errors = input_output_errors(&i.errors);
    let code = if !corpus.input_errors.is_empty() {
        Exit::Input
    } else if i.result.refused.is_some() {
        Exit::Negative
    } else {
        Exit::Ok
    };
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("impact", i.complete, &i.result, errors).to_json()
            );
        }
        Format::Text => {
            for line in render::impact_lines(&i.result) {
                let _ = writeln!(out, "{line}");
            }
            let mut errors = errors;
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(out, "{}", render::impact_summary(&i));
        }
    }
    code.code()
}
