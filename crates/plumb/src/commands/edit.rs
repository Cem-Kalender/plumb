//! `plumb new`, `plumb link` and `plumb rename-id` (US6, T101): the core plans the edit, the CLI
//! applies it (`fs::apply_plan`: no writes through symbolic links, temporary files, then
//! renames; a failure writes nothing, a partial rename failure is listed path by path).
//!
//! Exit codes (contracts/cli.md): 0 written or nothing to change, 1 refused, 3 schema errors,
//! 5 input errors (unreadable corpus files, malformed lock or acks) or a write failure.

use std::io::Write;

use plumb_core::Corpus;
use plumb_core::edit::{Edit, link, new_doc, rename_id};
use plumb_core::output::{Envelope, OutputError};

use crate::cli::Cli;
use crate::exit::Exit;
use crate::fs::apply_plan;
use crate::{Env, load, located_input_errors, render, resolve_root};

pub fn run_new(
    cli: &Cli,
    env: &Env<'_>,
    doc_type: &str,
    title: &str,
    id: Option<&str>,
    out: &mut dyn Write,
) -> i32 {
    run(cli, env, "new", out, |c| new_doc(c, doc_type, title, id))
}

pub fn run_link(
    cli: &Cli,
    env: &Env<'_>,
    source: &str,
    ref_type: &str,
    target: &str,
    out: &mut dyn Write,
) -> i32 {
    run(cli, env, "link", out, |c| link(c, source, ref_type, target))
}

pub fn run_rename(cli: &Cli, env: &Env<'_>, old: &str, new: &str, out: &mut dyn Write) -> i32 {
    run(cli, env, "rename-id", out, |c| rename_id(c, old, new))
}

fn run(
    cli: &Cli,
    env: &Env<'_>,
    command: &str,
    out: &mut dyn Write,
    plan: impl FnOnce(&Corpus) -> Edit,
) -> i32 {
    let mut corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let root = match resolve_root(cli, env) {
        Ok(r) => r,
        Err(_) => unreachable!("load resolved the root"),
    };
    // 006 FR-025 (c): rename-id rewrites `plumb.notlinks` (never refusing because of it).
    if command == "rename-id" {
        crate::fs::load_notlinks(&root, &mut corpus, false);
    }
    let e = plan(&corpus);
    let mut errors = located_input_errors(cli, env, &e.errors, None);
    let mut complete = e.complete;
    let mut output = e.output();
    if errors.is_empty()
        && e.result.refused.is_none()
        && !e.plan.is_empty()
        && let Err(failure) = apply_plan(&root, &e.plan)
    {
        complete = false;
        // `edits` lists what was written: nothing, or what a failed rename left replaced.
        output
            .edits
            .retain(|x| failure.written.iter().any(|w| *w == x.path.as_str()));
        errors = failure
            .errors
            .into_iter()
            .map(|(path, message)| OutputError {
                kind: "input".into(),
                path: Some(path),
                line: None,
                key: None,
                code: None,
                message,
                cwd: None,
                resolved: None,
            })
            .collect();
    }
    let code = Exit::most_severe([
        Exit::when(!errors.is_empty(), Exit::Input),
        Exit::when(e.result.refused.is_some(), Exit::Negative),
    ]);
    let mut sorted = errors.clone();
    sorted.sort();
    let no_errors = errors.is_empty();
    crate::emit(
        cli,
        out,
        || Envelope::new(command, complete, &output, errors).to_json(),
        |out| {
            if let Some(r) = &e.result.refused {
                let _ = writeln!(out, "plumb {command}: refused: {}", render::refusal_line(r));
            } else if no_errors {
                if output.edits.is_empty() {
                    let _ = writeln!(out, "plumb {command}: nothing to change");
                }
                for x in &output.edits {
                    let verb = if x.kind == "create" {
                        "created"
                    } else {
                        "modified"
                    };
                    let _ = writeln!(out, "{verb} {}", render::esc(x.path.as_str()));
                }
                if let Some(n) = &e.new {
                    for f in &n.fill_in {
                        let _ = writeln!(out, "fill in: {}", render::esc(f));
                    }
                    for c in &n.constraints {
                        let _ = writeln!(out, "not met yet: {}", render::esc(c));
                    }
                }
            }
            for err in &sorted {
                let _ = writeln!(out, "{}", render::error_line(err));
            }
        },
    );
    code.code()
}
