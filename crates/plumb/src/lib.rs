//! plumb CLI library: discovery, file writes, output rendering and hook adapters. `run` is the
//! whole program, callable in-process so tests can inject the directory listing and the
//! thread count (determinism gate).

pub mod cli;
pub mod commands;
pub mod exit;
pub mod fs;
pub mod hook;
pub mod render;

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Parser;
use plumb_core::output::{Envelope, OutputError};
use plumb_core::{Corpus, InputError, InputErrorKind};
use serde::Serialize;

use crate::cli::{Cli, Command, Format, HookAgent};
use crate::exit::Exit;
use crate::fs::{Lister, LoadError, find_root, load_corpus};

/// The process environment, injectable for tests.
pub struct Env<'a> {
    pub cwd: PathBuf,
    pub lister: &'a dyn Lister,
    /// Size of the rayon pool; `None` uses rayon's default.
    pub threads: Option<usize>,
}

/// Run plumb with `args` (including the program name) and an empty stdin. Returns the exit
/// code.
pub fn run<I, T>(args: I, env: &Env<'_>, out: &mut dyn Write, err: &mut dyn Write) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_io(args, env, &mut std::io::empty(), out, err)
}

/// Run plumb with `args` and `stdin`. Only the hook adapters read stdin (all of it, before
/// anything else runs); other commands never touch it, so they cannot block on a terminal.
pub fn run_io<I, T>(
    args: I,
    env: &Env<'_>,
    stdin: &mut dyn std::io::Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let code = if e.use_stderr() {
                Exit::Usage.code()
            } else {
                Exit::Ok.code()
            };
            let text = e.render().to_string();
            let _ = if e.use_stderr() {
                write!(err, "{text}")
            } else {
                write!(out, "{text}")
            };
            return code;
        }
    };
    let input = if matches!(cli.command, Command::Hook { .. }) {
        let mut bytes = Vec::new();
        match stdin.read_to_end(&mut bytes) {
            Ok(_) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(e) => Err(format!("cannot read the hook input: {}", e.kind())),
        }
    } else {
        Ok(String::new())
    };
    let input = &input;
    match env.threads {
        Some(n) => match rayon::ThreadPoolBuilder::new().num_threads(n).build() {
            Ok(pool) => {
                // Output is buffered so the closure is Send; written once the command ends.
                let (code, o, e) = pool.install(|| {
                    let (mut o, mut e) = (Vec::new(), Vec::new());
                    let code = dispatch(&cli, env, input, &mut o, &mut e);
                    (code, o, e)
                });
                let _ = out.write_all(&o);
                let _ = err.write_all(&e);
                code
            }
            Err(e) => {
                let _ = writeln!(err, "plumb: cannot start thread pool: {e}");
                Exit::Input.code()
            }
        },
        None => dispatch(&cli, env, input, out, err),
    }
}

fn dispatch(
    cli: &Cli,
    env: &Env<'_>,
    input: &Result<String, String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match &cli.command {
        Command::Validate => commands::validate::run(cli, env, out),
        Command::Impact {
            target,
            soft,
            changed: false,
            baseline: None,
        } => commands::impact::run(cli, env, target, *soft, out),
        Command::Impact {
            target,
            soft,
            changed: true,
            baseline,
        } => commands::impact::run_changed(cli, env, target, *soft, baseline.as_deref(), out),
        Command::Impact { .. } => {
            let _ = writeln!(err, "plumb impact: --baseline applies only with --changed");
            Exit::Usage.code()
        }
        Command::Hook {
            agent: HookAgent::Claude { event },
        } => commands::hook::run(cli, env, event, input, out),
        Command::Stale { baseline } => commands::stale::run(cli, env, baseline.as_deref(), out),
        Command::Lock { check } => commands::lock::run(cli, env, *check, out),
        Command::Ack {
            dependent,
            on,
            reason,
            prune,
            normalize,
        } => commands::ack::run(
            cli,
            env,
            commands::ack::Args {
                dependent: dependent.as_deref(),
                on: on.as_deref(),
                reason: reason.as_deref(),
                prune: *prune,
                normalize: *normalize,
            },
            out,
            err,
        ),
        Command::Graph => commands::graph::run(cli, env, out),
        Command::New {
            doc_type,
            title,
            id,
        } => commands::edit::run_new(cli, env, doc_type, title, id.as_deref(), out),
        Command::Link {
            source,
            ref_type,
            target,
        } => commands::edit::run_link(cli, env, source, ref_type, target, out),
        Command::RenameId { old, new } => commands::edit::run_rename(cli, env, old, new, out),
        Command::Guide {
            out: out_arg,
            check,
        } => commands::guide::run(cli, env, out_arg.as_deref(), *check, out),
        Command::DebugParse => debug_parse(cli, env, out),
    }
}

/// Resolve the corpus root: `--root` (relative to the working directory) or the nearest
/// ancestor containing `plumb.toml`.
pub(crate) fn resolve_root(cli: &Cli, cwd: &Path) -> Result<PathBuf, Box<OutputError>> {
    let no_corpus = |message: String| {
        Box::new(OutputError {
            code: None,
            kind: "no-corpus".into(),
            path: None,
            line: None,
            key: None,
            message,
        })
    };
    match &cli.root {
        Some(r) => {
            let root = cwd.join(r);
            if root.join(fs::SCHEMA_FILE).is_file() {
                Ok(root)
            } else {
                Err(no_corpus(format!(
                    "no plumb.toml in --root `{}`",
                    r.display()
                )))
            }
        }
        None => find_root(cwd).ok_or_else(|| {
            no_corpus(
                "no plumb.toml found in the working directory or any parent; pass --root".into(),
            )
        }),
    }
}

/// Output for failures before any result exists (no corpus, schema errors): exit 3.
fn emit_errors(cli: &Cli, out: &mut dyn Write, errors: Vec<OutputError>) -> i32 {
    match cli.format {
        Format::Json => {
            let env = Envelope::new(cli.command.name(), false, serde_json::Value::Null, errors);
            let _ = write!(out, "{}", env.to_json());
        }
        Format::Text => {
            let mut errors = errors;
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
        }
    }
    Exit::Schema.code()
}

/// Load the corpus or produce the exit-3 output.
pub(crate) fn load(cli: &Cli, env: &Env<'_>, out: &mut dyn Write) -> Result<Corpus, i32> {
    let root = resolve_root(cli, &env.cwd).map_err(|e| emit_errors(cli, out, vec![*e]))?;
    load_corpus(&root, env.lister)
        .map_err(|LoadError::Schema(errors)| emit_errors(cli, out, errors))
}

/// Input errors as output errors (paths are corpus-relative).
pub fn input_output_errors(errors: &[InputError]) -> Vec<OutputError> {
    errors
        .iter()
        .map(|e| OutputError {
            kind: match e.kind {
                InputErrorKind::Encoding
                | InputErrorKind::Unreadable
                | InputErrorKind::InvalidPath => "input".into(),
                InputErrorKind::Lock => "lock".into(),
                InputErrorKind::Acks => "acks".into(),
            },
            path: Some(e.path.clone()),
            line: e.line,
            key: None,
            code: None,
            message: e.message.clone(),
        })
        .collect()
}

#[derive(Serialize)]
struct DumpDoc {
    path: String,
    id: Option<String>,
    doc_type: Option<String>,
    sections: Vec<String>,
    references: Vec<String>,
}

#[derive(Serialize)]
struct Dump {
    documents: Vec<DumpDoc>,
    edges: Vec<String>,
    findings: Vec<plumb_core::validate::finding::Finding>,
}

/// Hidden `debug-parse`: everything discovery and parsing produced. A testing aid for the
/// determinism harness until real commands exist; not part of the output contract.
fn debug_parse(cli: &Cli, env: &Env<'_>, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let parsed = corpus.parse();
    let mut findings = Vec::new();
    let documents = parsed
        .documents
        .iter()
        .map(|d| {
            findings.extend(d.findings.iter().cloned());
            DumpDoc {
                path: d.path.to_string(),
                id: d.id.as_ref().map(ToString::to_string),
                doc_type: d.doc_type.clone(),
                sections: d
                    .sections
                    .iter()
                    .map(|s| format!("{}@{}", s.anchor, s.heading_line))
                    .collect(),
                references: d
                    .references()
                    .map(|r| {
                        format!(
                            "{} -{}-> {} @{}",
                            r.source, r.ref_type, r.target, r.loc.line
                        )
                    })
                    .collect(),
            }
        })
        .collect();
    plumb_core::validate::finding::sort_findings(&mut findings);
    let edges: Vec<String> = parsed
        .graph
        .edges()
        .into_iter()
        .map(|(a, b, kind)| {
            let kind = match kind {
                plumb_core::graph::EdgeKind::Contains => "contains",
                plumb_core::graph::EdgeKind::Ref { ref_type, .. } => ref_type.as_str(),
            };
            format!("{a} -{kind}-> {b}")
        })
        .collect();
    let complete = corpus.input_errors.is_empty() && parsed.documents.iter().all(|d| d.complete);
    let errors = input_output_errors(&corpus.input_errors);
    let code = if errors.is_empty() {
        Exit::Ok
    } else {
        Exit::Input
    };
    let dump = Dump {
        documents,
        edges,
        findings,
    };
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("debug-parse", complete, dump, errors).to_json()
            );
        }
        Format::Text => {
            let _ = writeln!(
                out,
                "{}, {}, {}",
                render::plural(dump.documents.len(), "document", "documents"),
                render::plural(dump.edges.len(), "edge", "edges"),
                render::plural(dump.findings.len(), "finding", "findings")
            );
            for f in &dump.findings {
                let _ = writeln!(out, "{}", render::finding_line(f));
            }
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
        }
    }
    code.code()
}
