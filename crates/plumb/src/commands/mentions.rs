//! `plumb mentions [<target>…] [--touched] [--all]` (003 FR-009; contracts/cli.md): text that
//! names an item without a declared reference. Advisory and read-only.

use std::io::Write;

use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::output::Envelope;

use crate::cli::Cli;
use crate::commands::impact::{corpus_relative, explain_outside};
use crate::exit::Exit;
use crate::{Env, located_input_errors, render, resolve_root};

/// Exit 0 whenever the mentions were computed (unlinked mentions are never a failure), 1 when
/// a narrowing target was refused, 5 when any input could not be read, 3 on schema errors.
pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    targets: &[String],
    touched: bool,
    all: bool,
    out: &mut dyn Write,
) -> i32 {
    let corpus = match crate::load_reading_notlinks(cli, env, out, true) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let root = resolve_root(cli, env).ok();
    let resolved: Vec<String> = targets
        .iter()
        .map(|t| match &root {
            Some(root) => corpus_relative(t, &env.cwd, root),
            None => t.clone(),
        })
        .collect();
    let mut m = mentions(
        &corpus,
        &MentionsRequest {
            targets: &resolved,
            touched,
            all,
        },
    );
    // The scope lists the targets as given.
    m.result.scope.targets = targets.to_vec();
    if let Some(r) = &m.result.refused
        && let Some(given) = targets
            .iter()
            .zip(&resolved)
            .find(|(_, res)| **res == r.value)
            .map(|(g, _)| g.clone())
    {
        if let Some(r) = m.result.refused.as_mut() {
            r.value = given.clone();
        }
        explain_outside(&mut m.result.refused, &given, &env.cwd, root.as_deref());
    }
    let errors = located_input_errors(cli, env, &m.errors, None);
    let code = Exit::most_severe([
        Exit::when(!corpus.input_errors.is_empty(), Exit::Input),
        Exit::when(m.result.refused.is_some(), Exit::Negative),
    ]);
    let mut sorted = errors.clone();
    sorted.sort();
    crate::emit(
        cli,
        out,
        || Envelope::new("mentions", m.complete, &m.result, errors).to_json(),
        |out| {
            for line in render::mentions_lines(&m.result) {
                let _ = writeln!(out, "{line}");
            }
            for e in &sorted {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            for line in render::mentions_summary(&m) {
                let _ = writeln!(out, "{line}");
            }
        },
    );
    code.code()
}
