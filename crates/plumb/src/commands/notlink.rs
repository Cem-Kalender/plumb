//! `plumb notlink <from> <to> --text <text> --reason <reason>`, `notlink --prune` and `notlink
//! --normalize` (006 FR-020–FR-025; contracts/cli.md), and (010 D2) `notlink <a> <b> --related
//! --reason <why>`: not-a-link records in `plumb.notlinks`,
//! written atomically, as `ack` writes `plumb.acks`. A mention-state reader (FR-025 (a)): a
//! malformed line is the input error `notlinks` (exit 5) and nothing is written.

use std::io::Write;

use plumb_core::notlinks::NotlinkRequest;
use plumb_core::output::{Envelope, OutputError};

use crate::cli::Cli;
use crate::exit::Exit;
use crate::{Env, located_input_errors, render, resolve_root};

pub struct Args<'a> {
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
    pub text: Option<&'a str>,
    pub reason: Option<&'a str>,
    pub prune: bool,
    pub normalize: bool,
    /// 010 D2: `--related`.
    pub related: bool,
}

enum Op<'a> {
    Add(NotlinkRequest<'a>),
    /// 010 D2: (a, b, reason).
    Related(&'a str, &'a str, &'a str),
    Prune,
    Normalize,
}

fn op<'a>(a: &Args<'a>) -> Result<Op<'a>, &'static str> {
    if a.related {
        return match (a.from, a.to, a.text, a.reason, a.prune, a.normalize) {
            (Some(from), Some(to), None, Some(reason), false, false) => {
                Ok(Op::Related(from, to, reason))
            }
            (_, _, Some(_), _, _, _) => Err("--text does not apply with --related"),
            _ => Err("notlink --related needs <a>, <b> and --reason <text>"),
        };
    }
    match (a.from, a.to, a.text, a.reason, a.prune, a.normalize) {
        (Some(from), Some(to), Some(text), Some(reason), false, false) => {
            Ok(Op::Add(NotlinkRequest {
                from,
                to,
                text,
                reason,
            }))
        }
        (None, None, None, None, true, false) => Ok(Op::Prune),
        (None, None, None, None, false, true) => Ok(Op::Normalize),
        (Some(_), _, _, _, false, false) => {
            Err("notlink needs <from>, <to>, --text <text> and --reason <text>")
        }
        _ => Err(
            "use one of: notlink <from> <to> --text <text> --reason <text> | notlink --prune | notlink --normalize",
        ),
    }
}

/// Exit 0 when done (written or nothing to change), 1 when refused, 2 on a wrong combination
/// of arguments, 5 on any input error (a malformed `plumb.notlinks` line included) or a failed
/// write.
pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    args: Args<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let op = match op(&args) {
        Ok(op) => op,
        Err(message) => {
            let _ = writeln!(err, "plumb notlink: {message}");
            return Exit::Usage.code();
        }
    };
    let corpus = match crate::load_reading_notlinks(cli, env, out, true) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let mut run = match &op {
        Op::Add(req) => plumb_core::notlinks::notlink(&corpus, req),
        Op::Related(from, to, reason) => {
            plumb_core::notlinks::notlink_related(&corpus, from, to, reason)
        }
        Op::Prune => plumb_core::notlinks::prune(&corpus),
        Op::Normalize => plumb_core::notlinks::normalize(&corpus),
    };
    let mut errors = located_input_errors(cli, env, &run.errors, None);
    let plan = run.plan();
    if errors.is_empty() && !plan.is_empty() {
        let written = resolve_root(cli, env)
            .map_err(|e| vec![(crate::fs::NOTLINKS_FILE.to_string(), e.message)])
            .and_then(|root| crate::fs::apply_plan(&root, &plan).map_err(|f| f.errors));
        if let Err(failures) = written {
            run.result = Default::default();
            run.complete = false;
            errors.extend(failures.into_iter().map(|(path, message)| OutputError {
                kind: "input".into(),
                path: Some(path),
                line: None,
                key: None,
                code: None,
                message,
                cwd: None,
                resolved: None,
            }));
        }
    }
    let code = Exit::most_severe([
        Exit::when(!errors.is_empty(), Exit::Input),
        Exit::when(run.result.refused.is_some(), Exit::Negative),
    ]);
    let mut sorted = errors.clone();
    sorted.sort();
    crate::emit(
        cli,
        out,
        || Envelope::new("notlink", run.complete, &run.result, errors).to_json(),
        |out| {
            for line in render::notlink_lines(&run.result) {
                let _ = writeln!(out, "{line}");
            }
            for e in &sorted {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
        },
    );
    code.code()
}
