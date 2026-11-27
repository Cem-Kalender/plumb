//! `plumb ack <dependent> --on <dependency> [--origin <address>] --reason <text>`, `ack --prune`
//! and `ack --normalize` (US4, T082; 002 FR-007, FR-022). Writes `plumb.acks` (and
//! `plumb.escalations` when the acknowledged pair was escalated) atomically and never through a
//! link.

use std::io::Write;

use plumb_core::acks::AckRequest;
use plumb_core::output::{Envelope, OutputError};

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, input_output_errors, load, render, resolve_root};

pub struct Args<'a> {
    pub dependent: Option<&'a str>,
    pub on: Option<&'a str>,
    pub reason: Option<&'a str>,
    pub origin: Option<&'a str>,
    pub prune: bool,
    pub normalize: bool,
}

enum Op<'a> {
    Ack(AckRequest<'a>),
    Prune,
    Normalize,
}

fn op<'a>(a: &Args<'a>) -> Result<Op<'a>, &'static str> {
    match (a.dependent, a.on, a.reason, a.prune, a.normalize) {
        (Some(dependent), Some(dependency), Some(reason), false, false) => {
            Ok(Op::Ack(AckRequest {
                dependent,
                dependency,
                origin: a.origin,
                reason,
            }))
        }
        _ if a.origin.is_some() && a.dependent.is_none() => {
            Err("--origin applies only to ack <dependent> --on <dependency> --reason <text>")
        }
        (None, None, None, true, false) => Ok(Op::Prune),
        (None, None, None, false, true) => Ok(Op::Normalize),
        (Some(_), _, _, false, false) => {
            Err("ack needs <dependent>, --on <dependency> and --reason <text>")
        }
        _ => Err(
            "use one of: ack <dependent> --on <dependency> --reason <text> | ack --prune | ack --normalize",
        ),
    }
}

/// Exit 0 when done (written or nothing to change), 1 when refused, 2 on a wrong combination
/// of arguments, 5 on any input error or a failed write (contracts/cli.md).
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
            let _ = writeln!(err, "plumb ack: {message}");
            return Exit::Usage.code();
        }
    };
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let mut run = match &op {
        Op::Ack(req) => plumb_core::acks::ack(&corpus, req),
        Op::Prune => plumb_core::acks::prune(&corpus),
        Op::Normalize => plumb_core::acks::normalize(&corpus),
    };
    let mut errors = input_output_errors(&run.errors);
    // `plumb.acks` and, when an escalation is removed (002 FR-007), `plumb.escalations`: one
    // plan, written with the shared atomic writer (temporary files, then renames).
    let plan = run.plan();
    if !plan.is_empty() {
        let written = resolve_root(cli, env)
            .map_err(|e| vec![(crate::fs::ACKS_FILE.to_string(), e.message)])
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
    let code = if !errors.is_empty() {
        Exit::Input
    } else if run.result.refused.is_some() {
        Exit::Negative
    } else {
        Exit::Ok
    };
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("ack", run.complete, &run.result, errors).to_json()
            );
        }
        Format::Text => {
            for line in render::ack_lines(&run.result) {
                let _ = writeln!(out, "{line}");
            }
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
        }
    }
    code.code()
}
