//! `plumb mentions [<target>…] [--touched] [--all]` (003 FR-009; contracts/cli.md): text that
//! names an item without a declared reference. Advisory and read-only.

use std::io::Write;

use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::output::{Envelope, OutputError};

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
            let strict_paths =
                corpus.schema.mentions.unresolved_paths == plumb_core::schema::PathRule::Finding;
            for line in render::mentions_summary(&m, strict_paths) {
                let _ = writeln!(out, "{line}");
            }
        },
    );
    code.code()
}

/// `plumb mentions --review [<target>…] [--touched]` (006 FR-040; contracts/files.md): the
/// review file on stdout (text mode; the file format itself) or its lines in `result.lines`
/// (`--format json`). Exit 0; 1 when a narrowing target was refused; 5 on input errors.
pub fn run_review(
    cli: &Cli,
    env: &Env<'_>,
    targets: &[String],
    touched: bool,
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
    let mut r = plumb_core::review::review(&corpus, &resolved, touched);
    if let Some(e) = &r.result.refused
        && let Some(given) = targets
            .iter()
            .zip(&resolved)
            .find(|(_, res)| **res == e.value)
            .map(|(g, _)| g.clone())
    {
        if let Some(e) = r.result.refused.as_mut() {
            e.value = given.clone();
        }
        explain_outside(&mut r.result.refused, &given, &env.cwd, root.as_deref());
    }
    let errors = located_input_errors(cli, env, &r.errors, None);
    let code = Exit::most_severe([
        Exit::when(!corpus.input_errors.is_empty(), Exit::Input),
        Exit::when(r.result.refused.is_some(), Exit::Negative),
    ]);
    let mut sorted = errors.clone();
    sorted.sort();
    crate::emit(
        cli,
        out,
        || Envelope::new("mentions", r.complete, &r.result, errors).to_json(),
        |out| {
            // A refusal or an input error is no review file: only the problem is printed.
            if let Some(e) = &r.result.refused {
                let _ = writeln!(out, "{}", render::target_error_line(e));
            } else if sorted.is_empty() {
                let _ = write!(out, "{}", r.file());
            }
            for e in &sorted {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
        },
    );
    code.code()
}

/// `plumb mentions --apply <file|->` (006 FR-042–FR-045; contracts/files.md): exit 0 when
/// applied (or nothing to do), 1 when refused (nothing written), 5 on input errors, an
/// unreadable review file or a failed write.
pub fn run_apply(
    cli: &Cli,
    env: &Env<'_>,
    file: &str,
    input: &Result<String, String>,
    out: &mut dyn Write,
) -> i32 {
    let corpus = match crate::load_reading_notlinks(cli, env, out, true) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let review = if file == "-" {
        input.clone()
    } else {
        let path = env.cwd.join(file);
        std::fs::read(&path)
            .map_err(|e| format!("cannot read the review file: {}", e.kind()))
            .and_then(|b| {
                String::from_utf8(b).map_err(|_| "the review file is not UTF-8".to_string())
            })
    };
    let mut run = match &review {
        Ok(text) => plumb_core::review::apply(&corpus, text),
        Err(_) => plumb_core::review::ApplyRun {
            complete: false,
            ..Default::default()
        },
    };
    let mut errors = located_input_errors(cli, env, &run.errors, None);
    if let Err(message) = review {
        errors.push(OutputError {
            kind: "input".into(),
            path: Some(file.to_string()),
            line: None,
            key: None,
            code: None,
            message,
            cwd: None,
            resolved: None,
        });
    }
    if errors.is_empty() && !run.plan.is_empty() {
        let written = resolve_root(cli, env)
            .map_err(|e| crate::fs::ApplyError {
                errors: vec![(crate::fs::NOTLINKS_FILE.to_string(), e.message)],
                written: Vec::new(),
            })
            .and_then(|root| crate::fs::apply_plan(&root, &run.plan));
        if let Err(failure) = written {
            run.complete = false;
            // `edits` lists what was written: nothing, or what a failed rename left replaced.
            run.result
                .edits
                .retain(|x| failure.written.iter().any(|w| *w == x.path.as_str()));
            errors.extend(
                failure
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
                    }),
            );
        }
    }
    let code = Exit::most_severe([
        Exit::when(!errors.is_empty(), Exit::Input),
        Exit::when(run.result.refused.is_some(), Exit::Negative),
    ]);
    let mut sorted = errors.clone();
    sorted.sort();
    let no_errors = errors.is_empty();
    crate::emit(
        cli,
        out,
        || Envelope::new("mentions", run.complete, &run.result, errors).to_json(),
        |out| {
            if no_errors {
                for line in render::apply_lines(&run.result) {
                    let _ = writeln!(out, "{line}");
                }
            }
            for e in &sorted {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
        },
    );
    code.code()
}
