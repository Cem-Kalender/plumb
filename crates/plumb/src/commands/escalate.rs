//! `plumb escalate <dependent> --on <dependency> [--origin <address>] --question <text>`,
//! `escalate --finding <path> --rule <rule> --value <value> --question <text>`,
//! `escalate --prune` and `escalate --normalize` (002 FR-001–FR-006; contracts/cli.md). The core
//! plans; this module applies the plan with the shared atomic writer (never through a link).
//!
//! Exit codes: 0 written or nothing to change, 1 refused, 2 wrong combination of arguments,
//! 3 schema errors, 5 input errors or a failed write.

use std::io::Write;
use std::path::Path;

use plumb_core::edit::escalate::{
    EscalateRun, FindingRequest, PairRequest, escalate_finding, escalate_pair, normalize, prune,
};
use plumb_core::output::{Envelope, OutputError};

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, load, located_input_errors, render, resolve_root};

pub struct Args<'a> {
    pub dependent: Option<&'a str>,
    pub on: Option<&'a str>,
    pub origin: Option<&'a str>,
    pub question: Option<&'a str>,
    pub finding: Option<&'a Path>,
    pub rule: Option<&'a str>,
    pub value: Option<&'a str>,
    pub prune: bool,
    pub normalize: bool,
}

enum Op<'a> {
    Pair {
        dependent: &'a str,
        dependency: &'a str,
        origin: Option<&'a str>,
        question: &'a str,
    },
    Finding {
        path: &'a Path,
        rule: &'a str,
        value: &'a str,
        question: &'a str,
    },
    Prune,
    Normalize,
}

const FORMS: &str = "use one of: escalate <dependent> --on <dependency> [--origin <address>] --question <text> | escalate --finding <path> --rule <rule> --value <value> --question <text> | escalate --prune | escalate --normalize";

fn op<'a>(a: &Args<'a>) -> Result<Op<'a>, &'static str> {
    let pair_args = a.dependent.is_some() || a.on.is_some() || a.origin.is_some();
    let finding_args = a.finding.is_some() || a.rule.is_some() || a.value.is_some();
    let edit_args = pair_args || finding_args || a.question.is_some();
    match (a.prune, a.normalize) {
        (true, false) if !edit_args => return Ok(Op::Prune),
        (false, true) if !edit_args => return Ok(Op::Normalize),
        (false, false) => {}
        _ => return Err(FORMS),
    }
    if pair_args && finding_args {
        return Err(FORMS);
    }
    if finding_args {
        return match (a.finding, a.rule, a.value, a.question) {
            (Some(path), Some(rule), Some(value), Some(question)) => Ok(Op::Finding {
                path,
                rule,
                value,
                question,
            }),
            _ => Err(
                "escalate --finding needs <path>, --rule <rule>, --value <value> and --question <text>",
            ),
        };
    }
    match (a.dependent, a.on, a.question) {
        (Some(dependent), Some(dependency), Some(question)) => Ok(Op::Pair {
            dependent,
            dependency,
            origin: a.origin,
            question,
        }),
        (Some(_), _, _) => {
            Err("escalate needs <dependent>, --on <dependency> and --question <text>")
        }
        _ => Err(FORMS),
    }
}

/// The corpus-relative form of `--finding <path>`: the path itself when it names a corpus file,
/// otherwise the path relative to the working directory when that lies under the root; else
/// as given (and then refused as `no-finding` if nothing matches).
fn finding_path(
    given: &Path,
    corpus: &plumb_core::Corpus,
    env: &Env<'_>,
    root: Option<&Path>,
) -> String {
    let slashed = given.to_string_lossy().replace('\\', "/");
    if plumb_core::model::RelPath::new(&slashed).is_ok_and(|p| corpus.files().contains_key(&p)) {
        return slashed;
    }
    root.and_then(|r| crate::hook::corpus_path(&slashed, &env.cwd, r))
        .unwrap_or(slashed)
}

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
            let _ = writeln!(err, "plumb escalate: {message}");
            return Exit::Usage.code();
        }
    };
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let root = resolve_root(cli, env);
    let mut run: EscalateRun = match op {
        Op::Pair {
            dependent,
            dependency,
            origin,
            question,
        } => escalate_pair(
            &corpus,
            &PairRequest {
                dependent,
                dependency,
                origin,
                question,
            },
        ),
        Op::Finding {
            path,
            rule,
            value,
            question,
        } => {
            let path = finding_path(path, &corpus, env, root.as_deref().ok());
            escalate_finding(
                &corpus,
                &FindingRequest {
                    path: &path,
                    rule,
                    value,
                    question,
                },
            )
        }
        Op::Prune => prune(&corpus),
        Op::Normalize => normalize(&corpus),
    };
    let mut errors = located_input_errors(cli, env, &run.errors, None);
    if !errors.is_empty() {
        // Never write from partial input: a missing file could hide a pair or a finding.
        if run.result.refused.is_none() {
            run.result = Default::default();
        }
    } else if !run.plan.is_empty() {
        let written = root
            .map_err(|e| vec![(crate::fs::ESCALATIONS_FILE.to_string(), e.message)])
            .and_then(|root| crate::fs::apply_plan(&root, &run.plan).map_err(|f| f.errors));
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
                Envelope::new("escalate", run.complete, &run.result, errors).to_json()
            );
        }
        Format::Text => {
            for line in render::escalate_lines(&run.result) {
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
